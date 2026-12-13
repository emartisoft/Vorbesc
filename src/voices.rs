// Voice discovery.
//
// Every Piper voice is a pair of files:
//   voices/<name>.onnx       — the ONNX model
//   voices/<name>.onnx.json  — the matching model config
//
// The list is built from the configured voice directory (see
// `AppSettings::voices_dir`), which defaults to the `voices` folder in the
// application's working directory. Dropping new voices there and pressing
// "Yenile" is enough.

use std::fs;
use std::path::{Path, PathBuf};

use crate::i18n::{self, Language};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    /// Display name (the `.onnx` file stem).
    pub name: String,
    pub onnx: PathBuf,
    pub config: PathBuf,
}

impl Voice {
    /// True when the companion `.onnx.json` exists next to the model.
    pub fn has_config(&self) -> bool {
        self.config.is_file()
    }
}

/// `<working directory>/voices`.
pub fn default_dir() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("voices")
}

/// Resolves the folder entered in Settings. An empty value means the default
/// `<cwd>/voices`; a relative value is resolved against the working directory.
pub fn resolve(configured: &str) -> PathBuf {
    let configured = configured.trim();
    if configured.is_empty() {
        return default_dir();
    }
    let path = PathBuf::from(configured);
    if path.is_absolute() {
        path
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    }
}

/// Lists every `.onnx` file in `dir`, sorted by name. A missing directory is an
/// empty list rather than an error, so the UI can still explain what to do.
pub fn scan(dir: &Path, language: Language) -> Result<Vec<Voice>, String> {
    let mut voices = Vec::new();
    if !dir.is_dir() {
        return Ok(voices);
    }
    let entries = fs::read_dir(dir).map_err(|error| {
        i18n::format(
            language,
            "Ses klasörü okunamadı: {error}",
            &[("error", &error.to_string())],
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            i18n::format(
                language,
                "Ses klasörü okunamadı: {error}",
                &[("error", &error.to_string())],
            )
        })?;
        let path = entry.path();
        let is_onnx = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("onnx"));
        if !is_onnx || !path.is_file() {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("voice")
            .to_string();
        // `foo.onnx` -> `foo.onnx.json`.
        let config = path.with_extension("onnx.json");
        voices.push(Voice {
            name,
            onnx: path,
            config,
        });
    }
    voices.sort_by_key(|a| a.name.to_lowercase());
    Ok(voices)
}
