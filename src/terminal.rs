//! VS Code "Dark Modern" style integrated terminal. Requires vt100 = "0.16".
use crate::icons::{apply_menu_popup_visuals, icon_btn, icon_menu_item, paint_ui_icon, CustomIconPack, UiIcon};
use crate::theme::ThemePalette;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Rect, Sense, Stroke};
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

const BG: Color32 = Color32::from_rgb(24, 24, 24);
const FG: Color32 = Color32::from_rgb(204, 204, 204);
const MUTED: Color32 = Color32::from_rgb(157, 157, 157);
const BORDER: Color32 = Color32::from_rgb(43, 43, 43);
const ACCENT: Color32 = Color32::from_rgb(0, 120, 212);
const HOVER: Color32 = Color32::from_rgb(49, 50, 51);
const SELECT: Color32 = Color32::from_rgb(38, 79, 120);
const ANSI: [u32; 16] = [
    0x000000, 0xcd3131, 0x0dbc79, 0xe5e510, 0x2472c8, 0xbc3fbc, 0x11a8cd, 0xe5e5e5,
    0x666666, 0xf14c4c, 0x23d18b, 0xf5f543, 0x3b8eea, 0xd670d6, 0x29b8db, 0xe5e5e5,
];

struct Session {
    parser: Arc<Mutex<vt100::Parser>>,
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    exited: Arc<AtomicBool>,
    name: String,
    size: (u16, u16),
    selection: Option<((u16, u16), (u16, u16))>,
    wheel: f32,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.killer.kill();
    }
}

impl Session {
    fn spawn(shell: &str, cwd: Option<&Path>, ctx: egui::Context) -> Result<Self, String> {
        let size = (24, 80);
        let pair = native_pty_system()
            .openpty(PtySize { rows: size.0, cols: size.1, pixel_width: 0, pixel_height: 0 })
            .map_err(|e| format!("Failed to open PTY: {e}"))?;
        let mut cmd = CommandBuilder::new(shell);
        if let Some(dir) = cwd.map(Path::to_path_buf).or_else(|| std::env::current_dir().ok()) {
            cmd.cwd(dir);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Failed to spawn shell '{shell}': {e}"))?;
        drop(pair.slave);
        let killer = child.clone_killer();
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
        let parser = Arc::new(Mutex::new(vt100::Parser::new(size.0, size.1, 5000)));
        let exited = Arc::new(AtomicBool::new(false));
        let (p, done) = (parser.clone(), exited.clone());
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n @ 1..) = reader.read(&mut buf) {
                if let Ok(mut parser) = p.lock() {
                    parser.process(&buf[..n]);
                }
                ctx.request_repaint();
            }
            let _ = child.wait();
            done.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        });
        let name = Path::new(shell)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "shell".into());
        Ok(Self { parser, writer, master: pair.master, killer, exited, name, size, selection: None, wheel: 0.0 })
    }

    fn write(&mut self, bytes: &[u8]) {
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
    }

    /// Keyboard or paste input: jumps to the bottom and drops the selection.
    fn input(&mut self, bytes: &[u8]) {
        if let Ok(mut p) = self.parser.lock() {
            p.screen_mut().set_scrollback(0);
        }
        self.selection = None;
        self.write(bytes);
    }

    fn scroll(&mut self, lines: i32) {
        if let Ok(mut p) = self.parser.lock() {
            let now = p.screen().scrollback() as i32;
            p.screen_mut().set_scrollback((now + lines).max(0) as usize);
        }
        self.selection = None;
    }

    fn selected_text(&self) -> Option<String> {
        let (a, b) = self.selection?;
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        let p = self.parser.lock().ok()?;
        Some(p.screen().contents_between(start.0, start.1, end.0, end.1 + 1))
    }

    fn clear(&mut self) {
        if let Ok(mut p) = self.parser.lock() {
            *p = vt100::Parser::new(self.size.0, self.size.1, 5000);
        }
        self.selection = None;
        self.write(&[0x0c]); // Ctrl+L: the shell redraws its prompt
    }

    fn handle_keys(&mut self, ui: &egui::Ui) {
        let (app_cursor, bracketed) = match self.parser.lock() {
            Ok(p) => (p.screen().application_cursor(), p.screen().bracketed_paste()),
            Err(_) => return,
        };
        for event in ui.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(t) => self.input(t.as_bytes()),
                egui::Event::Paste(t) => {
                    let t = t.replace("\r\n", "\r").replace('\n', "\r");
                    if bracketed {
                        self.input(format!("\x1b[200~{t}\x1b[201~").as_bytes());
                    } else {
                        self.input(t.as_bytes());
                    }
                }
                // egui turns Ctrl+C / Ctrl+X into these events
                egui::Event::Copy => match self.selected_text() {
                    Some(t) => {
                        ui.ctx().copy_text(t);
                        self.selection = None;
                    }
                    None if !ui.input(|i| i.modifiers.shift) => self.input(&[0x03]),
                    None => {}
                },
                egui::Event::Cut => self.input(&[0x18]),
                egui::Event::Key { key, pressed: true, modifiers: m, .. } => {
                    if m.shift && matches!(key, Key::PageUp | Key::PageDown) {
                        let page = self.size.0 as i32 - 1;
                        self.scroll(if key == Key::PageUp { page } else { -page });
                        continue;
                    }
                    let arrow = |c: char| {
                        if m.ctrl {
                            format!("\x1b[1;5{c}")
                        } else if app_cursor {
                            format!("\x1bO{c}")
                        } else {
                            format!("\x1b[{c}")
                        }
                    };
                    let seq: String = match key {
                        Key::Enter => "\r".into(),
                        Key::Backspace => if m.ctrl { "\x17" } else { "\x7f" }.into(),
                        Key::Tab => if m.shift { "\x1b[Z" } else { "\t" }.into(),
                        Key::Escape => "\x1b".into(),
                        Key::ArrowUp => arrow('A'),
                        Key::ArrowDown => arrow('B'),
                        Key::ArrowRight => arrow('C'),
                        Key::ArrowLeft => arrow('D'),
                        Key::Home => arrow('H'),
                        Key::End => arrow('F'),
                        Key::Insert => "\x1b[2~".into(),
                        Key::Delete => "\x1b[3~".into(),
                        Key::PageUp => "\x1b[5~".into(),
                        Key::PageDown => "\x1b[6~".into(),
                        Key::F1 => "\x1bOP".into(),
                        Key::F2 => "\x1bOQ".into(),
                        Key::F3 => "\x1bOR".into(),
                        Key::F4 => "\x1bOS".into(),
                        Key::F5 => "\x1b[15~".into(),
                        Key::F10 => "\x1b[21~".into(),
                        _ if m.ctrl => match key.name().as_bytes() {
                            [c @ b'A'..=b'Z'] => ((c & 0x1f) as char).to_string(),
                            _ => continue,
                        },
                        _ => continue,
                    };
                    self.input(seq.as_bytes());
                }
                _ => {}
            }
        }
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        font: FontId,
        take_focus: bool,
        palette: &ThemePalette,
        icon_pack: &CustomIconPack,
    ) {
        let id = ui.id().with("terminal_grid");
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        if resp.clicked() || resp.drag_started() || take_focus {
            resp.request_focus();
        }
        let (cw, ch) = ui.fonts(|f| (f.glyph_width(&font, 'M'), f.row_height(&font).round()));
        let origin = rect.min + vec2(20.0, 4.0);
        let rows = ((rect.height() - 8.0) / ch).floor().clamp(2.0, 300.0) as u16;
        let cols = ((rect.width() - 34.0) / cw).floor().clamp(10.0, 500.0) as u16;
        if (rows, cols) != self.size {
            self.size = (rows, cols);
            let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
            if let Ok(mut p) = self.parser.lock() {
                p.screen_mut().set_size(rows, cols);
            }
        }

        let cell_at = |p: egui::Pos2| {
            let r = ((p.y - origin.y) / ch).floor().clamp(0.0, rows as f32 - 1.0);
            let c = ((p.x - origin.x) / cw).floor().clamp(0.0, cols as f32 - 1.0);
            (r as u16, c as u16)
        };
        if let Some(p) = resp.interact_pointer_pos() {
            if resp.drag_started() {
                let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
                self.selection = Some((cell_at(start), cell_at(p)));
            } else if resp.dragged() {
                if let Some(s) = self.selection.as_mut() {
                    s.1 = cell_at(p);
                }
            } else if resp.clicked() {
                self.selection = None;
            }
        }

        if resp.hovered() {
            self.wheel += ui.input(|i| i.smooth_scroll_delta.y) / ch;
            let lines = self.wheel.trunc() as i32;
            if lines != 0 {
                self.wheel -= lines as f32;
                let alt = self.parser.lock().map(|p| p.screen().alternate_screen()).unwrap_or(false);
                if alt {
                    let seq: &[u8] = if lines > 0 { b"\x1b[A" } else { b"\x1b[B" };
                    for _ in 0..lines.abs() {
                        self.write(seq);
                    }
                } else {
                    self.scroll(lines);
                }
            }
        }

        let focused = resp.has_focus();
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true },
                )
            });
            self.handle_keys(ui);
        }

        resp.context_menu(|ui| {
            apply_menu_popup_visuals(ui, palette);
            if icon_menu_item(ui, icon_pack, UiIcon::Copy, "Copy", palette.editor_fg, palette.text_muted, palette) {
                if let Some(t) = self.selected_text() {
                    ui.ctx().copy_text(t);
                }
                ui.close_menu();
            }
            if icon_menu_item(ui, icon_pack, UiIcon::Paste, "Paste", palette.editor_fg, palette.text_muted, palette) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                ui.memory_mut(|m| m.request_focus(id));
                ui.close_menu();
            }
            ui.separator();
            if icon_menu_item(ui, icon_pack, UiIcon::Trash, "Clear", palette.editor_fg, palette.text_muted, palette) {
                self.clear();
                ui.close_menu();
            }
        });

        let Ok(parser) = self.parser.lock() else { return };
        let screen = parser.screen();
        let painter = ui.painter_at(rect);
        let sel = self.selection.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
        let cursor = (!screen.hide_cursor() && screen.scrollback() == 0).then(|| screen.cursor_position());

        for r in 0..rows {
            for c in 0..cols {
                let Some(cell) = screen.cell(r, c) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                let bold = cell.bold();
                let mut fg = color(cell.fgcolor(), FG, bold);
                let mut bg = color(cell.bgcolor(), BG, false);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                let width = if cell.is_wide() { cw * 2.0 } else { cw };
                let cr = Rect::from_min_size(origin + vec2(c as f32 * cw, r as f32 * ch), vec2(width, ch));
                if sel.is_some_and(|(a, b)| (r, c) >= a && (r, c) <= b) {
                    bg = SELECT;
                }
                if cursor == Some((r, c)) {
                    if focused {
                        bg = FG;
                        fg = BG;
                    } else {
                        let s = Stroke::new(1.0, FG);
                        painter.rect_stroke(cr, 0.0, s, egui::StrokeKind::Inside);
                    }
                }
                if bg != BG {
                    painter.rect_filled(cr, 0.0, bg);
                }
                let text = cell.contents();
                if !text.is_empty() && text != " " {
                    painter.text(cr.min, Align2::LEFT_TOP, text, font.clone(), fg);
                }
                if cell.underline() {
                    painter.hline(cr.x_range(), cr.bottom() - 1.0, Stroke::new(1.0, fg));
                }
            }
        }
    }
}

fn color(c: vt100::Color, default: Color32, bold: bool) -> Color32 {
    let hex = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    match c {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
        vt100::Color::Idx(i @ 0..=15) => hex(ANSI[if bold && i < 8 { i + 8 } else { i } as usize]),
        vt100::Color::Idx(i @ 16..=231) => {
            let n = i - 16;
            let f = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color32::from_rgb(f(n / 36), f(n / 6 % 6), f(n % 6))
        }
        vt100::Color::Idx(i) => Color32::from_gray(8 + (i - 232) * 10),
    }
}

pub struct IntegratedTerminal {
    sessions: Vec<Session>,
    active: usize,
    focus_next: bool,
    pub input_line: String, // unused: typing goes straight to the shell
    pub history: Vec<String>,
    pub shell_path: String,
    pub started: bool,
    pub status_error: Option<String>,
    /// The host should hide the panel, then reset this to false.
    pub close_requested: bool,
    /// The host should give the panel the full height while true.
    pub maximized: bool,
    /// Set when the OUTPUT tab is clicked.
    pub output_requested: bool,
}

impl Default for IntegratedTerminal {
    fn default() -> Self {
        Self {
            sessions: Vec::new(),
            active: 0,
            focus_next: false,
            input_line: String::new(),
            history: Vec::new(),
            shell_path: std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into()),
            started: false,
            status_error: None,
            close_requested: false,
            maximized: false,
            output_requested: false,
        }
    }
}

impl IntegratedTerminal {
    /// Starts (or restarts) the active session.
    pub fn start(&mut self, shell: &str, cwd: Option<&Path>, ctx: egui::Context) {
        if self.active < self.sessions.len() {
            self.sessions.remove(self.active);
        }
        self.new_session(shell, cwd, ctx);
    }

    fn new_session(&mut self, shell: &str, cwd: Option<&Path>, ctx: egui::Context) {
        self.shell_path = shell.to_string();
        self.status_error = None;
        match Session::spawn(shell, cwd, ctx) {
            Ok(s) => {
                self.sessions.push(s);
                self.active = self.sessions.len() - 1;
                self.focus_next = true;
            }
            Err(e) => self.status_error = Some(e),
        }
        self.started = !self.sessions.is_empty();
    }

    fn remove(&mut self, index: usize) {
        self.sessions.remove(index);
        if index < self.active || self.active >= self.sessions.len() {
            self.active = self.active.saturating_sub(1);
        }
        self.started = !self.sessions.is_empty();
        self.close_requested |= self.sessions.is_empty();
        self.focus_next = true;
    }

    pub fn send_bytes(&mut self, bytes: &[u8]) {
        if let Some(s) = self.sessions.get_mut(self.active) {
            s.input(bytes);
        }
    }

    pub fn send_command(&mut self, cmd: &str) {
        let trimmed = cmd.trim();
        if !trimmed.is_empty() && self.history.last().map(String::as_str) != Some(trimmed) {
            self.history.push(trimmed.to_string());
        }
        self.send_bytes(cmd.as_bytes());
        self.send_bytes(b"\r");
    }

    pub fn cd_to(&mut self, dir: &Path) {
        let escaped = dir.to_string_lossy().replace('\'', "'\"'\"'");
        self.send_command(&format!("cd '{escaped}'"));
    }

    pub fn send_ctrl_c(&mut self) {
        self.send_bytes(&[0x03]);
    }

    pub fn clear(&mut self) {
        if let Some(s) = self.sessions.get_mut(self.active) {
            s.clear();
        }
    }

    pub fn render(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        icon_pack: &CustomIconPack,
        font_size: f32,
        shell: &str,
        cwd: Option<&Path>,
        ctx: &egui::Context,
    ) {
        // Close sessions whose shell has exited (e.g. `exit`)
        while let Some(i) = self.sessions.iter().position(|s| s.exited.load(Ordering::Relaxed)) {
            self.remove(i);
        }
        if self.sessions.is_empty() && self.status_error.is_none() && !self.close_requested {
            self.new_session(shell, cwd, ctx.clone());
        }

        let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        ui.painter().rect_filled(area, 0.0, BG);
        ui.painter().hline(area.x_range(), area.top(), Stroke::new(1.0, BORDER));

        // Header: TERMINAL tab on the left, actions on the right
        let header = Rect::from_min_size(area.min, vec2(area.width(), 35.0));
        let out = Rect::from_min_size(header.min + vec2(12.0, 6.0), vec2(56.0, 22.0));
        let out_resp = ui.interact(out, ui.id().with("output_tab"), Sense::click());
        self.output_requested |= out_resp.clicked();
        let tint = if out_resp.hovered() { FG } else { MUTED };
        ui.painter().text(out.center(), Align2::CENTER_CENTER, "OUTPUT", FontId::proportional(11.0), tint);
        let title = ui.painter().text(
            header.left_center() + vec2(84.0, 0.0),
            Align2::LEFT_CENTER,
            "TERMINAL",
            FontId::proportional(11.0),
            Color32::from_rgb(231, 231, 231),
        );
        ui.painter().hline(title.x_range(), header.bottom() - 3.0, Stroke::new(1.0, ACCENT));

        let bar = header.shrink2(vec2(8.0, 5.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if icon_btn(ui, icon_pack, UiIcon::Close, "Close Panel", palette.text_muted, 12.5) {
                    self.close_requested = true;
                }
                let max_icon = if self.maximized {
                    UiIcon::ChevronDown
                } else {
                    UiIcon::ChevronUp
                };
                if icon_btn(ui, icon_pack, max_icon, "Maximize / Restore Panel", palette.text_muted, 12.5) {
                    self.maximized = !self.maximized;
                }
                if icon_btn(ui, icon_pack, UiIcon::Trash, "Kill Terminal", palette.text_muted, 12.5)
                    && !self.sessions.is_empty()
                {
                    self.remove(self.active);
                }
                if icon_btn(ui, icon_pack, UiIcon::Plus, "New Terminal", palette.text_muted, 12.5) {
                    self.new_session(shell, cwd, ctx.clone());
                }
                if let Some(s) = self.sessions.get(self.active) {
                    ui.add_space(4.0);
                    ui.colored_label(FG, &s.name);
                    let (tr, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    paint_ui_icon(ui.painter(), tr.center(), UiIcon::Terminal, 6.2, FG);
                }
            });
        });

        let mut body = Rect::from_min_max(header.left_bottom(), area.max);

        // Right-hand session list, shown with two or more terminals (as VS Code does)
        if self.sessions.len() > 1 {
            let list = Rect::from_min_max(pos2(body.right() - 140.0, body.top()), body.max);
            body.max.x = list.left();
            ui.painter().vline(list.left(), list.y_range(), Stroke::new(1.0, BORDER));
            let painter = ui.painter_at(list);
            for (i, s) in self.sessions.iter().enumerate() {
                let row = Rect::from_min_size(list.min + vec2(0.0, i as f32 * 22.0), vec2(140.0, 22.0));
                let resp = ui.interact(row, ui.id().with(("session", i)), Sense::click());
                if i == self.active || resp.hovered() {
                    painter.rect_filled(row, 0.0, HOVER);
                }
                if i == self.active {
                    painter.vline(row.left() + 1.0, row.y_range(), Stroke::new(2.0, ACCENT));
                }
                let label = format!(">_  {}", s.name);
                let tint = if i == self.active { FG } else { MUTED };
                painter.text(row.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.0), tint);
                if resp.clicked() {
                    self.active = i;
                    self.focus_next = true;
                }
            }
        }

        let focus = std::mem::take(&mut self.focus_next);
        if let Some(s) = self.sessions.get_mut(self.active) {
            s.show(ui, body, FontId::monospace(font_size), focus, palette, icon_pack);
        } else if let Some(err) = &self.status_error {
            ui.painter().text(body.min + vec2(20.0, 8.0), Align2::LEFT_TOP, err, FontId::proportional(13.0), color(vt100::Color::Idx(9), FG, false));
        }
    }
}

pub fn classify_terminal_line_color(line: &str, palette: &ThemePalette) -> Color32 {
    let lower = line.to_lowercase();
    if ["error", "failed", "panic", "exception", "not found"].iter().any(|w| lower.contains(w)) {
        Color32::from_rgb(216, 120, 120)
    } else if lower.contains("warning") || lower.contains("warn:") {
        Color32::from_rgb(225, 216, 75)
    } else if lower.contains("success") || line.starts_with("[Done]") {
        Color32::from_rgb(66, 214, 160)
    } else {
        palette.editor_fg
    }
}
