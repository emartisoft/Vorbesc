use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::i18n::{self, Language};
use crate::ollama::ChatMessage;

pub fn path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("vorbesc")
        .join("chat-history.json")
}

pub fn load(language: Language) -> Result<Vec<ChatMessage>, String> {
    load_from(&path(), language)
}

fn load_from(path: &Path, language: Language) -> Result<Vec<ChatMessage>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(i18n::format(
                language,
                "Sohbet geçmişi okunamadı ({path}): {error}",
                &[
                    ("path", &path.display().to_string()),
                    ("error", &error.to_string()),
                ],
            ));
        }
    };

    let mut messages: Vec<ChatMessage> = serde_json::from_str(&text).map_err(|error| {
        i18n::format(
            language,
            "Sohbet geçmişi çözümlenemedi: {error}",
            &[("error", &error.to_string())],
        )
    })?;
    if messages
        .last()
        .is_some_and(|message| message.role == "assistant" && message.content.is_empty())
    {
        messages.pop();
    }
    Ok(messages)
}

pub fn save(messages: &[ChatMessage], language: Language) -> Result<(), String> {
    save_to(&path(), messages, language)
}

fn save_to(path: &Path, messages: &[ChatMessage], language: Language) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            i18n::format(
                language,
                "Sohbet geçmişi klasörü oluşturulamadı: {error}",
                &[("error", &error.to_string())],
            )
        })?;
    }

    let text = serde_json::to_string_pretty(messages).map_err(|error| {
        i18n::format(
            language,
            "Sohbet geçmişi serileştirilemedi: {error}",
            &[("error", &error.to_string())],
        )
    })?;
    let temporary_path = path.with_extension("json.tmp");
    fs::write(&temporary_path, text).map_err(|error| {
        i18n::format(
            language,
            "Sohbet geçmişi yazılamadı: {error}",
            &[("error", &error.to_string())],
        )
    })?;
    if let Err(error) = fs::rename(&temporary_path, path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(i18n::format(
            language,
            "Sohbet geçmişi kaydedilemedi: {error}",
            &[("error", &error.to_string())],
        ));
    }
    Ok(())
}
