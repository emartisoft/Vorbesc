// Markdown notebook storage.
//
// Notes are plain `.md` files in `%APPDATA%\vorbesc\notes`. The panel keeps one
// file open at a time, writes edits automatically after a short pause, and
// remembers the open file in the application settings so the next session
// starts where the previous one ended.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::i18n::{self, Language};

/// How long typing must pause before the note is written to disk.
const AUTOSAVE_DELAY: Duration = Duration::from_millis(800);

#[derive(Clone, Debug)]
pub struct NoteEntry {
    pub path: PathBuf,
    pub title: String,
    modified: SystemTime,
}

/// The Markdown actions offered by the notebook toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownFormat {
    Bold,
    Italic,
    Strike,
    Heading,
    Bullet,
    Numbered,
    Code,
    CodeBlock,
    Link,
    HorizontalRule,
    Table,
}

pub struct Notebook {
    dir: PathBuf,
    language: Language,
    pub entries: Vec<NoteEntry>,
    active: Option<PathBuf>,
    pub content: String,
    pub preview: bool,
    pub dirty: bool,
    last_edit: Option<Instant>,
    /// Cursor/selection in the editor, as char indices.
    pub selection: Option<(usize, usize)>,
    /// Set after loading or creating a note so the editor puts the caret at 0.
    pub reset_cursor: bool,
    pub status: String,
    pub error: Option<String>,
}

impl Notebook {
    /// Opens the notes folder and restores `last_note` (or the newest note).
    pub fn open(last_note: &str, language: Language) -> Self {
        Self::in_dir(default_dir(), last_note, language)
    }

    fn in_dir(dir: PathBuf, last_note: &str, language: Language) -> Self {
        let _ = fs::create_dir_all(&dir);
        let mut notebook = Self {
            dir,
            language,
            entries: Vec::new(),
            active: None,
            content: String::new(),
            preview: false,
            dirty: false,
            last_edit: None,
            selection: None,
            reset_cursor: false,
            status: i18n::tr(language, "Otomatik kayıt açık.").to_string(),
            error: None,
        };
        notebook.scan();

        let restored = if last_note.is_empty() {
            None
        } else {
            // Newer settings store the full path (Save As may write outside the
            // notes folder); older ones stored just the file name.
            let candidate = PathBuf::from(last_note);
            if candidate.is_file() {
                Some(candidate)
            } else {
                notebook
                    .entries
                    .iter()
                    .find(|entry| {
                        entry.path.file_name().and_then(|name| name.to_str()) == Some(last_note)
                    })
                    .map(|entry| entry.path.clone())
            }
        };
        match restored.or_else(|| notebook.entries.first().map(|entry| entry.path.clone())) {
            Some(path) => notebook.load(&path),
            None => notebook.create_note(),
        }
        notebook
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
        if self.dirty {
            self.status = i18n::tr(language, "Kaydediliyor…").to_string();
        } else {
            self.status = i18n::tr(language, "Otomatik kayıt açık.").to_string();
        }
    }

    pub fn active_path(&self) -> Option<&Path> {
        self.active.as_deref()
    }

    pub fn active_file_name(&self) -> Option<String> {
        self.active
            .as_ref()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .map(str::to_string)
    }

    pub fn active_title(&self) -> Option<String> {
        let path = self.active.as_ref()?;
        if let Some(entry) = self.entries.iter().find(|entry| &entry.path == path) {
            return Some(entry.title.clone());
        }
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::to_string)
    }

    /// Re-reads the notes folder so external edits and new files show up.
    pub fn scan(&mut self) {
        self.entries.clear();
        let Ok(read_dir) = fs::read_dir(&self.dir) else {
            return;
        };
        for entry in read_dir.flatten() {
            let path = entry.path();
            if !is_markdown(&path) {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(UNIX_EPOCH);
            let fallback = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("Not")
                .to_string();
            let content = fs::read_to_string(&path).unwrap_or_default();
            self.entries.push(NoteEntry {
                path,
                title: title_from(&content, &fallback),
                modified,
            });
        }
        self.sort_entries();
    }

    /// Loads a note from disk. The current note must already be saved.
    fn load(&mut self, path: &Path) {
        match fs::read_to_string(path) {
            Ok(content) => {
                self.content = content;
                self.active = Some(path.to_path_buf());
                self.dirty = false;
                self.last_edit = None;
                self.selection = Some((0, 0));
                self.reset_cursor = true;
                self.error = None;
                self.status = i18n::tr(self.language, "Not yüklendi.").to_string();
                self.refresh_active_entry();
            }
            Err(error) => {
                self.error = Some(i18n::format(
                    self.language,
                    "Not okunamadı: {error}",
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    /// Saves the open note, creating a fresh file if none exists yet.
    pub fn save(&mut self) -> bool {
        let path = match self.active.clone() {
            Some(path) => path,
            None => {
                self.create_note();
                let Some(path) = self.active.clone() else {
                    return false;
                };
                path
            }
        };
        match fs::write(&path, &self.content) {
            Ok(()) => {
                self.dirty = false;
                self.last_edit = None;
                self.error = None;
                self.status = i18n::tr(self.language, "Kaydedildi.").to_string();
                self.refresh_active_entry();
                true
            }
            Err(error) => {
                self.error = Some(i18n::format(
                    self.language,
                    "Not kaydedilemedi: {error}",
                    &[("error", &error.to_string())],
                ));
                false
            }
        }
    }

    pub fn save_if_dirty(&mut self) {
        if self.dirty {
            self.save();
        }
    }

    pub fn autosave_due(&self) -> bool {
        self.dirty
            && self
                .last_edit
                .is_some_and(|instant| instant.elapsed() >= AUTOSAVE_DELAY)
    }

    pub fn mark_edited(&mut self) {
        self.dirty = true;
        self.last_edit = Some(Instant::now());
        self.status = i18n::tr(self.language, "Kaydediliyor…").to_string();
    }

    /// Creates a new note and opens it. The user picks the file name (and
    /// folder) in a save dialog; the note is saved there with a `.md`
    /// extension when the name has none.
    pub fn new_note(&mut self) -> bool {
        if self.active.is_some() && !self.save() {
            return false;
        }
        let Some(mut path) = self.prompt_new_path() else {
            return false;
        };
        if path.extension().is_none() {
            path.set_extension("md");
        }
        self.create_note_at(path)
    }

    /// Asks for a file name for a new note. Returns `None` when the dialog
    /// is cancelled.
    fn prompt_new_path(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title(i18n::tr(self.language, "Yeni not"))
            .add_filter(i18n::tr(self.language, "Markdown"), &["md", "markdown"])
            .set_file_name(i18n::tr(self.language, "Yeni not"))
            .set_directory(&self.dir)
            .save_file()
    }

    /// Opens another note from the list.
    pub fn switch_to(&mut self, index: usize) -> bool {
        let Some(path) = self.entries.get(index).map(|entry| entry.path.clone()) else {
            return false;
        };
        if self.active.as_deref() == Some(path.as_path()) {
            return false;
        }
        if self.active.is_some() && !self.save() {
            return false;
        }
        self.load(&path);
        self.error.is_none()
    }

    /// Imports a Markdown file from anywhere into the notebook folder and opens
    /// it. Returns false when the dialog is cancelled or the file cannot be read.
    pub fn import_from_dialog(&mut self) -> bool {
        let Some(source) = rfd::FileDialog::new()
            .set_title(i18n::tr(self.language, "Markdown notu aç"))
            .add_filter(
                i18n::tr(self.language, "Markdown"),
                &["md", "markdown", "txt"],
            )
            .pick_file()
        else {
            return false;
        };
        let content = match fs::read_to_string(&source) {
            Ok(content) => content,
            Err(error) => {
                self.error = Some(i18n::format(
                    self.language,
                    "Dosya okunamadı: {error}",
                    &[("error", &error.to_string())],
                ));
                return false;
            }
        };
        if self.active.is_some() && !self.save() {
            return false;
        }

        let stem = source
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Not");
        let destination = self.destination_for(stem);
        if let Err(error) = fs::write(&destination, &content) {
            self.error = Some(i18n::format(
                self.language,
                "Not kopyalanamadı: {error}",
                &[("error", &error.to_string())],
            ));
            return false;
        }

        self.active = Some(destination);
        self.content = content;
        self.dirty = false;
        self.last_edit = None;
        self.selection = Some((0, 0));
        self.reset_cursor = true;
        self.preview = false;
        self.error = None;
        self.status = i18n::tr(self.language, "Not açıldı.").to_string();
        self.scan();
        true
    }

    /// Deletes the active note's file and moves to another note (or
    /// creates a fresh default when none is left). The caller is expected
    /// to show a confirmation dialog first.
    pub fn delete_active(&mut self) -> bool {
        let Some(path) = self.active.clone() else {
            return false;
        };
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                self.error = Some(i18n::format(
                    self.language,
                    "Not silinemedi: {error}",
                    &[("error", &error.to_string())],
                ));
                return false;
            }
        }
        self.entries.retain(|entry| entry.path != path);
        if let Some(next) = self.entries.first().map(|entry| entry.path.clone()) {
            self.load(&next);
        } else {
            self.create_note();
        }
        true
    }

    /// Writes the open note to a new file chosen by the user and keeps editing
    /// that copy. Returns false when the dialog is cancelled or the file cannot
    /// be written.
    pub fn save_as_from_dialog(&mut self) -> bool {
        let suggested = self.active_file_name().unwrap_or_else(|| {
            let title = self.active_title().unwrap_or_else(|| "not".to_string());
            format!("{}.md", sanitize_file_name(&title))
        });
        let directory = self
            .active
            .as_ref()
            .and_then(|path| path.parent())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.dir.clone());
        let Some(mut path) = rfd::FileDialog::new()
            .set_title(i18n::tr(self.language, "Notu farklı kaydet"))
            .add_filter(i18n::tr(self.language, "Markdown"), &["md", "markdown"])
            .set_file_name(&suggested)
            .set_directory(directory)
            .save_file()
        else {
            return false;
        };
        if path.extension().is_none() {
            path.set_extension("md");
        }
        self.save_as_to(path)
    }

    /// Saves the current content to `path` and keeps editing that copy. Split
    /// out of the dialog so the storage behaviour can be tested.
    pub fn save_as_to(&mut self, mut path: PathBuf) -> bool {
        if path.extension().is_none() {
            path.set_extension("md");
        }
        if self.active.as_deref() == Some(path.as_path()) {
            return self.save();
        }
        match fs::write(&path, &self.content) {
            Ok(()) => {
                self.active = Some(path);
                self.dirty = false;
                self.last_edit = None;
                self.error = None;
                self.status = i18n::tr(self.language, "Farklı kaydedildi.").to_string();
                self.refresh_active_entry();
                true
            }
            Err(error) => {
                self.error = Some(i18n::format(
                    self.language,
                    "Not kaydedilemedi: {error}",
                    &[("error", &error.to_string())],
                ));
                false
            }
        }
    }

    fn create_note(&mut self) {
        let path = self.new_file_path("not");
        self.create_note_at(path);
    }

    /// Creates a note at the given path (adding `.md` when the path has no
    /// extension) and opens it.
    fn create_note_at(&mut self, mut path: PathBuf) -> bool {
        if path.extension().is_none() {
            path.set_extension("md");
        }
        let content = format!("# {}\n\n", i18n::tr(self.language, "Yeni not"));
        if let Err(error) = fs::write(&path, &content) {
            self.error = Some(i18n::format(
                self.language,
                "Not oluşturulamadı: {error}",
                &[("error", &error.to_string())],
            ));
            return false;
        }
        self.active = Some(path);
        self.content = content;
        self.dirty = false;
        self.last_edit = None;
        self.selection = Some((0, 0));
        self.reset_cursor = true;
        self.preview = false;
        self.error = None;
        self.status = i18n::tr(self.language, "Yeni not oluşturuldu.").to_string();
        self.refresh_active_entry();
        true
    }

    fn refresh_active_entry(&mut self) {
        let Some(path) = self.active.clone() else {
            return;
        };
        let fallback = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Not")
            .to_string();
        let title = title_from(&self.content, &fallback);
        let modified = fs::metadata(&path)
            .and_then(|metadata| metadata.modified())
            .unwrap_or_else(|_| SystemTime::now());
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.path == path) {
            entry.title = title;
            entry.modified = modified;
        } else {
            self.entries.push(NoteEntry {
                path,
                title,
                modified,
            });
        }
        self.sort_entries();
    }

    fn sort_entries(&mut self) {
        self.entries
            .sort_by_key(|entry| std::cmp::Reverse(entry.modified));
    }

    fn new_file_path(&self, stem: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis())
            .unwrap_or(0);
        self.destination_for(&format!("{stem}-{stamp}"))
    }

    fn destination_for(&self, stem: &str) -> PathBuf {
        let mut path = self.dir.join(format!("{stem}.md"));
        let mut counter = 2;
        while path.exists() {
            path = self.dir.join(format!("{stem} ({counter}).md"));
            counter += 1;
        }
        path
    }

    /// Applies a Markdown toolbar action to the saved selection and returns the
    /// new selection (char indices).
    pub fn apply_format(&mut self, format: MarkdownFormat) -> (usize, usize) {
        let range = self.selection.unwrap_or_else(|| {
            let end = self.content.chars().count();
            (end, end)
        });
        let (start, end) = if range.0 <= range.1 {
            range
        } else {
            (range.1, range.0)
        };
        let count = self.content.chars().count();
        let start = start.min(count);
        let end = end.min(count);

        let selection = match format {
            MarkdownFormat::Bold => {
                self.wrap(start, end, "**", "**", i18n::tr(self.language, "metin"))
            }
            MarkdownFormat::Italic => {
                self.wrap(start, end, "*", "*", i18n::tr(self.language, "metin"))
            }
            MarkdownFormat::Strike => {
                self.wrap(start, end, "~~", "~~", i18n::tr(self.language, "metin"))
            }
            MarkdownFormat::Code => self.wrap(start, end, "`", "`", i18n::tr(self.language, "kod")),
            MarkdownFormat::CodeBlock => {
                self.wrap(start, end, "```\n", "\n```", i18n::tr(self.language, "kod"))
            }
            MarkdownFormat::Link => self.wrap(
                start,
                end,
                "[",
                "](https://)",
                i18n::tr(self.language, "metin"),
            ),
            MarkdownFormat::HorizontalRule => self.insert_horizontal_rule(start),
            MarkdownFormat::Table => self.insert_table(start),
            MarkdownFormat::Heading | MarkdownFormat::Bullet | MarkdownFormat::Numbered => {
                self.prefix_lines(start, end, format)
            }
        };

        self.selection = Some(selection);
        self.mark_edited();
        selection
    }

    fn wrap(
        &mut self,
        start: usize,
        end: usize,
        prefix: &str,
        suffix: &str,
        placeholder: &str,
    ) -> (usize, usize) {
        let start_byte = char_to_byte(&self.content, start);
        let end_byte = char_to_byte(&self.content, end);
        if start == end {
            let insertion = format!("{prefix}{placeholder}{suffix}");
            self.content.insert_str(start_byte, &insertion);
            let selected = start + prefix.chars().count();
            (selected, selected + placeholder.chars().count())
        } else {
            let selected = self.content[start_byte..end_byte].to_string();
            self.content
                .replace_range(start_byte..end_byte, &format!("{prefix}{selected}{suffix}"));
            (start + prefix.chars().count(), end + prefix.chars().count())
        }
    }

    /// Inserts a thematic break (`---`) as a block of its own. The rule gets a
    /// blank line before and after it so Markdown cannot read it as a setext
    /// heading underline.
    fn insert_horizontal_rule(&mut self, at: usize) -> (usize, usize) {
        let at_byte = char_to_byte(&self.content, at);
        let line_start = self.content[..at_byte]
            .rfind('\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        let line_end = self.content[at_byte..]
            .find('\n')
            .map(|index| at_byte + index)
            .unwrap_or(self.content.len());
        let current_line = &self.content[line_start..line_end];

        // On a blank line the rule takes its place; after text it starts a new
        // block below the current line.
        let point = if current_line.trim().is_empty() {
            line_start
        } else {
            line_end
        };
        let before = &self.content[..point];

        let mut insertion = String::new();
        if !before.is_empty() && !before.ends_with("\n\n") {
            if before.ends_with('\n') {
                insertion.push('\n');
            } else {
                insertion.push_str("\n\n");
            }
        }
        insertion.push_str("---\n");
        self.content.insert_str(point, &insertion);

        let caret = byte_to_char(&self.content, point) + insertion.chars().count();
        (caret, caret)
    }

    /// Inserts a two-column Markdown table after the current line and selects
    /// the first header cell so the user can type over it.
    fn insert_table(&mut self, at: usize) -> (usize, usize) {
        let header1 = i18n::tr(self.language, "Başlık 1");
        let header2 = i18n::tr(self.language, "Başlık 2");
        let cell1 = i18n::tr(self.language, "Hücre 1");
        let cell2 = i18n::tr(self.language, "Hücre 2");
        let table = format!("| {header1} | {header2} |\n| --- | --- |\n| {cell1} | {cell2} |\n");

        let at_byte = char_to_byte(&self.content, at);
        let line_start = self.content[..at_byte]
            .rfind('\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        let line_end = self.content[at_byte..]
            .find('\n')
            .map(|index| at_byte + index)
            .unwrap_or(self.content.len());
        let current_line = &self.content[line_start..line_end];
        let point = if current_line.trim().is_empty() {
            line_start
        } else {
            line_end
        };
        let before = &self.content[..point];

        let mut insertion = String::new();
        if !before.is_empty() && !before.ends_with("\n\n") {
            if before.ends_with('\n') {
                insertion.push('\n');
            } else {
                insertion.push_str("\n\n");
            }
        }
        let table_start = byte_to_char(&self.content, point) + insertion.chars().count();
        insertion.push_str(&table);
        self.content.insert_str(point, &insertion);

        let cell_start = table_start + "| ".chars().count();
        let cell_end = cell_start + header1.chars().count();
        (cell_start, cell_end)
    }

    fn prefix_lines(&mut self, start: usize, end: usize, format: MarkdownFormat) -> (usize, usize) {
        let start_byte = char_to_byte(&self.content, start);
        let end_byte = char_to_byte(&self.content, end);
        let line_start = self.content[..start_byte]
            .rfind('\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        let line_end = self.content[end_byte..]
            .find('\n')
            .map(|index| end_byte + index)
            .unwrap_or(self.content.len());
        let block = self.content[line_start..line_end].to_string();
        let single_line = start == end;

        let mut prefixed = String::new();
        let mut number = 1;
        for (index, line) in block.split('\n').enumerate() {
            if index > 0 {
                prefixed.push('\n');
            }
            let add_prefix = !line.trim().is_empty() || (single_line && index == 0);
            if add_prefix {
                match format {
                    MarkdownFormat::Heading => prefixed.push_str("## "),
                    MarkdownFormat::Bullet => prefixed.push_str("- "),
                    MarkdownFormat::Numbered => {
                        prefixed.push_str(&format!("{number}. "));
                        number += 1;
                    }
                    _ => {}
                }
            }
            prefixed.push_str(line);
        }
        self.content.replace_range(line_start..line_end, &prefixed);

        if single_line {
            let prefix_len = match format {
                MarkdownFormat::Heading => 3,
                MarkdownFormat::Bullet => 2,
                MarkdownFormat::Numbered => 3,
                _ => 0,
            };
            (start + prefix_len, end + prefix_len)
        } else {
            (
                byte_to_char(&self.content, line_start),
                byte_to_char(&self.content, line_start + prefixed.len()),
            )
        }
    }
}

pub fn default_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("vorbesc")
        .join("notes")
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
        })
}

/// Turns a note title into something acceptable as a Windows file name.
fn sanitize_file_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || matches!(ch, ' ' | '-' | '_' | '.') {
                ch
            } else {
                ' '
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.');
    if cleaned.is_empty() {
        "not".to_string()
    } else {
        cleaned.chars().take(60).collect()
    }
}

fn title_from(content: &str, fallback: &str) -> String {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let title = trimmed.trim_start_matches('#').trim();
        if !title.is_empty() {
            let mut title: String = title.chars().take(46).collect();
            if title.chars().count() < trimmed.trim_start_matches('#').trim().chars().count() {
                title.push('…');
            }
            return title;
        }
    }
    fallback.to_string()
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

fn byte_to_char(text: &str, byte_index: usize) -> usize {
    text[..byte_index.min(text.len())].chars().count()
}
