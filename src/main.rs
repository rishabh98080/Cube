mod app;
mod browser;
mod debugger;
mod editor;
mod explorer;
mod extensions;
mod highlighter;
mod icons;
mod llm;
mod runner;
mod settings;
mod terminal;
mod theme;

use app::RustCodeApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RustCode")
        .with_decorations(false)
        .with_inner_size([1440.0, 860.0])
        .with_min_inner_size([860.0, 520.0]);

    if let Some(icon) = icons::load_embedded_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "RustCode",
        options,
        Box::new(|cc| Ok(Box::new(RustCodeApp::new(cc)))),
    )
}
