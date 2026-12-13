// Vorbesc desktop application.
//
// The window follows PdfCraft's shell: a compact title/menu bar, a right icon
// rail, the AI chat as the main panel and the Konuş tools plus the notebook in
// a collapsible right-hand side panel (Konuş on top, notebook underneath). The text area accepts arbitrary UTF-8 (including Romanian
// ă â î ș ț) pasted from the clipboard; Piper renders it with the selected
// `.onnx` voice. The AI panel talks to a local Ollama model over HTTP and
// renders the streamed reply as Markdown (with raw HTML normalised first).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, FontId, Rect, RichText, Stroke};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::html;
use crate::i18n::{self, Language};
use crate::icons::{self, Icon};
use crate::notes::{MarkdownFormat, Notebook};
use crate::ollama::{AiEvent, AiService, ChatMessage};
use crate::settings::AppSettings;
use crate::theme::{self, Tokens};
use crate::tts::{SynthOptions, TtsAction, TtsEvent, TtsService};
use crate::voices::{self, Voice};

const ERROR_COLOR: Color32 = Color32::from_rgb(0xE8, 0x6B, 0x6B);
const OK_COLOR: Color32 = Color32::from_rgb(0x5F, 0xC0, 0x7A);
const WARN_COLOR: Color32 = Color32::from_rgb(0xE0, 0xB0, 0x50);
/// Background of selected transcript text. The rest of the UI keeps egui's
/// blue selection; the chat is the only place that uses orange.
const TRANSCRIPT_SELECTION: Color32 = Color32::from_rgb(0xF2, 0x9A, 0x35);
const BUSY_REPAINT_INTERVAL: Duration = Duration::from_millis(100);

/// Body size of the AI transcript: the application body is 13.5, and the chat
/// asks for two points more so long answers read comfortably.
const TRANSCRIPT_FONT_SIZE: f32 = 15.5;
/// Monospace size inside the transcript, also two points above the body code
/// style (12.0).
const TRANSCRIPT_CODE_SIZE: f32 = 14.0;

#[derive(Clone, Copy)]
enum SelectionAction {
    Speak,
    Copy,
}

/// The selectable preview that opened the right-click menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectionArea {
    Transcript,
    Notes,
}

/// State of the `GET /api/tags` probe shown in the top bar and AI panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LinkState {
    Unknown,
    Checking,
    Ready,
    Failed,
}

#[derive(Clone)]
enum TranscriptMarkdown {
    Original,
    Converted(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WorkTab {
    Speak,
    Notes,
}

pub struct VorbescApp {
    settings: AppSettings,
    tokens: Tokens,
    applied_dark: bool,
    /// Whether the native window has been told about our light/dark choice.
    theme_command_sent: bool,
    settings_dirty: bool,

    /// AI is always the main panel; the right-hand panel switches between
    /// Konuş and Not Defteri.
    speak_open: bool,
    notes_open: bool,
    work_tab: WorkTab,
    notebook: Notebook,
    notes_cache: CommonMarkCache,

    voices: Vec<Voice>,
    selected_voice: Option<usize>,

    text: String,
    /// Last known caret/selection in the text box, as char indices. Kept so
    /// the Romanian letter buttons can insert exactly where the caret is.
    editor_selection: Option<(usize, usize)>,
    status: String,
    error: Option<String>,

    tts: TtsService,
    /// Generation id of the request whose result the UI still wants.
    pending: Option<u64>,
    busy: bool,
    progress: Option<(usize, usize)>,

    /// Kept alive for as long as the app runs; dropping it closes the device.
    audio: Option<(rodio::OutputStream, rodio::OutputStreamHandle)>,
    sink: Option<rodio::Sink>,
    /// Tracks the sink's playing state across frames so the status line can
    /// report when a playback finishes on its own.
    was_playing: bool,
    last_export: Option<PathBuf>,

    ai: AiService,
    ai_models: Vec<String>,
    ai_link: LinkState,
    models_request: u64,
    models_error: Option<String>,
    chat: Vec<ChatMessage>,
    transcript_markdown: Vec<Option<TranscriptMarkdown>>,
    capture_selection: bool,
    selected_text: Option<String>,
    /// Screen position and source area of the custom right-click menu, when open.
    selection_menu: Option<(egui::Pos2, SelectionArea)>,
    /// The transcript area for this frame, used to recognise right-clicks.
    transcript_rect: Rect,
    /// The notebook preview area for this frame, used to recognise right-clicks.
    notes_preview_rect: Rect,
    chat_dirty: bool,
    last_chat_save: Instant,
    chat_input: String,
    /// Last known caret/selection in the chat box, as char indices. Kept so
    /// the Romanian letter buttons insert exactly where the caret is.
    chat_selection: Option<(usize, usize)>,
    chat_generation: Option<u64>,
    ai_busy: bool,
    ai_error: Option<String>,
    markdown_cache: CommonMarkCache,

    show_settings: bool,
    show_about: bool,
}

impl VorbescApp {
    pub fn new(cc: &eframe::CreationContext<'_>, mut settings: AppSettings) -> Self {
        let language = settings.language;
        let notebook = Notebook::open(&settings.last_note, language);
        settings.last_note = notebook
            .active_path()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (chat, chat_error) = match crate::chat_history::load(language) {
            Ok(chat) => (chat, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        let transcript_markdown = vec![None; chat.len()];
        let tokens = theme::apply(&cc.egui_ctx, settings.dark);

        let mut app = Self {
            applied_dark: settings.dark,
            speak_open: settings.speak_open,
            notes_open: settings.notes_open,
            work_tab: if settings.speak_open {
                WorkTab::Speak
            } else {
                WorkTab::Notes
            },
            notebook,
            notes_cache: CommonMarkCache::default(),
            settings,
            tokens,
            theme_command_sent: false,
            settings_dirty: false,
            voices: Vec::new(),
            selected_voice: None,
            text: String::new(),
            editor_selection: None,
            status: i18n::tr(language, "Hazır.").to_string(),
            error: None,
            tts: TtsService::new(),
            pending: None,
            busy: false,
            progress: None,
            audio: None,
            sink: None,
            was_playing: false,
            last_export: None,
            ai: AiService::new(language),
            ai_models: Vec::new(),
            ai_link: LinkState::Unknown,
            models_request: 0,
            models_error: None,
            chat,
            transcript_markdown,
            capture_selection: false,
            selected_text: None,
            selection_menu: None,
            transcript_rect: Rect::NOTHING,
            notes_preview_rect: Rect::NOTHING,
            chat_dirty: false,
            last_chat_save: Instant::now(),
            chat_input: String::new(),
            chat_selection: None,
            chat_generation: None,
            ai_busy: false,
            ai_error: chat_error,
            markdown_cache: CommonMarkCache::default(),
            show_settings: false,
            show_about: false,
        };
        app.reload_voices();
        // Probe Ollama on startup so the side panel can show whether it is up.
        app.refresh_models();
        app
    }

    // ------------------------------------------------------------------ voices

    fn voices_dir(&self) -> PathBuf {
        voices::resolve(&self.settings.voices_dir)
    }

    fn reload_voices(&mut self) {
        let dir = self.voices_dir();
        match voices::scan(&dir, self.settings.language) {
            Ok(list) => {
                self.voices = list;

                // Restore the saved voice, then fall back to the first one.
                self.selected_voice = self.settings.voice.as_deref().and_then(|saved| {
                    self.voices.iter().position(|voice| {
                        voice.name == saved
                            || voice
                                .onnx
                                .file_name()
                                .and_then(|name| name.to_str())
                                .is_some_and(|name| name == saved)
                    })
                });
                if self.selected_voice.is_none() {
                    self.selected_voice = (!self.voices.is_empty()).then_some(0);
                }
                self.sync_selected_voice();

                self.status = if self.voices.is_empty() {
                    i18n::format(
                        self.settings.language,
                        "{path} içinde .onnx sesi bulunamadı. Piper ses dosyalarını bu klasöre koyun.",
                        &[("path", &dir.display().to_string())],
                    )
                } else {
                    i18n::format(
                        self.settings.language,
                        "{count} ses bulundu.",
                        &[("count", &self.voices.len().to_string())],
                    )
                };
                self.error = None;
            }
            Err(message) => {
                self.voices.clear();
                self.selected_voice = None;
                self.error = Some(message);
            }
        }
    }

    /// Writes the selected voice's file name into the settings (persisted by
    /// the save loop). An empty selection does not clear a previously saved
    /// voice, so the choice survives until the folder actually contains
    /// that model.
    fn sync_selected_voice(&mut self) {
        let selected = self
            .selected_voice
            .and_then(|index| self.voices.get(index))
            .and_then(|voice| voice.onnx.file_name())
            .and_then(|name| name.to_str())
            .map(str::to_string);
        if let Some(file_name) = selected
            && self.settings.voice.as_deref() != Some(file_name.as_str())
        {
            self.settings.voice = Some(file_name);
            self.settings_dirty = true;
        }
    }

    fn current_voice(&self) -> Option<&Voice> {
        self.selected_voice.and_then(|index| self.voices.get(index))
    }

    // ----------------------------------------------------------------- actions

    fn synth_options(&self) -> SynthOptions {
        let settings = &self.settings;
        SynthOptions {
            // UI shows speed as a multiplier; Piper's length_scale is inverse.
            length_scale: Some(1.0 / settings.speed.clamp(0.25, 4.0)),
            noise_scale: settings.advanced.then_some(settings.noise_scale),
            noise_w: settings.advanced.then_some(settings.noise_w),
            speaker_id: settings.speaker_enabled.then_some(settings.speaker_id),
        }
    }

    fn speak(&mut self) {
        let Some(voice) = self.current_voice().cloned() else {
            self.error = Some(i18n::tr(self.settings.language, "Önce bir ses seçin.").to_string());
            return;
        };
        if self.text.trim().is_empty() {
            self.error =
                Some(i18n::tr(self.settings.language, "Konuşulacak metin boş.").to_string());
            return;
        }
        if !voice.has_config() {
            self.error = Some(i18n::format(
                self.settings.language,
                "“{voice}” için .onnx.json bulunamadı: {path}",
                &[
                    ("voice", &voice.name),
                    ("path", &voice.config.display().to_string()),
                ],
            ));
            return;
        }

        // Starting a new utterance interrupts whatever is currently playing.
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        self.was_playing = false;

        let generation = self.tts.request(
            self.text.clone(),
            &voice,
            self.synth_options(),
            TtsAction::Speak,
            self.settings.language,
        );
        self.pending = Some(generation);
        self.busy = true;
        self.progress = None;
        self.error = None;
        self.status = i18n::format(
            self.settings.language,
            "“{voice}” ile sentezleniyor…",
            &[("voice", &voice.name)],
        );
    }

    fn stop_playback(&mut self) {
        self.tts.cancel();
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        self.was_playing = false;
        self.pending = None;
        self.busy = false;
        self.progress = None;
        self.status = i18n::tr(self.settings.language, "Durduruldu.").to_string();
    }

    fn export_wav(&mut self) {
        let Some(voice) = self.current_voice().cloned() else {
            self.error = Some(i18n::tr(self.settings.language, "Önce bir ses seçin.").to_string());
            return;
        };
        if self.text.trim().is_empty() {
            self.error =
                Some(i18n::tr(self.settings.language, "Dışa aktarılacak metin boş.").to_string());
            return;
        }
        if !voice.has_config() {
            self.error = Some(i18n::format(
                self.settings.language,
                "“{voice}” için .onnx.json bulunamadı: {path}",
                &[
                    ("voice", &voice.name),
                    ("path", &voice.config.display().to_string()),
                ],
            ));
            return;
        }

        let Some(path) = rfd::FileDialog::new()
            .add_filter(
                i18n::tr(self.settings.language, "WAV ses dosyası"),
                &["wav"],
            )
            .set_file_name(format!("{}.wav", voice.name))
            .set_directory(std::env::current_dir().unwrap_or_default())
            .save_file()
        else {
            self.status =
                i18n::tr(self.settings.language, "WAV dışa aktarma iptal edildi.").to_string();
            return;
        };
        let path = if path.extension().is_some() {
            path
        } else {
            path.with_extension("wav")
        };

        let generation = self.tts.request(
            self.text.clone(),
            &voice,
            self.synth_options(),
            TtsAction::Export(path.clone()),
            self.settings.language,
        );
        self.pending = Some(generation);
        self.busy = true;
        self.progress = None;
        self.error = None;
        self.status = i18n::format(
            self.settings.language,
            "WAV oluşturuluyor: {path}",
            &[("path", &path.display().to_string())],
        );
    }

    fn paste_clipboard(&mut self) {
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
            Ok(text) if text.is_empty() => {
                self.status = i18n::tr(self.settings.language, "Pano boş.").to_string();
            }
            Ok(text) => {
                if !self.text.is_empty() && !self.text.ends_with(char::is_whitespace) {
                    self.text.push('\n');
                }
                self.text.push_str(&text);
                self.status = i18n::format(
                    self.settings.language,
                    "Panodan {count} karakter yapıştırıldı.",
                    &[("count", &text.chars().count().to_string())],
                );
                self.error = None;
            }
            Err(error) => {
                self.error = Some(i18n::format(
                    self.settings.language,
                    "Pano okunamadı: {error}",
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    fn capture_selected_text(&mut self) {
        if !self.capture_selection {
            return;
        }
        self.capture_selection = false;
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
            Ok(text) if !text.trim().is_empty() => {
                self.selected_text = Some(text);
            }
            Ok(_) => {
                self.selected_text = None;
            }
            Err(error) => {
                self.selected_text = None;
                self.error = Some(i18n::format(
                    self.settings.language,
                    "Seçili metin panodan okunamadı: {error}",
                    &[("error", &error.to_string())],
                ));
            }
        }
    }

    fn perform_selection_action(&mut self, action: SelectionAction) {
        let Some(text) = self.selected_text.take() else {
            self.error = Some(
                i18n::tr(
                    self.settings.language,
                    "Konuşulacak veya kopyalanacak metni seçin.",
                )
                .to_string(),
            );
            return;
        };
        if text.trim().is_empty() {
            self.error = Some(i18n::tr(self.settings.language, "Seçilen metin boş.").to_string());
            return;
        }

        match action {
            SelectionAction::Speak => {
                self.text = text;
                let caret = self.text.chars().count();
                self.editor_selection = Some((caret, caret));
                self.speak_open = true;
                self.settings.speak_open = true;
                self.work_tab = WorkTab::Speak;
                self.settings_dirty = true;
                self.speak();
            }
            SelectionAction::Copy => {
                match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)) {
                    Ok(()) => {
                        self.status =
                            i18n::tr(self.settings.language, "Seçili metin panoya kopyalandı.")
                                .to_string();
                        self.error = None;
                    }
                    Err(error) => {
                        self.error = Some(i18n::format(
                            self.settings.language,
                            "Metin panoya kopyalanamadı: {error}",
                            &[("error", &error.to_string())],
                        ));
                    }
                }
            }
        }
    }

    /// Inserts a letter at the caret (or replaces the selection), then puts the
    /// caret right after it and returns focus to the text box so typing can
    /// continue seamlessly.
    fn insert_char_at_cursor(
        &mut self,
        ch: char,
        state: &mut egui::widgets::text_edit::TextEditState,
        editor_id: egui::Id,
        ctx: &egui::Context,
    ) {
        let caret = insert_char_into_text(&mut self.text, self.editor_selection, ch);
        self.editor_selection = Some((caret, caret));
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(caret),
            )));
        state.clone().store(ctx, editor_id);
        ctx.memory_mut(|memory| memory.request_focus(editor_id));
        ctx.request_repaint();
    }

    /// Inserts `ch` at the note editor's caret and moves the caret after it.
    fn insert_note_char_at_cursor(&mut self, ch: char, editor_id: egui::Id, ctx: &egui::Context) {
        let caret = insert_char_into_text(&mut self.notebook.content, self.notebook.selection, ch);
        self.notebook.selection = Some((caret, caret));
        self.notebook.mark_edited();
        store_caret(ctx, editor_id, caret);
    }

    /// Inserts `ch` at the chat box's caret and moves the caret after it.
    fn insert_chat_char_at_cursor(&mut self, ch: char, editor_id: egui::Id, ctx: &egui::Context) {
        let caret = insert_char_into_text(&mut self.chat_input, self.chat_selection, ch);
        self.chat_selection = Some((caret, caret));
        store_caret(ctx, editor_id, caret);
    }

    /// True while the rodio sink still has samples queued.
    fn is_playing(&self) -> bool {
        self.sink.as_ref().is_some_and(|sink| !sink.empty())
    }

    fn play(&mut self, samples: &[f32], sample_rate: u32) -> Result<(), String> {
        if sample_rate == 0 || samples.is_empty() {
            return Err(i18n::tr(self.settings.language, "Model ses üretmedi.").to_string());
        }
        if self.audio.is_none() {
            let (stream, handle) = rodio::OutputStream::try_default().map_err(|error| {
                i18n::format(
                    self.settings.language,
                    "Ses çıkışı açılamadı: {error}",
                    &[("error", &error.to_string())],
                )
            })?;
            self.audio = Some((stream, handle));
        }
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        let Some((_, handle)) = &self.audio else {
            return Err(i18n::tr(self.settings.language, "Ses çıkışı kullanılamıyor.").to_string());
        };
        let sink = rodio::Sink::try_new(handle).map_err(|error| {
            i18n::format(
                self.settings.language,
                "Ses kanalı oluşturulamadı: {error}",
                &[("error", &error.to_string())],
            )
        })?;
        sink.set_volume(self.settings.volume.clamp(0.0, 1.0));
        sink.append(rodio::buffer::SamplesBuffer::new(
            1,
            sample_rate,
            samples.to_vec(),
        ));
        self.sink = Some(sink);
        Ok(())
    }

    // ------------------------------------------------------------------ ollama

    /// Asks the worker to query `GET /api/tags` with the configured server.
    fn refresh_models(&mut self) {
        self.ai_link = LinkState::Checking;
        self.models_error = None;
        self.models_request = self
            .ai
            .list_models(&self.settings.ollama_url, self.settings.language);
    }

    fn build_request_messages(&self) -> Vec<ChatMessage> {
        let mut messages = Vec::new();
        let system = self.settings.ai_system_prompt.trim();
        if !system.is_empty() {
            messages.push(ChatMessage::new("system", system.to_string()));
        }

        // Ollama does not keep state: the whole trimmed history is resent. Keep
        // the newest messages that fit an approximate character budget derived
        // from `num_ctx` so the context window cannot be blown by a long chat.
        let budget = (self.settings.ai_num_ctx as usize)
            .saturating_mul(3)
            .clamp(2_000, 400_000);
        let mut used = 0usize;
        let mut recent = Vec::new();
        for message in self.chat.iter().rev() {
            if message.content.trim().is_empty() {
                continue;
            }
            let size = message.content.chars().count();
            if !recent.is_empty() && used + size > budget {
                break;
            }
            used += size;
            recent.push(message.clone());
        }
        recent.reverse();
        messages.extend(recent);
        messages
    }

    fn send_chat(&mut self) {
        if self.ai_busy {
            return;
        }
        let text = self.chat_input.trim().to_string();
        if text.is_empty() {
            return;
        }
        if self.settings.ollama_model.trim().is_empty() {
            self.ai_error = Some(
                i18n::tr(
                    self.settings.language,
                    "Ayarlar bölümünde bir Ollama modeli belirtin.",
                )
                .to_string(),
            );
            return;
        }
        let model = self.settings.ollama_model.trim().to_string();

        self.ai_error = None;
        self.chat.push(ChatMessage::new("user", text));
        self.transcript_markdown.push(None);
        self.chat_dirty = true;
        self.persist_chat_if_needed(true);
        let messages = self.build_request_messages();
        let generation = self.ai.chat(
            &self.settings.ollama_url,
            &model,
            messages,
            self.settings.ai_num_ctx.max(512),
            self.settings.language,
        );
        // Placeholder that streamed tokens are appended to.
        self.chat.push(ChatMessage::new("assistant", ""));
        self.transcript_markdown.push(None);
        self.chat_input.clear();
        self.chat_selection = None;
        self.chat_generation = Some(generation);
        self.ai_busy = true;
        self.status = i18n::format(
            self.settings.language,
            "“{model}” yanıtlıyor…",
            &[("model", &model)],
        );
    }

    fn stop_chat(&mut self) {
        let was_busy = self.ai_busy;
        if let Some(generation) = self.chat_generation.take() {
            self.ai.cancel(generation);
        }
        self.ai_busy = false;
        // Drop the placeholder if the model never produced anything.
        if self
            .chat
            .last()
            .is_some_and(|message| message.role == "assistant" && message.content.is_empty())
        {
            self.chat.pop();
            self.transcript_markdown.pop();
        }
        if was_busy {
            self.chat_dirty = true;
        }
        if was_busy {
            self.status = i18n::tr(self.settings.language, "AI yanıtı durduruldu.").to_string();
        }
    }

    fn clear_chat(&mut self) {
        self.stop_chat();
        self.chat.clear();
        self.transcript_markdown.clear();
        self.chat_dirty = true;
        self.ai_error = None;
        self.persist_chat_if_needed(true);
        self.status = i18n::tr(self.settings.language, "Sohbet temizlendi.").to_string();
    }

    fn persist_chat_if_needed(&mut self, force: bool) {
        if !self.chat_dirty || (!force && self.last_chat_save.elapsed() < Duration::from_secs(1)) {
            return;
        }
        match crate::chat_history::save(&self.chat, self.settings.language) {
            Ok(()) => {
                self.chat_dirty = false;
                self.last_chat_save = Instant::now();
            }
            Err(message) => {
                self.last_chat_save = Instant::now();
                self.ai_error = Some(message);
            }
        }
    }

    // ------------------------------------------------------------------ events

    fn poll_tts(&mut self) {
        for event in self.tts.poll() {
            match event {
                TtsEvent::Loading { generation, voice } => {
                    if self.pending == Some(generation) {
                        self.status = i18n::format(
                            self.settings.language,
                            "“{voice}” modeli yükleniyor…",
                            &[("voice", &voice)],
                        );
                    }
                }
                TtsEvent::Progress {
                    generation,
                    done,
                    total,
                } => {
                    if self.pending == Some(generation) {
                        self.progress = Some((done, total));
                        self.status = i18n::format(
                            self.settings.language,
                            "Sentezleniyor… {done}/{total}",
                            &[("done", &done.to_string()), ("total", &total.to_string())],
                        );
                    }
                }
                TtsEvent::Samples {
                    generation,
                    samples,
                    sample_rate,
                } => {
                    if self.pending == Some(generation) {
                        self.pending = None;
                        self.busy = false;
                        self.progress = None;
                        let seconds = samples.len() as f32 / sample_rate.max(1) as f32;
                        match self.play(&samples, sample_rate) {
                            Ok(()) => {
                                self.status = i18n::format(
                                    self.settings.language,
                                    "Konuşuyor… ({seconds} sn)",
                                    &[("seconds", &format!("{seconds:.1}"))],
                                );
                                self.error = None;
                            }
                            Err(message) => {
                                self.error = Some(message);
                                self.status =
                                    i18n::tr(self.settings.language, "Oynatma başlatılamadı.")
                                        .to_string();
                            }
                        }
                    }
                }
                TtsEvent::Exported {
                    generation,
                    path,
                    duration_secs,
                } => {
                    if self.pending == Some(generation) {
                        self.pending = None;
                        self.busy = false;
                        self.progress = None;
                        self.last_export = Some(path.clone());
                        self.status = i18n::format(
                            self.settings.language,
                            "WAV kaydedildi: {path} ({seconds} sn)",
                            &[
                                ("path", &path.display().to_string()),
                                ("seconds", &format!("{duration_secs:.1}")),
                            ],
                        );
                        self.error = None;
                    }
                }
                TtsEvent::Error {
                    generation,
                    message,
                } => {
                    if self.pending == Some(generation) {
                        self.pending = None;
                        self.busy = false;
                        self.progress = None;
                        self.status = i18n::tr(self.settings.language, "Hata.").to_string();
                        self.error = Some(message);
                    }
                }
            }
        }
    }

    fn poll_ai(&mut self) {
        for event in self.ai.poll() {
            match event {
                AiEvent::Token { generation, text } => {
                    if self.chat_generation == Some(generation) {
                        if let Some(last) = self.chat.last_mut() {
                            last.content.push_str(&text);
                            if let Some(markdown) = self.transcript_markdown.last_mut() {
                                *markdown = None;
                            }
                            self.chat_dirty = true;
                        }
                    }
                }
                AiEvent::Done { generation } => {
                    if self.chat_generation == Some(generation) {
                        self.chat_generation = None;
                        self.ai_busy = false;
                        self.status =
                            i18n::tr(self.settings.language, "AI yanıtı tamamlandı.").to_string();
                        self.persist_chat_if_needed(true);
                    }
                }
                AiEvent::Error {
                    generation,
                    message,
                } => {
                    // Generation 0 is a worker-level failure (no runtime).
                    if self.chat_generation == Some(generation) || generation == 0 {
                        self.chat_generation = None;
                        self.ai_busy = false;
                        self.status = i18n::tr(self.settings.language, "AI hatası.").to_string();
                        self.ai_error = Some(message);
                        self.persist_chat_if_needed(true);
                    }
                }
                AiEvent::Models {
                    request,
                    models,
                    error,
                } => {
                    if request == self.models_request {
                        self.ai_models = models;
                        match &error {
                            Some(_) => self.ai_link = LinkState::Failed,
                            None => self.ai_link = LinkState::Ready,
                        }
                        self.models_error = error;
                    }
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let save_pressed =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::S));
        if save_pressed && self.notes_open {
            self.note_save();
        }
        let pressed =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::Enter));
        if !pressed {
            return;
        }
        let speak_focused =
            ctx.memory(|memory| memory.has_focus(egui::Id::new("main-text-editor")));
        if self.speak_open && speak_focused {
            if !self.busy {
                self.speak();
            }
        } else if !self.ai_busy {
            self.send_chat();
        }
    }

    fn sync_theme(&mut self, ctx: &egui::Context) {
        let changed = self.applied_dark != self.settings.dark;
        if changed {
            self.tokens = theme::apply(ctx, self.settings.dark);
            self.applied_dark = self.settings.dark;
        }
        // Sent from `update` rather than from `new`, because viewport commands
        // issued before the first frame are dropped.
        if changed || !self.theme_command_sent {
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if self.settings.dark {
                egui::SystemTheme::Dark
            } else {
                egui::SystemTheme::Light
            }));
            self.theme_command_sent = true;
        }
    }

    /// Records the native window's position and size every frame so closing the
    /// app (which runs `Drop`, not `eframe`'s save hook) can persist them.
    fn remember_window_geometry(&mut self, ctx: &egui::Context) {
        ctx.input(|input| {
            let viewport = input.viewport();
            if let Some(outer) = viewport.outer_rect
                && outer.min.x.is_finite()
                && outer.min.y.is_finite()
            {
                self.settings.window_x = Some(outer.min.x);
                self.settings.window_y = Some(outer.min.y);
            }
            if let Some(inner) = viewport.inner_rect {
                let size = inner.size();
                if size.x.is_finite() && size.y.is_finite() && size.x >= 1.0 && size.y >= 1.0 {
                    self.settings.window_width = size.x;
                    self.settings.window_height = size.y;
                }
            }
        });
    }

    fn save_settings_if_dirty(&mut self) {
        if !self.settings_dirty {
            return;
        }
        // Persist immediately: waiting for a debounce window used to lose the
        // last change when the window was closed right after a slider drag
        // (eframe's own `App::save` hook is only active with the `persistence`
        // feature).
        self.settings_dirty = false;
        if let Err(message) = self.settings.save() {
            self.error = Some(message);
        }
    }

    // --------------------------------------------------------------- notebook

    fn toggle_notes(&mut self, open: bool) {
        if self.notes_open == open {
            return;
        }
        self.notes_open = open;
        self.settings.notes_open = open;
        self.settings_dirty = true;
        if !open {
            self.notebook.save_if_dirty();
        }
    }

    fn activate_work_tab(&mut self, tab: WorkTab) {
        self.work_tab = tab;
        match tab {
            WorkTab::Speak => {
                if !self.speak_open {
                    self.speak_open = true;
                    self.settings.speak_open = true;
                    self.settings_dirty = true;
                }
            }
            WorkTab::Notes => self.toggle_notes(true),
        }
    }

    fn sync_last_note(&mut self) {
        let path = self
            .notebook
            .active_path()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path != self.settings.last_note {
            self.settings.last_note = path;
            self.settings_dirty = true;
        }
    }

    fn note_save(&mut self) {
        if self.notebook.save() {
            self.sync_last_note();
        }
    }

    fn note_save_as(&mut self) {
        if self.notebook.save_as_from_dialog() {
            self.sync_last_note();
        }
    }

    fn note_new(&mut self) {
        if self.notebook.new_note() {
            self.sync_last_note();
        }
    }

    fn note_delete(&mut self) {
        let Some(title) = self.notebook.active_title() else {
            return;
        };
        let language = self.settings.language;
        let confirmed = rfd::MessageDialog::new()
            .set_title(i18n::tr(language, "Not sil"))
            .set_description(i18n::format(
                language,
                "\"{title}\" dosyası silinecek. Kaydedilmemiş değişiklikler kaybolur. Emin misiniz?",
                &[("title", &title)],
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes;
        if !confirmed {
            return;
        }
        if self.notebook.delete_active() {
            self.sync_last_note();
        }
    }

    fn note_open(&mut self) {
        if self.notebook.import_from_dialog() {
            self.sync_last_note();
        }
    }

    fn note_switch(&mut self, index: usize) {
        if self.notebook.switch_to(index) {
            self.sync_last_note();
        }
    }

    fn notes_autosave(&mut self) {
        if !self.notebook.autosave_due() {
            return;
        }
        if self.notebook.save() {
            self.sync_last_note();
        }
    }

    /// Draws the Markdown notebook side panel and applies toolbar actions.
    fn notes_section(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, t: &Tokens) {
        if !self.notes_open {
            return;
        }
        let language = self.settings.language;
        let mut open = true;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(i18n::tr(language, "Markdown"))
                    .small()
                    .color(t.text_muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::icon_button(
                    ui,
                    t,
                    Icon::Close,
                    false,
                    i18n::tr(language, "Paneli gizle"),
                )
                .clicked()
                {
                    open = false;
                }
                let toggle = if self.notebook.preview {
                    i18n::tr(language, "Düzenle")
                } else {
                    i18n::tr(language, "Önizleme")
                };
                if ui
                    .add(egui::Button::new(RichText::new(toggle).small()))
                    .clicked()
                {
                    self.notebook.preview = !self.notebook.preview;
                    if !self.notebook.preview
                        && self
                            .selection_menu
                            .is_some_and(|(_, area)| area == SelectionArea::Notes)
                    {
                        self.selection_menu = None;
                        self.selected_text = None;
                    }
                }
            });
        });

        ui.horizontal(|ui| {
            let (status, color) = if self.notebook.dirty {
                ("Kaydediliyor…".to_string(), WARN_COLOR)
            } else if let Some(error) = &self.notebook.error {
                (error.clone(), ERROR_COLOR)
            } else {
                (self.notebook.status.clone(), t.text_muted)
            };
            ui.label(RichText::new(status).small().color(color));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        self.notebook.entries.len(),
                        i18n::tr(language, "not")
                    ))
                    .small()
                    .color(t.text_muted),
                );
            });
        });

        let active_path = self.notebook.active_path().map(|path| path.to_path_buf());
        // The picker lists file names (without the `.md` extension).
        let selected_title = self
            .notebook
            .active_path()
            .and_then(|path| path.file_stem())
            .and_then(|stem| stem.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| i18n::tr(language, "Not seçin").to_string());
        let mut chosen = None;
        egui::ComboBox::from_id_salt("note-picker")
            .width(ui.available_width())
            .selected_text(RichText::new(selected_title).strong())
            .show_ui(ui, |ui| {
                if self.notebook.entries.is_empty() {
                    ui.label(i18n::tr(language, "Not bulunamadı"));
                }
                for (index, entry) in self.notebook.entries.iter().enumerate() {
                    let selected = active_path.as_deref() == Some(entry.path.as_path());
                    let name = entry
                        .path
                        .file_stem()
                        .map(|stem| stem.to_string_lossy().into_owned())
                        .unwrap_or_else(|| entry.title.clone());
                    if ui.selectable_label(selected, &name).clicked() {
                        chosen = Some(index);
                        ui.close_menu();
                    }
                }
            });
        if let Some(index) = chosen {
            self.note_switch(index);
        }

        ui.add_space(4.0);
        ui.separator();

        let editor_id = egui::Id::new("note-editor");
        let mut format_action = None;
        let mut edited = false;
        let mut editor_state = None;

        ui.horizontal_top(|ui| {
            let toolbar_size = egui::vec2(34.0, ui.available_height());
            format_action = ui
                .allocate_ui_with_layout(
                    toolbar_size,
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.note_toolbar(ui, t),
                )
                .inner;
            ui.separator();

            ui.vertical(|ui| {
                if self.notebook.preview {
                    let height = ui.available_height();
                    self.notes_preview_rect = Rect::from_min_size(
                        ui.cursor().min,
                        egui::vec2(ui.available_width(), height),
                    );

                    // The preview is made of selectable commonmark
                    // labels, so the same clipboard round-trip as the
                    // chat transcript is used to read the selection.
                    if ctx
                        .input(|input| input.pointer.button_pressed(egui::PointerButton::Secondary))
                        && let Some(pos) = ctx.pointer_interact_pos()
                        && self.notes_preview_rect.contains(pos)
                    {
                        let has_selection =
                            egui::text_selection::LabelSelectionState::load(ctx).has_selection();
                        if has_selection {
                            ctx.input_mut(|input| {
                                input.events.push(egui::Event::Copy);
                            });
                            self.capture_selection = true;
                            self.selected_text = None;
                            ctx.request_repaint();
                        } else {
                            self.selected_text = None;
                        }
                        self.selection_menu = Some((pos, SelectionArea::Notes));
                    }

                    egui::ScrollArea::vertical()
                        .id_salt("note-preview")
                        .auto_shrink([false, false])
                        .max_height(height)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.style_mut().interaction.selectable_labels = true;
                            if self.notebook.content.trim().is_empty() {
                                ui.label(
                                    RichText::new(i18n::tr(language, "Önizlenecek metin yok."))
                                        .italics()
                                        .color(t.text_muted),
                                );
                            } else {
                                let markdown = html::to_markdown(&self.notebook.content);
                                CommonMarkViewer::new()
                                    .syntax_theme_dark("base16-ocean.dark")
                                    .syntax_theme_light("InspiredGitHub")
                                    .show(ui, &mut self.notes_cache, markdown.as_ref());
                            }
                        });

                    self.selection_context_menu(ctx, t, SelectionArea::Notes);
                } else {
                    // Romanian special characters, grouped above the editor.
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
                        ui.label(
                            RichText::new(i18n::tr(language, "Rumence:"))
                                .small()
                                .color(t.text_muted),
                        );
                        for ch in ['ă', 'â', 'î', 'ș', 'ț', 'Ă', 'Â', 'Î', 'Ș', 'Ț'] {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(ch).size(11.5))
                                        .min_size(egui::vec2(22.0, 18.0)),
                                )
                                .on_hover_text(i18n::tr(language, "İmlecin olduğu yere ekle"))
                                .clicked()
                            {
                                self.insert_note_char_at_cursor(ch, editor_id, ui.ctx());
                            }
                        }
                    });
                    ui.add_space(4.0);

                    let height = ui.available_height().max(120.0);
                    egui::ScrollArea::vertical()
                        .id_salt("note-editor-scroll")
                        .auto_shrink([false, false])
                        .max_height(height)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.style_mut()
                                .text_styles
                                .insert(egui::TextStyle::Monospace, FontId::monospace(13.0));
                            let output = egui::TextEdit::multiline(&mut self.notebook.content)
                                .id(editor_id)
                                .desired_width(f32::INFINITY)
                                .desired_rows(30)
                                .hint_text(i18n::tr(language, "Markdown notunuzu buraya yazın…"))
                                .lock_focus(true)
                                .show(ui);
                            if output.response.changed() {
                                edited = true;
                            }
                            if let Some(range) = output.state.cursor.char_range() {
                                let start = range.primary.index.min(range.secondary.index);
                                let end = range.primary.index.max(range.secondary.index);
                                self.notebook.selection = Some((start, end));
                            }
                            editor_state = Some(output.state);
                        });
                }
            });
        });

        if edited {
            self.notebook.mark_edited();
        }

        if let Some(format) = format_action {
            // Formatting from the preview switches back to editing so
            // the result is visible.
            self.notebook.preview = false;
            let (start, end) = self.notebook.apply_format(format);
            let mut state = editor_state.unwrap_or_else(|| {
                egui::widgets::text_edit::TextEditState::load(ctx, editor_id).unwrap_or_default()
            });
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(start),
                    egui::text::CCursor::new(end),
                )));
            state.store(ctx, editor_id);
            self.notebook.selection = Some((start, end));
            self.notebook.reset_cursor = false;
            ctx.memory_mut(|memory| memory.request_focus(editor_id));
            ctx.request_repaint();
        } else if self.notebook.reset_cursor {
            if let Some(mut state) = editor_state {
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(0),
                    )));
                state.store(ctx, editor_id);
            }
            self.notebook.reset_cursor = false;
        }

        if !open {
            self.toggle_notes(false);
        }
    }

    /// PdfCraft-style vertical Markdown toolbar. File actions run immediately;
    /// text actions are returned so the editor can apply them with its cursor
    /// state.
    fn note_toolbar(&mut self, ui: &mut egui::Ui, t: &Tokens) -> Option<MarkdownFormat> {
        let language = self.settings.language;
        let mut format = None;
        ui.scope(|ui| {
            {
                let spacing = ui.spacing_mut();
                spacing.item_spacing = egui::vec2(2.0, 3.0);
                spacing.button_padding = egui::vec2(4.0, 4.0);
            }
            {
                let widgets = &mut ui.visuals_mut().widgets;
                widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                widgets.inactive.bg_stroke = Stroke::NONE;
                widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);
                widgets.hovered.weak_bg_fill = t.hover;
                widgets.hovered.bg_stroke = Stroke::NONE;
                widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.text);
                widgets.active.weak_bg_fill = t.selected;
                widgets.active.bg_stroke = Stroke::NONE;
                widgets.active.fg_stroke = Stroke::new(1.0_f32, t.accent);
            }

            let height = ui.available_height();
            egui::ScrollArea::vertical()
                .id_salt("note-toolbar-scroll")
                .auto_shrink([false, false])
                .max_height(height)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(28.0);
                        let tool = |ui: &mut egui::Ui, text: RichText, tip: &str| {
                            ui.add_sized([26.0, 23.0], egui::Button::new(text))
                                .on_hover_text(tip)
                        };
                        if icons::icon_button_small(
                            ui,
                            t,
                            Icon::Plus,
                            i18n::tr(language, "Yeni not"),
                        )
                        .clicked()
                        {
                            self.note_new();
                        }
                        if icons::icon_button_small(
                            ui,
                            t,
                            Icon::Folder,
                            i18n::tr(language, "Markdown notu aç…"),
                        )
                        .clicked()
                        {
                            self.note_open();
                        }
                        if icons::icon_button_small(
                            ui,
                            t,
                            Icon::Save,
                            i18n::tr(language, "Kaydet (Ctrl+S)"),
                        )
                        .clicked()
                        {
                            self.note_save();
                        }
                        if icons::icon_button_small(
                            ui,
                            t,
                            Icon::SaveAs,
                            i18n::tr(language, "Farklı kaydet…"),
                        )
                        .clicked()
                        {
                            self.note_save_as();
                        }
                        if icons::icon_button_small(
                            ui,
                            t,
                            Icon::Trash,
                            i18n::tr(language, "Not sil"),
                        )
                        .clicked()
                        {
                            self.note_delete();
                        }
                        ui.add_space(2.0);
                        ui.separator();
                        ui.add_space(2.0);
                        if tool(
                            ui,
                            RichText::new("B").strong().color(t.text),
                            i18n::tr(language, "Kalın"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::Bold);
                        }
                        if tool(
                            ui,
                            RichText::new("I").italics().color(t.text),
                            i18n::tr(language, "İtalik"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::Italic);
                        }
                        if tool(
                            ui,
                            RichText::new("S").strikethrough().color(t.text),
                            i18n::tr(language, "Üstü çizili"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::Strike);
                        }
                        if tool(
                            ui,
                            RichText::new("H").strong().color(t.text),
                            i18n::tr(language, "Başlık"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::Heading);
                        }
                        if tool(
                            ui,
                            RichText::new("•").size(16.0).color(t.text),
                            i18n::tr(language, "Madde listesi"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::Bullet);
                        }
                        if tool(
                            ui,
                            RichText::new("1.").strong().color(t.text),
                            i18n::tr(language, "Numaralı liste"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::Numbered);
                        }
                        if tool(
                            ui,
                            RichText::new("</>").size(11.0).color(t.text),
                            i18n::tr(language, "Satır içi kod"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::Code);
                        }
                        if tool(
                            ui,
                            RichText::new("{}").size(11.0).color(t.text),
                            i18n::tr(language, "Kod bloğu"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::CodeBlock);
                        }
                        if icons::icon_button_small(
                            ui,
                            t,
                            Icon::Link,
                            i18n::tr(language, "Bağlantı"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::Link);
                        }
                        if icons::icon_button_small(
                            ui,
                            t,
                            Icon::HorizontalRule,
                            i18n::tr(language, "Yatay çizgi"),
                        )
                        .clicked()
                        {
                            format = Some(MarkdownFormat::HorizontalRule);
                        }
                        if icons::icon_button_small(ui, t, Icon::Table, i18n::tr(language, "Tablo"))
                            .clicked()
                        {
                            format = Some(MarkdownFormat::Table);
                        }
                    });
                });
        });
        format
    }

    // ----------------------------------------------------------------- widgets

    fn top_bar(&mut self, ctx: &egui::Context, t: &Tokens) {
        let language = self.settings.language;
        egui::TopBottomPanel::top("app-bar")
            .frame(
                egui::Frame::new()
                    .fill(t.panel)
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.set_height(38.0);
                    icons::brand(ui, t);
                    ui.add_space(4.0);
                    ui.label(RichText::new("Vorbesc").size(15.0).strong());
                    ui.label(
                        RichText::new(i18n::tr(language, "yerel AI · Piper TTS"))
                            .small()
                            .color(t.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (icon, tooltip) = if self.settings.dark {
                            (Icon::Sun, i18n::tr(language, "Açık temaya geç"))
                        } else {
                            (Icon::Moon, i18n::tr(language, "Koyu temaya geç"))
                        };
                        if icons::icon_button(ui, t, icon, false, tooltip).clicked() {
                            self.settings.dark = !self.settings.dark;
                            self.settings_dirty = true;
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.set_height(34.0);
                    ui.menu_button(RichText::new(i18n::tr(language, "Menü")).strong(), |ui| {
                        ui.set_min_width(230.0);
                        if ui.button(i18n::tr(language, "Ayarlar…")).clicked() {
                            self.show_settings = true;
                            ui.close_menu();
                        }
                        if ui.button(i18n::tr(language, "Hakkında")).clicked() {
                            self.show_about = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .checkbox(&mut self.settings.dark, i18n::tr(language, "Koyu tema"))
                            .changed()
                        {
                            self.settings_dirty = true;
                        }
                        if ui
                            .checkbox(
                                &mut self.speak_open,
                                i18n::tr(language, "Konuş panelini göster"),
                            )
                            .changed()
                        {
                            self.settings.speak_open = self.speak_open;
                            self.settings_dirty = true;
                        }
                        if ui
                            .checkbox(
                                &mut self.notes_open,
                                i18n::tr(language, "Not defteri panelini göster"),
                            )
                            .changed()
                        {
                            self.settings.notes_open = self.notes_open;
                            self.settings_dirty = true;
                            self.notebook.save_if_dirty();
                        }
                        ui.separator();
                        ui.label(i18n::tr(language, "Arayüz dili"));
                        let mut selected = self.settings.language;
                        for option in [Language::English, Language::Romanian, Language::Turkish] {
                            ui.selectable_value(&mut selected, option, option.label());
                        }
                        if selected != self.settings.language {
                            let was_default_prompt = self.settings.ai_system_prompt.trim()
                                == i18n::default_system_prompt(self.settings.language);
                            if was_default_prompt {
                                self.settings.ai_system_prompt =
                                    i18n::default_system_prompt(selected).to_string();
                            }
                            self.settings.language = selected;
                            self.settings.language_selected = true;
                            self.notebook.set_language(selected);
                            self.settings_dirty = true;
                            self.status = i18n::tr(selected, "Hazır.").to_string();
                            ctx.request_repaint();
                        }
                        ui.separator();
                        if ui.button(i18n::tr(language, "Çıkış")).clicked() {
                            ui.close_menu();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (dot, label) = match self.ai_link {
                            LinkState::Checking => (
                                WARN_COLOR,
                                i18n::tr(language, "Ollama bağlantısı kontrol ediliyor…"),
                            ),
                            LinkState::Ready => (OK_COLOR, i18n::tr(language, "Ollama bağlı")),
                            LinkState::Failed => {
                                (ERROR_COLOR, i18n::tr(language, "Ollama bağlı değil"))
                            }
                            LinkState::Unknown => {
                                (t.text_muted, i18n::tr(language, "Ollama durumu bilinmiyor"))
                            }
                        };
                        ui.label(RichText::new(label).small().color(t.text_muted));
                        ui.label(RichText::new("●").color(dot));
                        ui.separator();
                        ui.label(
                            RichText::new(&self.settings.ollama_model)
                                .small()
                                .color(t.text_muted),
                        );
                    });
                });
            });
    }

    fn right_rail(&mut self, ctx: &egui::Context, t: &Tokens) {
        let language = self.settings.language;
        egui::SidePanel::right("icon-rail")
            .resizable(false)
            .exact_width(48.0)
            .frame(
                egui::Frame::new()
                    .fill(t.panel)
                    .inner_margin(egui::Margin::symmetric(6, 10)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    icons::icon_button(
                        ui,
                        t,
                        Icon::Chat,
                        true,
                        i18n::tr(language, "AI sohbeti (ana panel)"),
                    );
                    ui.add_space(4.0);
                    if icons::icon_button(
                        ui,
                        t,
                        Icon::Note,
                        self.work_tab == WorkTab::Notes,
                        i18n::tr(language, "Not Defteri sekmesini aç"),
                    )
                    .clicked()
                    {
                        self.activate_work_tab(WorkTab::Notes);
                    }
                    ui.add_space(4.0);
                    if icons::icon_button(
                        ui,
                        t,
                        Icon::PanelRight,
                        self.work_tab == WorkTab::Speak,
                        i18n::tr(language, "Konuş sekmesini aç"),
                    )
                    .clicked()
                    {
                        self.activate_work_tab(WorkTab::Speak);
                    }
                });
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context, t: &Tokens) {
        let language = self.settings.language;
        egui::TopBottomPanel::bottom("status-bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.busy || self.ai_busy {
                    ui.label(RichText::new("●").color(WARN_COLOR));
                }
                if let Some(error) = &self.error {
                    ui.label(RichText::new(error).color(ERROR_COLOR));
                } else {
                    ui.label(RichText::new(&self.status).color(t.text_muted));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let summary = i18n::format(
                        language,
                        "{messages} mesaj · Konuş {characters} karakter",
                        &[
                            ("messages", &self.chat.len().to_string()),
                            ("characters", &self.text.chars().count().to_string()),
                        ],
                    );
                    ui.label(RichText::new(summary).small().color(t.text_muted));
                });
            });
        });
    }

    fn speak_section(&mut self, ui: &mut egui::Ui, t: &Tokens) {
        if !self.speak_open {
            return;
        }
        let language = self.settings.language;
        let mut open = true;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Piper TTS").small().color(t.text_muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::icon_button(
                    ui,
                    t,
                    Icon::Close,
                    false,
                    i18n::tr(language, "Paneli gizle"),
                )
                .clicked()
                {
                    open = false;
                }
            });
        });
        ui.add_space(2.0);
        ui.separator();

        egui::ScrollArea::vertical()
            .id_salt("speak-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(8.0);

                // Voice picker stays visible so the panel is usable
                // without opening Preferences for a model swap.
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(i18n::tr(language, "Ses"))
                            .small()
                            .color(t.text_muted),
                    );
                    let selected_text = self
                        .current_voice()
                        .map(|voice| voice.name.clone())
                        .unwrap_or_else(|| i18n::tr(language, "Ses seçin").to_string());
                    let mut selected = self.selected_voice;
                    egui::ComboBox::from_id_salt("speak-voice")
                        .width(210.0)
                        .selected_text(RichText::new(selected_text))
                        .show_ui(ui, |ui| {
                            if self.voices.is_empty() {
                                ui.label(i18n::tr(language, "Ses klasöründe .onnx bulunamadı"));
                            }
                            for (index, voice) in self.voices.iter().enumerate() {
                                let label = if voice.has_config() {
                                    voice.name.clone()
                                } else {
                                    format!("{} (…onnx.json yok)", voice.name)
                                };
                                ui.selectable_value(&mut selected, Some(index), label);
                            }
                        });
                    if selected != self.selected_voice {
                        self.selected_voice = selected;
                        self.sync_selected_voice();
                    }
                    if ui.button(i18n::tr(language, "Yenile")).clicked() {
                        self.reload_voices();
                    }
                });
                ui.add_space(8.0);

                // Text box.
                theme::card(ui, t, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(i18n::tr(language, "Metin")).strong());
                        ui.label(
                            RichText::new(i18n::tr(language, "Rumence: ă â î ș ț"))
                                .small()
                                .color(t.text_muted),
                        );
                    });
                    ui.add_space(4.0);
                    let editor_id = egui::Id::new("main-text-editor");
                    // Keep the input compact: three visible lines, the
                    // rest scrolls inside the box.
                    let editor_height = ui.text_style_height(&egui::TextStyle::Body) * 3.0 + 10.0;
                    let mut output = egui::ScrollArea::vertical()
                        .id_salt("text-editor-scroll")
                        .max_height(editor_height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::TextEdit::multiline(&mut self.text)
                                .id(editor_id)
                                .desired_width(f32::INFINITY)
                                .desired_rows(3)
                                .hint_text(i18n::tr(
                                    language,
                                    "Konuşulacak metni buraya yazın veya yapıştırın (Ctrl+V)…",
                                ))
                                .lock_focus(true)
                                .show(ui)
                        })
                        .inner;

                    // Remember where the caret is so the letter buttons
                    // below can insert at exactly that spot.
                    if let Some(range) = output.state.cursor.char_range() {
                        let start = range.primary.index.min(range.secondary.index);
                        let end = range.primary.index.max(range.secondary.index);
                        self.editor_selection = Some((start, end));
                    }

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(i18n::tr(language, "Rumence harfler:"))
                                .small()
                                .color(t.text_muted),
                        );
                        for ch in ['ă', 'â', 'î', 'ș', 'ț', 'Ă', 'Â', 'Î', 'Ș', 'Ț'] {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(ch).strong())
                                        .min_size(egui::vec2(30.0, 24.0)),
                                )
                                .on_hover_text(i18n::tr(language, "İmlecin olduğu yere ekle"))
                                .clicked()
                            {
                                self.insert_char_at_cursor(
                                    ch,
                                    &mut output.state,
                                    editor_id,
                                    ui.ctx(),
                                );
                            }
                        }
                    });
                });
                ui.add_space(10.0);

                // Action buttons.
                ui.horizontal_wrapped(|ui| {
                    let can_act =
                        !self.busy && self.selected_voice.is_some() && !self.text.trim().is_empty();
                    let speak_button = egui::Button::new(
                        RichText::new(i18n::tr(language, "Konuş"))
                            .strong()
                            .color(t.on_accent),
                    )
                    .fill(t.accent);
                    if ui.add_enabled(can_act, speak_button).clicked() {
                        self.speak();
                    }
                    if ui
                        .add_enabled(
                            self.busy || self.is_playing(),
                            egui::Button::new(i18n::tr(language, "Durdur")),
                        )
                        .clicked()
                    {
                        self.stop_playback();
                    }
                    if ui
                        .add_enabled(
                            can_act,
                            egui::Button::new(i18n::tr(language, "WAV olarak kaydet…")),
                        )
                        .clicked()
                    {
                        self.export_wav();
                    }
                    ui.separator();
                    if ui.button(i18n::tr(language, "Yapıştır")).clicked() {
                        self.paste_clipboard();
                    }
                    if ui
                        .add_enabled(
                            !self.text.is_empty(),
                            egui::Button::new(i18n::tr(language, "Temizle")),
                        )
                        .clicked()
                    {
                        self.text.clear();
                        self.status = i18n::tr(language, "Metin temizlendi.").to_string();
                    }
                });
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    if self.busy {
                        let label = match self.progress {
                            Some((done, total)) => i18n::format(
                                language,
                                "Sentezleniyor… {done}/{total}",
                                &[("done", &done.to_string()), ("total", &total.to_string())],
                            ),
                            None => i18n::tr(language, "Hazırlanıyor…").to_string(),
                        };
                        ui.label(RichText::new(label).color(t.text_muted));
                    } else if let Some(path) = &self.last_export {
                        ui.label(
                            RichText::new(i18n::format(
                                language,
                                "Son WAV: {path}",
                                &[("path", &path.display().to_string())],
                            ))
                            .small()
                            .color(t.text_muted),
                        );
                    } else {
                        ui.label(
                            RichText::new(i18n::tr(language, "Kısayol: Ctrl+Enter ile konuş."))
                                .small()
                                .color(t.text_muted),
                        );
                    }
                });
            });
        if open != self.speak_open {
            self.speak_open = open;
            self.settings.speak_open = open;
            self.settings_dirty = true;
        }
    }

    /// Right-hand work column: Konuş and Not Defteri use the same space and
    /// switch through tabs instead of being vertically stacked.
    fn right_column(&mut self, ctx: &egui::Context, t: &Tokens) {
        if !self.speak_open && !self.notes_open {
            return;
        }
        if self.work_tab == WorkTab::Speak && !self.speak_open {
            self.work_tab = WorkTab::Notes;
        } else if self.work_tab == WorkTab::Notes && !self.notes_open {
            self.work_tab = WorkTab::Speak;
        }
        egui::SidePanel::right("work-column")
            .resizable(true)
            .default_width(390.0)
            .width_range(300.0..=640.0)
            .frame(
                egui::Frame::new()
                    .fill(t.panel)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                let mut selected_tab = None;
                ui.horizontal(|ui| {
                    if self.speak_open
                        && ui
                            .selectable_label(
                                self.work_tab == WorkTab::Speak,
                                RichText::new(i18n::tr(self.settings.language, "Konuş")).strong(),
                            )
                            .clicked()
                    {
                        selected_tab = Some(WorkTab::Speak);
                    }
                    if self.notes_open
                        && ui
                            .selectable_label(
                                self.work_tab == WorkTab::Notes,
                                RichText::new(i18n::tr(self.settings.language, "Not Defteri"))
                                    .strong(),
                            )
                            .clicked()
                    {
                        selected_tab = Some(WorkTab::Notes);
                    }
                });
                if let Some(tab) = selected_tab {
                    self.activate_work_tab(tab);
                }
                ui.separator();
                match self.work_tab {
                    WorkTab::Speak => self.speak_section(ui, t),
                    WorkTab::Notes => {
                        let ctx = ui.ctx().clone();
                        self.notes_section(&ctx, ui, t);
                    }
                }
            });
    }

    fn ai_panel(&mut self, ctx: &egui::Context, t: &Tokens) {
        let language = self.settings.language;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(t.pasteboard)
                    .inner_margin(egui::Margin::symmetric(18, 6)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(i18n::tr(language, "AI Sohbeti"))
                            .size(20.0)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(i18n::tr(language, "Yerel Ollama modeli"))
                            .small()
                            .color(t.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::icon_button(
                            ui,
                            t,
                            Icon::Trash,
                            false,
                            i18n::tr(language, "Sohbeti temizle"),
                        )
                        .clicked()
                        {
                            self.clear_chat();
                        }
                        if icons::icon_button(
                            ui,
                            t,
                            Icon::Refresh,
                            false,
                            i18n::tr(language, "Modelleri yenile"),
                        )
                        .clicked()
                        {
                            self.refresh_models();
                        }
                    });
                });
                ui.add_space(6.0);

                // Connection status and model picker.
                ui.horizontal_wrapped(|ui| {
                    let (dot, label) = match self.ai_link {
                        LinkState::Checking => (
                            WARN_COLOR,
                            i18n::tr(language, "Ollama bağlantısı kontrol ediliyor…"),
                        ),
                        LinkState::Ready => (OK_COLOR, i18n::tr(language, "bağlı")),
                        LinkState::Failed => (ERROR_COLOR, i18n::tr(language, "bağlı değil")),
                        LinkState::Unknown => (t.text_muted, i18n::tr(language, "bilinmiyor")),
                    };
                    ui.label(RichText::new("●").color(dot));
                    ui.label(
                        RichText::new(format!("Ollama {label}"))
                            .small()
                            .color(t.text_muted),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(i18n::tr(language, "Model"))
                            .small()
                            .color(t.text_muted),
                    );

                    let current = self.settings.ollama_model.clone();
                    let mut options = self.ai_models.clone();
                    if !current.is_empty() && !options.iter().any(|model| model == &current) {
                        options.insert(0, current.clone());
                    }
                    let mut selected = current.clone();
                    egui::ComboBox::from_id_salt("ai-model")
                        .width(240.0)
                        .selected_text(RichText::new(if current.is_empty() {
                            i18n::tr(language, "Model seçin").to_string()
                        } else {
                            current.clone()
                        }))
                        .show_ui(ui, |ui| {
                            if options.is_empty() {
                                ui.label(i18n::tr(language, "Kurulu model bulunamadı"));
                            }
                            for model in &options {
                                ui.selectable_value(&mut selected, model.clone(), model);
                            }
                        });
                    if selected != self.settings.ollama_model {
                        self.settings.ollama_model = selected;
                        self.settings_dirty = true;
                    }
                });

                if let Some(error) = &self.models_error {
                    ui.label(RichText::new(error).small().color(ERROR_COLOR));
                }
                if let Some(error) = &self.ai_error {
                    ui.label(RichText::new(error).small().color(ERROR_COLOR));
                }

                ui.add_space(4.0);
                ui.separator();

                // Transcript. The input area below is reserved first so the
                // chat does not push the message box off screen.
                let transcript_height = (ui.available_height() - 195.0).max(160.0);
                self.transcript_rect = Rect::from_min_size(
                    ui.cursor().min,
                    egui::vec2(ui.available_width(), transcript_height),
                );

                // A right-click inside the transcript opens our own menu. The
                // selected text is copied with egui's Copy event and read from
                // the clipboard on the next frame, which works even when the
                // click lands on a widget the commonmark viewer created.
                if ctx.input(|input| input.pointer.button_pressed(egui::PointerButton::Secondary))
                    && let Some(pos) = ctx.pointer_interact_pos()
                    && self.transcript_rect.contains(pos)
                {
                    let has_selection =
                        egui::text_selection::LabelSelectionState::load(ctx).has_selection();
                    if has_selection {
                        ctx.input_mut(|input| input.events.push(egui::Event::Copy));
                        self.capture_selection = true;
                        self.selected_text = None;
                        ctx.request_repaint();
                    } else {
                        self.selected_text = None;
                    }
                    self.selection_menu = Some((pos, SelectionArea::Transcript));
                }

                egui::ScrollArea::both()
                    .id_salt("ai-transcript")
                    .stick_to_bottom(true)
                    .max_height(transcript_height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.style_mut().interaction.selectable_labels = true;
                        // The chat is the one place that uses an orange
                        // selection highlight; every other editor keeps the
                        // theme's blue selection.
                        ui.visuals_mut().selection.bg_fill = TRANSCRIPT_SELECTION;
                        ui.visuals_mut().selection.stroke =
                            Stroke::new(1.0_f32, Color32::from_rgb(0xC9, 0x70, 0x14));
                        ui.style_mut().text_styles.insert(
                            egui::TextStyle::Body,
                            FontId::proportional(TRANSCRIPT_FONT_SIZE),
                        );
                        ui.style_mut().text_styles.insert(
                            egui::TextStyle::Monospace,
                            FontId::monospace(TRANSCRIPT_CODE_SIZE),
                        );
                        render_transcript(
                            ui,
                            &mut self.markdown_cache,
                            &mut self.transcript_markdown,
                            &self.chat,
                            self.ai_busy,
                            &self.settings.ollama_model,
                            language,
                            t,
                        );
                    });

                self.selection_context_menu(ctx, t, SelectionArea::Transcript);

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(i18n::tr(language, "Mesaj")).strong());
                    ui.label(
                        RichText::new(i18n::tr(
                            language,
                            "Enter: yeni satır · Ctrl+Enter: gönder · Seçip sağ tıklayın",
                        ))
                        .small()
                        .color(t.text_muted),
                    );
                });
                let chat_editor_id = egui::Id::new("ai-input");
                egui::ScrollArea::vertical()
                    .id_salt("ai-input-scroll")
                    .max_height(92.0)
                    .show(ui, |ui| {
                        ui.style_mut().text_styles.insert(
                            egui::TextStyle::Body,
                            FontId::proportional(TRANSCRIPT_FONT_SIZE),
                        );
                        let output = egui::TextEdit::multiline(&mut self.chat_input)
                            .id(chat_editor_id)
                            .desired_width(f32::INFINITY)
                            .desired_rows(3)
                            .hint_text(i18n::tr(language, "Yerel modele bir mesaj yazın…"))
                            .show(ui);
                        // Remember the caret so the letter buttons below can
                        // insert exactly there.
                        if let Some(range) = output.state.cursor.char_range() {
                            let start = range.primary.index.min(range.secondary.index);
                            let end = range.primary.index.max(range.secondary.index);
                            self.chat_selection = Some((start, end));
                        }
                    });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
                    ui.label(
                        RichText::new(i18n::tr(language, "Rumence harfler:"))
                            .small()
                            .color(t.text_muted),
                    );
                    for ch in ['ă', 'â', 'î', 'ș', 'ț', 'Ă', 'Â', 'Î', 'Ș', 'Ț'] {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(ch).strong())
                                    .min_size(egui::vec2(26.0, 20.0)),
                            )
                            .on_hover_text(i18n::tr(language, "İmlecin olduğu yere ekle"))
                            .clicked()
                        {
                            self.insert_chat_char_at_cursor(ch, chat_editor_id, ui.ctx());
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let can_send = !self.ai_busy && !self.chat_input.trim().is_empty();
                    let send = egui::Button::new(
                        RichText::new(i18n::tr(language, "Gönder"))
                            .strong()
                            .color(t.on_accent),
                    )
                    .fill(t.accent);
                    if ui.add_enabled(can_send, send).clicked() {
                        self.send_chat();
                    }
                    if ui
                        .add_enabled(
                            self.ai_busy,
                            egui::Button::new(i18n::tr(language, "Durdur")),
                        )
                        .clicked()
                    {
                        self.stop_chat();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(i18n::tr(language, "Markdown ve HTML biçimlendirilir."))
                                .small()
                                .color(t.text_muted),
                        );
                    });
                });
            });
    }

    /// Draws the selection menu for the transcript or the notebook preview.
    fn selection_context_menu(&mut self, ctx: &egui::Context, t: &Tokens, area: SelectionArea) {
        let Some((pos, menu_area)) = self.selection_menu else {
            return;
        };
        if menu_area != area {
            return;
        }
        let has_selection = self
            .selected_text
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty());
        let language = self.settings.language;
        let mut action = None;
        let mut close = false;
        let id = match area {
            SelectionArea::Transcript => "transcript-context-menu",
            SelectionArea::Notes => "notes-preview-context-menu",
        };

        let area = egui::Area::new(egui::Id::new(id))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(t.panel)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .corner_radius(t.radius())
                    .show(ui, |ui| {
                        ui.set_min_width(220.0);
                        let speak = ui.add_enabled(
                            has_selection,
                            egui::Button::new(i18n::tr(language, "Seçili metni konuş")),
                        );
                        if speak.clicked() {
                            action = Some(SelectionAction::Speak);
                            close = true;
                        }
                        let copy = ui.add_enabled(
                            has_selection,
                            egui::Button::new(i18n::tr(language, "Seçili metni kopyala")),
                        );
                        if copy.clicked() {
                            action = Some(SelectionAction::Copy);
                            close = true;
                        }
                        if !has_selection {
                            ui.label(
                                RichText::new(i18n::tr(language, "Önce metni seçin."))
                                    .small()
                                    .color(t.text_muted),
                            );
                        }
                    });
            });

        let menu_rect = area.response.rect;
        let pointer_down =
            ctx.input(|input| input.pointer.button_pressed(egui::PointerButton::Primary));
        let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let outside = pointer_down
            && ctx
                .pointer_interact_pos()
                .is_some_and(|pos| !menu_rect.contains(pos));
        if close || escape || outside {
            self.selection_menu = None;
        }
        if let Some(action) = action {
            self.selection_menu = None;
            self.perform_selection_action(action);
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context, t: &Tokens) {
        if !self.show_settings {
            return;
        }
        let language = self.settings.language;
        let mut open = self.show_settings;
        egui::Window::new(i18n::tr(language, "Ayarlar"))
            .open(&mut open)
            .default_width(460.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(560.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(i18n::tr(language, "Ses")).strong());
                        ui.horizontal(|ui| {
                            let selected_text = self
                                .current_voice()
                                .map(|voice| voice.name.clone())
                                .unwrap_or_else(|| i18n::tr(language, "Ses seçin").to_string());
                            let mut selected = self.selected_voice;
                            egui::ComboBox::from_id_salt("voice-select")
                                .width(300.0)
                                .selected_text(RichText::new(selected_text))
                                .show_ui(ui, |ui| {
                                    if self.voices.is_empty() {
                                        ui.label(
                                            i18n::tr(language, "Ses klasöründe .onnx bulunamadı"),
                                        );
                                    }
                                    for (index, voice) in self.voices.iter().enumerate() {
                                        let label = if voice.has_config() {
                                            voice.name.clone()
                                        } else {
                                            format!("{} (…onnx.json yok)", voice.name)
                                        };
                                        ui.selectable_value(&mut selected, Some(index), label);
                                    }
                                });
                            if selected != self.selected_voice {
                                self.selected_voice = selected;
                                self.sync_selected_voice();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(i18n::tr(language, "Klasör"));
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.settings.voices_dir)
                                        .desired_width(230.0)
                                        .hint_text(voices::default_dir().display().to_string()),
                                )
                                .changed()
                            {
                                self.settings_dirty = true;
                            }
                            if ui.button(i18n::tr(language, "Gözat…")).clicked() {
                                let start = self.voices_dir();
                                if let Some(dir) = rfd::FileDialog::new()
                                    .set_title(i18n::tr(language, "Ses klasörünü seç"))
                                    .set_directory(start)
                                    .pick_folder()
                                {
                                    self.settings.voices_dir = dir.display().to_string();
                                    self.settings_dirty = true;
                                    self.reload_voices();
                                }
                            }
                            if ui.button(i18n::tr(language, "Yenile")).clicked() {
                                self.reload_voices();
                            }
                        });
                        let dir = self.voices_dir();
                        ui.label(
                            RichText::new(dir.display().to_string())
                                .monospace()
                                .small()
                                .color(t.text_muted),
                        );
                        ui.horizontal(|ui| {
                            if ui.button(i18n::tr(language, "Klasörü oluştur")).clicked() {
                                match std::fs::create_dir_all(&dir) {
                                    Ok(()) => {
                                        self.status = i18n::format(
                                            language,
                                            "Klasör hazır: {path}",
                                            &[("path", &dir.display().to_string())],
                                        );
                                        self.error = None;
                                    }
                                    Err(error) => {
                                        self.error =
                                            Some(i18n::format(
                                                language,
                                                "Klasör oluşturulamadı: {error}",
                                                &[("error", &error.to_string())],
                                            ));
                                    }
                                }
                            }
                            if ui.button(i18n::tr(language, "Varsayılana dön")).clicked() {
                                self.settings.voices_dir.clear();
                                self.settings_dirty = true;
                                self.reload_voices();
                            }
                        });
                        ui.label(
                            RichText::new(i18n::tr(
                                language,
                                "Her ses için <ad>.onnx ve <ad>.onnx.json dosyalarını bu klasöre koyun. Boş bırakılırsa çalışma dizinindeki voices klasörü kullanılır; göreli yollar çalışma dizinine göre çözülür.",
                            ))
                            .small()
                            .color(t.text_muted),
                        );

                        ui.add_space(8.0);
                        ui.separator();
                        ui.label(RichText::new(i18n::tr(language, "Konuşma")).strong());
                        ui.add_space(2.0);
                        if ui
                            .add(
                                egui::Slider::new(&mut self.settings.speed, 0.5..=2.0)
                                    .text(i18n::tr(language, "Konuşma hızı"))
                                    .suffix("×")
                                    .fixed_decimals(2),
                            )
                            .changed()
                        {
                            self.settings_dirty = true;
                        }
                        ui.label(
                            RichText::new(i18n::tr(language, "1.00 normal hızdır; 2.00 iki kat hızlı okur. Değer Piper'ın length_scale ayarına dönüştürülür."))
                            .small()
                            .color(t.text_muted),
                        );

                        ui.add_space(4.0);
                        if ui
                            .checkbox(
                                &mut self.settings.advanced,
                                i18n::tr(language, "Gelişmiş sentez ayarlarını kullan"),
                            )
                            .changed()
                        {
                            self.settings_dirty = true;
                        }
                        if self.settings.advanced {
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.settings.noise_scale, 0.0..=1.5)
                                        .text(i18n::tr(language, "Gürültü ölçeği (noise_scale)"))
                                        .fixed_decimals(3),
                                )
                                .changed()
                            {
                                self.settings_dirty = true;
                            }
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.settings.noise_w, 0.0..=1.5)
                                        .text(i18n::tr(language, "Gürültü genişliği (noise_w)"))
                                        .fixed_decimals(3),
                                )
                                .changed()
                            {
                                self.settings_dirty = true;
                            }
                            ui.label(
                                RichText::new(i18n::tr(language, "Gürültü değerleri sesin tonunu ve ritmini etkiler. Kapalıyken modelin kendi varsayılanları kullanılır."))
                                .small()
                                .color(t.text_muted),
                            );
                        }

                        ui.add_space(4.0);
                        if ui
                            .checkbox(
                                &mut self.settings.speaker_enabled,
                                i18n::tr(language, "Hoparlör kimliği kullan (çok konuşmacılı modeller)"),
                            )
                            .changed()
                        {
                            self.settings_dirty = true;
                        }
                        if self.settings.speaker_enabled {
                            ui.horizontal(|ui| {
                                ui.label(i18n::tr(language, "Hoparlör ID"));
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut self.settings.speaker_id)
                                            .range(0..=999),
                                    )
                                    .changed()
                                {
                                    self.settings_dirty = true;
                                }
                            });
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.label(RichText::new(i18n::tr(language, "Oynatma")).strong());
                        if ui
                            .add(
                                egui::Slider::new(&mut self.settings.volume, 0.0..=1.0)
                                    .text(i18n::tr(language, "Ses düzeyi"))
                                    .custom_formatter(|value, _| format!("{:.0}%", value * 100.0)),
                            )
                            .changed()
                        {
                            self.settings_dirty = true;
                            if let Some(sink) = &self.sink {
                                sink.set_volume(self.settings.volume);
                            }
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.label(RichText::new(i18n::tr(language, "AI (Ollama)")).strong());
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.label(i18n::tr(language, "Sunucu"));
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.settings.ollama_url)
                                        .desired_width(260.0)
                                        .hint_text("http://localhost:11434"),
                                )
                                .changed()
                            {
                                self.settings_dirty = true;
                            }
                            if ui.button(i18n::tr(language, "Bağlantıyı sına")).clicked() {
                                self.refresh_models();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(i18n::tr(language, "Model"));
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.settings.ollama_model)
                                        .desired_width(260.0)
                                        .hint_text("gemma4:e2b"),
                                )
                                .changed()
                            {
                                self.settings_dirty = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(i18n::tr(language, "Bağlam penceresi (num_ctx)"));
                            if ui
                                .add(
                                    egui::DragValue::new(&mut self.settings.ai_num_ctx)
                                        .range(512..=131_072)
                                        .speed(256.0),
                                )
                                .changed()
                            {
                                self.settings_dirty = true;
                            }
                        });
                        ui.label(i18n::tr(language, "Sistem istemi"));
                        if ui
                            .add(
                                egui::TextEdit::multiline(&mut self.settings.ai_system_prompt)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(4),
                            )
                            .changed()
                        {
                            self.settings_dirty = true;
                        }
                        ui.label(
                            RichText::new(i18n::tr(language, "AI paneli bu sunucudaki modelleri listeler. Yanıtlar kalın, italik ve renkli kod bloklarıyla Markdown olarak biçimlendirilir; HTML içerik de gösterilir. Uzun sohbetlerde yalnızca son mesajlar gönderilir."))
                            .small()
                            .color(t.text_muted),
                        );

                        ui.add_space(8.0);
                        ui.separator();
                        ui.label(RichText::new(i18n::tr(language, "Görünüm")).strong());
                        if ui
                            .checkbox(
                                &mut self.settings.dark,
                                i18n::tr(language, "Koyu tema"),
                            )
                            .changed()
                        {
                            self.settings_dirty = true;
                        }

                        if let Some(error) = &self.error {
                            ui.add_space(6.0);
                            ui.label(RichText::new(error).small().color(ERROR_COLOR));
                        }
                    });
            });
        self.show_settings = open;
    }

    fn about_window(&mut self, ctx: &egui::Context, t: &Tokens) {
        if !self.show_about {
            return;
        }
        let language = self.settings.language;
        let mut open = self.show_about;
        egui::Window::new(i18n::tr(language, "Hakkında"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                ui.heading("Vorbesc");
                ui.label(i18n::tr(
                    language,
                    "Piper TTS ve yerel Ollama modelleriyle çalışan masaüstü uygulaması.",
                ));
                ui.add_space(6.0);
                ui.label(
                    RichText::new(i18n::tr(
                        language,
                        "Konuş panelinde metni yazın veya panodan yapıştırın; seçili ses klasöründeki bir .onnx sesi seçip Konuş düğmesine basın. WAV olarak kaydet düğmesi aynı metni 16-bit mono WAV dosyasına yazar. Panel sağdaki tutamakla veya Menü'den gizlenip açılabilir.",
                    ))
                    .color(t.text_muted),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(i18n::tr(
                        language,
                        "AI paneli Ollama'nın /api/chat uç noktasına akışlı istek gönderir; yanıt Markdown ve HTML biçiminde, renkli kod bloklarıyla gösterilir. Sunucu ve model Ayarlar'da, Ayarlar da Menü'de bulunur.",
                    ))
                    .color(t.text_muted),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(i18n::tr(
                        language,
                        "Ses modelleri: huggingface.co/rhasspy/piper-voices (Rumence için ro_RO seslerini indirin).",
                    ))
                    .small()
                    .color(t.text_muted),
                );
                ui.add_space(10.0);
                if ui.button(i18n::tr(language, "Tamam")).clicked() {
                    self.show_about = false;
                }
            });
        self.show_about = open;
    }
}

impl eframe::App for VorbescApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.remember_window_geometry(ctx);
        self.sync_theme(ctx);
        self.capture_selected_text();
        // The notebook menu belongs to the preview; drop it when that view or
        // its panel is no longer on screen so it does not reappear later.
        if self
            .selection_menu
            .is_some_and(|(_, area)| area == SelectionArea::Notes)
            && (!self.notes_open || !self.notebook.preview)
        {
            self.selection_menu = None;
            self.selected_text = None;
        }
        self.poll_tts();
        self.poll_ai();
        self.handle_shortcuts(ctx);

        // Notice when a playback ends on its own so the status line stops
        // claiming that the voice is still talking.
        let playing = self.is_playing();
        if self.was_playing && !playing {
            self.status = i18n::tr(self.settings.language, "Konuşma tamamlandı.").to_string();
        }
        self.was_playing = playing;

        let tokens = self.tokens;
        self.top_bar(ctx, &tokens);
        self.status_bar(ctx, &tokens);
        self.notes_autosave();
        // The rail is added before the work column so it stays the outermost
        // strip on the right, exactly like PdfCraft's icon rail.
        self.right_rail(ctx, &tokens);
        self.right_column(ctx, &tokens);
        self.ai_panel(ctx, &tokens);
        self.settings_window(ctx, &tokens);
        self.about_window(ctx, &tokens);

        // Windows above may have just changed a setting; write it out now.
        self.save_settings_if_dirty();
        self.persist_chat_if_needed(false);

        if self.busy
            || self.is_playing()
            || self.ai_busy
            || matches!(self.ai_link, LinkState::Checking)
        {
            ctx.request_repaint_after(BUSY_REPAINT_INTERVAL);
        }
        if self.notebook.dirty {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        // Also persists on shutdown, even if a slider was moved moments ago.
        self.notebook.save_if_dirty();
        self.sync_last_note();
        let _ = self.settings.save();
    }
}

impl Drop for VorbescApp {
    fn drop(&mut self) {
        self.persist_chat_if_needed(true);
        self.notebook.save_if_dirty();
        self.sync_last_note();
        let _ = self.settings.save();
    }
}

/// Renders the chat transcript. Assistant replies go through the CommonMark
/// viewer so bold, italics, lists and syntax-highlighted code blocks appear as
/// formatted text while the answer streams in. Replies that contain HTML are
/// normalised to Markdown first and any leftover fragment is drawn as text.
fn render_transcript(
    ui: &mut egui::Ui,
    cache: &mut CommonMarkCache,
    transcript_markdown: &mut Vec<Option<TranscriptMarkdown>>,
    chat: &[ChatMessage],
    busy: bool,
    model: &str,
    language: Language,
    t: &Tokens,
) {
    transcript_markdown.resize_with(chat.len(), || None);

    if chat.is_empty() {
        ui.add_space(28.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(i18n::tr(language, "Yerel modelle sohbet")).heading(),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(i18n::format(
                    language,
                    "Aşağıya bir mesaj yazın; yanıt “{model}” modelinden akış olarak gelir.",
                    &[("model", model)],
                ))
                .color(t.text_muted),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new(i18n::tr(
                    language,
                    "Yanıtlar Markdown olarak biçimlendirilir: kalın, italik, listeler, renkli kod blokları. HTML yanıtlar da tarayıcıdaki gibi gösterilir.",
                ))
                .small()
                .color(t.text_muted),
            );
        });
        return;
    }

    let last_index = chat.len().saturating_sub(1);
    let recent_start = chat.len().saturating_sub(8);
    for (index, message) in chat.iter().enumerate() {
        let is_user = message.role == "user";

        if index < recent_start {
            let role = i18n::tr(language, if is_user { "Sen" } else { "Asistan" });
            let excerpt = message
                .content
                .lines()
                .find(|line| !line.trim().is_empty())
                .unwrap_or_default();
            let mut chars = excerpt.chars();
            let mut summary = chars.by_ref().take(80).collect::<String>();
            if chars.next().is_some() {
                summary.push('…');
            }
            let title = if summary.is_empty() {
                role.to_string()
            } else {
                format!("{role} · {summary}")
            };
            egui::CollapsingHeader::new(RichText::new(title).strong().color(if is_user {
                t.accent
            } else {
                t.text
            }))
            .id_salt(("transcript-message", index))
            .default_open(false)
            .show(ui, |ui| {
                render_transcript_message(
                    ui,
                    cache,
                    transcript_markdown,
                    index,
                    message,
                    is_user,
                    index == last_index && busy,
                    language,
                    t,
                );
            });
        } else {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n::tr(language, if is_user { "Sen" } else { "Asistan" }))
                        .strong()
                        .color(if is_user { t.accent } else { t.text }),
                );
                if !is_user && index == last_index && busy {
                    ui.label(RichText::new("●").color(WARN_COLOR));
                }
            });
            render_transcript_message(
                ui,
                cache,
                transcript_markdown,
                index,
                message,
                is_user,
                index == last_index && busy,
                language,
                t,
            );
        }

        if index + 1 < chat.len() {
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
        }
    }
}

fn render_transcript_message(
    ui: &mut egui::Ui,
    cache: &mut CommonMarkCache,
    transcript_markdown: &mut [Option<TranscriptMarkdown>],
    index: usize,
    message: &ChatMessage,
    is_user: bool,
    busy: bool,
    language: Language,
    t: &Tokens,
) {
    if is_user {
        ui.add(egui::Label::new(RichText::new(&message.content)).selectable(true));
    } else if message.content.is_empty() {
        let text = if busy {
            "Yanıt bekleniyor…"
        } else {
            "(boş yanıt)"
        };
        ui.label(
            RichText::new(i18n::tr(language, text))
                .italics()
                .color(t.text_muted),
        );
    } else {
        if transcript_markdown[index].is_none() {
            transcript_markdown[index] = Some(match html::to_markdown(&message.content) {
                std::borrow::Cow::Borrowed(_) => TranscriptMarkdown::Original,
                std::borrow::Cow::Owned(markdown) => TranscriptMarkdown::Converted(markdown),
            });
        }
        let markdown = match transcript_markdown[index].as_ref() {
            Some(TranscriptMarkdown::Converted(markdown)) => markdown.as_str(),
            Some(TranscriptMarkdown::Original) | None => message.content.as_str(),
        };
        let html_renderer = |ui: &mut egui::Ui, html: &str| {
            let text = html::plain_text(html);
            if !text.trim().is_empty() {
                ui.add(egui::Label::new(RichText::new(text)).selectable(true));
            }
        };
        CommonMarkViewer::new()
            .syntax_theme_dark("base16-ocean.dark")
            .syntax_theme_light("InspiredGitHub")
            .render_html_fn(Some(&html_renderer))
            .show(ui, cache, markdown);
    }
}

/// Inserts `ch` into `text` at `selection` (char indices), replacing a selected
/// range, and returns the caret position just after the inserted letter.
fn insert_char_into_text(text: &mut String, selection: Option<(usize, usize)>, ch: char) -> usize {
    let char_count = text.chars().count();
    // Fall back to the end of the text if the box has never had focus.
    let (start, end) = match selection {
        Some((a, b)) => (a.min(b).min(char_count), a.max(b).min(char_count)),
        None => (char_count, char_count),
    };
    let start_byte = char_to_byte_index(text, start);
    let end_byte = char_to_byte_index(text, end);
    text.replace_range(start_byte..end_byte, &ch.to_string());
    start + 1
}

/// Writes `caret` into the editor's saved state and focuses it so typing can
/// continue right after the inserted letter.
fn store_caret(ctx: &egui::Context, editor_id: egui::Id, caret: usize) {
    let mut state =
        egui::widgets::text_edit::TextEditState::load(ctx, editor_id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(caret),
        )));
    state.store(ctx, editor_id);
    ctx.memory_mut(|memory| memory.request_focus(editor_id));
    ctx.request_repaint();
}

/// Byte offset of the `char_index`-th character in `text` (or its length when
/// the index is at/after the end).
fn char_to_byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}
