// Persistent application settings.
//
// Settings live in the platform config directory (e.g.
// `%APPDATA%\vorbesc\settings.toml` on Windows), mirroring SidCraft's
// config-file approach. Every field has a sane default so an older or partial
// file still loads.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::i18n::{self, Language};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// File name of the selected `.onnx` voice in the `voices` directory.
    pub voice: Option<String>,
    /// Playback speed multiplier: 1.0 is normal, 2.0 is twice as fast.
    pub speed: f32,
    /// When false the model's own `noise_scale` / `noise_w` are used.
    pub advanced: bool,
    pub noise_scale: f32,
    pub noise_w: f32,
    /// Multi-speaker models allow choosing a speaker id.
    pub speaker_enabled: bool,
    pub speaker_id: i64,
    /// Playback volume (0.0–1.0), applied to the rodio sink.
    pub volume: f32,
    pub dark: bool,
    pub language: Language,
    /// Whether the Konuş side panel is open on the right.
    pub speak_open: bool,
    /// Whether the Markdown notebook tab is available in the right-hand panel.
    pub notes_open: bool,
    /// Path of the note that was open when the app last closed. Older files
    /// store just the file name; both forms are accepted at startup.
    pub last_note: String,

    /// Last window position (outer top-left, screen points). `None` lets the
    /// window manager choose.
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    /// Last inner size of the window, in points.
    pub window_width: f32,
    pub window_height: f32,

    /// Folder scanned for Piper `.onnx` voices. Empty means `<cwd>/voices`.
    pub voices_dir: String,

    /// Base URL of the local Ollama server (no trailing `/api/chat`).
    pub ollama_url: String,
    /// Model tag used by the AI panel, e.g. `gemma4:e2b`.
    pub ollama_model: String,
    /// Context window passed as `options.num_ctx`.
    pub ai_num_ctx: u32,
    /// System prompt prepended to every AI request.
    pub ai_system_prompt: String,
}

/// The prompt Vorbesc ships with. Models are asked for Turkish Markdown with
/// Romanian text in blue and no pronunciation notes; the transcript renders
/// the replies with egui_commonmark.
pub const DEFAULT_SYSTEM_PROMPT: &str = "Yanıtları türkçe yaz. markdown olarak syntax kullan. \
     rumence metinleri mavi renkte yaz. telaffuz yazma.";

/// Prompts earlier releases shipped. A settings file still carrying one of
/// them is moved to [`DEFAULT_SYSTEM_PROMPT`] on load; a prompt the user edited
/// is left alone.
const LEGACY_SYSTEM_PROMPT: &str = "Sen yardımcı, kısa ve net yanıtlar veren bir asistansın. \
     Yanıtlarını Türkçe yaz; kod örneklerini markdown kod blokları içinde ver.";

const PREVIOUS_SYSTEM_PROMPTS: &[&str] = &[
    "Yanıtları türkçe yaz. markdown olarak syntax kullan. renkli içerik, kod blokları, \
     maddeler, kalın, italik vb.",
    "Yanıtları türkçe yaz. markdown olarak syntax kullan. renkli içerik, kod blokları, \
     maddeler, kalın, italik vb. rumence metinleri mavi renkte yaz.",
    "Yanıtları türkçe yaz. markdown olarak syntax kullan. renkli içerik, kod blokları, \
     maddeler, kalın, italik vb. Rumence metinleri mavi göstermek için \
     <span style=\"color:blue;\">…</span> kullan; etiketi ters tırnak veya kod bloğu \
     içine alma.",
];

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            voice: None,
            speed: 1.0,
            advanced: false,
            // Piper's usual model defaults, used only when advanced is on.
            noise_scale: 0.667,
            noise_w: 0.8,
            speaker_enabled: false,
            speaker_id: 0,
            volume: 1.0,
            dark: true,
            language: Language::Turkish,
            speak_open: true,
            notes_open: true,
            last_note: String::new(),
            window_x: None,
            window_y: None,
            window_width: 1180.0,
            window_height: 780.0,
            voices_dir: String::new(),
            ollama_url: "http://localhost:11434".to_string(),
            ollama_model: "gemma4:e2b".to_string(),
            ai_num_ctx: 8192,
            ai_system_prompt: DEFAULT_SYSTEM_PROMPT.to_string(),
        }
    }
}

/// Replaces a prompt shipped by an earlier release with the current default.
/// A prompt the user edited is left untouched.
fn migrate_system_prompt(prompt: &mut String) {
    let trimmed = prompt.trim();
    if trimmed == LEGACY_SYSTEM_PROMPT || PREVIOUS_SYSTEM_PROMPTS.contains(&trimmed) {
        *prompt = DEFAULT_SYSTEM_PROMPT.to_string();
    }
}

impl AppSettings {
    /// `%APPDATA%\vorbesc\settings.toml` on Windows.
    pub fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("vorbesc")
            .join("settings.toml")
    }

    /// Loads the saved settings, falling back to defaults when the file is
    /// missing or unreadable.
    pub fn load() -> Self {
        let path = Self::path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut settings: Self = toml::from_str(&text).unwrap_or_default();
        migrate_system_prompt(&mut settings.ai_system_prompt);
        settings
    }

    /// Writes the settings file, creating its directory if needed.
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                i18n::format(
                    self.language,
                    "Ayarlar klasörü oluşturulamadı: {error}",
                    &[("error", &error.to_string())],
                )
            })?;
        }
        let text = toml::to_string_pretty(self).map_err(|error| {
            i18n::format(
                self.language,
                "Ayarlar serileştirilemedi: {error}",
                &[("error", &error.to_string())],
            )
        })?;
        fs::write(&path, text).map_err(|error| {
            i18n::format(
                self.language,
                "Ayarlar yazılamadı: {error}",
                &[("error", &error.to_string())],
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::AppSettings;
    use crate::i18n::Language;

    #[test]
    fn older_settings_without_language_default_to_turkish() {
        let settings: AppSettings = toml::from_str("").unwrap();
        assert_eq!(settings.language, Language::Turkish);
    }

    #[test]
    fn selected_language_round_trips_through_settings() {
        let settings: AppSettings = toml::from_str("language = \"romanian\"").unwrap();
        assert_eq!(settings.language, Language::Romanian);
        assert_eq!(
            toml::to_string(&settings)
                .unwrap()
                .lines()
                .find(|line| line.starts_with("language = ")),
            Some("language = \"romanian\"")
        );
    }
}
