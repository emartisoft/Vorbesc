// Vorbesc — Piper TTS ile metinden sese.
//
// Metni yapıştırın, `voices` klasöründen bir .onnx modeli seçin ve Konuş'a
// basın. Aynı metin WAV olarak da dışa aktarılabilir.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod chat_history;
mod html;
mod i18n;
mod icon_art;
mod icons;
mod notes;
mod ollama;
mod settings;
mod theme;
mod tts;
mod voices;

use app::VorbescApp;
use settings::AppSettings;

fn main() -> eframe::Result<()> {
    let icon = eframe::egui::IconData {
        rgba: icon_art::rgba(256),
        width: 256,
        height: 256,
    };
    let settings = AppSettings::load();
    let width = if settings.window_width.is_finite() {
        settings.window_width.clamp(860.0, 8000.0)
    } else {
        1180.0
    };
    let height = if settings.window_height.is_finite() {
        settings.window_height.clamp(560.0, 8000.0)
    } else {
        780.0
    };
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Vorbesc")
        .with_app_id("vorbesc")
        .with_icon(icon)
        .with_inner_size([width, height])
        .with_min_inner_size([860.0, 560.0]);
    if let (Some(x), Some(y)) = (settings.window_x, settings.window_y)
        && x.is_finite()
        && y.is_finite()
    {
        viewport = viewport.with_position([x, y]);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Vorbesc",
        native_options,
        Box::new(move |cc| Ok(Box::new(VorbescApp::new(cc, settings)))),
    )
}
