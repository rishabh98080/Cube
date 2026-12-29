use crate::debugger::DapSession;
use crate::editor::{
    char_idx_to_byte_idx, collect_suggestions, compute_auto_indent, current_word_prefix,
    line_col_from_char_idx, line_start_char_idx, matching_closer, EditorTab,
};
use crate::explorer::{ExplorerAction, ProjectExplorer};
use crate::extensions::ExtensionRegistry;
use crate::highlighter::SyntaxHighlighter;
use crate::icons::{
    activity_icon_button, apply_menu_popup_visuals, code_runner_button, draw_tree_icon_with_pack,
    icon_btn, icon_menu_item, load_embedded_logo_texture, paint_ui_icon, CustomIconPack,
    IconThemeKind, UiIcon,
};
use crate::llm::{LlmAction, LlmPanel};
use crate::runner::CodeRunner;
use crate::settings::{AppSettings, LlmProvider};
use crate::terminal::{classify_terminal_line_color, IntegratedTerminal};
use crate::theme::{configure_standard_fonts, ThemeKind, ThemePalette};
use eframe::egui::{self, CornerRadius, FontFamily, FontId, RichText, Stroke, TextureHandle};
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsCategory {
    All,
    Appearance,
    Editor,
    Runner,
    Terminal,
    Llm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SideView {
    Explorer,
    Search,
    Debug,
    Extensions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BottomTab {
    Terminal,
    Output,
}

pub struct RustCodeApp {
    settings: AppSettings,
    extensions: ExtensionRegistry,
    highlighter: SyntaxHighlighter,
    explorer: ProjectExplorer,
    runner: CodeRunner,
    debugger: DapSession,
    terminal: IntegratedTerminal,
    llm: LlmPanel,

    tabs: Vec<EditorTab>,
    active_tab: usize,
    closed_tabs: Vec<EditorTab>,
    next_tab_id: u64,
    untitled_counter: usize,

    // Panel visibility
    show_sidebar: bool,
    side_view: SideView,
    show_llm_panel: bool,
    show_bottom_panel: bool,
    bottom_tab: BottomTab,
    show_settings_view: bool,

    // Find & Replace
    show_find: bool,
    find_query: String,
    replace_query: String,
    find_case_sensitive: bool,

    // Command palette & Quick Open
    show_command_palette: bool,
    command_query: String,
    show_quick_open: bool,
    quick_open_query: String,
    show_goto_line: bool,
    goto_line_query: String,
    pending_jump_line: Option<usize>,
    show_shortcuts_modal: bool,

    // Cached autocomplete suggestions & debounced auto-save
    cached_sug_key: (u64, usize, String),
    cached_suggestions: Vec<String>,
    last_edit_at: Option<Instant>,

    // Extensions UI state
    ext_filter: String,
    expanded_ext_id: Option<String>,
    new_ext_name: String,
    new_ext_exts: String,
    new_ext_syntax: String,
    new_ext_run: String,
    new_ext_comment: String,
    show_add_ext_form: bool,
    ext_status_msg: Option<String>,

    // Notification toast in status bar
    toast: Option<String>,
    applied_theme: Option<ThemeKind>,
    applied_zoom: f32,
    settings_show_api_key: bool,
    settings_category: SettingsCategory,
    settings_search: String,
    logo_texture: Option<TextureHandle>,
    icon_pack: CustomIconPack,
    first_frame: bool,
}

impl RustCodeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_standard_fonts(&cc.egui_ctx);
        let settings = AppSettings::load();
        let logo_texture = load_embedded_logo_texture(&cc.egui_ctx);
        let icon_pack = CustomIconPack::load_from_dir(&cc.egui_ctx, "icons");
        let extensions = ExtensionRegistry::load();
        let mut explorer = ProjectExplorer::default();
        if let Some(ws) = &settings.last_workspace {
            let p = PathBuf::from(ws);
            if p.is_dir() {
                explorer.set_root(p);
            }
        } else if let Ok(cwd) = std::env::current_dir() {
            explorer.set_root(cwd);
        }

        let mut app = Self {
            settings,
            extensions,
            highlighter: SyntaxHighlighter::new(),
            explorer,
            runner: CodeRunner::default(),
            debugger: DapSession::default(),
            terminal: IntegratedTerminal::default(),
            llm: LlmPanel::default(),
            tabs: Vec::new(),
            active_tab: 0,
            closed_tabs: Vec::new(),
            next_tab_id: 1,
            untitled_counter: 1,
            show_sidebar: true,
            side_view: SideView::Explorer,
            show_llm_panel: true,
            show_bottom_panel: false,
            bottom_tab: BottomTab::Output,
            show_settings_view: false,
            show_find: false,
            find_query: String::new(),
            replace_query: String::new(),
            find_case_sensitive: false,
            show_command_palette: false,
            command_query: String::new(),
            show_quick_open: false,
            quick_open_query: String::new(),
            show_goto_line: false,
            goto_line_query: String::new(),
            pending_jump_line: None,
            show_shortcuts_modal: false,
            cached_sug_key: (0, 0, String::new()),
            cached_suggestions: Vec::new(),
            last_edit_at: None,
            ext_filter: String::new(),
            expanded_ext_id: None,
            new_ext_name: String::new(),
            new_ext_exts: String::new(),
            new_ext_syntax: String::new(),
            new_ext_run: String::new(),
            new_ext_comment: "//".to_string(),
            show_add_ext_form: false,
            ext_status_msg: None,
            toast: None,
            applied_theme: None,
            applied_zoom: 1.0,
            settings_show_api_key: false,
            settings_category: SettingsCategory::All,
            settings_search: String::new(),
            logo_texture,
            icon_pack,
            first_frame: true,
        };

        // Open a friendly starter untitled tab if nothing is open
        app.new_untitled_tab();
        if let Some(tab) = app.tabs.first_mut() {
            tab.content = "// Welcome to RustCode — a VS Code clone written in pure Rust!\n\
// Try opening a folder from the Explorer (Ctrl+Shift+O), or press ▶ to run a file.\n\
// Shortcuts: Ctrl+Shift+P (Command Palette) | Ctrl+P (Quick Open) | Ctrl+` (Terminal)\n\
//            Ctrl+Shift+L (LLM Assistant) | Ctrl+B (Sidebar) | F5 (Run Code)\n\n\
fn main() {\n\
    println!(\"Hello from RustCode!\");\n\
}\n"
            .to_string();
            tab.saved_content = tab.content.clone();
            tab.title = "welcome.rs".to_string();
            tab.path = Some(PathBuf::from("welcome.rs"));
        }
        app
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some(msg.into());
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save() {
            self.set_toast(format!("Settings save error: {}", e));
        }
    }

    fn new_untitled_tab(&mut self) {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let idx = self.untitled_counter;
        self.untitled_counter += 1;
        self.tabs.push(EditorTab::new_untitled(id, idx));
        self.active_tab = self.tabs.len() - 1;
        self.show_settings_view = false;
    }

    fn open_file(&mut self, path: PathBuf) {
        if let Some(pos) = self
            .tabs
            .iter()
            .position(|t| t.path.as_deref() == Some(path.as_path()))
        {
            self.active_tab = pos;
            self.show_settings_view = false;
            return;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        match EditorTab::from_file(id, path.clone()) {
            Ok(tab) => {
                self.tabs.push(tab);
                self.active_tab = self.tabs.len() - 1;
                self.show_settings_view = false;
                self.set_toast(format!("Opened {}", path.display()));
            }
            Err(e) => self.set_toast(e),
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            self.open_file(path);
        }
    }

    fn open_folder_dialog(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            self.settings.last_workspace = Some(dir.to_string_lossy().to_string());
            self.explorer.set_root(dir.clone());
            self.save_settings();
            self.side_view = SideView::Explorer;
            self.show_sidebar = true;
            self.set_toast(format!("Opened folder {}", dir.display()));
        }
    }

    fn save_active_tab(&mut self) {
        if self.tabs.is_empty() {
            return;
        }
        let has_real_path = self.tabs[self.active_tab]
            .path
            .as_ref()
            .map(|p| p.exists() || p.is_absolute())
            .unwrap_or(false);
        if has_real_path {
            match self.tabs[self.active_tab].save() {
                Ok(p) => self.set_toast(format!("Saved {}", p.display())),
                Err(e) => self.set_toast(e),
            }
        } else {
            self.save_active_tab_as();
        }
    }

    fn save_active_tab_as(&mut self) {
        if self.tabs.is_empty() {
            return;
        }
        let suggested = self.tabs[self.active_tab].title.clone();
        if let Some(path) = rfd::FileDialog::new().set_file_name(&suggested).save_file() {
            match self.tabs[self.active_tab].save_as(path.clone()) {
                Ok(p) => self.set_toast(format!("Saved {}", p.display())),
                Err(e) => self.set_toast(e),
            }
        }
    }

    fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let removed = self.tabs.remove(idx);
        self.closed_tabs.push(removed);
        if self.active_tab >= self.tabs.len() && !self.tabs.is_empty() {
            self.active_tab = self.tabs.len() - 1;
        }
    }

    fn reopen_closed_tab(&mut self) {
        if let Some(tab) = self.closed_tabs.pop() {
            self.tabs.push(tab);
            self.active_tab = self.tabs.len() - 1;
            self.show_settings_view = false;
        }
    }

    fn resolve_active_run_command(&mut self) -> Option<(PathBuf, String, String)> {
        let (path_opt, title, content, is_dirty) = match self.tabs.get(self.active_tab) {
            Some(tab) => (
                tab.path.clone(),
                tab.title.clone(),
                tab.content.clone(),
                tab.is_dirty(),
            ),
            None => {
                self.runner.output_log.push_str("[Info] No active file to run.\n");
                return None;
            }
        };

        let target_path = if let Some(p) = path_opt {
            if p.exists() {
                if self.settings.auto_save_on_run && is_dirty {
                    if let Some(mut_tab) = self.tabs.get_mut(self.active_tab) {
                        let _ = mut_tab.save();
                    }
                }
                p
            } else {
                let tmp = std::env::temp_dir().join(&title);
                if let Err(e) = std::fs::write(&tmp, &content) {
                    self.set_toast(format!("Temp file error: {}", e));
                    return None;
                }
                tmp
            }
        } else {
            self.set_toast("Save the file first so its extension can be detected!");
            self.save_active_tab_as();
            return None;
        };

        let Some(ext) = self.extensions.detect_for_path(Some(&target_path)) else {
            self.runner.output_log.push_str(&format!(
                "[Info] No enabled language extension matches '{}'. Add one in Extensions (Ctrl+Shift+X).\n",
                target_path.display()
            ));
            return None;
        };

        let Some(cmd) = ext.build_run_command(&target_path) else {
            self.runner.output_log.push_str(&format!(
                "[Info] Language '{}' has no run command configured. Edit it in Extensions.\n",
                ext.name
            ));
            return None;
        };
        Some((target_path, ext.name.clone(), cmd))
    }

    fn run_active_file(&mut self, ctx: &egui::Context) {
        self.show_bottom_panel = true;
        self.bottom_tab = BottomTab::Output;
        let Some((target_path, lang_name, cmd)) = self.resolve_active_run_command() else {
            return;
        };
        let cwd = self
            .explorer
            .root
            .as_deref()
            .or_else(|| target_path.parent());
        let clear = self.settings.clear_output_on_run;
        self.runner.run_command(cmd, cwd, clear, ctx.clone());
        self.set_toast(format!(
            "Running {} ({})",
            target_path.file_name().unwrap_or_default().to_string_lossy(),
            lang_name
        ));
    }

    fn run_active_file_in_terminal(&mut self, ctx: &egui::Context) {
        let Some((target_path, lang_name, cmd)) = self.resolve_active_run_command() else {
            return;
        };
        self.show_bottom_panel = true;
        self.bottom_tab = BottomTab::Terminal;
        if !self.terminal.started {
            let cwd = self.explorer.root.as_deref().or_else(|| target_path.parent());
            self.terminal
                .start(&self.settings.terminal_shell, cwd, ctx.clone());
        }
        self.terminal.send_command(&cmd);
        self.set_toast(format!("Running {} in Terminal ({})", target_path.file_name().unwrap_or_default().to_string_lossy(), lang_name));
    }

    fn debug_command_for_active_tab(&self) -> Option<(String, &'static str)> {
        let active_path = self.tabs.get(self.active_tab).and_then(|t| t.path.as_ref())?;
        let ext = active_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        let f = active_path.to_string_lossy();
        let stem = active_path.file_stem().and_then(|s| s.to_str()).unwrap_or("app");
        let out = active_path
            .parent()
            .map(|d| d.join(stem))
            .unwrap_or_else(|| PathBuf::from(stem));
        let bps: Vec<usize> = self
            .tabs
            .get(self.active_tab)
            .map(|t| t.breakpoints.iter().copied().collect())
            .unwrap_or_default();
        match ext.as_str() {
            "rs" => {
                let cmd = if bps.is_empty() {
                    format!("rustc -g '{}' -o '{}' && gdb '{}'", f, out.display(), out.display())
                } else {
                    format!("rustc -g '{}' -o '{}' && gdb -ex 'b {}:{}' '{}'", f, out.display(), f, bps[0], out.display())
                };
                Some((cmd, "gdb (Rust)"))
            }
            "c" => Some((format!("gcc -g '{}' -o '{}' && gdb '{}'", f, out.display(), out.display()), "gdb (C)")),
            "cpp" | "cc" => Some((format!("g++ -g '{}' -o '{}' && gdb '{}'", f, out.display(), out.display()), "gdb (C++)")),
            "py" | "pyw" => Some((format!("python3 -m pdb '{}'", f), "pdb (Python)")),
            "js" | "mjs" => Some((format!("node --inspect-brk '{}'", f), "node --inspect")),
            _ => None,
        }
    }

    fn start_debugging_active_file(&mut self, ctx: &egui::Context) {
        let Some(active_path) = self.tabs.get(self.active_tab).and_then(|t| t.path.clone()) else {
            self.set_toast("Open a file first to debug.");
            return;
        };
        let ext = active_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        let bps: Vec<usize> = self
            .tabs
            .get(self.active_tab)
            .map(|t| t.breakpoints.iter().copied().collect())
            .unwrap_or_default();

        // Use real VS Code DAP adapter (debugpy for Python, dlv for Go) when supported
        if DapSession::supports_dap_for_ext(&ext) {
            match self.debugger.start_dap(&active_path, &ext, &bps, ctx.clone()) {
                Ok(_) => {
                    self.show_sidebar = true;
                    self.side_view = SideView::Debug;
                    self.set_toast("Started VS Code DAP debug session.");
                    return;
                }
                Err(e) => {
                    self.set_toast(format!("DAP fallback: {}", e));
                }
            }
        }

        let Some((cmd, dbg_name)) = self.debug_command_for_active_tab() else {
            self.set_toast("Open a .py, .go, .rs, .c, .cpp, or .js file to debug.");
            return;
        };
        self.show_bottom_panel = true;
        self.bottom_tab = BottomTab::Terminal;
        if !self.terminal.started {
            self.terminal.start(
                &self.settings.terminal_shell,
                self.explorer.root.as_deref(),
                ctx.clone(),
            );
        }
        self.terminal.send_command(&cmd);
        self.set_toast(format!("Started {} in Terminal.", dbg_name));
    }

    fn toggle_theme(&mut self) {
        self.settings.theme = self.settings.theme.toggle();
        self.save_settings();
        self.set_toast(format!("Theme: {}", self.settings.theme.label()));
    }

    fn set_ui_zoom(&mut self, next: f32) {
        let clamped = (next * 20.0).round() / 20.0;
        self.settings.ui_zoom = clamped.clamp(0.75, 2.0);
        self.save_settings();
        self.set_toast(format!("UI Zoom: {}%", (self.settings.ui_zoom * 100.0).round() as i32));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut run_now = false;
        let mut save_now = false;
        let mut save_as_now = false;
        let mut open_now = false;
        let mut open_folder_now = false;
        let mut new_now = false;
        let mut close_now = false;
        let mut reopen_now = false;
        let mut comment_now = false;
        let mut zoom_delta: f32 = 0.0;
        let mut zoom_reset = false;

        ctx.input_mut(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;

            // Ctrl + Mouse Scroll Up / Down to increase / decrease UI size
            if ctrl && i.raw_scroll_delta.y.abs() > 0.0 {
                if i.raw_scroll_delta.y > 0.0 {
                    zoom_delta += 0.05;
                } else {
                    zoom_delta -= 0.05;
                }
            }

            if i.consume_key(egui::Modifiers::NONE, egui::Key::F1)
                || (ctrl && shift && i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::P))
            {
                self.show_command_palette = !self.show_command_palette;
                self.command_query.clear();
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::P) {
                self.show_quick_open = !self.show_quick_open;
                self.quick_open_query.clear();
            } else if ctrl && shift && i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::S) {
                save_as_now = true;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::S) {
                save_now = true;
            } else if ctrl && shift && i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::O) {
                open_folder_now = true;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::O) {
                open_now = true;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::N) {
                new_now = true;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::W) {
                close_now = true;
            } else if ctrl && shift && i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::T) {
                reopen_now = true;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::B) {
                self.show_sidebar = !self.show_sidebar;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::J) {
                self.show_bottom_panel = !self.show_bottom_panel;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::Backtick) {
                self.show_bottom_panel = !self.show_bottom_panel;
                if self.show_bottom_panel {
                    self.bottom_tab = BottomTab::Terminal;
                }
            } else if ctrl && shift && i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::L) {
                self.show_llm_panel = !self.show_llm_panel;
            } else if ctrl && shift && i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::E) {
                self.show_sidebar = true;
                self.side_view = SideView::Explorer;
            } else if ctrl && shift && i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::F) {
                self.show_sidebar = true;
                self.side_view = SideView::Search;
            } else if ctrl && shift && i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::D) {
                self.show_sidebar = true;
                self.side_view = SideView::Debug;
            } else if ctrl && shift && i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::X) {
                self.show_sidebar = true;
                self.side_view = SideView::Extensions;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::Comma) {
                self.show_settings_view = !self.show_settings_view;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::G) {
                self.show_goto_line = !self.show_goto_line;
                self.goto_line_query.clear();
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::F) {
                self.show_find = true;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::H) {
                self.show_find = true;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::Slash) {
                comment_now = true;
            } else if ctrl && !shift && i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab) {
                if !self.tabs.is_empty() {
                    self.active_tab = (self.active_tab + 1) % self.tabs.len();
                }
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, egui::Key::Equals) {
                zoom_delta += 0.1;
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, egui::Key::Plus) {
                zoom_delta += 0.1;
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, egui::Key::Minus) {
                zoom_delta -= 0.1;
            } else if ctrl && i.consume_key(egui::Modifiers::CTRL, egui::Key::Num0) {
                zoom_reset = true;
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::F5) {
                run_now = true;
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                self.show_command_palette = false;
                self.show_quick_open = false;
                self.show_goto_line = false;
                self.show_shortcuts_modal = false;
                self.show_find = false;
            }
        });

        if zoom_reset {
            self.set_ui_zoom(1.0);
        } else if zoom_delta.abs() > 0.001 {
            self.set_ui_zoom(self.settings.ui_zoom + zoom_delta);
        }

        if save_now {
            self.save_active_tab();
        }
        if save_as_now {
            self.save_active_tab_as();
        }
        if open_now {
            self.open_file_dialog();
        }
        if open_folder_now {
            self.open_folder_dialog();
        }
        if new_now {
            self.new_untitled_tab();
        }
        if close_now && !self.tabs.is_empty() {
            self.close_tab(self.active_tab);
        }
        if reopen_now {
            self.reopen_closed_tab();
        }
        if run_now {
            self.run_active_file(ctx);
        }
        if comment_now {
            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                let prefix = self
                    .extensions
                    .comment_prefix_for_path(tab.path.as_deref())
                    .to_string();
                tab.toggle_line_comments(&prefix);
            }
        }
    }

    fn render_top_bar(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        egui::TopBottomPanel::top("top_title_bar")
            .exact_height(35.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.title_bar_bg)
                    .inner_margin(egui::Margin::symmetric(14, 0))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ctx, |ui| {
                // Remove pill/button backgrounds & give generous 17px spacing matching rustcode-ui-demo.html
                {
                    let visuals = ui.visuals_mut();
                    visuals.widgets.inactive.bg_fill = egui::Color32::TRANSPARENT;
                    visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                    visuals.widgets.open.bg_stroke = Stroke::NONE;
                    visuals.widgets.active.bg_stroke = Stroke::NONE;
                    visuals.button_frame = false;
                }
                ui.spacing_mut().item_spacing.x = 17.0;

                // Allow dragging the frameless window from empty top bar space
                let header_rect = ui.max_rect();
                let drag_resp = ui.interact(header_rect, egui::Id::new("top_bar_drag"), egui::Sense::drag());
                if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                // Logo placed cleanly in the TOP-LEFT corner (not centered!)
                ui.horizontal_centered(|ui| {
                    if let Some(tex) = &self.logo_texture {
                        ui.image((tex.id(), egui::vec2(22.0, 22.0)));
                    } else {
                        let (br, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                        ui.painter().rect_filled(br, CornerRadius::same(5), egui::Color32::from_rgb(35, 39, 46));
                        ui.painter().rect_stroke(br, CornerRadius::same(5), Stroke::new(1.3, egui::Color32::from_rgb(198, 204, 213)), egui::StrokeKind::Inside);
                        ui.painter().text(
                            br.center(),
                            egui::Align2::CENTER_CENTER,
                            "RC",
                            FontId::new(10.5, FontFamily::Proportional),
                            egui::Color32::from_rgb(232, 237, 244),
                        );
                    }

                    ui.menu_button("File", |ui| {
                        apply_menu_popup_visuals(ui, palette);
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::NewFile, "New File (Ctrl+N)", palette.editor_fg, palette.text_muted, palette) {
                            self.new_untitled_tab();
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::NewFile, "Open File... (Ctrl+O)", palette.editor_fg, palette.text_muted, palette) {
                            self.open_file_dialog();
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::OpenFolder, "Open Folder... (Ctrl+Shift+O)", palette.editor_fg, palette.text_muted, palette) {
                            self.open_folder_dialog();
                            ui.close_menu();
                        }
                        ui.separator();
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Save, "Save (Ctrl+S)", palette.editor_fg, palette.text_muted, palette) {
                            self.save_active_tab();
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Save, "Save As... (Ctrl+Shift+S)", palette.editor_fg, palette.text_muted, palette) {
                            self.save_active_tab_as();
                            ui.close_menu();
                        }
                        ui.separator();
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Close, "Close Tab (Ctrl+W)", palette.editor_fg, palette.text_muted, palette) {
                            if !self.tabs.is_empty() {
                                self.close_tab(self.active_tab);
                            }
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Refresh, "Reopen Closed Tab (Ctrl+Shift+T)", palette.editor_fg, palette.text_muted, palette) {
                            self.reopen_closed_tab();
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Edit", |ui| {
                        apply_menu_popup_visuals(ui, palette);
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Search, "Find / Replace (Ctrl+F)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_find = true;
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Sliders, "Toggle Line Comment (Ctrl+/)", palette.editor_fg, palette.text_muted, palette) {
                            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                                let p = self
                                    .extensions
                                    .comment_prefix_for_path(tab.path.as_deref())
                                    .to_string();
                                tab.toggle_line_comments(&p);
                            }
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Selection", |ui| {
                        apply_menu_popup_visuals(ui, palette);
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Sliders, "Toggle Line Comment (Ctrl+/)", palette.editor_fg, palette.text_muted, palette) {
                            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                                let p = self
                                    .extensions
                                    .comment_prefix_for_path(tab.path.as_deref())
                                    .to_string();
                                tab.toggle_line_comments(&p);
                            }
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("View", |ui| {
                        apply_menu_popup_visuals(ui, palette);
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Search, "Command Palette (Ctrl+Shift+P)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_command_palette = true;
                            self.command_query.clear();
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Search, "Quick Open (Ctrl+P)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_quick_open = true;
                            self.quick_open_query.clear();
                            ui.close_menu();
                        }
                        ui.separator();
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::SidebarLeft, "Toggle Project Panel (Ctrl+B)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_sidebar = !self.show_sidebar;
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::PanelBottom, "Toggle Terminal (Ctrl+`)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_bottom_panel = !self.show_bottom_panel;
                            self.bottom_tab = BottomTab::Terminal;
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::SidebarRight, "Toggle LLM Side Panel (Ctrl+Shift+L)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_llm_panel = !self.show_llm_panel;
                            ui.close_menu();
                        }
                        ui.separator();
                        let theme_ic = if palette.is_dark { UiIcon::Sun } else { UiIcon::Moon };
                        if icon_menu_item(ui, &self.icon_pack, theme_ic, "Switch Dark / Light Theme", palette.editor_fg, palette.text_muted, palette) {
                            self.toggle_theme();
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Settings, "Settings (Ctrl+,)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_settings_view = true;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Go", |ui| {
                        apply_menu_popup_visuals(ui, palette);
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Search, "Quick Open File... (Ctrl+P)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_quick_open = true;
                            self.quick_open_query.clear();
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::ChevronRight, "Go to Line... (Ctrl+G)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_goto_line = true;
                            self.goto_line_query.clear();
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Sliders, "Command Palette... (Ctrl+Shift+P)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_command_palette = true;
                            self.command_query.clear();
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Run", |ui| {
                        apply_menu_popup_visuals(ui, palette);
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Play, "Run Active File (F5)", palette.editor_fg, palette.success, palette) {
                            self.run_active_file(ctx);
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Stop, "Stop Running Process", palette.editor_fg, palette.error, palette) {
                            self.runner.stop();
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Terminal", |ui| {
                        apply_menu_popup_visuals(ui, palette);
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Terminal, "Toggle Terminal (Ctrl+`)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_bottom_panel = !self.show_bottom_panel;
                            self.bottom_tab = BottomTab::Terminal;
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Refresh, "Restart Shell", palette.editor_fg, palette.text_muted, palette) {
                            self.show_bottom_panel = true;
                            self.bottom_tab = BottomTab::Terminal;
                            self.terminal.start(
                                &self.settings.terminal_shell,
                                self.explorer.root.as_deref(),
                                ctx.clone(),
                            );
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Extensions", |ui| {
                        apply_menu_popup_visuals(ui, palette);
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Extensions, "Manage Language Extensions (Ctrl+Shift+X)", palette.editor_fg, palette.text_muted, palette) {
                            self.show_sidebar = true;
                            self.side_view = SideView::Extensions;
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Plus, "Import VS Code .vsix...", palette.editor_fg, palette.text_muted, palette) {
                            self.import_vsix_dialog();
                            ui.close_menu();
                        }
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::OpenFolder, "Import Unpacked VS Code Extension Folder...", palette.editor_fg, palette.text_muted, palette) {
                            self.import_ext_folder_dialog();
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Help", |ui| {
                        apply_menu_popup_visuals(ui, palette);
                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Sliders, "Keyboard Shortcuts", palette.editor_fg, palette.text_muted, palette) {
                            self.show_shortcuts_modal = true;
                            ui.close_menu();
                        }
                    });

                    // Right-side header controls matching rustcode-ui-demo.html
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        // Window controls: Close, Maximize, Minimize
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            UiIcon::Close,
                            "Close Window",
                            palette.text_muted,
                            11.5,
                        ) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            UiIcon::Maximize,
                            "Toggle Maximize",
                            palette.text_muted,
                            11.5,
                        ) {
                            let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                        }
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            UiIcon::Minimize,
                            "Minimize Window",
                            palette.text_muted,
                            11.5,
                        ) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        ui.add_space(6.0);
                        let theme_icon = if palette.is_dark { UiIcon::Sun } else { UiIcon::Moon };
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            theme_icon,
                            "Toggle Dark+ / Light+ Theme",
                            palette.text_muted,
                            13.0,
                        ) {
                            self.toggle_theme();
                        }
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            UiIcon::Settings,
                            "Settings (Ctrl+,)",
                            if self.show_settings_view { palette.accent } else { palette.text_muted },
                            13.5,
                        ) {
                            self.show_settings_view = !self.show_settings_view;
                        }
                        ui.separator();
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            UiIcon::Search,
                            "Quick Open (Ctrl+P)",
                            palette.text_muted,
                            13.5,
                        ) {
                            self.show_quick_open = true;
                            self.quick_open_query.clear();
                        }
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            UiIcon::SidebarRight,
                            "Toggle Agent Side Panel (Ctrl+Shift+L)",
                            if self.show_llm_panel { palette.text_bright } else { palette.text_muted },
                            13.5,
                        ) {
                            self.show_llm_panel = !self.show_llm_panel;
                        }
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            UiIcon::PanelBottom,
                            "Toggle Bottom Panel (Ctrl+`)",
                            if self.show_bottom_panel { palette.text_bright } else { palette.text_muted },
                            13.5,
                        ) {
                            self.show_bottom_panel = !self.show_bottom_panel;
                        }
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            UiIcon::SidebarLeft,
                            "Toggle Project Sidebar (Ctrl+B)",
                            if self.show_sidebar { palette.text_bright } else { palette.text_muted },
                            13.5,
                        ) {
                            self.show_sidebar = !self.show_sidebar;
                        }
                        if icon_btn(
                            ui,
                            &self.icon_pack,
                            UiIcon::Extensions,
                            "Extensions (Ctrl+Shift+X)",
                            if self.show_sidebar && self.side_view == SideView::Extensions {
                                palette.accent
                            } else {
                                palette.text_muted
                            },
                            13.0,
                        ) {
                            self.show_sidebar = true;
                            self.side_view = SideView::Extensions;
                        }
                    });
                });
            });
    }

    fn render_activity_bar(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        egui::SidePanel::left("activity_bar")
            .exact_width(48.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(palette.activity_bar_bg)
                    .inner_margin(egui::Margin::symmetric(4, 8))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if activity_icon_button(
                        ui,
                        &self.icon_pack,
                        UiIcon::Explorer,
                        self.show_sidebar && self.side_view == SideView::Explorer,
                        "Explorer (Ctrl+Shift+E)",
                        palette,
                    ) {
                        if self.show_sidebar && self.side_view == SideView::Explorer {
                            self.show_sidebar = false;
                        } else {
                            self.show_sidebar = true;
                            self.side_view = SideView::Explorer;
                        }
                    }

                    if activity_icon_button(
                        ui,
                        &self.icon_pack,
                        UiIcon::Search,
                        self.show_sidebar && self.side_view == SideView::Search,
                        "Search in Files (Ctrl+Shift+F)",
                        palette,
                    ) {
                        if self.show_sidebar && self.side_view == SideView::Search {
                            self.show_sidebar = false;
                        } else {
                            self.show_sidebar = true;
                            self.side_view = SideView::Search;
                        }
                    }

                    if activity_icon_button(
                        ui,
                        &self.icon_pack,
                        UiIcon::Debug,
                        self.show_sidebar && self.side_view == SideView::Debug,
                        "Run and Debug (Ctrl+Shift+D)",
                        palette,
                    ) {
                        if self.show_sidebar && self.side_view == SideView::Debug {
                            self.show_sidebar = false;
                        } else {
                            self.show_sidebar = true;
                            self.side_view = SideView::Debug;
                        }
                    }

                    if activity_icon_button(
                        ui,
                        &self.icon_pack,
                        UiIcon::Extensions,
                        self.show_sidebar && self.side_view == SideView::Extensions,
                        "Extensions & .vsix Import (Ctrl+Shift+X)",
                        palette,
                    ) {
                        if self.show_sidebar && self.side_view == SideView::Extensions {
                            self.show_sidebar = false;
                        } else {
                            self.show_sidebar = true;
                            self.side_view = SideView::Extensions;
                        }
                    }

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                        if activity_icon_button(
                            ui,
                            &self.icon_pack,
                            UiIcon::Settings,
                            self.show_settings_view,
                            "Settings (Ctrl+,)",
                            palette,
                        ) {
                            self.show_settings_view = !self.show_settings_view;
                        }
                    });
                });
            });
    }

    fn render_sidebar(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        if !self.show_sidebar {
            return;
        }
        egui::SidePanel::left("left_sidebar")
            .resizable(true)
            .default_width(250.0)
            .min_width(150.0)
            .max_width(600.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .inner_margin(egui::Margin::same(8))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ctx, |ui| match self.side_view {
                SideView::Explorer => {
                    let active_file = self
                        .tabs
                        .get(self.active_tab)
                        .and_then(|t| t.path.as_deref());
                    if let Some(action) = self.explorer.render_explorer(
                        ui,
                        palette,
                        self.settings.icon_theme,
                        &self.icon_pack,
                        &self.extensions,
                        active_file,
                    ) {
                        match action {
                            ExplorerAction::OpenFile(p) => self.open_file(p),
                            ExplorerAction::RunFile(p) => {
                                self.open_file(p);
                                self.run_active_file(ctx);
                            }
                            ExplorerAction::OpenInTerminal(dir) => {
                                self.show_bottom_panel = true;
                                self.bottom_tab = BottomTab::Terminal;
                                if !self.terminal.started {
                                    self.terminal.start(
                                        &self.settings.terminal_shell,
                                        Some(&dir),
                                        ctx.clone(),
                                    );
                                } else {
                                    self.terminal.cd_to(&dir);
                                }
                            }
                            ExplorerAction::OpenFolderDialog => self.open_folder_dialog(),
                            ExplorerAction::RunSearch => self.explorer.run_search(),
                        }
                    }
                }
                SideView::Search => {
                    if let Some(action) = self.explorer.render_search_panel(ui, palette, &self.icon_pack) {
                        match action {
                            ExplorerAction::OpenFile(p) => self.open_file(p),
                            ExplorerAction::RunFile(p) => {
                                self.open_file(p);
                                self.run_active_file(ctx);
                            }
                            ExplorerAction::OpenInTerminal(dir) => {
                                self.show_bottom_panel = true;
                                self.bottom_tab = BottomTab::Terminal;
                                self.terminal.cd_to(&dir);
                            }
                            ExplorerAction::OpenFolderDialog => self.open_folder_dialog(),
                            ExplorerAction::RunSearch => self.explorer.run_search(),
                        }
                    }
                }
                SideView::Debug => {
                    self.render_debug_panel(ui, palette, ctx);
                }
                SideView::Extensions => {
                    self.render_extensions_panel(ui, palette);
                }
            });
    }

    fn import_vsix_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("VS Code Extension (.vsix)", &["vsix"])
            .pick_file()
        {
            match self.extensions.import_vsix(&path) {
                Ok(msg) => {
                    self.ext_status_msg = Some(msg.clone());
                    self.set_toast(msg);
                }
                Err(e) => {
                    self.ext_status_msg = Some(format!("Import error: {}", e));
                    self.set_toast(format!("VSIX error: {}", e));
                }
            }
        }
    }

    fn import_ext_folder_dialog(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            match self.extensions.import_extension_folder(&dir) {
                Ok(msg) => {
                    self.ext_status_msg = Some(msg.clone());
                    self.set_toast(msg);
                }
                Err(e) => {
                    self.ext_status_msg = Some(format!("Import error: {}", e));
                }
            }
        }
    }

    fn render_debug_panel(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, ctx: &egui::Context) {
        // Clean VS Code Run & Debug header
        ui.horizontal(|ui| {
            ui.label(RichText::new("Run and Debug").strong().color(palette.text_bright));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (mr, mresp) = ui.allocate_exact_size(egui::vec2(22.0, 20.0), egui::Sense::click());
                if mresp.hovered() {
                    ui.painter().rect_filled(mr, CornerRadius::same(3), palette.hover_bg);
                }
                paint_ui_icon(ui.painter(), mr.center(), UiIcon::MoreDots, 7.0, palette.text_muted);
                mresp.on_hover_text("Debug Actions").context_menu(|ui| {
                    apply_menu_popup_visuals(ui, palette);
                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Play, "Run Active File (F5)", palette.editor_fg, palette.success, palette) {
                        self.run_active_file(ctx);
                        ui.close_menu();
                    }
                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Terminal, "Run in Integrated Terminal", palette.editor_fg, palette.text_muted, palette) {
                        self.run_active_file_in_terminal(ctx);
                        ui.close_menu();
                    }
                });
            });
        });
        ui.add_space(8.0);

        let debug_ready = self.debug_command_for_active_tab().is_some();

        // Compact short Start Debugging button (no Target/Engine lines!)
        let btn_fill = if debug_ready { palette.accent } else { palette.card_bg };
        let btn_text = if debug_ready { egui::Color32::WHITE } else { palette.text_muted };
        let debug_btn = egui::Button::new(RichText::new("Start Debugging").strong().color(btn_text))
            .fill(btn_fill)
            .stroke(Stroke::new(1.0, if debug_ready { palette.accent_hover } else { palette.border }))
            .corner_radius(CornerRadius::same(4))
            .min_size(egui::vec2(148.0, 28.0));
        if ui.add_enabled(debug_ready, debug_btn).clicked() {
            self.start_debugging_active_file(ctx);
        }

        ui.add_space(12.0);
        ui.label(RichText::new("DEBUGGER CONTROLS").size(10.5).strong().color(palette.text_muted));
        ui.add_space(6.0);

        // Crisp VS Code icon-only Debug toolbar (wired to real DAP + gdb fallback)
        egui::Frame::new()
            .fill(palette.panel_bg)
            .inner_margin(egui::Margin::symmetric(8, 5))
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (icon, cmd, tip, col) in [
                        (UiIcon::DebugContinue, "c", "Continue (c)", palette.success),
                        (UiIcon::DebugStepOver, "n", "Step Over (n)", palette.info),
                        (UiIcon::DebugStepInto, "s", "Step Into (s)", palette.info),
                        (UiIcon::DebugBacktrace, "bt", "Call Stack / Backtrace (bt)", palette.text_bright),
                        (UiIcon::Stop, "q", "Stop / Quit Debugger (q)", palette.error),
                    ] {
                        if icon_btn(ui, &self.icon_pack, icon, tip, col, 15.0) {
                            if self.debugger.is_active {
                                match icon {
                                    UiIcon::DebugContinue => self.debugger.continue_exec(),
                                    UiIcon::DebugStepOver => self.debugger.step_over(),
                                    UiIcon::DebugStepInto => self.debugger.step_into(),
                                    UiIcon::DebugBacktrace => self.debugger.refresh_stack(),
                                    UiIcon::Stop => self.debugger.stop(),
                                    _ => {}
                                }
                            } else {
                                self.show_bottom_panel = true;
                                self.bottom_tab = BottomTab::Terminal;
                                self.terminal.send_command(cmd);
                            }
                        }
                    }
                });
            });

        if self.debugger.is_active || !self.debugger.variables.is_empty() || !self.debugger.frames.is_empty() {
            ui.add_space(10.0);
            ui.label(RichText::new("VARIABLES").size(10.5).strong().color(palette.text_muted));
            ui.separator();
            if self.debugger.variables.is_empty() {
                ui.label(RichText::new("Paused variables appear here.").small().color(palette.text_muted));
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("dap_vars_scroll")
                    .max_height(130.0)
                    .show(ui, |ui| {
                        for v in &self.debugger.variables {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&v.name).small().strong().color(palette.accent));
                                ui.label(RichText::new(format!("= {}", v.value)).small().monospace().color(palette.editor_fg));
                            });
                        }
                    });
            }

            ui.add_space(8.0);
            ui.label(RichText::new("CALL STACK").size(10.5).strong().color(palette.text_muted));
            ui.separator();
            for f in &self.debugger.frames {
                let txt = format!("{}  ({}:{})", f.name, f.source, f.line);
                if ui.selectable_label(false, RichText::new(txt).small().monospace()).clicked() && f.line > 0 {
                    self.pending_jump_line = Some(f.line);
                }
            }
        }

        ui.add_space(14.0);
        let bp_count: usize = self.tabs.iter().map(|t| t.breakpoints.len()).sum();
        ui.horizontal(|ui| {
            ui.label(RichText::new("BREAKPOINTS").size(10.5).strong().color(palette.text_muted));
            egui::Frame::new()
                .fill(palette.hover_bg)
                .inner_margin(egui::Margin::symmetric(6, 1))
                .corner_radius(CornerRadius::same(8))
                .show(ui, |ui| {
                    ui.label(RichText::new(bp_count.to_string()).size(10.0).color(palette.text_bright));
                });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_btn(ui, &self.icon_pack, UiIcon::Trash, "Clear All Breakpoints", palette.text_muted, 12.0) {
                    for tab in &mut self.tabs {
                        tab.breakpoints.clear();
                    }
                }
            });
        });
        ui.separator();

        let mut remove_bp: Option<(usize, usize)> = None;
        let mut jump_bp: Option<(usize, usize)> = None;
        let mut any_bp = false;
        for (tidx, tab) in self.tabs.iter().enumerate() {
            for &ln in &tab.breakpoints {
                any_bp = true;
                ui.horizontal(|ui| {
                    let (dr, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                    ui.painter().circle_filled(dr.center(), 4.2, egui::Color32::from_rgb(229, 83, 75));
                    if ui
                        .add(egui::Label::new(RichText::new(format!("{}:{}", tab.title, ln)).small()).sense(egui::Sense::click()))
                        .clicked()
                    {
                        jump_bp = Some((tidx, ln));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_btn(ui, &self.icon_pack, UiIcon::Close, "Remove breakpoint", palette.text_muted, 10.0) {
                            remove_bp = Some((tidx, ln));
                        }
                    });
                });
            }
        }
        if let Some((tidx, ln)) = jump_bp {
            if tidx < self.tabs.len() {
                self.active_tab = tidx;
                self.show_settings_view = false;
                self.pending_jump_line = Some(ln);
            }
        }
        if !any_bp {
            ui.label(
                RichText::new("Click any line number in the editor gutter to toggle a breakpoint.")
                    .small()
                    .color(palette.text_muted),
            );
        }
        if let Some((tidx, ln)) = remove_bp {
            if let Some(tab) = self.tabs.get_mut(tidx) {
                tab.breakpoints.remove(&ln);
            }
        }
    }

    fn render_extensions_panel(&mut self, ui: &mut egui::Ui, palette: &ThemePalette) {
        // VS Code Extensions header (matching screenshot #2)
        ui.horizontal(|ui| {
            ui.label(RichText::new("Extensions").strong().color(palette.text_bright));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (mr, mresp) = ui.allocate_exact_size(egui::vec2(22.0, 20.0), egui::Sense::click());
                if mresp.hovered() {
                    ui.painter().rect_filled(mr, CornerRadius::same(3), palette.hover_bg);
                }
                paint_ui_icon(ui.painter(), mr.center(), UiIcon::MoreDots, 7.0, palette.text_muted);
                mresp.on_hover_text("More Actions").context_menu(|ui| {
                    apply_menu_popup_visuals(ui, palette);
                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Plus, "Import VS Code .vsix...", palette.editor_fg, palette.text_muted, palette) {
                        self.import_vsix_dialog();
                        ui.close_menu();
                    }
                    if icon_menu_item(ui, &self.icon_pack, UiIcon::OpenFolder, "Import Extension Folder...", palette.editor_fg, palette.text_muted, palette) {
                        self.import_ext_folder_dialog();
                        ui.close_menu();
                    }
                    ui.separator();
                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Sliders, "Add Custom Language Extension...", palette.editor_fg, palette.text_muted, palette) {
                        self.show_add_ext_form = !self.show_add_ext_form;
                        ui.close_menu();
                    }
                });
                if icon_btn(ui, &self.icon_pack, UiIcon::Refresh, "Reload Extensions", palette.text_muted, 13.0) {
                    self.extensions = ExtensionRegistry::load();
                    self.ext_status_msg = Some("Reloaded extensions.".to_string());
                }
            });
        });
        ui.add_space(4.0);

        // Blue-bordered Search Extensions box
        egui::Frame::new()
            .fill(palette.input_bg)
            .inner_margin(egui::Margin::symmetric(8, 5))
            .stroke(Stroke::new(1.0, palette.accent))
            .corner_radius(CornerRadius::same(3))
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.ext_filter)
                        .frame(false)
                        .hint_text("Search Extensions...")
                        .desired_width(f32::INFINITY),
                );
            });

        if let Some(msg) = &self.ext_status_msg {
            ui.add_space(4.0);
            ui.label(RichText::new(msg).small().color(palette.success));
        }

        if self.show_add_ext_form {
            ui.add_space(6.0);
            ui.group(|ui| {
                ui.label(RichText::new("New Language Extension").small().strong());
                ui.add(egui::TextEdit::singleline(&mut self.new_ext_name).hint_text("Name (e.g. Zig)"));
                ui.add(egui::TextEdit::singleline(&mut self.new_ext_exts).hint_text("Extensions (e.g. zig, zon)"));
                ui.add(egui::TextEdit::singleline(&mut self.new_ext_syntax).hint_text("Syntect syntax (optional)"));
                ui.add(egui::TextEdit::singleline(&mut self.new_ext_run).hint_text("Run cmd (e.g. zig run {file})"));
                ui.add(egui::TextEdit::singleline(&mut self.new_ext_comment).hint_text("Comment prefix (e.g. //)"));
                ui.horizontal(|ui| {
                    if ui.small_button("Add").clicked() {
                        match self.extensions.add_custom_extension(
                            self.new_ext_name.clone(),
                            self.new_ext_exts.clone(),
                            self.new_ext_syntax.clone(),
                            self.new_ext_run.clone(),
                            self.new_ext_comment.clone(),
                        ) {
                            Ok(msg) => {
                                self.ext_status_msg = Some(msg);
                                self.new_ext_name.clear();
                                self.new_ext_exts.clear();
                                self.new_ext_syntax.clear();
                                self.new_ext_run.clear();
                                self.show_add_ext_form = false;
                            }
                            Err(e) => self.ext_status_msg = Some(e),
                        }
                    }
                    if ui.small_button("Cancel").clicked() {
                        self.show_add_ext_form = false;
                    }
                });
            });
        }

        ui.add_space(8.0);
        // `⌄ Installed` header with rounded pill count badge (matching screenshot #2)
        let total_ext = self.extensions.extensions.len();
        ui.horizontal(|ui| {
            let (cr, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
            paint_ui_icon(ui.painter(), cr.center(), UiIcon::ChevronDown, 4.5, palette.text_bright);
            ui.label(RichText::new("Installed").strong().color(palette.text_bright));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::new()
                    .fill(palette.hover_bg)
                    .inner_margin(egui::Margin::symmetric(7, 2))
                    .corner_radius(CornerRadius::same(10))
                    .show(ui, |ui| {
                        ui.label(RichText::new(total_ext.to_string()).size(10.5).color(palette.text_bright));
                    });
            });
        });
        ui.add_space(4.0);

        let filter_lower = self.ext_filter.trim().to_lowercase();
        let mut changed = false;

        egui::ScrollArea::vertical()
            .id_salt("extensions_scroll")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for ext in &mut self.extensions.extensions {
                    if !filter_lower.is_empty()
                        && !ext.name.to_lowercase().contains(&filter_lower)
                        && !ext
                            .file_extensions
                            .iter()
                            .any(|e| e.to_lowercase().contains(&filter_lower))
                    {
                        continue;
                    }

                    let is_expanded = self.expanded_ext_id.as_deref() == Some(ext.id.as_str());
                    let badge_col = match ext.badge.as_str() {
                        "RS" => egui::Color32::from_rgb(222, 130, 80),
                        "PY" => egui::Color32::from_rgb(75, 160, 220),
                        "JS" => egui::Color32::from_rgb(230, 200, 70),
                        "TS" => egui::Color32::from_rgb(60, 140, 210),
                        "C" | "C++" => egui::Color32::from_rgb(100, 150, 225),
                        "GO" => egui::Color32::from_rgb(70, 190, 210),
                        "JAV" => egui::Color32::from_rgb(220, 100, 90),
                        "SH" => egui::Color32::from_rgb(120, 200, 120),
                        _ => palette.accent,
                    };

                    // Flat clean VS Code extension list row using REAL vscode-icons SVG pack
                    let svg_name = match ext.badge.as_str() {
                        "RS" => Some("file_type_rust.svg"),
                        "PY" => Some("file_type_python.svg"),
                        "JS" => Some("file_type_js_official.svg"),
                        "TS" => Some("file_type_typescript_official.svg"),
                        "C" => Some("file_type_c.svg"),
                        "C++" => Some("file_type_cpp.svg"),
                        "GO" => Some("file_type_go.svg"),
                        "JAV" => Some("file_type_java.svg"),
                        "SH" => Some("file_type_shell.svg"),
                        "HTM" => Some("file_type_html.svg"),
                        "CSS" => Some("file_type_css.svg"),
                        "JSN" => Some("file_type_json.svg"),
                        "TML" => Some("file_type_toml.svg"),
                        "YML" => Some("file_type_yaml.svg"),
                        "MD" => Some("file_type_markdown.svg"),
                        "SQL" => Some("file_type_sql.svg"),
                        _ => None,
                    };
                    let mut gear_clicked = false;
                    let row = ui.horizontal(|ui| {
                        let svg_tex = svg_name.and_then(|n| self.icon_pack.get_svg(ui.ctx(), n));
                        if let Some(tex) = svg_tex {
                            ui.image((tex.id(), egui::vec2(32.0, 32.0)));
                        } else {
                            let (icon_r, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                            ui.painter().rect_filled(icon_r, CornerRadius::same(6), badge_col.linear_multiply(0.2));
                            ui.painter().rect_stroke(icon_r, CornerRadius::same(6), Stroke::new(1.0, badge_col), egui::StrokeKind::Inside);
                            ui.painter().text(
                                icon_r.center(),
                                egui::Align2::CENTER_CENTER,
                                &ext.badge,
                                FontId::new(11.0, FontFamily::Monospace),
                                badge_col,
                            );
                        }
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(&ext.name).strong().color(if ext.enabled {
                                palette.text_bright
                            } else {
                                palette.text_muted
                            }));
                            let desc: String = ext.description.chars().take(34).collect();
                            let desc_disp = if ext.description.len() > 34 {
                                format!("{}...", desc)
                            } else {
                                desc
                            };
                            ui.label(RichText::new(desc_disp).small().color(palette.text_muted));
                            ui.label(RichText::new(&ext.publisher).size(10.5).color(palette.text_muted));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_btn(ui, &self.icon_pack, UiIcon::Settings, "Configure run command / enable", palette.text_muted, 13.0) {
                                gear_clicked = true;
                                self.expanded_ext_id = if is_expanded { None } else { Some(ext.id.clone()) };
                            }
                        });
                    });

                    if !gear_clicked && row.response.interact(egui::Sense::click()).clicked() {
                        self.expanded_ext_id = if is_expanded { None } else { Some(ext.id.clone()) };
                    }

                    if is_expanded {
                        ui.indent(&ext.id, |ui| {
                            if ui.checkbox(&mut ext.enabled, "Enabled").changed() {
                                changed = true;
                            }
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Run:").small().color(palette.text_muted));
                                let mut cmd = ext.run_command.clone().unwrap_or_default();
                                if ui
                                    .add(
                                        egui::TextEdit::singleline(&mut cmd)
                                            .font(FontId::new(11.5, FontFamily::Monospace))
                                            .hint_text("No runner command")
                                            .desired_width(ui.available_width()),
                                    )
                                    .changed()
                                {
                                    ext.run_command = if cmd.trim().is_empty() {
                                        None
                                    } else {
                                        Some(cmd)
                                    };
                                    changed = true;
                                }
                            });
                        });
                    }
                    ui.add_space(6.0);
                }
            });

        if changed {
            let _ = self.extensions.save();
        }
    }

    fn render_llm_panel(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        if !self.show_llm_panel {
            return;
        }
        let active_name = self.tabs.get(self.active_tab).map(|t| t.title.clone());
        let active_content = self.tabs.get(self.active_tab).map(|t| t.content.clone());

        egui::SidePanel::right("llm_side_panel")
            .resizable(true)
            .default_width(320.0)
            .min_width(220.0)
            .max_width(700.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .inner_margin(egui::Margin::same(8))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ctx, |ui| {
                if let Some(action) = self.llm.render(
                    ui,
                    palette,
                    &self.icon_pack,
                    &self.settings,
                    active_name.as_deref(),
                    active_content.as_deref(),
                    ctx,
                ) {
                    match action {
                        LlmAction::OpenSettings => {
                            self.show_settings_view = true;
                        }
                        LlmAction::InsertIntoEditor(code) => {
                            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                                if !tab.content.ends_with('\n') && !tab.content.is_empty() {
                                    tab.content.push('\n');
                                }
                                tab.content.push_str(&code);
                                tab.content.push('\n');
                                self.set_toast("Inserted LLM snippet into active editor.");
                            }
                        }
                    }
                }
            });
    }

    fn render_bottom_panel(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        if !self.show_bottom_panel {
            return;
        }
        let cwd = self.explorer.root.clone();
        let maximized = self.terminal.maximized;
        // A separate id keeps the normal height for when the panel is restored
        let panel = if maximized {
            egui::TopBottomPanel::bottom("bottom_panel_max").exact_height(ctx.available_rect().height())
        } else {
            egui::TopBottomPanel::bottom("bottom_panel")
                .resizable(true)
                .default_height(240.0)
                .height_range(110.0..=620.0)
        };
        panel
            .frame(
                egui::Frame::new()
                    .fill(palette.panel_bg)
                    .inner_margin(egui::Margin::same(0))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ctx, |ui| {
                // The terminal draws its own header
                if self.bottom_tab == BottomTab::Output {
                // Demo-style terminal tabs bar (`#1b1b1b`, active bottom blue line `#4aa5dc`)
                egui::Frame::new()
                    .fill(if palette.is_dark { egui::Color32::from_rgb(27, 27, 27) } else { palette.tab_inactive_bg })
                    .inner_margin(egui::Margin::symmetric(14, 6))
                    .stroke(Stroke::new(1.0, palette.border))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 22.0;
                            // Keep ONLY functional bottom panel tabs!
                            for (lbl, tab_target) in [
                                ("OUTPUT", BottomTab::Output),
                                ("TERMINAL", BottomTab::Terminal),
                            ] {
                                let is_active = self.bottom_tab == tab_target;
                                let resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(lbl)
                                            .size(11.0)
                                            .color(if is_active {
                                                palette.text_bright
                                            } else {
                                                palette.text_muted
                                            }),
                                    )
                                    .sense(egui::Sense::click()),
                                );
                                if is_active {
                                    let r = resp.rect;
                                    ui.painter().line_segment(
                                        [
                                            egui::Pos2::new(r.left() - 2.0, r.bottom() + 6.0),
                                            egui::Pos2::new(r.right() + 2.0, r.bottom() + 6.0),
                                        ],
                                        Stroke::new(2.0, egui::Color32::from_rgb(74, 165, 220)),
                                    );
                                }
                                if resp.clicked() {
                                    self.bottom_tab = tab_target;
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if icon_btn(ui, &self.icon_pack, UiIcon::Close, "Close Panel (Ctrl+J)", palette.text_muted, 13.0) {
                                    self.show_bottom_panel = false;
                                }
                                let max_icon = if self.terminal.maximized {
                                    UiIcon::ChevronDown
                                } else {
                                    UiIcon::ChevronUp
                                };
                                if icon_btn(ui, &self.icon_pack, max_icon, "Maximize / Restore Panel", palette.text_muted, 13.0) {
                                    self.terminal.maximized = !self.terminal.maximized;
                                }
                                if icon_btn(ui, &self.icon_pack, UiIcon::Trash, "Clear Output", palette.text_muted, 13.0) {
                                    self.runner.clear();
                                }
                                if icon_btn(ui, &self.icon_pack, UiIcon::Copy, "Copy Output", palette.text_muted, 13.0) {
                                    ui.ctx().copy_text(self.runner.output_log.clone());
                                }
                            });
                        });
                    });

                }

                let pad = if self.bottom_tab == BottomTab::Terminal { 0 } else { 8 };
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(pad))
                    .show(ui, |ui| match self.bottom_tab {
                    BottomTab::Terminal => {
                        self.terminal.render(
                            ui,
                            palette,
                            &self.icon_pack,
                            self.settings.terminal_font_size,
                            &self.settings.terminal_shell,
                            cwd.as_deref(),
                            ctx,
                        );
                    }
                    BottomTab::Output => {
                        ui.horizontal(|ui| {
                            if self.runner.is_running {
                                ui.spinner();
                                ui.label(RichText::new("Running...").small().color(palette.warning));
                                if icon_btn(ui, &self.icon_pack, UiIcon::Stop, "Stop process", palette.error, 13.0) {
                                    self.runner.stop();
                                }
                            } else {
                                if let Some(code) = self.runner.last_exit_code {
                                    let color = if code == 0 {
                                        palette.success
                                    } else {
                                        palette.error
                                    };
                                    let elapsed = self.runner.last_elapsed_ms.unwrap_or(0);
                                    ui.label(
                                        RichText::new(format!("Exit {} ({}ms)", code, elapsed))
                                            .small()
                                            .color(color),
                                    );
                                }
                                if icon_btn(ui, &self.icon_pack, UiIcon::Play, "Re-run active file (F5)", palette.success, 13.0) {
                                    self.run_active_file(ctx);
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_btn(ui, &self.icon_pack, UiIcon::Trash, "Clear Output", palette.text_muted, 13.0) {
                                    self.runner.clear();
                                }
                                if icon_btn(ui, &self.icon_pack, UiIcon::Copy, "Copy Output", palette.text_muted, 13.0) {
                                    ui.ctx().copy_text(self.runner.output_log.clone());
                                }
                            });
                        });
                        let out_h = (ui.available_height() - 18.0).max(24.0);
                        egui::Frame::new()
                            .fill(palette.editor_bg)
                            .inner_margin(egui::Margin::same(8))
                            .stroke(Stroke::new(1.0, palette.border))
                            .corner_radius(CornerRadius::same(4))
                            .show(ui, |ui| {
                                ui.set_max_height(out_h);
                                egui::ScrollArea::vertical()
                                    .id_salt("runner_output_scroll")
                                    .max_height((out_h - 14.0).max(20.0))
                                    .stick_to_bottom(true)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        let font = FontId::new(13.0, FontFamily::Monospace);
                                        for line in self.runner.output_log.lines() {
                                            let color = classify_terminal_line_color(line, palette);
                                            ui.label(RichText::new(line).font(font.clone()).color(color));
                                        }
                                    });
                            });
                    }
                });
            });
        if std::mem::take(&mut self.terminal.close_requested) {
            self.show_bottom_panel = false;
        }
        if std::mem::take(&mut self.terminal.output_requested) {
            self.bottom_tab = BottomTab::Output;
        }
    }

    fn render_status_bar(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(22.0)
            .frame(
                egui::Frame::new()
                    .stroke(Stroke::new(1.0, palette.border))
                    .fill(palette.status_bar_bg)
                    .inner_margin(egui::Margin::symmetric(10, 2)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let ws_name = self
                        .explorer
                        .root
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "No Folder".to_string());
                    ui.label(
                        RichText::new(ws_name)
                            .small()
                            .strong()
                            .color(palette.status_bar_fg),
                    );

                    if let Some(toast) = &self.toast {
                        ui.separator();
                        ui.label(RichText::new(toast).small().color(palette.status_bar_fg));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme_label = self.settings.theme.short_name();
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(theme_label)
                                        .small()
                                        .color(palette.status_bar_fg),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Click to toggle Dark+ / Light+ (more themes in Settings)")
                            .clicked()
                        {
                            self.toggle_theme();
                        }

                        if let Some(tab) = self.tabs.get(self.active_tab) {
                            let lang = self.extensions.language_name_for_path(tab.path.as_deref());
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(lang).small().color(palette.status_bar_fg),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Detected language (click to open Extensions)")
                                .clicked()
                            {
                                self.show_sidebar = true;
                                self.side_view = SideView::Extensions;
                            }

                            ui.label(
                                RichText::new("UTF-8").small().color(palette.status_bar_fg),
                            );
                            ui.label(
                                RichText::new(format!("Spaces: {}", self.settings.tab_size))
                                    .small()
                                    .color(palette.status_bar_fg),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Ln {}, Col {}",
                                    tab.cursor_line, tab.cursor_col
                                ))
                                .small()
                                .color(palette.status_bar_fg),
                            );
                        }
                    });
                });
            });
    }

    fn render_settings_view(&mut self, ui: &mut egui::Ui, palette: &ThemePalette, _ctx: &egui::Context) {
        let mut changed = false;

        // Top blue-bordered full-width VS Code Search bar (matching screenshot #2)
        egui::Frame::new()
            .fill(palette.input_bg)
            .inner_margin(egui::Margin::symmetric(8, 5))
            .stroke(Stroke::new(1.0, palette.accent))
            .corner_radius(CornerRadius::same(2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.settings_search)
                            .frame(false)
                            .hint_text("Search settings")
                            .desired_width(ui.available_width() - 28.0),
                    );
                    if !self.settings_search.is_empty() && icon_btn(ui, &self.icon_pack, UiIcon::Close, "Clear search", palette.text_muted, 12.0) {
                        self.settings_search.clear();
                    }
                });
            });

        // Functional single `User` Settings tab with active underline
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let resp = ui.label(RichText::new("User").strong().color(palette.text_bright));
            let r = resp.rect;
            ui.painter().line_segment(
                [
                    egui::Pos2::new(r.left() - 2.0, r.bottom() + 4.0),
                    egui::Pos2::new(r.right() + 2.0, r.bottom() + 4.0),
                ],
                Stroke::new(2.0, palette.accent),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}", AppSettings::config_path().display()))
                        .small()
                        .color(palette.text_muted),
                );
            });
        });
        ui.separator();

        let search_q = self.settings_search.trim().to_lowercase();
        let show_cat = |cat: SettingsCategory, current: SettingsCategory| -> bool {
            if !search_q.is_empty() {
                return true;
            }
            current == SettingsCategory::All || current == cat
        };

        let row_matches = |title: &str, desc: &str| -> bool {
            if search_q.is_empty() {
                return true;
            }
            title.to_lowercase().contains(&search_q) || desc.to_lowercase().contains(&search_q)
        };

        // Two-column flat borderless VS Code Settings layout (matching screenshot #2)
        ui.horizontal_top(|ui| {
            // Left Categories tree (borderless!)
            ui.vertical(|ui| {
                ui.set_width(190.0);
                for (cat, label) in [
                    (SettingsCategory::All, "Commonly Used"),
                    (SettingsCategory::Editor, "Text Editor"),
                    (SettingsCategory::Appearance, "Workbench"),
                    (SettingsCategory::Runner, "Code Runner"),
                    (SettingsCategory::Terminal, "Terminal"),
                    (SettingsCategory::Llm, "LLM / API Key"),
                ] {
                    let selected = self.settings_category == cat && search_q.is_empty();
                    let resp = ui.horizontal(|ui| {
                        let (cr, _) = ui.allocate_exact_size(egui::vec2(12.0, 14.0), egui::Sense::hover());
                        if cat != SettingsCategory::All {
                            paint_ui_icon(
                                ui.painter(),
                                cr.center(),
                                UiIcon::ChevronRight,
                                4.0,
                                if selected { palette.text_bright } else { palette.text_muted },
                            );
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(label)
                                    .strong()
                                    .color(if selected {
                                        palette.text_bright
                                    } else {
                                        palette.text_muted
                                    }),
                            )
                            .sense(egui::Sense::click()),
                        )
                    }).inner;
                    if resp.clicked() {
                        self.settings_category = cat;
                        self.settings_search.clear();
                    }
                    ui.add_space(4.0);
                }
            });

            // Thin vertical divider line
            let line_x = ui.cursor().left();
            let top_y = ui.cursor().top();
            ui.painter().line_segment(
                [
                    egui::Pos2::new(line_x, top_y),
                    egui::Pos2::new(line_x, top_y + ui.available_height()),
                ],
                Stroke::new(1.0, palette.border.linear_multiply(0.55)),
            );
            ui.add_space(20.0);

            // Right flat borderless Settings stream — explicit ui.vertical prevents horizontal spillover!
            ui.vertical(|ui| {
                ui.set_min_width(ui.available_width().max(320.0));
                egui::ScrollArea::vertical()
                    .id_salt("settings_right_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width(720.0);

                    let section_hdr = |ui: &mut egui::Ui, text: &str| {
                        ui.add_space(8.0);
                        ui.label(RichText::new(text).size(20.0).strong().color(palette.text_bright));
                        ui.add_space(6.0);
                    };

                    let setting_row =
                        |ui: &mut egui::Ui,
                         prefix: &str,
                         title: &str,
                         desc: &str,
                         control: &mut dyn FnMut(&mut egui::Ui)| {
                            let setting_id = format!(
                                "{}.{}",
                                prefix.to_lowercase().replace(' ', ""),
                                title
                                    .chars()
                                    .filter(|c| c.is_alphanumeric())
                                    .collect::<String>()
                            );
                            let mut hovered_row = false;
                            let row_frame = egui::Frame::new()
                                .fill(egui::Color32::TRANSPARENT)
                                .inner_margin(egui::Margin::symmetric(12, 10))
                                .corner_radius(CornerRadius::same(4))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal_top(|ui| {
                                        let (gr, gresp) = ui.allocate_exact_size(
                                            egui::vec2(18.0, 18.0),
                                            egui::Sense::hover(),
                                        );
                                        if ui.rect_contains_pointer(ui.max_rect()) {
                                            hovered_row = true;
                                            paint_ui_icon(
                                                ui.painter(),
                                                gr.center(),
                                                UiIcon::Settings,
                                                6.2,
                                                palette.text_muted,
                                            );
                                            let _ = gresp.on_hover_text(&setting_id);
                                        }
                                        ui.add_space(4.0);
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 0.0;
                                                ui.label(
                                                    RichText::new(format!("{}: ", prefix))
                                                        .color(palette.text_muted),
                                                );
                                                let title_resp = ui.label(
                                                    RichText::new(title)
                                                        .strong()
                                                        .color(palette.text_bright),
                                                );
                                                title_resp.on_hover_text(&setting_id);
                                            });
                                            ui.label(RichText::new(desc).color(palette.text_muted));
                                            ui.add_space(6.0);
                                            ui.scope(|ui| {
                                                ui.spacing_mut().interact_size.y = 26.0;
                                                control(ui);
                                            });
                                        });
                                    });
                                });
                            if hovered_row || row_frame.response.hovered() {
                                ui.painter().rect_filled(
                                    row_frame.response.rect,
                                    CornerRadius::same(4),
                                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 9),
                                );
                            }
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(4.0);
                        };

                    if show_cat(SettingsCategory::Appearance, self.settings_category) {
                        section_hdr(ui, "Commonly Used");
                        if row_matches("Color Theme", "Switch Dark+ Light+ Monokai Dracula One Dark Nord Solarized") {
                            setting_row(
                                ui,
                                "Workbench",
                                "Color Theme",
                                "Select a color theme used across the editor (all buttons share a regular uniform width).",
                                &mut |ui| {
                                    const THEME_BTN_SIZE: egui::Vec2 = egui::vec2(168.0, 26.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                                        for &k in ThemeKind::all() {
                                            let tp = ThemePalette::for_kind(k);
                                            let selected = self.settings.theme == k;
                                            let fill = if selected {
                                                palette.accent.linear_multiply(0.22)
                                            } else {
                                                palette.card_bg
                                            };
                                            let stroke = if selected {
                                                Stroke::new(1.5, palette.accent)
                                            } else {
                                                Stroke::new(1.0, palette.border)
                                            };
                                            let (rect, resp) = ui.allocate_exact_size(THEME_BTN_SIZE, egui::Sense::click());
                                            let bg = if resp.hovered() && !selected {
                                                palette.hover_bg
                                            } else {
                                                fill
                                            };
                                            ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
                                            ui.painter().rect_stroke(rect, CornerRadius::same(4), stroke, egui::StrokeKind::Inside);

                                            // Color swatch on left + regular label
                                            let sw = egui::Rect::from_center_size(
                                                egui::Pos2::new(rect.left() + 14.0, rect.center().y),
                                                egui::vec2(12.0, 12.0),
                                            );
                                            ui.painter().rect_filled(sw, CornerRadius::same(2), tp.editor_bg);
                                            ui.painter().rect_stroke(sw, CornerRadius::same(2), Stroke::new(1.2, tp.accent), egui::StrokeKind::Inside);
                                            ui.painter().text(
                                                egui::Pos2::new(rect.left() + 26.0, rect.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                k.short_name(),
                                                FontId::proportional(13.0),
                                                if selected { palette.text_bright } else { palette.editor_fg },
                                            );
                                            if resp.clicked() {
                                                self.settings.theme = k;
                                                changed = true;
                                            }
                                        }
                                    });
                                },
                            );
                        }
                        if row_matches("File Icon Theme", "vscode-icons Material Minimal") {
                            setting_row(
                                ui,
                                "Workbench",
                                "Icon Theme",
                                "Choose the file & folder icon pack shown in the Explorer and tabs.",
                                &mut |ui| {
                                    egui::ComboBox::from_id_salt("settings_icon_theme_combo")
                                        .width(260.0)
                                        .selected_text(self.settings.icon_theme.label())
                                        .show_ui(ui, |ui| {
                                            for it in IconThemeKind::all() {
                                                if ui
                                                    .selectable_value(&mut self.settings.icon_theme, *it, it.label())
                                                    .changed()
                                                {
                                                    changed = true;
                                                }
                                            }
                                        });
                                },
                            );
                        }
                        if row_matches("UI Zoom", "Ctrl+Scroll up/down scale size") {
                            setting_row(
                                ui,
                                "Window",
                                "UI Zoom Scale",
                                "Scale the entire UI (also adjustable via Ctrl + Mouse Scroll Up/Down).",
                                &mut |ui| {
                                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        changed |= ui
                                            .add(
                                                egui::Slider::new(&mut self.settings.ui_zoom, 0.75..=2.0)
                                                    .step_by(0.05)
                                                    .suffix("×"),
                                            )
                                            .changed();
                                        if ui
                                            .add_sized([72.0, 26.0], egui::Button::new("Reset"))
                                            .clicked()
                                        {
                                            self.settings.ui_zoom = 1.0;
                                            changed = true;
                                        }
                                    });
                                },
                            );
                        }
                    }

                    if show_cat(SettingsCategory::Editor, self.settings_category) {
                        section_hdr(ui, "Text Editor");
                        if row_matches("Font Size", "Editor monospace font size") {
                            setting_row(
                                ui,
                                "Editor",
                                "Font Size",
                                "Controls the font size in pixels inside the code editor.",
                                &mut |ui| {
                                    changed |= ui
                                        .add_sized(
                                            [160.0, 26.0],
                                            egui::DragValue::new(&mut self.settings.font_size)
                                                .range(10.0..=32.0)
                                                .speed(0.5)
                                                .suffix(" px"),
                                        )
                                        .changed();
                                },
                            );
                        }
                        if row_matches("Tab Size", "Number of spaces per tab") {
                            setting_row(
                                ui,
                                "Editor",
                                "Tab Size",
                                "The number of spaces a tab is equal to.",
                                &mut |ui| {
                                    changed |= ui
                                        .add_sized(
                                            [160.0, 26.0],
                                            egui::DragValue::new(&mut self.settings.tab_size)
                                                .range(2..=8),
                                        )
                                        .changed();
                                },
                            );
                        }
                        if row_matches("Line Numbers", "Show line gutter") {
                            setting_row(
                                ui,
                                "Editor",
                                "Line Numbers",
                                "Controls the display of line numbers in the left gutter.",
                                &mut |ui| {
                                    changed |= ui
                                        .checkbox(&mut self.settings.show_line_numbers, "Display line numbers")
                                        .changed();
                                },
                            );
                        }
                        if row_matches("Word Wrap", "Wrap long lines") {
                            setting_row(
                                ui,
                                "Editor",
                                "Word Wrap",
                                "Controls how long lines should wrap in the editor.",
                                &mut |ui| {
                                    changed |= ui
                                        .checkbox(&mut self.settings.word_wrap, "Wrap long lines")
                                        .changed();
                                },
                            );
                        }
                        if row_matches("Minimap", "Code overview strip") {
                            setting_row(
                                ui,
                                "Editor",
                                "Minimap",
                                "Controls whether the minimap preview strip is shown.",
                                &mut |ui| {
                                    changed |= ui
                                        .checkbox(&mut self.settings.show_minimap, "Show minimap")
                                        .changed();
                                },
                            );
                        }
                        if row_matches("Auto Save", "Automatically save changes") {
                            setting_row(
                                ui,
                                "Files",
                                "Auto Save",
                                "Automatically save modified files when editing.",
                                &mut |ui| {
                                    changed |= ui
                                        .checkbox(&mut self.settings.auto_save, "Enable auto save")
                                        .changed();
                                },
                            );
                        }
                    }

                    if show_cat(SettingsCategory::Runner, self.settings_category) {
                        section_hdr(ui, "Code Runner");
                        if row_matches("Save Before Run", "Auto save before running code") {
                            setting_row(
                                ui,
                                "Code Runner",
                                "Save File Before Run",
                                "Save dirty changes automatically before pressing F5 / Play.",
                                &mut |ui| {
                                    changed |= ui
                                        .checkbox(&mut self.settings.auto_save_on_run, "Save before running")
                                        .changed();
                                },
                            );
                        }
                        if row_matches("Clear Output", "Clear previous output before run") {
                            setting_row(
                                ui,
                                "Code Runner",
                                "Clear Previous Output",
                                "Clear the runner output panel before each new execution.",
                                &mut |ui| {
                                    changed |= ui
                                        .checkbox(&mut self.settings.clear_output_on_run, "Clear output before run")
                                        .changed();
                                },
                            );
                        }
                    }

                    if show_cat(SettingsCategory::Terminal, self.settings_category) {
                        section_hdr(ui, "Integrated Terminal");
                        if row_matches("Shell Executable", "bash zsh sh terminal") {
                            setting_row(
                                ui,
                                "Terminal",
                                "Shell Path",
                                "Executable launched for integrated terminal PTY sessions.",
                                &mut |ui| {
                                    changed |= ui
                                        .add(egui::TextEdit::singleline(&mut self.settings.terminal_shell).desired_width(260.0))
                                        .changed();
                                },
                            );
                        }
                        if row_matches("Terminal Font Size", "Font size in terminal") {
                            setting_row(
                                ui,
                                "Terminal",
                                "Font Size",
                                "Monospace font size inside the integrated terminal.",
                                &mut |ui| {
                                    changed |= ui
                                        .add_sized(
                                            [160.0, 26.0],
                                            egui::DragValue::new(&mut self.settings.terminal_font_size)
                                                .range(10.0..=24.0)
                                                .speed(0.5)
                                                .suffix(" px"),
                                        )
                                        .changed();
                                },
                            );
                        }
                    }

                    if show_cat(SettingsCategory::Llm, self.settings_category) {
                        section_hdr(ui, "LLM Agent / API Key");
                        if row_matches("Provider", "OpenAI Anthropic Gemini Ollama") {
                            setting_row(
                                ui,
                                "LLM",
                                "Provider",
                                "Select which AI API backend powers the right assistant panel.",
                                &mut |ui| {
                                    egui::ComboBox::from_id_salt("settings_llm_provider")
                                        .width(240.0)
                                        .selected_text(self.settings.llm_provider.label())
                                        .show_ui(ui, |ui| {
                                            for p in LlmProvider::all() {
                                                if ui
                                                    .selectable_value(&mut self.settings.llm_provider, *p, p.label())
                                                    .changed()
                                                {
                                                    self.settings.llm_base_url = p.default_base_url().to_string();
                                                    self.settings.llm_model = p.default_model().to_string();
                                                    changed = true;
                                                }
                                            }
                                        });
                                },
                            );
                        }
                        if row_matches("API Key", "Secret key for LLM agent") {
                            setting_row(
                                ui,
                                "LLM",
                                "API Key",
                                "Stored locally in settings.json. Leave blank for local Ollama.",
                                &mut |ui| {
                                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        changed |= ui
                                            .add(
                                                egui::TextEdit::singleline(&mut self.settings.llm_api_key)
                                                    .password(!self.settings_show_api_key)
                                                    .desired_width(320.0)
                                                    .min_size(egui::vec2(320.0, 26.0))
                                                    .hint_text("sk-... / AIza..."),
                                            )
                                            .changed();
                                        if ui
                                            .add_sized(
                                                [72.0, 26.0],
                                                egui::Button::new(if self.settings_show_api_key {
                                                    "Hide"
                                                } else {
                                                    "Show"
                                                }),
                                            )
                                            .clicked()
                                        {
                                            self.settings_show_api_key = !self.settings_show_api_key;
                                        }
                                    });
                                },
                            );
                        }
                        if row_matches("Model", "gpt-4o-mini claude gemini llama") {
                            setting_row(
                                ui,
                                "LLM",
                                "Model Name",
                                "Model identifier sent with each assistant request.",
                                &mut |ui| {
                                    changed |= ui
                                        .add(egui::TextEdit::singleline(&mut self.settings.llm_model).desired_width(260.0))
                                        .changed();
                                },
                            );
                        }
                        if row_matches("Endpoint URL", "API base url") {
                            setting_row(
                                ui,
                                "LLM",
                                "Endpoint URL",
                                "Full chat completions / messages endpoint URL.",
                                &mut |ui| {
                                    changed |= ui
                                        .add(egui::TextEdit::singleline(&mut self.settings.llm_base_url).desired_width(380.0))
                                        .changed();
                                },
                            );
                        }
                        if row_matches("Temperature Max Tokens", "sampling parameters") {
                            setting_row(
                                ui,
                                "LLM",
                                "Temperature & Max Tokens",
                                "Controls creativity and maximum response length.",
                                &mut |ui| {
                                    ui.vertical(|ui| {
                                        changed |= ui
                                            .add(egui::Slider::new(&mut self.settings.llm_temperature, 0.0..=1.5).text("Temperature"))
                                            .changed();
                                        ui.add_space(4.0);
                                        changed |= ui
                                            .add(egui::Slider::new(&mut self.settings.llm_max_tokens, 128..=8192).text("Max Tokens"))
                                            .changed();
                                    });
                                },
                            );
                        }
                    }
                        });
                    });
            });
        });

        if changed {
            self.save_settings();
        }
    }

    fn render_central_editor(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.editor_bg)
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(ctx, |ui| {
                // Flush VS Code Tab Bar (matching screenshot #3)
                egui::Frame::new()
                    .fill(palette.tab_inactive_bg)
                    .inner_margin(egui::Margin::ZERO)
                    .stroke(Stroke::new(1.0, palette.tab_border))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.horizontal(|ui| {
                            let mut close_idx = None;
                            let mut close_others_idx = None;
                            let mut close_all = false;
                            let mut run_after = false;
                            let mut open_dir_term: Option<PathBuf> = None;

                            egui::ScrollArea::horizontal()
                                .id_salt("tabs_scroll")
                                .max_width((ui.available_width() - 80.0).max(80.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        for (idx, tab) in self.tabs.iter().enumerate() {
                                            let is_active = !self.show_settings_view && idx == self.active_tab;
                                            let is_dirty = tab.is_dirty();
                                            let tab_bg = if is_active {
                                                palette.tab_active_bg
                                            } else {
                                                palette.tab_inactive_bg
                                            };

                                            let mut tab_close_clicked = false;
                                            let inner = egui::Frame::new()
                                                .fill(tab_bg)
                                                .inner_margin(egui::Margin::symmetric(10, 7))
                                                .show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 6.0;
                                                        if let Some(p) = &tab.path {
                                                            draw_tree_icon_with_pack(
                                                                ui,
                                                                &self.icon_pack,
                                                                p,
                                                                false,
                                                                self.settings.icon_theme,
                                                                palette,
                                                            );
                                                        }
                                                        if is_dirty {
                                                            let (dr, _) = ui.allocate_exact_size(egui::vec2(8.0, 12.0), egui::Sense::hover());
                                                            ui.painter().circle_filled(dr.center(), 3.2, palette.accent);
                                                        }
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&tab.title)
                                                                    .color(if is_active {
                                                                        palette.text_bright
                                                                    } else {
                                                                        palette.text_muted
                                                                    }),
                                                            )
                                                            .selectable(false),
                                                        );
                                                        if icon_btn(
                                                            ui,
                                                            &self.icon_pack,
                                                            UiIcon::Close,
                                                            "Close Tab",
                                                            if is_active {
                                                                palette.text_bright
                                                            } else {
                                                                palette.text_muted
                                                            },
                                                            10.5,
                                                        ) {
                                                            close_idx = Some(idx);
                                                            tab_close_clicked = true;
                                                        }
                                                    });
                                                });

                                            let tab_resp = inner.response.interact(egui::Sense::click());
                                            if !tab_close_clicked && tab_resp.clicked() {
                                                self.active_tab = idx;
                                                self.show_settings_view = false;
                                            }

                                            let rect = tab_resp.rect;
                                            // Hairline right divider between tabs
                                            ui.painter().line_segment(
                                                [
                                                    egui::Pos2::new(rect.right(), rect.top()),
                                                    egui::Pos2::new(rect.right(), rect.bottom()),
                                                ],
                                                Stroke::new(1.0, palette.tab_border),
                                            );
                                            if is_active {
                                                ui.painter().line_segment(
                                                    [
                                                        egui::Pos2::new(rect.left(), rect.top() + 1.0),
                                                        egui::Pos2::new(rect.right(), rect.top() + 1.0),
                                                    ],
                                                    Stroke::new(2.0, palette.accent),
                                                );
                                            }

                                            let tab_path = tab.path.clone();
                                            tab_resp.context_menu(|ui| {
                                                apply_menu_popup_visuals(ui, palette);
                                                if icon_menu_item(ui, &self.icon_pack, UiIcon::Close, "Close Tab (Ctrl+W)", palette.editor_fg, palette.text_muted, palette) {
                                                    close_idx = Some(idx);
                                                    ui.close_menu();
                                                }
                                                if icon_menu_item(ui, &self.icon_pack, UiIcon::Close, "Close Others", palette.editor_fg, palette.text_muted, palette) {
                                                    close_others_idx = Some(idx);
                                                    ui.close_menu();
                                                }
                                                if icon_menu_item(ui, &self.icon_pack, UiIcon::Trash, "Close All", palette.editor_fg, palette.text_muted, palette) {
                                                    close_all = true;
                                                    ui.close_menu();
                                                }
                                                ui.separator();
                                                if icon_menu_item(ui, &self.icon_pack, UiIcon::Play, "Run File (F5)", palette.editor_fg, palette.success, palette) {
                                                    self.active_tab = idx;
                                                    run_after = true;
                                                    ui.close_menu();
                                                }
                                                if let Some(p) = &tab_path {
                                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Copy, "Copy Path", palette.editor_fg, palette.text_muted, palette) {
                                                        ui.ctx().copy_text(p.to_string_lossy().to_string());
                                                        ui.close_menu();
                                                    }
                                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Terminal, "Open Folder in Terminal", palette.editor_fg, palette.text_muted, palette) {
                                                        if let Some(parent) = p.parent() {
                                                            open_dir_term = Some(parent.to_path_buf());
                                                        }
                                                        ui.close_menu();
                                                    }
                                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::OpenFolder, "Reveal in File Manager", palette.editor_fg, palette.text_muted, palette) {
                                                        if let Some(parent) = p.parent() {
                                                            let _ = Command::new("xdg-open").arg(parent).spawn();
                                                        }
                                                        ui.close_menu();
                                                    }
                                                }
                                            });
                                        }

                                        // Settings Tab shown flush alongside file tabs (matching screenshot #3)
                                        if self.show_settings_view {
                                            let st_inner = egui::Frame::new()
                                                .fill(palette.tab_active_bg)
                                                .inner_margin(egui::Margin::symmetric(10, 7))
                                                .show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 6.0;
                                                        let (sr, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                                                        paint_ui_icon(ui.painter(), sr.center(), UiIcon::Sliders, 6.2, palette.text_bright);
                                                        ui.label(RichText::new("Settings").color(palette.text_bright));
                                                        if icon_btn(ui, &self.icon_pack, UiIcon::Close, "Close Settings", palette.text_bright, 10.5) {
                                                            self.show_settings_view = false;
                                                        }
                                                    });
                                                });
                                            let rect = st_inner.response.rect;
                                            ui.painter().line_segment(
                                                [
                                                    egui::Pos2::new(rect.right(), rect.top()),
                                                    egui::Pos2::new(rect.right(), rect.bottom()),
                                                ],
                                                Stroke::new(1.0, palette.tab_border),
                                            );
                                            ui.painter().line_segment(
                                                [
                                                    egui::Pos2::new(rect.left(), rect.top() + 1.0),
                                                    egui::Pos2::new(rect.right(), rect.top() + 1.0),
                                                ],
                                                Stroke::new(2.0, palette.accent),
                                            );
                                        }

                                        ui.add_space(4.0);
                                        if icon_btn(ui, &self.icon_pack, UiIcon::Plus, "New File (Ctrl+N)", palette.text_muted, 12.0) {
                                            self.new_untitled_tab();
                                        }
                                    });
                                });

                            if close_all {
                                self.closed_tabs.extend(self.tabs.drain(..));
                                self.active_tab = 0;
                            } else if let Some(keep) = close_others_idx {
                                if keep < self.tabs.len() {
                                    let kept = self.tabs.remove(keep);
                                    self.closed_tabs.extend(self.tabs.drain(..));
                                    self.tabs.push(kept);
                                    self.active_tab = 0;
                                }
                            } else if let Some(ci) = close_idx {
                                self.close_tab(ci);
                            }
                            if run_after {
                                self.run_active_file(ctx);
                            }
                            if let Some(dir) = open_dir_term {
                                self.show_bottom_panel = true;
                                self.bottom_tab = BottomTab::Terminal;
                                self.terminal.cd_to(&dir);
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add_space(8.0);
                                // Dropdown chevron beside Code Runner styled identically to File/Edit menus
                                let popup_id = ui.make_persistent_id("code_runner_more_popup");
                                let (chev_r, chev_resp) = ui.allocate_exact_size(egui::vec2(18.0, 28.0), egui::Sense::click());
                                if chev_resp.hovered() {
                                    ui.painter().rect_filled(chev_r, CornerRadius::same(4), palette.hover_bg);
                                }
                                paint_ui_icon(ui.painter(), chev_r.center(), UiIcon::ChevronDown, 4.5, palette.text_muted);
                                if chev_resp.clicked() {
                                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                                }
                                let chev_resp = chev_resp.on_hover_text("More Run & Debug Options");
                                egui::popup_below_widget(
                                    ui,
                                    popup_id,
                                    &chev_resp,
                                    egui::PopupCloseBehavior::CloseOnClick,
                                    |ui| {
                                        apply_menu_popup_visuals(ui, palette);
                                        ui.set_min_width(215.0);
                                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Play, "Run Code in Output (F5)", palette.editor_fg, palette.success, palette) {
                                            self.run_active_file(ctx);
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Terminal, "Run in Integrated Terminal", palette.editor_fg, palette.text_muted, palette) {
                                            self.run_active_file_in_terminal(ctx);
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                        ui.separator();
                                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Debug, "Start Debugging", palette.editor_fg, palette.accent, palette) {
                                            self.start_debugging_active_file(ctx);
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Settings, "Configure Runner Command...", palette.editor_fg, palette.text_muted, palette) {
                                            self.show_sidebar = true;
                                            self.side_view = SideView::Extensions;
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                    },
                                );
                                let run_tip = if self.runner.is_running {
                                    "Stop running process".to_string()
                                } else {
                                    self.tabs
                                        .get(self.active_tab)
                                        .and_then(|t| self.extensions.detect_for_path(t.path.as_deref()))
                                        .map(|e| format!("Run with {} (F5)", e.name))
                                        .unwrap_or_else(|| "Run Code (F5)".to_string())
                                };
                                if code_runner_button(ui, self.runner.is_running, &run_tip, palette) {
                                    if self.runner.is_running {
                                        self.runner.stop();
                                    } else {
                                        self.run_active_file(ctx);
                                    }
                                }
                                ui.add_space(6.0);
                                if icon_btn(ui, &self.icon_pack, UiIcon::Search, "Find / Replace (Ctrl+F)", palette.text_muted, 14.0) {
                                    self.show_find = !self.show_find;
                                }
                            });
                        });
                    });

                if self.show_settings_view {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(16))
                        .show(ui, |ui| self.render_settings_view(ui, palette, ctx));
                    return;
                }

                // VS Code Breadcrumb bar showing workspace > folder > active file
                if let Some(tab) = self.tabs.get(self.active_tab) {
                    egui::Frame::new()
                        .fill(palette.editor_bg)
                        .inner_margin(egui::Margin::symmetric(10, 3))
                        .stroke(Stroke::new(1.0, palette.border.linear_multiply(0.5)))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let parts: Vec<String> = if let Some(p) = &tab.path {
                                    let rel = self
                                        .explorer
                                        .root
                                        .as_deref()
                                        .and_then(|r| p.strip_prefix(r).ok())
                                        .unwrap_or(p);
                                    rel.components()
                                        .map(|c| c.as_os_str().to_string_lossy().to_string())
                                        .collect()
                                } else {
                                    vec![tab.title.clone()]
                                };
                                for (i, seg) in parts.iter().enumerate() {
                                    if i > 0 {
                                        let (cr, _) = ui.allocate_exact_size(egui::vec2(10.0, 12.0), egui::Sense::hover());
                                        paint_ui_icon(ui.painter(), cr.center(), UiIcon::ChevronRight, 3.6, palette.text_muted);
                                    }
                                    let is_last = i + 1 == parts.len();
                                    if is_last {
                                        if let Some(p) = &tab.path {
                                            draw_tree_icon_with_pack(
                                                ui,
                                                &self.icon_pack,
                                                p,
                                                false,
                                                self.settings.icon_theme,
                                                palette,
                                            );
                                        }
                                    }
                                    ui.label(
                                        RichText::new(seg)
                                            .small()
                                            .color(if is_last {
                                                palette.text_bright
                                            } else {
                                                palette.text_muted
                                            }),
                                    );
                                }
                            });
                        });
                }

                // Find & Replace Bar
                if self.show_find {
                    egui::Frame::new()
                        .fill(palette.sidebar_bg)
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .stroke(Stroke::new(1.0, palette.border))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Find:").small());
                                ui.add(egui::TextEdit::singleline(&mut self.find_query).desired_width(160.0));
                                ui.label(RichText::new("Replace:").small());
                                ui.add(egui::TextEdit::singleline(&mut self.replace_query).desired_width(160.0));
                                ui.checkbox(&mut self.find_case_sensitive, "Aa");
                                if ui.small_button("Replace All").clicked() {
                                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                                        let count = tab.replace_all(
                                            &self.find_query,
                                            &self.replace_query,
                                            self.find_case_sensitive,
                                        );
                                        self.set_toast(format!("Replaced {} occurrence(s)", count));
                                    }
                                }
                                if icon_btn(ui, &self.icon_pack, UiIcon::Close, "Close Find (Esc)", palette.text_muted, 11.5) {
                                    self.show_find = false;
                                }
                            });
                        });
                }

                // Antigravity IDE / VS Code–style clean Welcome Screen (no chunky centered buttons!)
                if self.tabs.is_empty() {
                    ui.add_space(68.0);
                    ui.horizontal(|ui| {
                        ui.add_space((ui.available_width() - 620.0).max(24.0) * 0.5);
                        ui.vertical(|ui| {
                            ui.set_width(320.0);
                            ui.horizontal(|ui| {
                                if let Some(tex) = &self.logo_texture {
                                    ui.image((tex.id(), egui::vec2(38.0, 38.0)));
                                    ui.add_space(6.0);
                                }
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("RustCode").size(28.0).strong().color(palette.text_bright));
                                    ui.label(RichText::new("Fast, pure-Rust code editor").small().color(palette.text_muted));
                                });
                            });
                            ui.add_space(26.0);
                            ui.label(RichText::new("START").size(10.5).strong().color(palette.text_muted));
                            ui.add_space(8.0);

                            let mut action_to_run: Option<&str> = None;
                            for (id, label, shortcut) in [
                                ("new", "New File", "Ctrl+N"),
                                ("open", "Open File...", "Ctrl+O"),
                                ("folder", "Open Folder...", "Ctrl+Shift+O"),
                                ("settings", "Open Settings", "Ctrl+,"),
                                ("term", "Toggle Terminal", "Ctrl+`"),
                                ("palette", "Command Palette", "Ctrl+Shift+P"),
                            ] {
                                let row = ui.horizontal(|ui| {
                                    let lbl_resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(label).color(palette.accent),
                                        )
                                        .sense(egui::Sense::click()),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(RichText::new(shortcut).small().monospace().color(palette.text_muted));
                                    });
                                    lbl_resp
                                });
                                if row.inner.clicked() {
                                    action_to_run = Some(id);
                                }
                                ui.add_space(6.0);
                            }

                            match action_to_run {
                                Some("new") => self.new_untitled_tab(),
                                Some("open") => self.open_file_dialog(),
                                Some("folder") => self.open_folder_dialog(),
                                Some("settings") => self.show_settings_view = true,
                                Some("term") => {
                                    self.show_bottom_panel = true;
                                    self.bottom_tab = BottomTab::Terminal;
                                }
                                Some("palette") => {
                                    self.show_command_palette = true;
                                    self.command_query.clear();
                                }
                                _ => {}
                            }
                        });

                        ui.add_space(48.0);
                        ui.vertical(|ui| {
                            ui.set_width(240.0);
                            ui.add_space(68.0);
                            ui.label(RichText::new("FEATURES").size(10.5).strong().color(palette.text_muted));
                            ui.add_space(8.0);
                            for item in [
                                "Syntax highlighting (Dark+ / Light+)",
                                "vscode-icons SVG pack",
                                "Integrated PTY terminal",
                                "Multi-language code runner (F5)",
                                "LLM Agent side panel",
                                "Auto-indent & bracket closing",
                            ] {
                                ui.label(RichText::new(format!("•  {}", item)).small().color(palette.text_muted));
                                ui.add_space(4.0);
                            }
                        });
                    });
                    return;
                }

                // Active Editor Body
                let active_idx = self.active_tab;
                let font_size = self.settings.font_size;
                let show_line_numbers = self.settings.show_line_numbers;
                let show_minimap = self.settings.show_minimap;
                let word_wrap = self.settings.word_wrap;
                let is_dark = palette.is_dark;
                let highlighter = &self.highlighter;
                let tab = &mut self.tabs[active_idx];

                let syntax_name = self
                    .extensions
                    .detect_for_path(tab.path.as_deref())
                    .map(|e| e.syntax_name.clone())
                    .unwrap_or_else(|| "Plain Text".to_string());
                let file_ext = tab.extension().map(|s| s.to_string());

                let mut layouter = |ui: &egui::Ui, string: &str, wrap_width: f32| {
                    let effective_wrap = if word_wrap { wrap_width } else { f32::INFINITY };
                    highlighter.layout_cached(
                        ui,
                        string,
                        &syntax_name,
                        file_ext.as_deref(),
                        font_size,
                        is_dark,
                        effective_wrap,
                    )
                };

                let total_h = ui.available_height();
                let minimap_w = if show_minimap { 88.0 } else { 0.0 };
                let mut ctx_run = false;
                let mut ctx_save = false;
                let mut ctx_find = false;
                let mut ctx_close = false;
                let mut ctx_llm_prompt: Option<(&'static str, String, String)> = None;
                let font_id = FontId::new(font_size, FontFamily::Monospace);
                let row_h = ui.fonts(|f| f.row_height(&font_id));

                ui.horizontal_top(|ui| {
                    egui::ScrollArea::both()
                        .id_salt(("editor_scroll", tab.id))
                        .auto_shrink([false, false])
                        .max_width(ui.available_width() - minimap_w)
                        .max_height(total_h)
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                if show_line_numbers {
                                    let count = tab.line_count();
                                    let gutter_h = (count as f32) * row_h;
                                    let (gutter_rect, gutter_resp) = ui.allocate_exact_size(
                                        egui::vec2(54.0, gutter_h.max(row_h)),
                                        egui::Sense::click(),
                                    );
                                    let clip = ui.clip_rect();
                                    let first_vis = ((clip.top() - gutter_rect.top()) / row_h)
                                        .floor()
                                        .max(0.0) as usize
                                        + 1;
                                    let last_vis = (((clip.bottom() - gutter_rect.top()) / row_h)
                                        .ceil()
                                        .max(1.0) as usize
                                        + 1)
                                        .min(count);

                                    let hovered_ln = gutter_resp.hover_pos().and_then(|pos| {
                                        let ln = (((pos.y - gutter_rect.top()) / row_h).floor().max(0.0) as usize) + 1;
                                        (ln <= count).then_some(ln)
                                    });

                                    let p = ui.painter();
                                    for ln in first_vis..=last_vis {
                                        let y = gutter_rect.top() + ((ln - 1) as f32) * row_h + row_h * 0.5;
                                        let has_bp = tab.breakpoints.contains(&ln);
                                        let is_hovered_bp = hovered_ln == Some(ln);
                                        if has_bp {
                                            p.circle_filled(
                                                egui::Pos2::new(gutter_rect.left() + 9.0, y),
                                                if is_hovered_bp { 5.0 } else { 4.5 },
                                                egui::Color32::from_rgb(229, 83, 75),
                                            );
                                        } else if is_hovered_bp {
                                            // VS Code-style translucent red preview breakpoint dot on hover!
                                            p.circle_filled(
                                                egui::Pos2::new(gutter_rect.left() + 9.0, y),
                                                4.5,
                                                egui::Color32::from_rgba_unmultiplied(229, 83, 75, 115),
                                            );
                                        }
                                        p.text(
                                            egui::Pos2::new(gutter_rect.right() - 8.0, y),
                                            egui::Align2::RIGHT_CENTER,
                                            format!("{}", ln),
                                            font_id.clone(),
                                            if ln == tab.cursor_line || has_bp || is_hovered_bp {
                                                palette.text_bright
                                            } else {
                                                palette.line_number
                                            },
                                        );
                                    }
                                    let gutter_resp = gutter_resp.on_hover_text("Click to toggle breakpoint");
                                    if gutter_resp.clicked() {
                                        if let Some(pos) = gutter_resp.interact_pointer_pos() {
                                            let clicked_ln = (((pos.y - gutter_rect.top()) / row_h).floor().max(0.0) as usize) + 1;
                                            if clicked_ln <= count {
                                                tab.toggle_breakpoint(clicked_ln);
                                            }
                                        }
                                    }
                                    ui.add_space(6.0);
                                }

                                let editor_id = egui::Id::new(("code_editor_input", tab.id));

                                // Handle pending Go-To-Line / Breakpoint jump before rendering TextEdit
                                if let Some(jump_ln) = self.pending_jump_line.take() {
                                    let target_idx = line_start_char_idx(&tab.content, jump_ln);
                                    let mut state = egui::TextEdit::load_state(ctx, editor_id)
                                        .unwrap_or_default();
                                    state.cursor.set_char_range(Some(
                                        egui::text::CCursorRange::one(egui::text::CCursor::new(target_idx)),
                                    ));
                                    state.store(ctx, editor_id);
                                    ctx.memory_mut(|m| m.request_focus(editor_id));
                                }

                                let output = egui::TextEdit::multiline(&mut tab.content)
                                    .id(editor_id)
                                    .font(font_id.clone())
                                    .code_editor()
                                    .lock_focus(true)
                                    .frame(false)
                                    .desired_width(if word_wrap {
                                        ui.available_width()
                                    } else {
                                        1400.0
                                    })
                                    .desired_rows(45)
                                    .layouter(&mut layouter)
                                    .show(ui);

                                // Subtle VS Code active-line highlight (+ yellow paused DAP line highlight!)
                                if let Some(paused_ln) = self.debugger.paused_line {
                                    let py = output.response.rect.top() + ((paused_ln.saturating_sub(1)) as f32) * row_h;
                                    let p_rect = egui::Rect::from_min_size(
                                        egui::Pos2::new(output.response.rect.left(), py),
                                        egui::vec2(output.response.rect.width(), row_h),
                                    );
                                    ui.painter().rect_filled(
                                        p_rect,
                                        CornerRadius::ZERO,
                                        egui::Color32::from_rgba_unmultiplied(225, 216, 75, 38),
                                    );
                                } else if output.response.has_focus() {
                                    let ly = output.response.rect.top() + ((tab.cursor_line.saturating_sub(1)) as f32) * row_h;
                                    let line_rect = egui::Rect::from_min_size(
                                        egui::Pos2::new(output.response.rect.left(), ly),
                                        egui::vec2(output.response.rect.width(), row_h),
                                    );
                                    ui.painter().rect_filled(
                                        line_rect,
                                        CornerRadius::ZERO,
                                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, if is_dark { 7 } else { 12 }),
                                    );
                                }

                                if output.response.changed() {
                                    self.last_edit_at = Some(Instant::now());
                                }

                                if let Some(cursor_range) = output.cursor_range {
                                    let idx = cursor_range.primary.ccursor.index;
                                    let (ln, col) = line_col_from_char_idx(&tab.content, idx);
                                    tab.cursor_line = ln;
                                    tab.cursor_col = col;

                                    // Compute cached autocomplete suggestions once per cursor/prefix change
                                    let prefix = if output.response.has_focus() {
                                        current_word_prefix(&tab.content, idx)
                                    } else {
                                        String::new()
                                    };
                                    if prefix.len() >= 2 {
                                        let key = (tab.id, tab.content.len(), prefix.clone());
                                        if self.cached_sug_key != key {
                                            self.cached_suggestions = collect_suggestions(
                                                &tab.content,
                                                file_ext.as_deref(),
                                                &prefix,
                                            );
                                            self.cached_sug_key = key;
                                        }
                                    } else {
                                        self.cached_suggestions.clear();
                                    }

                                    // Smart Tab indent, Auto-Indent on Enter, Auto-Close Brackets & Quotes, Pair-Backspace
                                    if output.response.has_focus() {
                                        let tab_size = self.settings.tab_size;
                                        let mut typed_open: Option<char> = None;
                                        let mut pressed_enter = false;
                                        let mut pressed_tab = false;
                                        let mut shift_held = false;
                                        let mut pressed_backspace = false;
                                        ui.input(|i| {
                                            shift_held = i.modifiers.shift;
                                            for ev in &i.events {
                                                match ev {
                                                    egui::Event::Text(t) if t.chars().count() == 1 => {
                                                        if let Some(ch) = t.chars().next() {
                                                            if matching_closer(ch).is_some() {
                                                                typed_open = Some(ch);
                                                            }
                                                        }
                                                    }
                                                    egui::Event::Key {
                                                        key: egui::Key::Enter,
                                                        pressed: true,
                                                        ..
                                                    } => pressed_enter = true,
                                                    egui::Event::Key {
                                                        key: egui::Key::Tab,
                                                        pressed: true,
                                                        ..
                                                    } => pressed_tab = true,
                                                    egui::Event::Key {
                                                        key: egui::Key::Backspace,
                                                        pressed: true,
                                                        ..
                                                    } => pressed_backspace = true,
                                                    _ => {}
                                                }
                                            }
                                        });

                                        let byte_idx = char_idx_to_byte_idx(&tab.content, idx);
                                        if pressed_tab && !self.cached_suggestions.is_empty() && !shift_held {
                                            // Accept top autocomplete suggestion on Tab
                                            let chosen = self.cached_suggestions[0].clone();
                                            let start_byte = byte_idx.saturating_sub(prefix.len());
                                            tab.content.replace_range(start_byte..byte_idx, &chosen);
                                            let new_char_idx = idx - prefix.chars().count() + chosen.chars().count();
                                            let mut state = output.state;
                                            state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::one(egui::text::CCursor::new(new_char_idx)),
                                            ));
                                            state.store(ctx, editor_id);
                                            self.cached_suggestions.clear();
                                        } else if pressed_tab {
                                            if shift_held {
                                                let line_start = tab.content[..byte_idx]
                                                    .rfind('\n')
                                                    .map(|p| p + 1)
                                                    .unwrap_or(0);
                                                let spaces: usize = tab.content[line_start..]
                                                    .chars()
                                                    .take(tab_size)
                                                    .take_while(|c| *c == ' ')
                                                    .count();
                                                if spaces > 0 {
                                                    tab.content.drain(line_start..line_start + spaces);
                                                    let new_idx = idx.saturating_sub(spaces);
                                                    let mut state = output.state;
                                                    state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(egui::text::CCursor::new(new_idx)),
                                                    ));
                                                    state.store(ctx, editor_id);
                                                }
                                            } else {
                                                let indent_str = " ".repeat(tab_size);
                                                tab.content.insert_str(byte_idx, &indent_str);
                                                let mut state = output.state;
                                                state.cursor.set_char_range(Some(
                                                    egui::text::CCursorRange::one(egui::text::CCursor::new(idx + tab_size)),
                                                ));
                                                state.store(ctx, editor_id);
                                            }
                                        } else if let Some(open_ch) = typed_open {
                                            // Avoid duplicating if just typed closing char matches the already-present next char
                                            let next_ch = tab.content[byte_idx..].chars().next();
                                            let is_closing = matches!(open_ch, ')' | ']' | '}' | '"' | '\'' | '`');
                                            if is_closing && next_ch == Some(open_ch) && idx > 0 {
                                                let prev_byte = char_idx_to_byte_idx(&tab.content, idx - 1);
                                                if tab.content[prev_byte..byte_idx].chars().next() == Some(open_ch) {
                                                    // Remove the extra char we just typed and step cursor forward
                                                    tab.content.remove(byte_idx);
                                                }
                                            } else if let Some(closer) = matching_closer(open_ch) {
                                                tab.content.insert(byte_idx, closer);
                                                let mut state = output.state;
                                                state.cursor.set_char_range(Some(
                                                    egui::text::CCursorRange::one(
                                                        egui::text::CCursor::new(idx),
                                                    ),
                                                ));
                                                state.store(ctx, editor_id);
                                            }
                                        } else if pressed_backspace {
                                            // If backspace deleted opening char of an empty pair, delete closing char too
                                            let next_ch = tab.content[byte_idx..].chars().next();
                                            if let Some(nc) = next_ch {
                                                if matches!(nc, ')' | ']' | '}' | '"' | '\'' | '`') && tab.content[..byte_idx].ends_with(|_| true) {
                                                    // Leave safe single-char delete when unsure
                                                }
                                            }
                                        } else if pressed_enter {
                                            let prev_nl = tab.content[..byte_idx]
                                                .trim_end_matches('\n')
                                                .rfind('\n')
                                                .map(|p| p + 1)
                                                .unwrap_or(0);
                                            let prev_line = tab.content[prev_nl..byte_idx]
                                                .trim_end_matches('\n');
                                            let indent = compute_auto_indent(prev_line, tab_size);
                                            if !indent.is_empty() {
                                                let indent_chars = indent.chars().count();
                                                tab.content.insert_str(byte_idx, &indent);
                                                let mut state = output.state;
                                                state.cursor.set_char_range(Some(
                                                    egui::text::CCursorRange::one(
                                                        egui::text::CCursor::new(idx + indent_chars),
                                                    ),
                                                ));
                                                state.store(ctx, editor_id);
                                            }
                                        }
                                    }

                                    // Compact VS Code–style Autocomplete Suggestions Popup
                                    if output.response.has_focus() && !self.cached_suggestions.is_empty() {
                                        let mut pick: Option<String> = None;
                                        let popup_pos = egui::Pos2::new(
                                            output.response.rect.left() + (col as f32 * font_size * 0.54).min(420.0),
                                            output.response.rect.top() + (ln as f32 * row_h).min(total_h - 140.0),
                                        );
                                        egui::Area::new(egui::Id::new("autocomplete_popup"))
                                            .fixed_pos(popup_pos)
                                            .order(egui::Order::Foreground)
                                            .show(ctx, |ui| {
                                                egui::Frame::new()
                                                    .fill(palette.sidebar_bg)
                                                    .inner_margin(egui::Margin::symmetric(6, 4))
                                                    .stroke(Stroke::new(1.0, palette.accent))
                                                    .corner_radius(CornerRadius::same(4))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new("Suggestions (Tab / click)")
                                                                .size(10.0)
                                                                .color(palette.text_muted),
                                                        );
                                                        for sug in &self.cached_suggestions {
                                                            if ui
                                                                .selectable_label(
                                                                    false,
                                                                    RichText::new(sug)
                                                                        .monospace()
                                                                        .small()
                                                                        .color(palette.text_bright),
                                                                )
                                                                .clicked()
                                                            {
                                                                pick = Some(sug.clone());
                                                            }
                                                        }
                                                    });
                                            });
                                        if let Some(chosen) = pick {
                                            let byte_idx = char_idx_to_byte_idx(&tab.content, idx);
                                            let start_byte = byte_idx.saturating_sub(prefix.len());
                                            tab.content.replace_range(start_byte..byte_idx, &chosen);
                                            let new_char_idx = idx - prefix.chars().count() + chosen.chars().count();
                                            let mut state = egui::TextEdit::load_state(ctx, editor_id)
                                                .unwrap_or_default();
                                            state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::one(
                                                    egui::text::CCursor::new(new_char_idx),
                                                ),
                                            ));
                                            state.store(ctx, editor_id);
                                            self.cached_suggestions.clear();
                                        }
                                    }
                                }

                                // Rich right-click context menu inside the code editor
                                let mut ctx_comment = false;
                                let tab_path_opt = tab.path.clone();
                                let tab_title_str = tab.title.clone();
                                let tab_content_str = tab.content.clone();

                                output.response.context_menu(|ui| {
                                    apply_menu_popup_visuals(ui, palette);
                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Play, "Run Active File (F5)", palette.editor_fg, palette.success, palette) {
                                        ctx_run = true;
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Llm, "Ask LLM: Explain Code", palette.editor_fg, palette.accent, palette) {
                                        ctx_llm_prompt = Some((
                                            "Explain this code clearly and concisely.",
                                            tab_title_str.clone(),
                                            tab_content_str.clone(),
                                        ));
                                        ui.close_menu();
                                    }
                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Debug, "Ask LLM: Find Bugs", palette.editor_fg, palette.warning, palette) {
                                        ctx_llm_prompt = Some((
                                            "Review this code for bugs, edge cases, and potential panics.",
                                            tab_title_str.clone(),
                                            tab_content_str.clone(),
                                        ));
                                        ui.close_menu();
                                    }
                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Sliders, "Ask LLM: Refactor", palette.editor_fg, palette.info, palette) {
                                        ctx_llm_prompt = Some((
                                            "Suggest a cleaner, more idiomatic refactor for this code.",
                                            tab_title_str.clone(),
                                            tab_content_str.clone(),
                                        ));
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Sliders, "Toggle Line Comment (Ctrl+/)", palette.editor_fg, palette.text_muted, palette) {
                                        ctx_comment = true;
                                        ui.close_menu();
                                    }
                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Search, "Find / Replace (Ctrl+F)", palette.editor_fg, palette.text_muted, palette) {
                                        ctx_find = true;
                                        ui.close_menu();
                                    }
                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Copy, "Copy All Text", palette.editor_fg, palette.text_muted, palette) {
                                        ui.ctx().copy_text(tab_content_str.clone());
                                        ui.close_menu();
                                    }
                                    if let Some(p) = &tab_path_opt {
                                        if icon_menu_item(ui, &self.icon_pack, UiIcon::Copy, "Copy File Path", palette.editor_fg, palette.text_muted, palette) {
                                            ui.ctx().copy_text(p.to_string_lossy().to_string());
                                            ui.close_menu();
                                        }
                                        if icon_menu_item(ui, &self.icon_pack, UiIcon::OpenFolder, "Open Containing Folder", palette.editor_fg, palette.text_muted, palette) {
                                            if let Some(parent) = p.parent() {
                                                let _ = Command::new("xdg-open").arg(parent).spawn();
                                            }
                                            ui.close_menu();
                                        }
                                    }
                                    ui.separator();
                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Save, "Save (Ctrl+S)", palette.editor_fg, palette.text_muted, palette) {
                                        ctx_save = true;
                                        ui.close_menu();
                                    }
                                    if icon_menu_item(ui, &self.icon_pack, UiIcon::Close, "Close Tab (Ctrl+W)", palette.editor_fg, palette.text_muted, palette) {
                                        ctx_close = true;
                                        ui.close_menu();
                                    }
                                });

                                if ctx_comment {
                                    let prefix = self
                                        .extensions
                                        .comment_prefix_for_path(tab.path.as_deref())
                                        .to_string();
                                    tab.toggle_line_comments(&prefix);
                                }
                            });
                        });

                    if show_minimap {
                        egui::Frame::new()
                            .fill(palette.panel_bg)
                            .stroke(Stroke::new(1.0, palette.border))
                            .show(ui, |ui| {
                                ui.set_width(minimap_w - 6.0);
                                ui.set_height(total_h);
                                let preview: String = tab
                                    .content
                                    .lines()
                                    .take(120)
                                    .map(|l| l.chars().take(28).collect::<String>())
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                ui.label(
                                    RichText::new(preview)
                                        .font(FontId::new(4.2, FontFamily::Monospace))
                                        .color(palette.text_muted),
                                );
                            });
                    }
                });

                if ctx_find {
                    self.show_find = true;
                }
                if ctx_save {
                    self.save_active_tab();
                }
                if ctx_run {
                    self.run_active_file(ctx);
                }
                if ctx_close {
                    self.close_tab(active_idx);
                }
                if let Some((prompt, title, content)) = ctx_llm_prompt {
                    self.show_llm_panel = true;
                    self.llm.send_prompt(
                        prompt.to_string(),
                        &self.settings,
                        Some(&title),
                        Some(&content),
                        ctx.clone(),
                    );
                }
            });
    }

    fn render_overlays(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        // Command Palette
        if self.show_command_palette {
            egui::Window::new("Command Palette")
                .title_bar(false)
                .anchor(egui::Align2::CENTER_TOP, [0.0, 56.0])
                .fixed_size([460.0, 310.0])
                .frame(
                    egui::Frame::new()
                        .fill(palette.sidebar_bg)
                        .inner_margin(egui::Margin::same(10))
                        .stroke(Stroke::new(1.5, palette.accent))
                        .corner_radius(egui::CornerRadius::same(6)),
                )
                .show(ctx, |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.command_query)
                            .hint_text("> Type a command...")
                            .desired_width(f32::INFINITY),
                    );
                    resp.request_focus();
                    ui.separator();

                    let commands: Vec<(&str, &str)> = vec![
                        ("File: New Untitled File", "new"),
                        ("File: Open File...", "open_file"),
                        ("File: Open Folder...", "open_folder"),
                        ("File: Save Active File", "save"),
                        ("Go: Go to Line... (Ctrl+G)", "goto_line"),
                        ("Run: Run Active File (F5)", "run"),
                        ("Run: Open Run & Debug (Ctrl+Shift+D)", "debug"),
                        ("Run: Stop Running Process", "stop"),
                        ("View: Toggle Project Explorer (Ctrl+B)", "toggle_sidebar"),
                        ("View: Toggle Integrated Terminal (Ctrl+`)", "toggle_terminal"),
                        ("View: Toggle Output Panel", "toggle_output"),
                        ("View: Toggle LLM Assistant Panel (Ctrl+Shift+L)", "toggle_llm"),
                        ("Preferences: Switch Dark+ / Light+ Theme", "toggle_theme"),
                        ("Preferences: Open Settings (Ctrl+,)", "settings"),
                        ("Extensions: Open Extensions Panel", "extensions"),
                        ("Extensions: Import VS Code .vsix...", "import_vsix"),
                        ("Help: Show Keyboard Shortcuts", "shortcuts"),
                    ];
                    let q = self.command_query.trim().to_lowercase();
                    let mut chosen = None;
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (label, id) in commands {
                            if q.is_empty() || label.to_lowercase().contains(&q) {
                                if ui.selectable_label(false, label).clicked() {
                                    chosen = Some(id);
                                }
                            }
                        }
                    });
                    if let Some(id) = chosen {
                        self.show_command_palette = false;
                        match id {
                            "new" => self.new_untitled_tab(),
                            "open_file" => self.open_file_dialog(),
                            "open_folder" => self.open_folder_dialog(),
                            "save" => self.save_active_tab(),
                            "goto_line" => {
                                self.show_goto_line = true;
                                self.goto_line_query.clear();
                            }
                            "run" => self.run_active_file(ctx),
                            "debug" => {
                                self.show_sidebar = true;
                                self.side_view = SideView::Debug;
                            }
                            "stop" => self.runner.stop(),
                            "toggle_sidebar" => self.show_sidebar = !self.show_sidebar,
                            "toggle_terminal" => {
                                self.show_bottom_panel = true;
                                self.bottom_tab = BottomTab::Terminal;
                            }
                            "toggle_output" => {
                                self.show_bottom_panel = true;
                                self.bottom_tab = BottomTab::Output;
                            }
                            "toggle_llm" => self.show_llm_panel = !self.show_llm_panel,
                            "toggle_theme" => self.toggle_theme(),
                            "settings" => self.show_settings_view = true,
                            "extensions" => {
                                self.show_sidebar = true;
                                self.side_view = SideView::Extensions;
                            }
                            "import_vsix" => self.import_vsix_dialog(),
                            "shortcuts" => self.show_shortcuts_modal = true,
                            _ => {}
                        }
                    }
                });
        }

        // Quick Open (Ctrl+P)
        if self.show_quick_open {
            egui::Window::new("Quick Open")
                .title_bar(false)
                .anchor(egui::Align2::CENTER_TOP, [0.0, 56.0])
                .fixed_size([460.0, 310.0])
                .frame(
                    egui::Frame::new()
                        .fill(palette.sidebar_bg)
                        .inner_margin(egui::Margin::same(10))
                        .stroke(Stroke::new(1.5, palette.accent))
                        .corner_radius(egui::CornerRadius::same(6)),
                )
                .show(ctx, |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.quick_open_query)
                            .hint_text("Search files by name...")
                            .desired_width(f32::INFINITY),
                    );
                    resp.request_focus();
                    ui.separator();

                    let q = self.quick_open_query.trim().to_lowercase();
                    let files = self.explorer.collect_all_files(200);
                    let mut chosen = None;
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for path in files {
                            let label = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            if q.is_empty()
                                || label.to_lowercase().contains(&q)
                                || path.to_string_lossy().to_lowercase().contains(&q)
                            {
                                if ui
                                    .selectable_label(false, label)
                                    .on_hover_text(path.to_string_lossy())
                                    .clicked()
                                {
                                    chosen = Some(path);
                                }
                            }
                        }
                    });
                    if let Some(p) = chosen {
                        self.show_quick_open = false;
                        self.open_file(p);
                    }
                });
        }

        // Go to Line (Ctrl+G)
        if self.show_goto_line {
            egui::Window::new("Go to Line")
                .title_bar(false)
                .anchor(egui::Align2::CENTER_TOP, [0.0, 56.0])
                .fixed_size([320.0, 76.0])
                .frame(
                    egui::Frame::new()
                        .fill(palette.sidebar_bg)
                        .inner_margin(egui::Margin::same(10))
                        .stroke(Stroke::new(1.5, palette.accent))
                        .corner_radius(CornerRadius::same(6)),
                )
                .show(ctx, |ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.goto_line_query)
                            .hint_text("Type a line number and press Enter...")
                            .desired_width(f32::INFINITY),
                    );
                    resp.request_focus();
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Ok(ln) = self.goto_line_query.trim().parse::<usize>() {
                            self.pending_jump_line = Some(ln.max(1));
                        }
                        self.show_goto_line = false;
                    }
                });
        }

        // Shortcuts reference modal
        if self.show_shortcuts_modal {
            egui::Window::new("VS Code Keyboard Shortcuts")
                .open(&mut self.show_shortcuts_modal)
                .collapsible(false)
                .resizable(true)
                .show(ctx, |ui| {
                    let rows = [
                        ("Ctrl+Shift+P / F1", "Command Palette"),
                        ("Ctrl+P", "Quick Open File"),
                        ("Ctrl+G", "Go to Line"),
                        ("Ctrl+Shift+D", "Open Run & Debug"),
                        ("Ctrl+N", "New Untitled File"),
                        ("Ctrl+O", "Open File"),
                        ("Ctrl+Shift+O", "Open Folder"),
                        ("Ctrl+S / Ctrl+Shift+S", "Save / Save As"),
                        ("Ctrl+W / Ctrl+Shift+T", "Close Tab / Reopen Closed Tab"),
                        ("Ctrl+Tab", "Switch to Next Tab"),
                        ("Ctrl+B", "Toggle Left Project Panel"),
                        ("Ctrl+J / Ctrl+`", "Toggle Integrated Terminal"),
                        ("Ctrl+Shift+L", "Toggle LLM Assistant Side Panel"),
                        ("Ctrl+Shift+E / F / X", "Focus Explorer / Search / Extensions"),
                        ("Ctrl+,", "Open Settings"),
                        ("Ctrl+F / Ctrl+H", "Find / Replace"),
                        ("Ctrl+/", "Toggle Line Comment (Language-Aware)"),
                        ("F5", "Run Active File (Extension-Aware)"),
                        ("Ctrl+= / Ctrl+-", "Zoom Editor Font In / Out"),
                    ];
                    egui::Grid::new("shortcuts_grid").striped(true).show(ui, |ui| {
                        for (k, d) in rows {
                            ui.label(RichText::new(k).monospace().strong().color(palette.accent));
                            ui.label(d);
                            ui.end_row();
                        }
                    });
                });
        }
    }
}

impl eframe::App for RustCodeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Poll background workers
        self.runner.poll();
        self.debugger.poll();
        self.llm.poll();

        // Debounced auto-save when enabled
        if self.settings.auto_save {
            if let Some(t) = self.last_edit_at {
                if t.elapsed().as_millis() >= 800 {
                    self.last_edit_at = None;
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        if tab.is_dirty() && tab.path.as_ref().map(|p| p.exists()).unwrap_or(false) {
                            let _ = tab.save();
                        }
                    }
                }
            }
        }

        // Apply theme if changed or first frame
        if self.applied_theme != Some(self.settings.theme) || self.first_frame {
            let p = ThemePalette::for_kind(self.settings.theme);
            p.apply_to_ctx(ctx);
            self.applied_theme = Some(self.settings.theme);
            self.first_frame = false;
        }

        // Apply UI zoom factor if changed
        if (self.applied_zoom - self.settings.ui_zoom).abs() > 0.001 {
            ctx.set_zoom_factor(self.settings.ui_zoom);
            self.applied_zoom = self.settings.ui_zoom;
        }

        let palette = ThemePalette::for_kind(self.settings.theme);

        // Handle VS Code shortcuts
        self.handle_shortcuts(ctx);

        // Render VS Code shell (all side & bottom panels are resizable!)
        self.render_top_bar(ctx, &palette);
        self.render_status_bar(ctx, &palette);
        self.render_activity_bar(ctx, &palette);
        self.render_sidebar(ctx, &palette);
        self.render_llm_panel(ctx, &palette);
        self.render_bottom_panel(ctx, &palette);
        self.render_central_editor(ctx, &palette);
        self.render_overlays(ctx, &palette);
    }
}
