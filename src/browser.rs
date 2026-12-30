use crate::icons::{apply_menu_popup_visuals, icon_btn, icon_menu_item, CustomIconPack, UiIcon};
use crate::theme::ThemePalette;
use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Stroke};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

const HOME_URL: &str = "about:home";

#[derive(Debug, Clone)]
pub struct ParsedPage {
    pub url: String,
    pub title: String,
    pub status_code: Option<u16>,
    pub load_ms: u128,
    pub blocks: Vec<PageBlock>,
}

#[derive(Debug, Clone)]
pub enum PageBlock {
    Heading { level: u8, text: String },
    Text(String),
    ListItem(String),
    CodeBlock(String),
    Quote(String),
    Link { label: String, url: String },
    ImageAlt(String),
    Divider,
}

pub struct WebPreviewPanel {
    pub url_input: String,
    pub history: Vec<String>,
    pub history_idx: usize,
    pub is_loading: bool,
    pub error: Option<String>,
    pub page: Option<ParsedPage>,
    pub is_open_tab: bool,
    focus_address_bar: bool,
    pending: Arc<Mutex<Option<Result<ParsedPage, String>>>>,
    request_id: Arc<Mutex<u64>>,
    active_req_id: u64,
    wry_child: Option<std::process::Child>,
}

impl Default for WebPreviewPanel {
    fn default() -> Self {
        Self {
            url_input: HOME_URL.to_string(),
            history: vec![HOME_URL.to_string()],
            history_idx: 0,
            is_loading: false,
            error: None,
            page: Some(home_page()),
            is_open_tab: false,
            focus_address_bar: false,
            pending: Arc::new(Mutex::new(None)),
            request_id: Arc::new(Mutex::new(0)),
            active_req_id: 0,
            wry_child: None,
        }
    }
}

impl Drop for WebPreviewPanel {
    fn drop(&mut self) {
        if let Some(mut child) = self.wry_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl WebPreviewPanel {
    pub fn tab_title(&self) -> String {
        if self.is_loading {
            return "Loading...".to_string();
        }
        if let Some(p) = &self.page {
            if !p.title.trim().is_empty() {
                let t = p.title.trim();
                if t.chars().count() > 24 {
                    let short: String = t.chars().take(23).collect();
                    return format!("{short}…");
                }
                return t.to_string();
            }
        }
        "Browser".to_string()
    }

    pub fn poll(&mut self) {
        if let Some(child) = self.wry_child.as_mut() {
            if let Ok(Some(_)) = child.try_wait() {
                self.wry_child = None;
            }
        }
        let res = self.pending.lock().ok().and_then(|mut s| s.take());
        if let Some(r) = res {
            self.is_loading = false;
            match r {
                Ok(p) => {
                    self.url_input = p.url.clone();
                    self.error = None;
                    self.page = Some(p);
                }
                Err(e) => {
                    self.error = Some(e);
                }
            }
        }
    }

    /// Launches a full native OS WebView (`wry`) window lazily for complete HTML5/CSS/JS rendering.
    pub fn open_in_wry(&mut self, raw_url: &str) {
        let url = normalize_url(raw_url);
        let target = if url.is_empty() || url == HOME_URL {
            "https://example.com".to_string()
        } else {
            url
        };
        if let Ok(exe) = std::env::current_exe() {
            if let Some(mut old) = self.wry_child.take() {
                let _ = old.kill();
                let _ = old.wait();
            }
            if let Ok(child) = std::process::Command::new(exe)
                .args(["--browser", &target])
                .spawn()
            {
                self.wry_child = Some(child);
                self.error = None;
            } else {
                self.error = Some("Failed to spawn wry WebView process.".to_string());
            }
        }
    }

    pub fn stop(&mut self) {
        self.is_loading = false;
        if let Ok(mut id) = self.request_id.lock() {
            *id = id.wrapping_add(1);
        }
    }

    pub fn navigate(&mut self, raw_url: &str, record_history: bool, ctx: egui::Context) {
        let url = normalize_url(raw_url);
        if url.is_empty() {
            return;
        }
        self.is_open_tab = true;
        self.url_input = url.clone();
        self.error = None;

        if record_history {
            if self.history_idx + 1 < self.history.len() {
                self.history.truncate(self.history_idx + 1);
            }
            if self.history.last().map(String::as_str) != Some(url.as_str()) {
                self.history.push(url.clone());
                if self.history.len() > 30 {
                    self.history.remove(0);
                }
            }
            self.history_idx = self.history.len().saturating_sub(1);
        }

        if url == HOME_URL {
            self.stop();
            self.page = Some(home_page());
            return;
        }

        self.is_loading = true;
        let my_id = {
            if let Ok(mut g) = self.request_id.lock() {
                *g = g.wrapping_add(1);
                *g
            } else {
                self.active_req_id.wrapping_add(1)
            }
        };
        self.active_req_id = my_id;

        let pending = Arc::clone(&self.pending);
        let req_guard = Arc::clone(&self.request_id);
        thread::spawn(move || {
            let result = fetch_and_parse(&url);
            let still_latest = req_guard.lock().map(|g| *g == my_id).unwrap_or(true);
            if still_latest {
                if let Ok(mut slot) = pending.lock() {
                    *slot = Some(result);
                }
                ctx.request_repaint();
            }
        });
    }

    pub fn go_back(&mut self, ctx: &egui::Context) {
        if self.history_idx > 0 && !self.history.is_empty() {
            self.history_idx -= 1;
            if let Some(u) = self.history.get(self.history_idx).cloned() {
                self.navigate(&u, false, ctx.clone());
            }
        }
    }

    pub fn go_forward(&mut self, ctx: &egui::Context) {
        if self.history_idx + 1 < self.history.len() {
            self.history_idx += 1;
            if let Some(u) = self.history.get(self.history_idx).cloned() {
                self.navigate(&u, false, ctx.clone());
            }
        }
    }

    /// Renders a full VS Code Simple Browser-style page inside the central editor area.
    /// Returns `true` if the user clicked Close.
    pub fn render_page(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        icon_pack: &CustomIconPack,
        ctx: &egui::Context,
    ) -> bool {
        let mut close_requested = false;

        // Browser keyboard shortcuts while page is active
        let (sc_reload, sc_back, sc_fwd, sc_addr) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let alt = i.modifiers.alt;
            (
                (ctrl && i.key_pressed(egui::Key::R)) || i.key_pressed(egui::Key::F5),
                alt && i.key_pressed(egui::Key::ArrowLeft),
                alt && i.key_pressed(egui::Key::ArrowRight),
                ctrl && i.key_pressed(egui::Key::L),
            )
        });
        if sc_reload {
            let u = self.url_input.clone();
            self.navigate(&u, false, ctx.clone());
        }
        if sc_back {
            self.go_back(ctx);
        }
        if sc_fwd {
            self.go_forward(ctx);
        }
        if sc_addr {
            self.focus_address_bar = true;
        }

        // Top Browser Toolbar (Back, Forward, Reload/Stop, Home, Address Bar, Go, Open External, Close)
        egui::Frame::new()
            .fill(palette.sidebar_bg)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .stroke(Stroke::new(1.0, palette.border))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let can_back = self.history_idx > 0 && !self.history.is_empty();
                    let can_fwd = self.history_idx + 1 < self.history.len();

                    let back_btn = egui::Button::new(
                        RichText::new("←")
                            .size(14.0)
                            .color(if can_back { palette.text_bright } else { palette.text_muted.linear_multiply(0.4) }),
                    )
                    .frame(false);
                    if ui.add_enabled(can_back, back_btn).on_hover_text("Back (Alt+Left)").clicked() {
                        self.go_back(ctx);
                    }

                    let fwd_btn = egui::Button::new(
                        RichText::new("→")
                            .size(14.0)
                            .color(if can_fwd { palette.text_bright } else { palette.text_muted.linear_multiply(0.4) }),
                    )
                    .frame(false);
                    if ui.add_enabled(can_fwd, fwd_btn).on_hover_text("Forward (Alt+Right)").clicked() {
                        self.go_forward(ctx);
                    }

                    if self.is_loading {
                        if icon_btn(ui, icon_pack, UiIcon::Close, "Stop Loading", palette.error, 12.5) {
                            self.stop();
                        }
                    } else if icon_btn(ui, icon_pack, UiIcon::Refresh, "Reload (Ctrl+R)", palette.text_bright, 13.0) {
                        let u = self.url_input.clone();
                        self.navigate(&u, false, ctx.clone());
                    }

                    if ui
                        .add(egui::Button::new(RichText::new("⌂").size(14.0).color(palette.text_muted)).frame(false))
                        .on_hover_text("Home")
                        .clicked()
                    {
                        self.navigate(HOME_URL, true, ctx.clone());
                    }

                    // Address bar
                    let addr_w = (ui.available_width() - 184.0).max(120.0);
                    egui::Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.border))
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .corner_radius(CornerRadius::same(14))
                        .show(ui, |ui| {
                            ui.set_width(addr_w);
                            ui.horizontal(|ui| {
                                let badge = if self.url_input.starts_with("https://") {
                                    ("🔒", palette.success)
                                } else if self.url_input.starts_with("file://") || self.url_input == HOME_URL {
                                    ("•", palette.accent)
                                } else {
                                    ("○", palette.text_muted)
                                };
                                ui.label(RichText::new(badge.0).small().color(badge.1));
                                let edit_w = (addr_w - 28.0).max(60.0);
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.url_input)
                                        .frame(false)
                                        .clip_text(true)
                                        .hint_text("Enter URL (http://localhost:8000) or search...")
                                        .desired_width(edit_w),
                                );
                                if self.focus_address_bar {
                                    resp.request_focus();
                                    self.focus_address_bar = false;
                                }
                                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    let u = self.url_input.clone();
                                    self.navigate(&u, true, ctx.clone());
                                }
                            });
                        });

                    if icon_btn(ui, icon_pack, UiIcon::Send, "Navigate", palette.accent, 13.0) {
                        let u = self.url_input.clone();
                        self.navigate(&u, true, ctx.clone());
                    }
                    let wry_label = if self.wry_child.is_some() { "WebView ●" } else { "WebView" };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(wry_label).small().color(palette.text_bright))
                                .fill(palette.accent.linear_multiply(0.28))
                                .stroke(Stroke::new(1.0, palette.accent))
                                .corner_radius(CornerRadius::same(4)),
                        )
                        .on_hover_text("Open full HTML5/CSS/JS page in lightweight native wry WebView")
                        .clicked()
                    {
                        let u = self.url_input.clone();
                        self.open_in_wry(&u);
                    }
                    if icon_btn(ui, icon_pack, UiIcon::OpenFolder, "Open in System Browser", palette.text_muted, 13.0) {
                        let target = self.url_input.trim();
                        if !target.is_empty() && target != HOME_URL {
                            let _ = std::process::Command::new("xdg-open").arg(target).spawn();
                        }
                    }
                    if icon_btn(ui, icon_pack, UiIcon::Close, "Close Browser Tab", palette.text_muted, 12.0) {
                        close_requested = true;
                    }
                });
            });

        // Subtle loading bar
        if self.is_loading {
            let (bar, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.5), egui::Sense::hover());
            let t = (ctx.input(|i| i.time) as f32 * 0.9) % 1.0;
            let seg_w = bar.width() * 0.35;
            let x0 = bar.left() + (bar.width() + seg_w) * t - seg_w;
            ui.painter().rect_filled(bar, 0.0, palette.border);
            let seg = egui::Rect::from_min_max(
                egui::pos2(x0.max(bar.left()), bar.top()),
                egui::pos2((x0 + seg_w).min(bar.right()), bar.bottom()),
            );
            if seg.width() > 0.0 {
                ui.painter().rect_filled(seg, 0.0, palette.accent);
            }
            ctx.request_repaint();
        }

        // Main Page Content Viewport
        let mut next_nav: Option<String> = None;
        let footer_h = 24.0;
        let scroll_h = (ui.available_height() - footer_h).max(60.0);
        egui::ScrollArea::vertical()
            .id_salt("browser_page_scroll")
            .max_height(scroll_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let page_max_w = 880.0_f32.min((ui.available_width() - 48.0).max(260.0));
                let side_pad = ((ui.available_width() - page_max_w) * 0.5).max(20.0);

                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.add_space(side_pad);
                    ui.vertical(|ui| {
                        ui.set_max_width(page_max_w);

                        if let Some(err) = self.error.clone() {
                            egui::Frame::new()
                                .fill(palette.error.linear_multiply(0.10))
                                .stroke(Stroke::new(1.0, palette.error.linear_multiply(0.55)))
                                .inner_margin(egui::Margin::same(16))
                                .corner_radius(CornerRadius::same(8))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Unable to open page")
                                            .size(18.0)
                                            .strong()
                                            .color(palette.error),
                                    );
                                    ui.add_space(4.0);
                                    ui.add(egui::Label::new(RichText::new(&err).color(palette.editor_fg)).wrap());
                                    ui.add_space(10.0);
                                    ui.horizontal(|ui| {
                                        if ui.button("Retry").clicked() {
                                            next_nav = Some(self.url_input.clone());
                                        }
                                        if ui.button("Open Externally").clicked() {
                                            let _ = std::process::Command::new("xdg-open").arg(&self.url_input).spawn();
                                        }
                                        if ui.button("Back to Home").clicked() {
                                            next_nav = Some(HOME_URL.to_string());
                                        }
                                    });
                                });
                            return;
                        }

                        let Some(page) = self.page.clone() else {
                            if self.is_loading {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(RichText::new("Loading page...").color(palette.text_muted));
                                });
                            }
                            return;
                        };

                        if !page.title.is_empty() {
                            ui.label(
                                RichText::new(&page.title)
                                    .size(24.0)
                                    .strong()
                                    .color(palette.text_bright),
                            );
                            if page.url != HOME_URL {
                                ui.label(RichText::new(&page.url).small().color(palette.text_muted));
                            }
                            ui.add_space(6.0);
                            ui.separator();
                            ui.add_space(10.0);
                        }

                        // Quick bookmarks grid on Home page
                        if page.url == HOME_URL {
                            ui.label(RichText::new("Quick Open").strong().color(palette.text_bright));
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                                for (title, url) in [
                                    ("localhost:3000", "http://localhost:3000"),
                                    ("localhost:5173 (Vite)", "http://localhost:5173"),
                                    ("localhost:8000", "http://localhost:8000"),
                                    ("docs.rs", "https://docs.rs"),
                                    ("doc.rust-lang.org", "https://doc.rust-lang.org/book/"),
                                    ("example.com", "https://example.com"),
                                ] {
                                    let card = egui::Button::new(
                                        RichText::new(format!("{title}\n{url}")).small().color(palette.editor_fg),
                                    )
                                    .fill(palette.card_bg)
                                    .stroke(Stroke::new(1.0, palette.border))
                                    .corner_radius(CornerRadius::same(6));
                                    if ui.add_sized([200.0, 48.0], card).clicked() {
                                        next_nav = Some(url.to_string());
                                    }
                                }
                            });
                            ui.add_space(16.0);
                            ui.separator();
                            ui.add_space(10.0);
                        }

                        for block in &page.blocks {
                            match block {
                                PageBlock::Heading { level, text } => {
                                    let sz = match level {
                                        1 => 22.0,
                                        2 => 18.0,
                                        _ => 15.0,
                                    };
                                    ui.add_space(8.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(text).size(sz).strong().color(palette.text_bright),
                                        )
                                        .wrap(),
                                    );
                                    ui.add_space(2.0);
                                }
                                PageBlock::Text(t) => {
                                    ui.add(
                                        egui::Label::new(RichText::new(t).size(14.5).color(palette.editor_fg)).wrap(),
                                    );
                                    ui.add_space(4.0);
                                }
                                PageBlock::ListItem(t) => {
                                    ui.horizontal_top(|ui| {
                                        ui.add_space(10.0);
                                        ui.label(RichText::new("•").color(palette.accent));
                                        ui.add(
                                            egui::Label::new(RichText::new(t).size(14.0).color(palette.editor_fg))
                                                .wrap(),
                                        );
                                    });
                                    ui.add_space(2.0);
                                }
                                PageBlock::CodeBlock(code) => {
                                    egui::Frame::new()
                                        .fill(palette.card_bg)
                                        .stroke(Stroke::new(1.0, palette.border))
                                        .inner_margin(egui::Margin::symmetric(12, 8))
                                        .corner_radius(CornerRadius::same(6))
                                        .show(ui, |ui| {
                                            ui.set_width((page_max_w - 28.0).max(120.0));
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(code)
                                                        .font(FontId::monospace(13.0))
                                                        .color(palette.editor_fg),
                                                )
                                                .selectable(true)
                                                .wrap(),
                                            );
                                        });
                                    ui.add_space(6.0);
                                }
                                PageBlock::Quote(q) => {
                                    let resp = egui::Frame::new()
                                        .fill(Color32::from_rgba_unmultiplied(128, 128, 128, 18))
                                        .inner_margin(egui::Margin::symmetric(12, 6))
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(q).italics().color(palette.text_muted),
                                                )
                                                .wrap(),
                                            );
                                        });
                                    ui.painter().vline(
                                        resp.response.rect.left() + 1.0,
                                        resp.response.rect.y_range(),
                                        Stroke::new(3.0, palette.accent),
                                    );
                                    ui.add_space(4.0);
                                }
                                PageBlock::Link { label, url } => {
                                    let resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(label).size(14.0).underline().color(palette.accent),
                                        )
                                        .sense(egui::Sense::click())
                                        .wrap(),
                                    );
                                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(url);
                                    if resp.clicked() {
                                        next_nav = Some(url.clone());
                                    }
                                    resp.context_menu(|ui| {
                                        apply_menu_popup_visuals(ui, palette);
                                        if icon_menu_item(ui, icon_pack, UiIcon::OpenFolder, "Follow Link", palette.editor_fg, palette.accent, palette) {
                                            next_nav = Some(url.clone());
                                            ui.close_menu();
                                        }
                                        if icon_menu_item(ui, icon_pack, UiIcon::Copy, "Copy Link Address", palette.editor_fg, palette.text_muted, palette) {
                                            ctx.copy_text(url.clone());
                                            ui.close_menu();
                                        }
                                        if icon_menu_item(ui, icon_pack, UiIcon::Send, "Open in System Browser", palette.editor_fg, palette.text_muted, palette) {
                                            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
                                            ui.close_menu();
                                        }
                                    });
                                    ui.add_space(2.0);
                                }
                                PageBlock::ImageAlt(alt) => {
                                    egui::Frame::new()
                                        .fill(palette.card_bg)
                                        .stroke(Stroke::new(1.0, palette.border))
                                        .inner_margin(egui::Margin::symmetric(8, 4))
                                        .corner_radius(CornerRadius::same(4))
                                        .show(ui, |ui| {
                                            ui.label(RichText::new(format!("[image: {alt}]")).small().color(palette.text_muted));
                                        });
                                    ui.add_space(4.0);
                                }
                                PageBlock::Divider => {
                                    ui.add_space(4.0);
                                    ui.separator();
                                    ui.add_space(4.0);
                                }
                            }
                        }
                        ui.add_space(24.0);
                    });
                });
            });

        // Page status footer
        egui::Frame::new()
            .fill(palette.sidebar_bg)
            .inner_margin(egui::Margin::symmetric(12, 3))
            .stroke(Stroke::new(1.0, palette.border.linear_multiply(0.6)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(p) = &self.page {
                        let status = p
                            .status_code
                            .map(|c| format!("HTTP {c}"))
                            .unwrap_or_else(|| if p.url == HOME_URL { "Local".to_string() } else { "File".to_string() });
                        ui.label(
                            RichText::new(format!("{status}  •  {} ms  •  {} blocks", p.load_ms, p.blocks.len()))
                                .small()
                                .color(palette.text_muted),
                        );
                    } else {
                        ui.label(RichText::new("Ready").small().color(palette.text_muted));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("Pure-Rust Reader (Ctrl+L address • Ctrl+R reload • Alt+←/→ history)")
                                .small()
                                .color(palette.text_muted),
                        );
                    });
                });
            });

        if let Some(u) = next_nav {
            self.navigate(&u, true, ctx.clone());
        }
        close_requested
    }
}

fn home_page() -> ParsedPage {
    ParsedPage {
        url: HOME_URL.to_string(),
        title: "Cube Browser".to_string(),
        status_code: None,
        load_ms: 0,
        blocks: vec![
            PageBlock::Text(
                "Lightweight built-in web page viewer (zero Chromium overhead). Supports local dev servers (localhost), HTTP/HTTPS documentation pages, and local file:// HTML files.".to_string(),
            ),
            PageBlock::Text(
                "Ctrl+Click or right-click → Follow Link on any URL in the integrated terminal to open it right here.".to_string(),
            ),
        ],
    }
}

pub fn normalize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed == HOME_URL
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("file://")
    {
        return trimmed.to_string();
    }
    if trimmed.starts_with("localhost")
        || trimmed.starts_with("127.0.0.1")
        || (!trimmed.contains(' ') && trimmed.contains('.'))
    {
        let scheme = if trimmed.starts_with("localhost") || trimmed.starts_with("127.0.0.1") {
            "http"
        } else {
            "https"
        };
        return format!("{scheme}://{trimmed}");
    }
    let q = trimmed.replace(' ', "+");
    format!("https://duckduckgo.com/html/?q={q}")
}

fn fetch_and_parse(url: &str) -> Result<ParsedPage, String> {
    let t0 = Instant::now();
    let (status_code, body) = if let Some(path) = url.strip_prefix("file://") {
        let content = std::fs::read_to_string(path).map_err(|e| format!("Failed to read {path}: {e}"))?;
        (None, content)
    } else {
        let resp = ureq::get(url)
            .set("User-Agent", "Cube/0.1 (Lightweight Reader)")
            .timeout(std::time::Duration::from_secs(10))
            .call()
            .map_err(|e| format!("Request failed: {e}"))?;
        let code = resp.status();
        let raw = resp.into_string().map_err(|e| format!("Read error: {e}"))?;
        // Cap HTML size to keep RAM footprint small
        (Some(code), raw.chars().take(180_000).collect())
    };
    let mut page = parse_html_summary(url, &body);
    page.status_code = status_code;
    page.load_ms = t0.elapsed().as_millis();
    Ok(page)
}

pub fn parse_html_summary(base_url: &str, html: &str) -> ParsedPage {
    let title = extract_tag_text(html, "title").unwrap_or_default();
    let mut blocks = Vec::new();
    let mut text_buf = String::new();
    let bytes = html.as_bytes();
    let mut i = 0usize;
    let mut in_skip_tag = false;
    let mut heading_level: u8 = 0;
    let mut in_list_item = false;
    let mut in_pre = false;
    let mut in_quote = false;
    let mut active_href: Option<String> = None;

    while i < bytes.len() && blocks.len() < 240 {
        if bytes[i] == b'<' {
            let raw_text = if in_pre {
                decode_entities(&text_buf)
            } else {
                decode_entities(text_buf.trim())
            };
            text_buf.clear();
            if !raw_text.trim().is_empty() && !in_skip_tag {
                if let Some(href) = active_href.take() {
                    let resolved = resolve_link(base_url, &href);
                    blocks.push(PageBlock::Link {
                        label: raw_text,
                        url: resolved,
                    });
                } else if in_pre {
                    blocks.push(PageBlock::CodeBlock(raw_text));
                } else if heading_level > 0 {
                    blocks.push(PageBlock::Heading {
                        level: heading_level,
                        text: raw_text,
                    });
                } else if in_list_item {
                    blocks.push(PageBlock::ListItem(raw_text));
                } else if in_quote {
                    blocks.push(PageBlock::Quote(raw_text));
                } else {
                    blocks.push(PageBlock::Text(raw_text));
                }
            }
            if let Some(end_rel) = html[i..].find('>') {
                let tag_raw = &html[i + 1..i + end_rel];
                let tag_l = tag_raw.trim().to_ascii_lowercase();
                let name = tag_l.split_whitespace().next().unwrap_or("");
                match name {
                    "script" | "style" | "svg" | "noscript" => in_skip_tag = true,
                    "/script" | "/style" | "/svg" | "/noscript" => in_skip_tag = false,
                    "h1" => heading_level = 1,
                    "h2" => heading_level = 2,
                    "h3" | "h4" => heading_level = 3,
                    "/h1" | "/h2" | "/h3" | "/h4" => heading_level = 0,
                    "li" => in_list_item = true,
                    "/li" => in_list_item = false,
                    "pre" => in_pre = true,
                    "/pre" => in_pre = false,
                    "blockquote" => in_quote = true,
                    "/blockquote" => in_quote = false,
                    "hr" => {
                        if !in_skip_tag {
                            blocks.push(PageBlock::Divider);
                        }
                    }
                    "img" => {
                        if !in_skip_tag {
                            if let Some(alt) = extract_attr(tag_raw, "alt") {
                                if !alt.trim().is_empty() {
                                    blocks.push(PageBlock::ImageAlt(decode_entities(alt.trim())));
                                }
                            }
                        }
                    }
                    "a" => active_href = extract_attr(tag_raw, "href"),
                    "/a" => active_href = None,
                    _ => {}
                }
                i += end_rel + 1;
                continue;
            } else {
                break;
            }
        }
        let ch = html[i..].chars().next().unwrap_or(' ');
        if !in_skip_tag {
            if in_pre {
                text_buf.push(ch);
            } else if ch.is_whitespace() {
                if !text_buf.ends_with(' ') && !text_buf.is_empty() {
                    text_buf.push(' ');
                }
            } else {
                text_buf.push(ch);
            }
        }
        i += ch.len_utf8();
    }

    let tail = decode_entities(text_buf.trim());
    if !tail.is_empty() && !in_skip_tag {
        blocks.push(PageBlock::Text(tail));
    }

    ParsedPage {
        url: base_url.to_string(),
        title,
        status_code: None,
        load_ms: 0,
        blocks,
    }
}

fn extract_tag_text(html: &str, tag: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let s = lower.find(&open)?;
    let after_open = html[s..].find('>')? + s + 1;
    let e = lower[after_open..].find(&close)? + after_open;
    let inner = decode_entities(html[after_open..e].trim());
    (!inner.is_empty()).then_some(inner)
}

fn extract_attr(tag_raw: &str, attr: &str) -> Option<String> {
    let lower = tag_raw.to_ascii_lowercase();
    let needle = format!("{attr}=");
    let pos = lower.find(&needle)?;
    let after = tag_raw[pos + needle.len()..].trim_start();
    if let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') {
        let rest = &after[1..];
        let end = rest.find(q)?;
        Some(rest[..end].to_string())
    } else {
        let end = after.find(char::is_whitespace).unwrap_or(after.len());
        Some(after[..end].to_string())
    }
}

fn resolve_link(base: &str, href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") || href.starts_with("file://") {
        return href.to_string();
    }
    if href.starts_with("//") {
        return format!("https:{href}");
    }
    if href.starts_with('/') {
        if let Some(scheme_end) = base.find("://") {
            let rest = &base[scheme_end + 3..];
            let host_end = rest.find('/').unwrap_or(rest.len());
            return format!("{}{}", &base[..scheme_end + 3 + host_end], href);
        }
    }
    href.to_string()
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_html_title_headings_and_links() {
        let html = "<html><head><title>Hello Rust</title><style>body{}</style></head><body><h1>Welcome</h1><ul><li>Item 1</li></ul><pre>fn main() {}</pre><p>Read <a href=\"/docs\">Docs</a></p></body></html>";
        let page = parse_html_summary("http://localhost:8080/index.html", html);
        assert_eq!(page.title, "Hello Rust");
        assert!(page.blocks.iter().any(|b| matches!(b, PageBlock::Heading { level: 1, text } if text == "Welcome")));
        assert!(page.blocks.iter().any(|b| matches!(b, PageBlock::ListItem(t) if t == "Item 1")));
        assert!(page.blocks.iter().any(|b| matches!(b, PageBlock::CodeBlock(c) if c.contains("fn main()"))));
        assert!(page.blocks.iter().any(|b| matches!(b, PageBlock::Link { url, .. } if url == "http://localhost:8080/docs")));
    }

    #[test]
    fn normalizes_urls_and_queries() {
        assert_eq!(normalize_url("localhost:5173"), "http://localhost:5173");
        assert_eq!(normalize_url("docs.rs"), "https://docs.rs");
        assert_eq!(normalize_url("rust egui"), "https://duckduckgo.com/html/?q=rust+egui");
        assert_eq!(normalize_url("about:home"), "about:home");
    }
}
