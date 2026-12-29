use crate::extensions::ExtensionRegistry;
use crate::icons::{
    apply_menu_popup_visuals, draw_tree_icon_with_pack, icon_btn, icon_menu_item, paint_ui_icon,
    CustomIconPack, IconThemeKind, UiIcon,
};
use crate::theme::ThemePalette;
use eframe::egui::{self, Color32, RichText};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct SearchMatch {
    pub path: PathBuf,
    pub line_number: usize,
    pub line_text: String,
}

pub struct ProjectExplorer {
    pub root: Option<PathBuf>,
    pub expanded_dirs: HashSet<PathBuf>,
    pub filter: String,
    pub show_filter_box: bool,
    pub new_item_parent: Option<PathBuf>,
    pub new_item_is_dir: bool,
    pub new_item_name: String,
    pub rename_target: Option<PathBuf>,
    pub rename_name: String,
    // Search-in-files
    pub search_query: String,
    pub search_case_sensitive: bool,
    pub search_results: Vec<SearchMatch>,
    pub last_status: Option<String>,
    dir_cache: HashMap<PathBuf, Vec<(PathBuf, String, bool)>>,
    pending_delete: Option<PathBuf>,
}

impl Default for ProjectExplorer {
    fn default() -> Self {
        Self {
            root: None,
            expanded_dirs: HashSet::new(),
            filter: String::new(),
            show_filter_box: false,
            new_item_parent: None,
            new_item_is_dir: false,
            new_item_name: String::new(),
            rename_target: None,
            rename_name: String::new(),
            search_query: String::new(),
            search_case_sensitive: false,
            search_results: Vec::new(),
            last_status: None,
            dir_cache: HashMap::new(),
            pending_delete: None,
        }
    }
}

pub enum ExplorerAction {
    OpenFile(PathBuf),
    RunFile(PathBuf),
    OpenInTerminal(PathBuf),
    OpenFolderDialog,
    RunSearch,
}

impl ProjectExplorer {
    pub fn set_root(&mut self, path: PathBuf) {
        self.expanded_dirs.clear();
        self.expanded_dirs.insert(path.clone());
        self.root = Some(path);
        self.search_results.clear();
        self.dir_cache.clear();
    }

    pub fn invalidate_cache(&mut self) {
        self.dir_cache.clear();
    }

    fn get_dir_entries(&mut self, dir: &Path) -> Vec<(PathBuf, String, bool)> {
        if let Some(cached) = self.dir_cache.get(dir) {
            return cached.clone();
        }
        let Ok(read_dir) = fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut entries: Vec<(PathBuf, String, bool)> = read_dir
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let path = e.path();
                let name = path.file_name()?.to_string_lossy().to_string();
                if name == ".git" || name == "target" || name == "node_modules" {
                    return None;
                }
                let is_dir = e.file_type().map(|ft| ft.is_dir()).unwrap_or_else(|_| path.is_dir());
                Some((path, name, is_dir))
            })
            .collect();

        entries.sort_by(|a, b| match (a.2, b.2) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.1.to_lowercase().cmp(&b.1.to_lowercase()),
        });

        if self.dir_cache.len() > 256 {
            self.dir_cache.clear();
        }
        self.dir_cache.insert(dir.to_path_buf(), entries.clone());
        entries
    }

    pub fn collect_all_files(&self, limit: usize) -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Some(root) = &self.root {
            collect_files_rec(root, &mut out, limit, 0);
        }
        out
    }

    pub fn run_search(&mut self) {
        self.search_results.clear();
        let query = self.search_query.trim();
        if query.is_empty() {
            return;
        }
        let needle = if self.search_case_sensitive {
            query.to_string()
        } else {
            query.to_lowercase()
        };
        let files = self.collect_all_files(500);
        for path in files {
            if let Ok(content) = fs::read_to_string(&path) {
                for (idx, line) in content.lines().enumerate() {
                    let hit = if self.search_case_sensitive {
                        line.contains(&needle)
                    } else {
                        line.to_lowercase().contains(&needle)
                    };
                    if hit {
                        self.search_results.push(SearchMatch {
                            path: path.clone(),
                            line_number: idx + 1,
                            line_text: line.trim().chars().take(120).collect(),
                        });
                        if self.search_results.len() >= 300 {
                            return;
                        }
                    }
                }
            }
        }
    }

    pub fn render_explorer(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        icon_theme: IconThemeKind,
        icon_pack: &CustomIconPack,
        extensions: &ExtensionRegistry,
        active_file: Option<&Path>,
    ) -> Option<ExplorerAction> {
        let mut action = None;

        ui.horizontal(|ui| {
            ui.label(RichText::new("EXPLORER").size(11.0).color(palette.text_bright));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (mr, mresp) = ui.allocate_exact_size(egui::vec2(22.0, 20.0), egui::Sense::click());
                if mresp.hovered() {
                    ui.painter().rect_filled(mr, egui::CornerRadius::same(3), palette.hover_bg);
                }
                paint_ui_icon(ui.painter(), mr.center(), UiIcon::MoreDots, 7.0, palette.text_muted);
                mresp.on_hover_text("More Actions").context_menu(|ui| {
                    apply_menu_popup_visuals(ui, palette);
                    if icon_menu_item(ui, icon_pack, UiIcon::OpenFolder, "Open Folder... (Ctrl+Shift+O)", palette.editor_fg, palette.text_muted, palette) {
                        action = Some(ExplorerAction::OpenFolderDialog);
                        ui.close_menu();
                    }
                    if icon_menu_item(ui, icon_pack, UiIcon::Refresh, "Refresh Explorer", palette.editor_fg, palette.text_muted, palette) {
                        self.invalidate_cache();
                        self.last_status = Some("Refreshed.".to_string());
                        ui.close_menu();
                    }
                    if let Some(root) = self.root.clone() {
                        if icon_menu_item(ui, icon_pack, UiIcon::CollapseAll, "Collapse All Folders", palette.editor_fg, palette.text_muted, palette) {
                            self.expanded_dirs.clear();
                            self.expanded_dirs.insert(root);
                            ui.close_menu();
                        }
                    }
                });
                let filter_color = if self.show_filter_box || !self.filter.is_empty() {
                    palette.accent
                } else {
                    palette.text_muted
                };
                if icon_btn(ui, icon_pack, UiIcon::Filter, "Filter files", filter_color, 13.0) {
                    self.show_filter_box = !self.show_filter_box;
                    if !self.show_filter_box {
                        self.filter.clear();
                    }
                }
            });
        });
        ui.add_space(2.0);

        if let Some(msg) = self.last_status.clone() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(msg).small().color(palette.text_muted));
                if icon_btn(ui, icon_pack, UiIcon::Close, "Dismiss", palette.text_muted, 10.5) {
                    self.last_status = None;
                }
            });
        }

        let Some(root) = self.root.clone() else {
            ui.add_space(16.0);
            ui.label(RichText::new("You have not yet opened a folder.").color(palette.text_muted));
            ui.add_space(8.0);
            let open_btn = egui::Button::new(RichText::new("Open Folder").color(Color32::WHITE))
                .fill(palette.accent)
                .stroke(egui::Stroke::new(1.0, palette.accent_hover))
                .corner_radius(egui::CornerRadius::same(4));
            if ui.add(open_btn).clicked() {
                action = Some(ExplorerAction::OpenFolderDialog);
            }
            return action;
        };

        // Expandable rectangular Filter input box (clamped width so clicking Filter NEVER widens the sidebar!)
        if self.show_filter_box || !self.filter.is_empty() {
            let max_box_w = (ui.available_width() - 4.0).max(80.0);
            ui.allocate_ui_with_layout(
                egui::vec2(max_box_w, 28.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    egui::Frame::new()
                        .fill(palette.input_bg)
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .stroke(egui::Stroke::new(1.0, palette.accent))
                        .corner_radius(egui::CornerRadius::same(4))
                        .show(ui, |ui| {
                            ui.set_max_width(max_box_w);
                            ui.horizontal(|ui| {
                                let input_w = (max_box_w - 42.0).max(60.0);
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.filter)
                                        .frame(false)
                                        .clip_text(true)
                                        .hint_text("Filter files...")
                                        .desired_width(input_w),
                                );
                                if resp.clicked() || self.filter.is_empty() {
                                    resp.request_focus();
                                }
                                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                    self.filter.clear();
                                    self.show_filter_box = false;
                                }
                                if icon_btn(ui, icon_pack, UiIcon::Close, "Close Filter", palette.text_muted, 10.5) {
                                    self.filter.clear();
                                    self.show_filter_box = false;
                                }
                            });
                        });
                },
            );
            ui.add_space(4.0);
        }

        // VS Code–style inline New File / New Folder input (Enter creates, Esc cancels — no Create/Cancel card!)
        if let Some(parent) = self.new_item_parent.clone() {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let dummy_path = if self.new_item_is_dir {
                    Path::new("new_folder")
                } else {
                    Path::new("new_file.txt")
                };
                draw_tree_icon_with_pack(ui, icon_pack, dummy_path, false, icon_theme, palette);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_item_name)
                        .hint_text(if self.new_item_is_dir {
                            "folder name (Enter)"
                        } else {
                            "file name (Enter)"
                        })
                        .desired_width((ui.available_width() - 4.0).max(80.0)),
                );
                resp.request_focus();
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.new_item_parent = None;
                    self.new_item_name.clear();
                } else if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let name = self.new_item_name.trim().to_string();
                    if !name.is_empty() {
                        let target = parent.join(&name);
                        let res = if self.new_item_is_dir {
                            fs::create_dir_all(&target)
                        } else {
                            if let Some(p) = target.parent() {
                                let _ = fs::create_dir_all(p);
                            }
                            fs::write(&target, "")
                        };
                        match res {
                            Ok(_) => {
                                self.dir_cache.remove(&parent);
                                self.expanded_dirs.insert(parent);
                                if !self.new_item_is_dir {
                                    action = Some(ExplorerAction::OpenFile(target));
                                }
                                self.last_status = Some(format!("Created {}", name));
                            }
                            Err(e) => {
                                self.last_status = Some(format!("Error: {}", e));
                            }
                        }
                    }
                    self.new_item_parent = None;
                    self.new_item_name.clear();
                }
            });
            ui.add_space(4.0);
        }

        // Rename inline prompt
        if let Some(target) = self.rename_target.clone() {
            ui.group(|ui| {
                ui.label(RichText::new("Rename to:").small().color(palette.accent));
                let resp = ui.text_edit_singleline(&mut self.rename_name);
                ui.horizontal(|ui| {
                    if ui.small_button("Rename").clicked()
                        || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        let name = self.rename_name.trim();
                        if !name.is_empty() {
                            if let Some(parent) = target.parent() {
                                let dest = parent.join(name);
                                match fs::rename(&target, &dest) {
                                    Ok(_) => {
                                        self.dir_cache.remove(parent);
                                        self.last_status = Some(format!("Renamed to {}", name));
                                    }
                                    Err(e) => {
                                        self.last_status = Some(format!("Rename error: {}", e));
                                    }
                                }
                            }
                        }
                        self.rename_target = None;
                    }
                    if ui.small_button("Cancel").clicked() {
                        self.rename_target = None;
                    }
                });
            });
        }

        if let Some(target) = self.pending_delete.clone() {
            egui::Modal::new(egui::Id::new("confirm_delete")).show(ui.ctx(), |ui| {
                let name = target.file_name().unwrap_or_default().to_string_lossy();
                ui.label(RichText::new(format!("Are you sure you want to permanently delete '{name}'?")).strong());
                ui.label("This action is irreversible!");
                ui.horizontal(|ui| {
                    if ui.button("Delete").clicked() {
                        let res = if target.is_dir() && !target.is_symlink() {
                            fs::remove_dir_all(&target)
                        } else {
                            fs::remove_file(&target)
                        };
                        if let Err(e) = res {
                            self.last_status = Some(format!("Delete failed: {e}"));
                        }
                        self.dir_cache.clear();
                        self.pending_delete = None;
                    }
                    if ui.button("Cancel").clicked() {
                        self.pending_delete = None;
                    }
                });
            });
        }

        // Collapsible project root row matching screenshot #1 (`⌄ Code...  [+file][+dir][↻][⊟]`)
        let root_expanded = self.expanded_dirs.contains(&root);
        let root_name = root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| root.to_string_lossy().to_string());
        let hovered = ui.rect_contains_pointer(ui.max_rect());

        ui.horizontal(|ui| {
            let (cr, cresp) = ui.allocate_exact_size(egui::vec2(14.0, 18.0), egui::Sense::click());
            paint_ui_icon(
                ui.painter(),
                cr.center(),
                if root_expanded { UiIcon::ChevronDown } else { UiIcon::ChevronRight },
                5.0,
                palette.text_bright,
            );
            let name_resp = ui.add(
                egui::Label::new(RichText::new(root_name.to_uppercase()).size(11.0).strong().color(palette.text_bright))
                    .truncate()
                    .sense(egui::Sense::click()),
            ).on_hover_text(&root_name);
            if cresp.clicked() || name_resp.clicked() {
                if root_expanded {
                    self.expanded_dirs.remove(&root);
                } else {
                    self.expanded_dirs.insert(root.clone());
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !hovered {
                    return;
                }
                if icon_btn(ui, icon_pack, UiIcon::CollapseAll, "Collapse Folders in Explorer", palette.text_muted, 13.0) {
                    self.expanded_dirs.clear();
                    self.expanded_dirs.insert(root.clone());
                }
                if icon_btn(ui, icon_pack, UiIcon::Refresh, "Refresh Explorer", palette.text_muted, 12.5) {
                    self.invalidate_cache();
                    self.last_status = Some("Refreshed.".to_string());
                }
                if icon_btn(ui, icon_pack, UiIcon::NewFolder, "New Folder", palette.text_muted, 13.0) {
                    self.new_item_parent = Some(root.clone());
                    self.new_item_is_dir = true;
                    self.new_item_name.clear();
                }
                if icon_btn(ui, icon_pack, UiIcon::NewFile, "New File", palette.text_muted, 13.0) {
                    self.new_item_parent = Some(root.clone());
                    self.new_item_is_dir = false;
                    self.new_item_name.clear();
                }
            });
        });

        if root_expanded {
            egui::ScrollArea::vertical()
                .id_salt("explorer_tree_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let filter_lower = self.filter.trim().to_lowercase();
                    self.render_dir_entries(
                        ui,
                        &root,
                        &root,
                        0,
                        &filter_lower,
                        palette,
                        icon_theme,
                        icon_pack,
                        extensions,
                        active_file,
                        &mut action,
                    );
                });
        }

        action
    }

    #[allow(clippy::too_many_arguments)]
    fn render_dir_entries(
        &mut self,
        ui: &mut egui::Ui,
        root: &Path,
        dir: &Path,
        depth: usize,
        filter_lower: &str,
        palette: &ThemePalette,
        icon_theme: IconThemeKind,
        icon_pack: &CustomIconPack,
        extensions: &ExtensionRegistry,
        active_file: Option<&Path>,
        action: &mut Option<ExplorerAction>,
    ) {
        let entries = self.get_dir_entries(dir);

        for (path, name, is_dir) in entries {
            if !is_dir && !filter_lower.is_empty() && !name.to_lowercase().contains(filter_lower) {
                continue;
            }

            let is_selected = active_file == Some(path.as_path());
            let expanded = self.expanded_dirs.contains(&path);
            let (row, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::click());
            if is_selected {
                ui.painter().rect_filled(row, 0.0, Color32::from_rgb(4, 57, 94));
                ui.painter().rect_stroke(row, 0.0, egui::Stroke::new(1.0, Color32::from_rgb(0, 127, 212)), egui::StrokeKind::Inside);
            } else if resp.hovered() {
                ui.painter().rect_filled(row, 0.0, Color32::from_rgb(42, 45, 46));
            }
            for lvl in 0..depth {
                ui.painter().vline(row.left() + 15.0 + lvl as f32 * 8.0, row.y_range(), egui::Stroke::new(1.0, Color32::from_rgb(64, 64, 64)));
            }
            let mut inner = row;
            inner.min.x += 8.0 + depth as f32 * 8.0;
            let mut line = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
            line.spacing_mut().item_spacing.x = 4.0;
            let (cr, _) = line.allocate_exact_size(egui::vec2(14.0, 18.0), egui::Sense::hover());
            if is_dir {
                let chevron = if expanded { UiIcon::ChevronDown } else { UiIcon::ChevronRight };
                paint_ui_icon(line.painter(), cr.center(), chevron, 4.5, palette.text_muted);
            }
            draw_tree_icon_with_pack(&mut line, icon_pack, &path, expanded, icon_theme, palette);
            let tint = if is_selected { Color32::WHITE } else { palette.editor_fg };
            line.add(egui::Label::new(RichText::new(&name).size(13.0).color(tint)).selectable(false).truncate());
            if resp.clicked() {
                if !is_dir {
                    *action = Some(ExplorerAction::OpenFile(path.clone()));
                } else if expanded {
                    self.expanded_dirs.remove(&path);
                } else {
                    self.expanded_dirs.insert(path.clone());
                }
            }

            let can_run = !is_dir
                && extensions
                    .detect_for_path(Some(&path))
                    .and_then(|e| e.run_command.as_ref())
                    .is_some();

            // Rich VS Code–style Right-Click Context Menu
            resp.context_menu(|ui| {
                apply_menu_popup_visuals(ui, palette);
                if is_dir {
                    if icon_menu_item(ui, icon_pack, UiIcon::NewFile, "New File...", palette.editor_fg, palette.text_muted, palette) {
                        self.new_item_parent = Some(path.clone());
                        self.new_item_is_dir = false;
                        self.new_item_name.clear();
                        ui.close_menu();
                    }
                    if icon_menu_item(ui, icon_pack, UiIcon::NewFolder, "New Folder...", palette.editor_fg, palette.text_muted, palette) {
                        self.new_item_parent = Some(path.clone());
                        self.new_item_is_dir = true;
                        self.new_item_name.clear();
                        ui.close_menu();
                    }
                    ui.separator();
                    if icon_menu_item(ui, icon_pack, UiIcon::Terminal, "Open in Integrated Terminal", palette.editor_fg, palette.text_muted, palette) {
                        *action = Some(ExplorerAction::OpenInTerminal(path.clone()));
                        ui.close_menu();
                    }
                    if icon_menu_item(ui, icon_pack, UiIcon::OpenFolder, "Reveal in File Manager", palette.editor_fg, palette.text_muted, palette) {
                        let _ = Command::new("xdg-open").arg(&path).spawn();
                        ui.close_menu();
                    }
                } else {
                    if icon_menu_item(ui, icon_pack, UiIcon::NewFile, "Open", palette.editor_fg, palette.text_muted, palette) {
                        *action = Some(ExplorerAction::OpenFile(path.clone()));
                        ui.close_menu();
                    }
                    if can_run && icon_menu_item(ui, icon_pack, UiIcon::Play, "Run File (F5)", palette.editor_fg, palette.success, palette) {
                        *action = Some(ExplorerAction::RunFile(path.clone()));
                        ui.close_menu();
                    }
                    if icon_menu_item(ui, icon_pack, UiIcon::Terminal, "Open Containing Folder in Terminal", palette.editor_fg, palette.text_muted, palette) {
                        if let Some(parent) = path.parent() {
                            *action = Some(ExplorerAction::OpenInTerminal(parent.to_path_buf()));
                        }
                        ui.close_menu();
                    }
                    if icon_menu_item(ui, icon_pack, UiIcon::OpenFolder, "Reveal in File Manager", palette.editor_fg, palette.text_muted, palette) {
                        if let Some(parent) = path.parent() {
                            let _ = Command::new("xdg-open").arg(parent).spawn();
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    if icon_menu_item(ui, icon_pack, UiIcon::Copy, "Duplicate File", palette.editor_fg, palette.text_muted, palette) {
                        if let Some(parent) = path.parent() {
                            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("copy");
                            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                            let dup_name = if ext.is_empty() {
                                format!("{}_copy", stem)
                            } else {
                                format!("{}_copy.{}", stem, ext)
                            };
                            let dest = parent.join(&dup_name);
                            self.last_status = match fs::copy(&path, &dest) {
                                Ok(_) => {
                                    self.dir_cache.remove(parent);
                                    Some(format!("Duplicated as {}", dup_name))
                                }
                                Err(e) => Some(format!("Duplicate failed: {}", e)),
                            };
                        }
                        ui.close_menu();
                    }
                }

                ui.separator();
                if icon_menu_item(ui, icon_pack, UiIcon::Copy, "Copy Path", palette.editor_fg, palette.text_muted, palette) {
                    ui.ctx().copy_text(path.to_string_lossy().to_string());
                    self.last_status = Some("Copied full path.".to_string());
                    ui.close_menu();
                }
                if icon_menu_item(ui, icon_pack, UiIcon::Copy, "Copy Relative Path", palette.editor_fg, palette.text_muted, palette) {
                    let rel = path
                        .strip_prefix(root)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .to_string();
                    ui.ctx().copy_text(rel);
                    self.last_status = Some("Copied relative path.".to_string());
                    ui.close_menu();
                }
                ui.separator();
                if icon_menu_item(ui, icon_pack, UiIcon::Rename, "Rename", palette.editor_fg, palette.text_muted, palette) {
                    self.rename_target = Some(path.clone());
                    self.rename_name = name.clone();
                    ui.close_menu();
                }
                if icon_menu_item(ui, icon_pack, UiIcon::Trash, "Delete", palette.error, palette.error, palette) {
                    self.pending_delete = Some(path.clone());
                    ui.close_menu();
                }
            });

            if is_dir && (expanded || !filter_lower.is_empty()) {
                self.render_dir_entries(
                    ui,
                    root,
                    &path,
                    depth + 1,
                    filter_lower,
                    palette,
                    icon_theme,
                    icon_pack,
                    extensions,
                    active_file,
                    action,
                );
            }
        }
    }

    pub fn render_search_panel(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        icon_pack: &CustomIconPack,
    ) -> Option<ExplorerAction> {
        let mut action = None;

        // VS Code Search header with icon toolbar (matching screenshot #1)
        ui.horizontal(|ui| {
            ui.label(RichText::new("SEARCH").size(11.0).color(palette.text_bright));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_btn(ui, icon_pack, UiIcon::Trash, "Clear Search Results", palette.text_muted, 13.0) {
                    self.search_query.clear();
                    self.search_results.clear();
                }
                if icon_btn(ui, icon_pack, UiIcon::Refresh, "Refresh Search", palette.text_muted, 13.0) {
                    action = Some(ExplorerAction::RunSearch);
                }
            });
        });
        ui.add_space(4.0);

        if self.root.is_none() {
            ui.label(RichText::new("Open a folder to search across files.").color(palette.text_muted));
            ui.add_space(6.0);
            if ui.button("Open Folder").clicked() {
                action = Some(ExplorerAction::OpenFolderDialog);
            }
            return action;
        }

        // Blue-bordered Search input with inline Aa / ab / .* toggles
        egui::Frame::new()
            .fill(palette.input_bg)
            .inner_margin(egui::Margin::symmetric(8, 5))
            .stroke(egui::Stroke::new(1.0, palette.accent))
            .corner_radius(egui::CornerRadius::same(3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .frame(false)
                            .hint_text("Search")
                            .desired_width((ui.available_width() - 62.0).max(60.0)),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if enter {
                        action = Some(ExplorerAction::RunSearch);
                    }
                    let aa_col = if self.search_case_sensitive {
                        palette.accent
                    } else {
                        palette.text_muted
                    };
                    if ui
                        .add(
                            egui::Label::new(RichText::new("Aa").small().strong().color(aa_col))
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_text("Match Case")
                        .clicked()
                    {
                        self.search_case_sensitive = !self.search_case_sensitive;
                        action = Some(ExplorerAction::RunSearch);
                    }
                });
            });

        ui.add_space(4.0);
        ui.add_space(4.0);
        let groups: Vec<&[SearchMatch]> = self.search_results.chunk_by(|a, b| a.path == b.path).collect();
        let summary = format!("{} results in {} files", self.search_results.len(), groups.len());
        ui.label(RichText::new(summary).small().color(palette.text_muted));

        egui::ScrollArea::vertical()
            .id_salt("search_results_scroll")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for group in groups {
                    let path = &group[0].path;
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    egui::CollapsingHeader::new(format!("{name}  ({})", group.len()))
                        .id_salt(path)
                        .default_open(true)
                        .show(ui, |ui| {
                            for m in group {
                                let text = egui::Label::new(&m.line_text).truncate().sense(egui::Sense::click());
                                if ui.add(text).on_hover_text(format!("Line {}", m.line_number)).clicked() {
                                    action = Some(ExplorerAction::OpenFile(path.clone()));
                                }
                            }
                        });
                }
            });
        action
    }
}

fn collect_files_rec(dir: &Path, out: &mut Vec<PathBuf>, limit: usize, depth: usize) {
    if depth > 6 || out.len() >= limit {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.filter_map(|e| e.ok()) {
        if out.len() >= limit {
            return;
        }
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name == ".git" || name == "target" || name == "node_modules" || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect_files_rec(&path, out, limit, depth + 1);
        } else {
            out.push(path);
        }
    }
}
