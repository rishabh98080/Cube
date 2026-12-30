use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

/// Runs a lightweight native OS WebView window powered by `wry`
/// (WebKitGTK on Linux, WebView2 on Windows, WKWebView on macOS).
///
/// Invoked lazily via `cube --browser <url>` so it consumes zero RAM
/// until opened and runs on its own GTK/native event loop without conflicting
/// with `eframe`/`winit`.
pub fn run_wry_browser(initial_url: &str) -> Result<(), String> {
    let url = crate::browser::normalize_url(initial_url);
    let target = if url.is_empty() || url == "about:home" {
        "https://example.com".to_string()
    } else {
        url
    };

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title(format!("Cube Browser — {target}"))
        .with_inner_size(tao::dpi::LogicalSize::new(1120.0, 720.0))
        .build(&event_loop)
        .map_err(|e| format!("Failed to create browser window: {e}"))?;

    #[cfg(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    ))]
    let builder = WebViewBuilder::new();

    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    )))]
    let builder = WebViewBuilder::new();

    #[cfg(target_os = "linux")]
    let _webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window
            .default_vbox()
            .ok_or_else(|| "GTK window missing default vbox".to_string())?;
        builder
            .with_url(&target)
            .with_devtools(true)
            .build_gtk(vbox)
            .map_err(|e| format!("Failed to initialize WebKitGTK view: {e}"))?
    };

    #[cfg(not(target_os = "linux"))]
    let _webview = builder
        .with_url(&target)
        .with_devtools(true)
        .build(&window)
        .map_err(|e| format!("Failed to initialize WebView: {e}"))?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
