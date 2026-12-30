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
mod viewer;
mod wry_window;

use app::CubeApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    // Lazy OS WebView subprocess: `cube --browser <url>`
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--browser") {
        let url = args
            .get(pos + 1)
            .map(String::as_str)
            .unwrap_or("https://example.com");
        if let Err(e) = wry_window::run_wry_browser(url) {
            eprintln!("Cube Browser error: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Cube")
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
        "Cube",
        options,
        Box::new(|cc| Ok(Box::new(CubeApp::new(cc)))),
    )
}
