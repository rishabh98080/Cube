use crate::theme::ThemePalette;
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Pos2, Rect, Stroke, TextureHandle, TextureOptions,
    Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum IconThemeKind {
    #[default]
    Seti,
    Material,
    Minimal,
}

impl IconThemeKind {
    pub fn label(&self) -> &'static str {
        match self {
            IconThemeKind::Seti => "vscode-icons (SVG Pack)",
            IconThemeKind::Material => "Material Icon Theme",
            IconThemeKind::Minimal => "Minimal Monochrome",
        }
    }

    pub fn all() -> &'static [IconThemeKind] {
        &[
            IconThemeKind::Seti,
            IconThemeKind::Material,
            IconThemeKind::Minimal,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiIcon {
    Explorer,
    Search,
    Extensions,
    Debug,
    Llm,
    Terminal,
    Settings,
    Play,
    Stop,
    DebugContinue,
    DebugStepOver,
    DebugStepInto,
    DebugBacktrace,
    Close,
    Plus,
    Trash,
    Refresh,
    Copy,
    Paste,
    Insert,
    Send,
    Attach,
    Save,
    Rename,
    Filter,
    SidebarLeft,
    SidebarRight,
    PanelBottom,
    NewFile,
    NewFolder,
    OpenFolder,
    CollapseAll,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    MoreDots,
    Minimize,
    Maximize,
    Sun,
    Moon,
    Sliders,
}

impl UiIcon {
    pub fn filename(&self) -> &'static str {
        match self {
            UiIcon::Explorer => "explorer.png",
            UiIcon::Search => "search.png",
            UiIcon::Extensions => "extensions.png",
            UiIcon::Debug => "debug.png",
            UiIcon::Llm => "llm.png",
            UiIcon::Terminal => "terminal.png",
            UiIcon::Settings => "settings.png",
            UiIcon::Play => "play.png",
            UiIcon::Stop => "stop.png",
            UiIcon::DebugContinue => "debug_continue.png",
            UiIcon::DebugStepOver => "debug_step_over.png",
            UiIcon::DebugStepInto => "debug_step_into.png",
            UiIcon::DebugBacktrace => "debug_backtrace.png",
            UiIcon::Close => "close.png",
            UiIcon::Plus => "plus.png",
            UiIcon::Trash => "trash.png",
            UiIcon::Refresh => "refresh.png",
            UiIcon::Copy => "copy.png",
            UiIcon::Paste => "paste.png",
            UiIcon::Insert => "insert.png",
            UiIcon::Send => "send.png",
            UiIcon::Attach => "attach.png",
            UiIcon::Save => "save.png",
            UiIcon::Rename => "rename.png",
            UiIcon::Filter => "filter.png",
            UiIcon::SidebarLeft => "sidebar_left.png",
            UiIcon::SidebarRight => "sidebar_right.png",
            UiIcon::PanelBottom => "panel_bottom.png",
            UiIcon::NewFile => "new_file.png",
            UiIcon::NewFolder => "new_folder.png",
            UiIcon::OpenFolder => "open_folder.png",
            UiIcon::CollapseAll => "collapse_all.png",
            UiIcon::ChevronRight => "chevron_right.png",
            UiIcon::ChevronDown => "chevron_down.png",
            UiIcon::ChevronUp => "chevron_up.png",
            UiIcon::MoreDots => "more.png",
            UiIcon::Minimize => "minimize.png",
            UiIcon::Maximize => "maximize.png",
            UiIcon::Sun => "sun.png",
            UiIcon::Moon => "moon.png",
            UiIcon::Sliders => "sliders.png",
        }
    }
}

/// Optional user-supplied PNG UI icons AND real `vscode-icons` SVG file/folder icon cache!
#[derive(Default)]
pub struct CustomIconPack {
    ui_textures: HashMap<String, TextureHandle>,
    svg_cache: std::cell::RefCell<HashMap<String, Option<TextureHandle>>>,
    svg_dir: Option<PathBuf>,
}

fn resolve_icon_base_dirs(dir: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let rel = PathBuf::from(dir);
    if rel.is_dir() {
        dirs.push(rel);
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        for _ in 0..4 {
            if let Some(p) = cur {
                for cand in [
                    p.join(dir),
                    p.join("share").join("cube").join(dir),
                ] {
                    if cand.is_dir() && !dirs.contains(&cand) {
                        dirs.push(cand);
                    }
                }
                cur = p.parent();
            }
        }
    }
    #[cfg(unix)]
    for sys_dir in [
        Path::new("/usr/share/cube").join(dir),
        Path::new("/usr/local/share/cube").join(dir),
    ] {
        if sys_dir.is_dir() && !dirs.contains(&sys_dir) {
            dirs.push(sys_dir);
        }
    }
    let manifest_cand = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    if manifest_cand.is_dir() && !dirs.contains(&manifest_cand) {
        dirs.push(manifest_cand);
    }
    if let Some(proj) = directories::ProjectDirs::from("io", "cube", "Cube") {
        let cfg_cand = proj.config_dir().join(dir);
        if cfg_cand.is_dir() && !dirs.contains(&cfg_cand) {
            dirs.push(cfg_cand);
        }
    }
    dirs
}

impl CustomIconPack {
    pub fn load_from_dir(ctx: &egui::Context, dir: &str) -> Self {
        let mut ui_textures = HashMap::new();
        let base_dirs = resolve_icon_base_dirs(dir);

        if let Some(base) = base_dirs.first() {
            if let Ok(entries) = std::fs::read_dir(base) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("png"))
                        .unwrap_or(false)
                    {
                        if let (Some(fname), Ok(img)) = (
                            path.file_name().and_then(|n| n.to_str()),
                            image::open(&path),
                        ) {
                            let rgba = img.to_rgba8();
                            let size = [rgba.width() as usize, rgba.height() as usize];
                            let ci = ColorImage::from_rgba_unmultiplied(size, &rgba.into_raw());
                            let tex = ctx.load_texture(
                                format!("ui_icon_{}", fname),
                                ci,
                                TextureOptions::LINEAR,
                            );
                            ui_textures.insert(fname.to_lowercase(), tex);
                        }
                    }
                }
            }
        }

        // Locate the real vscode-icons SVG directory across cwd, exe ancestors, manifest dir, and config
        let mut svg_dir = None;
        for base in &base_dirs {
            let candidates = [
                base.join("icons"),
                base.join("vscode-icons-master").join("icons"),
                base.to_path_buf(),
            ];
            if let Some(found) = candidates
                .into_iter()
                .find(|p| p.is_dir() && p.join("default_file.svg").is_file())
            {
                svg_dir = Some(found);
                break;
            }
        }

        Self {
            ui_textures,
            svg_cache: std::cell::RefCell::new(HashMap::new()),
            svg_dir,
        }
    }

    pub fn get(&self, icon: UiIcon) -> Option<&TextureHandle> {
        self.ui_textures.get(&icon.filename().to_lowercase())
    }

    /// Lazily rasterize and cache a real SVG icon from `icons/icons/<name>` using `resvg`.
    pub fn get_svg(&self, ctx: &egui::Context, svg_name: &str) -> Option<TextureHandle> {
        if let Some(cached) = self.svg_cache.borrow().get(svg_name) {
            return cached.clone();
        }
        let dir = self.svg_dir.as_ref()?;
        let path = dir.join(svg_name);
        let mut tex = if path.is_file() {
            render_svg_to_texture(ctx, &path, 32)
        } else {
            None
        };
        if tex.is_none() && svg_name != "default_file.svg" {
            let fallback_name = if svg_name.contains("folder") && svg_name.contains("opened") {
                "default_folder_opened.svg"
            } else if svg_name.contains("folder") {
                "default_folder.svg"
            } else {
                "default_file.svg"
            };
            if svg_name != fallback_name {
                let fb_path = dir.join(fallback_name);
                if fb_path.is_file() {
                    tex = render_svg_to_texture(ctx, &fb_path, 32);
                }
            }
        }
        let mut cache = self.svg_cache.borrow_mut();
        if cache.len() >= 128 {
            cache.clear();
        }
        cache.insert(svg_name.to_string(), tex.clone());
        tex
    }

    pub fn has_svg_pack(&self) -> bool {
        self.svg_dir.is_some()
    }
}

fn render_svg_to_texture(ctx: &egui::Context, path: &Path, target_px: u32) -> Option<TextureHandle> {
    let data = std::fs::read(path).ok()?;
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(&data, &opt).ok()?;
    let size = tree.size();
    let sx = (target_px as f32) / size.width().max(1.0);
    let sy = (target_px as f32) / size.height().max(1.0);
    let scale = sx.min(sy);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(target_px, target_px)?;
    let tx = (target_px as f32 - size.width() * scale) * 0.5;
    let ty = (target_px as f32 - size.height() * scale) * 0.5;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // Convert premultiplied RGBA to unmultiplied ColorImage for egui
    let raw = pixmap.data();
    let mut unmul = vec![0u8; raw.len()];
    for i in (0..raw.len()).step_by(4) {
        let a = raw[i + 3] as f32;
        if a > 0.0 {
            let inv = 255.0 / a;
            unmul[i] = ((raw[i] as f32) * inv).min(255.0) as u8;
            unmul[i + 1] = ((raw[i + 1] as f32) * inv).min(255.0) as u8;
            unmul[i + 2] = ((raw[i + 2] as f32) * inv).min(255.0) as u8;
            unmul[i + 3] = raw[i + 3];
        }
    }
    let ci = ColorImage::from_rgba_unmultiplied([target_px as usize, target_px as usize], &unmul);
    Some(ctx.load_texture(
        format!("svg_{}", path.file_name().unwrap_or_default().to_string_lossy()),
        ci,
        TextureOptions::LINEAR,
    ))
}

/// Resolve the exact `vscode-icons` SVG filename for a path.
pub fn vscode_svg_for_path(path: &Path, expanded: bool) -> &'static str {
    if path.is_dir() {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
        return match (name.as_str(), expanded) {
            ("src", true) => "folder_type_src_opened.svg",
            ("src", false) => "folder_type_src.svg",
            ("test" | "tests", true) => "folder_type_test_opened.svg",
            ("test" | "tests", false) => "folder_type_test.svg",
            ("docs" | "doc", true) => "folder_type_docs_opened.svg",
            ("docs" | "doc", false) => "folder_type_docs.svg",
            ("images" | "img" | "logo" | "assets" | "icons", true) => "folder_type_images_opened.svg",
            ("images" | "img" | "logo" | "assets" | "icons", false) => "folder_type_images.svg",
            (".github", true) => "folder_type_github_opened.svg",
            (".github", false) => "folder_type_github.svg",
            (".vscode", true) => "folder_type_vscode_opened.svg",
            (".vscode", false) => "folder_type_vscode.svg",
            (_, true) => "default_folder_opened.svg",
            (_, false) => "default_folder.svg",
        };
    }

    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();

    match (name.as_str(), ext.as_str()) {
        ("cargo.toml" | "cargo.lock", _) => "file_type_cargo.svg",
        ("package.json" | "package-lock.json", _) => "file_type_npm.svg",
        ("dockerfile", _) => "file_type_docker.svg",
        (".gitignore" | ".gitattributes", _) => "file_type_git.svg",
        ("license" | "license.md" | "license.txt", _) => "file_type_license.svg",
        (_, "rs") => "file_type_rust.svg",
        (_, "py" | "pyw") => "file_type_python.svg",
        (_, "js" | "mjs" | "cjs" | "jsx") => "file_type_js_official.svg",
        (_, "ts" | "tsx") => "file_type_typescript_official.svg",
        (_, "c" | "h") => "file_type_c.svg",
        (_, "cpp" | "cc" | "cxx" | "hpp") => "file_type_cpp.svg",
        (_, "go") => "file_type_go.svg",
        (_, "java") => "file_type_java.svg",
        (_, "sh" | "bash" | "zsh") => "file_type_shell.svg",
        (_, "html" | "htm") => "file_type_html.svg",
        (_, "css" | "scss" | "sass") => "file_type_css.svg",
        (_, "json" | "jsonc") => "file_type_json.svg",
        (_, "toml") => "file_type_toml.svg",
        (_, "yml" | "yaml") => "file_type_yaml.svg",
        (_, "md" | "markdown") => "file_type_markdown.svg",
        (_, "sql") => "file_type_sql.svg",
        (_, "svg") => "file_type_svg.svg",
        (_, "xml") => "file_type_xml.svg",
        (_, "png" | "jpg" | "jpeg" | "gif" | "webp" | "ico") => "file_type_image.svg",
        _ => "default_file.svg",
    }
}

/// Small crisp icon-only toolbar button.
pub fn icon_btn(
    ui: &mut egui::Ui,
    pack: &CustomIconPack,
    icon: UiIcon,
    tooltip: &str,
    color: Color32,
    size_px: f32,
) -> bool {
    let btn_size = Vec2::splat(size_px + 8.0);
    let (rect, resp) = ui.allocate_exact_size(btn_size, egui::Sense::click_and_drag());
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(4),
            color.linear_multiply(0.14),
        );
    }
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size_px));
    if let Some(tex) = pack.get(icon) {
        ui.painter().image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        paint_ui_icon(ui.painter(), icon_rect.center(), icon, size_px * 0.5, color);
    }
    resp.on_hover_text(tooltip).clicked()
}

/// Apply VS Code File/Edit dropdown menu visuals (borderless flat rows + subtle hover highlight).
pub fn apply_menu_popup_visuals(ui: &mut egui::Ui, palette: &ThemePalette) {
    let visuals = ui.visuals_mut();
    visuals.window_fill = palette.sidebar_bg;
    visuals.panel_fill = palette.sidebar_bg;
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.bg_fill = palette.hover_bg;
    visuals.widgets.hovered.weak_bg_fill = palette.hover_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.weak_bg_fill = palette.accent;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.open.bg_stroke = Stroke::NONE;
    visuals.button_frame = false;
    ui.spacing_mut().item_spacing.y = 2.0;
}

/// Menu/context-menu row with a crisp leading icon aligned in a fixed 16px column.
/// Measures label width so text never overflows outside the popup rect.
pub fn icon_menu_item(
    ui: &mut egui::Ui,
    pack: &CustomIconPack,
    icon: UiIcon,
    label: &str,
    text_color: Color32,
    icon_color: Color32,
    palette: &ThemePalette,
) -> bool {
    let font_id = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, text_color);
    let min_needed_w = 28.0 + galley.size().x + 14.0;
    let desired_w = ui.available_width().max(min_needed_w).max(180.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, 26.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(4), palette.hover_bg);
    }
    let icon_center = Pos2::new(rect.left() + 14.0, rect.center().y);
    if let Some(tex) = pack.get(icon) {
        let ir = Rect::from_center_size(icon_center, Vec2::splat(13.0));
        ui.painter().image(
            tex.id(),
            ir,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        paint_ui_icon(ui.painter(), icon_center, icon, 6.0, icon_color);
    }
    let text_pos = Pos2::new(rect.left() + 28.0, rect.center().y - galley.size().y * 0.5);
    let override_col = if resp.hovered() { palette.text_bright } else { text_color };
    ui.painter().galley(text_pos, galley, override_col);
    resp.clicked()
}

/// Regular VS Code-style solid Play (and Stop) toolbar button.
pub fn code_runner_button(
    ui: &mut egui::Ui,
    is_running: bool,
    tooltip: &str,
    palette: &ThemePalette,
) -> bool {
    let size = Vec2::new(26.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let icon_col = if is_running {
        Color32::from_rgb(241, 76, 76)
    } else if resp.hovered() {
        palette.text_bright
    } else {
        palette.editor_fg
    };

    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(4), palette.hover_bg);
    }

    if is_running {
        paint_ui_icon(p, rect.center(), UiIcon::Stop, 6.2, icon_col);
    } else {
        paint_ui_icon(p, rect.center(), UiIcon::Play, 7.0, icon_col);
    }

    resp.on_hover_text(tooltip).clicked()
}

/// Circular primary action icon button (e.g. blue arrow Send button in LLM chat).
pub fn circle_icon_btn(
    ui: &mut egui::Ui,
    pack: &CustomIconPack,
    icon: UiIcon,
    tooltip: &str,
    bg: Color32,
    fg: Color32,
    diameter: f32,
    enabled: bool,
) -> bool {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), sense);
    let fill = if !enabled {
        bg.linear_multiply(0.4)
    } else if resp.hovered() {
        bg.linear_multiply(1.15)
    } else {
        bg
    };
    ui.painter().circle_filled(rect.center(), diameter * 0.5, fill);
    if let Some(tex) = pack.get(icon) {
        let ir = Rect::from_center_size(rect.center(), Vec2::splat(diameter * 0.58));
        ui.painter().image(
            tex.id(),
            ir,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        paint_ui_icon(ui.painter(), rect.center(), icon, diameter * 0.28, fg);
    }
    enabled && resp.on_hover_text(tooltip).clicked()
}

/// Crisp VS Code vector Activity Bar icon with an active left indicator bar.
pub fn activity_icon_button(
    ui: &mut egui::Ui,
    pack: &CustomIconPack,
    icon: UiIcon,
    active: bool,
    tooltip: &str,
    palette: &ThemePalette,
) -> bool {
    let size = Vec2::new(40.0, 38.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();
    let color = if active {
        palette.activity_bar_active
    } else if hovered {
        palette.text_bright
    } else {
        palette.activity_bar_fg
    };

    let p = ui.painter();
    if active {
        let indicator = Rect::from_min_max(
            Pos2::new(rect.left() - 2.0, rect.top() + 6.0),
            Pos2::new(rect.left() + 1.0, rect.bottom() - 6.0),
        );
        p.rect_filled(indicator, CornerRadius::same(1), palette.accent);
        p.rect_filled(
            rect,
            CornerRadius::same(4),
            palette.hover_bg.linear_multiply(0.55),
        );
    } else if hovered {
        p.rect_filled(
            rect,
            CornerRadius::same(4),
            palette.hover_bg.linear_multiply(0.35),
        );
    }

    if let Some(tex) = pack.get(icon) {
        let ir = Rect::from_center_size(rect.center(), Vec2::splat(21.0));
        p.image(
            tex.id(),
            ir,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        paint_ui_icon(p, rect.center(), icon, 9.0, color);
    }

    resp.on_hover_text(tooltip).clicked()
}

pub fn paint_ui_icon(p: &egui::Painter, c: Pos2, icon: UiIcon, r: f32, color: Color32) {
    let st = Stroke::new((r * 0.17).max(1.2), color);
    match icon {
        UiIcon::Explorer => {
            let back_tl = c + Vec2::new(-r * 0.85, -r * 0.9);
            let back_tr_x = c.x + r * 0.28;
            let front = Rect::from_min_size(c + Vec2::new(-r * 0.28, -r * 0.48), Vec2::new(r * 1.15, r * 1.38));
            // Exposed L-outline of the back page so no opaque black fill is needed
            p.line_segment([back_tl, Pos2::new(back_tr_x, back_tl.y)], st);
            p.line_segment([back_tl, Pos2::new(back_tl.x, c.y + r * 0.45)], st);
            p.line_segment([Pos2::new(back_tl.x, c.y + r * 0.45), Pos2::new(front.left(), c.y + r * 0.45)], st);
            p.line_segment([Pos2::new(back_tr_x, back_tl.y), Pos2::new(back_tr_x, front.top())], st);
            p.rect_stroke(front, CornerRadius::same(1), st, egui::StrokeKind::Inside);
        }
        UiIcon::Search => {
            let lc = c + Vec2::new(-r * 0.18, -r * 0.18);
            p.circle_stroke(lc, r * 0.62, st);
            p.line_segment([lc + Vec2::new(r * 0.44, r * 0.44), c + Vec2::new(r * 0.9, r * 0.9)], st);
        }
        UiIcon::Extensions => {
            for off in [
                Vec2::new(-r * 0.8, r * 0.05),
                Vec2::new(r * 0.05, r * 0.05),
                Vec2::new(-r * 0.8, -r * 0.8),
            ] {
                let b = Rect::from_min_size(c + off, Vec2::new(r * 0.72, r * 0.72));
                p.rect_stroke(b, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            }
            let top = Rect::from_min_size(c + Vec2::new(r * 0.22, -r * 0.98), Vec2::new(r * 0.68, r * 0.68));
            p.rect_stroke(top, CornerRadius::same(1), st, egui::StrokeKind::Inside);
        }
        UiIcon::Debug => {
            // Crisp VS Code Run & Debug icon (bug body + play triangle overlay)
            let body = Rect::from_center_size(c + Vec2::new(r * 0.08, r * 0.08), Vec2::new(r * 0.92, r * 1.15));
            p.rect_stroke(body, CornerRadius::same(4), st, egui::StrokeKind::Inside);
            // Legs
            for dy in [-r * 0.25, r * 0.1, r * 0.45] {
                p.line_segment([Pos2::new(body.left(), c.y + dy), Pos2::new(body.left() - r * 0.36, c.y + dy)], st);
                p.line_segment([Pos2::new(body.right(), c.y + dy), Pos2::new(body.right() + r * 0.36, c.y + dy)], st);
            }
            // Small play triangle at top-left
            let pc = c + Vec2::new(-r * 0.58, -r * 0.52);
            let tri = vec![
                pc + Vec2::new(-r * 0.22, -r * 0.3),
                pc + Vec2::new(-r * 0.22, r * 0.3),
                pc + Vec2::new(r * 0.28, 0.0),
            ];
            p.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        UiIcon::Filter => {
            // Crisp funnel filter icon
            let y_top = c.y - r * 0.65;
            let y_mid = c.y + r * 0.05;
            let y_bot = c.y + r * 0.72;
            p.line_segment([Pos2::new(c.x - r * 0.82, y_top), Pos2::new(c.x + r * 0.82, y_top)], st);
            p.line_segment([Pos2::new(c.x - r * 0.82, y_top), Pos2::new(c.x - r * 0.22, y_mid)], st);
            p.line_segment([Pos2::new(c.x + r * 0.82, y_top), Pos2::new(c.x + r * 0.22, y_mid)], st);
            p.line_segment([Pos2::new(c.x - r * 0.22, y_mid), Pos2::new(c.x - r * 0.22, y_bot)], st);
            p.line_segment([Pos2::new(c.x + r * 0.22, y_mid), Pos2::new(c.x + r * 0.22, y_bot - r * 0.14)], st);
        }
        UiIcon::Llm => {
            let pts = vec![
                c + Vec2::new(0.0, -r),
                c + Vec2::new(r * 0.28, -r * 0.28),
                c + Vec2::new(r, 0.0),
                c + Vec2::new(r * 0.28, r * 0.28),
                c + Vec2::new(0.0, r),
                c + Vec2::new(-r * 0.28, r * 0.28),
                c + Vec2::new(-r, 0.0),
                c + Vec2::new(-r * 0.28, -r * 0.28),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        UiIcon::Terminal => {
            let bx = Rect::from_center_size(c, Vec2::new(r * 1.85, r * 1.48));
            p.rect_stroke(bx, CornerRadius::same(2), st, egui::StrokeKind::Inside);
            p.line_segment([c + Vec2::new(-r * 0.52, -r * 0.28), c + Vec2::new(-r * 0.12, r * 0.05)], st);
            p.line_segment([c + Vec2::new(-r * 0.12, r * 0.05), c + Vec2::new(-r * 0.52, r * 0.38)], st);
            p.line_segment([c + Vec2::new(r * 0.08, r * 0.38), c + Vec2::new(r * 0.55, r * 0.38)], st);
        }
        UiIcon::Settings => {
            p.circle_stroke(c, r * 0.58, Stroke::new((r * 0.2).max(1.4), color));
            p.circle_stroke(c, r * 0.24, Stroke::new((r * 0.14).max(1.1), color));
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(ang.cos(), ang.sin());
                p.line_segment(
                    [c + dir * (r * 0.65), c + dir * (r * 0.96)],
                    Stroke::new((r * 0.22).max(1.6), color),
                );
            }
        }
        UiIcon::Sliders => {
            let y1 = c.y - r * 0.35;
            let y2 = c.y + r * 0.35;
            p.line_segment([Pos2::new(c.x - r * 0.85, y1), Pos2::new(c.x + r * 0.85, y1)], st);
            p.line_segment([Pos2::new(c.x - r * 0.85, y2), Pos2::new(c.x + r * 0.85, y2)], st);
            p.circle_filled(Pos2::new(c.x - r * 0.28, y1), r * 0.22, color);
            p.circle_filled(Pos2::new(c.x + r * 0.32, y2), r * 0.22, color);
        }
        UiIcon::Play => {
            let tri = vec![
                c + Vec2::new(-r * 0.55, -r * 0.78),
                c + Vec2::new(-r * 0.55, r * 0.78),
                c + Vec2::new(r * 0.78, 0.0),
            ];
            p.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        UiIcon::Stop => {
            let sq = Rect::from_center_size(c, Vec2::splat(r * 1.25));
            p.rect_filled(sq, CornerRadius::same(1), color);
        }
        UiIcon::DebugContinue => {
            // Vertical bar + play triangle (VS Code Continue)
            p.line_segment([c + Vec2::new(-r * 0.65, -r * 0.72), c + Vec2::new(-r * 0.65, r * 0.72)], st);
            let tri = vec![
                c + Vec2::new(-r * 0.25, -r * 0.72),
                c + Vec2::new(-r * 0.25, r * 0.72),
                c + Vec2::new(r * 0.75, 0.0),
            ];
            p.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        UiIcon::DebugStepOver => {
            // Curved arc arrow over dot (VS Code Step Over)
            p.circle_filled(c + Vec2::new(0.0, r * 0.55), (r * 0.22).max(1.5), color);
            p.line_segment([c + Vec2::new(-r * 0.72, r * 0.1), c + Vec2::new(-r * 0.28, -r * 0.55)], st);
            p.line_segment([c + Vec2::new(-r * 0.28, -r * 0.55), c + Vec2::new(r * 0.35, -r * 0.55)], st);
            p.line_segment([c + Vec2::new(r * 0.35, -r * 0.55), c + Vec2::new(r * 0.68, r * 0.05)], st);
            p.line_segment([c + Vec2::new(r * 0.35, r * 0.05), c + Vec2::new(r * 0.68, r * 0.05)], st);
            p.line_segment([c + Vec2::new(r * 0.68, -r * 0.3), c + Vec2::new(r * 0.68, r * 0.05)], st);
        }
        UiIcon::DebugStepInto => {
            // Down arrow pointing to dot (VS Code Step Into)
            p.circle_filled(c + Vec2::new(0.0, r * 0.68), (r * 0.22).max(1.5), color);
            p.line_segment([c + Vec2::new(0.0, -r * 0.8), c + Vec2::new(0.0, r * 0.25)], st);
            p.line_segment([c + Vec2::new(-r * 0.45, -r * 0.18), c + Vec2::new(0.0, r * 0.25)], st);
            p.line_segment([c + Vec2::new(r * 0.45, -r * 0.18), c + Vec2::new(0.0, r * 0.25)], st);
        }
        UiIcon::DebugBacktrace => {
            // Stacked call-stack lines (VS Code Call Stack / Backtrace)
            for dy in [-r * 0.55, 0.0, r * 0.55] {
                p.line_segment([c + Vec2::new(-r * 0.72, dy), c + Vec2::new(r * 0.72, dy)], st);
            }
        }
        UiIcon::Close => {
            let d = r * 0.68;
            p.line_segment([c + Vec2::new(-d, -d), c + Vec2::new(d, d)], st);
            p.line_segment([c + Vec2::new(d, -d), c + Vec2::new(-d, d)], st);
        }
        UiIcon::Plus | UiIcon::Attach => {
            let d = r * 0.78;
            p.line_segment([c + Vec2::new(-d, 0.0), c + Vec2::new(d, 0.0)], st);
            p.line_segment([c + Vec2::new(0.0, -d), c + Vec2::new(0.0, d)], st);
        }
        UiIcon::Trash => {
            let lid = Rect::from_center_size(c + Vec2::new(0.0, -r * 0.55), Vec2::new(r * 1.45, r * 0.16));
            p.rect_filled(lid, CornerRadius::same(1), color);
            let body = Rect::from_center_size(c + Vec2::new(0.0, r * 0.15), Vec2::new(r * 1.1, r * 1.2));
            p.rect_stroke(body, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            p.line_segment([c + Vec2::new(-r * 0.2, -r * 0.22), c + Vec2::new(-r * 0.2, r * 0.5)], st);
            p.line_segment([c + Vec2::new(r * 0.2, -r * 0.22), c + Vec2::new(r * 0.2, r * 0.5)], st);
        }
        UiIcon::Refresh => {
            // Circular open arc with clear arrowhead (VS Code Codicon Refresh)
            let rad = r * 0.72;
            let segs = 18;
            let start_ang = -0.35_f32; // radians (right-top gap)
            let sweep = std::f32::consts::TAU * 0.78;
            for i in 0..segs {
                let a0 = start_ang + (i as f32 / segs as f32) * sweep;
                let a1 = start_ang + ((i + 1) as f32 / segs as f32) * sweep;
                let p0 = c + Vec2::new(a0.cos(), a0.sin()) * rad;
                let p1 = c + Vec2::new(a1.cos(), a1.sin()) * rad;
                p.line_segment([p0, p1], st);
            }
            let tip = c + Vec2::new(start_ang.cos(), start_ang.sin()) * rad;
            p.line_segment([tip, tip + Vec2::new(-r * 0.42, -r * 0.05)], st);
            p.line_segment([tip, tip + Vec2::new(-r * 0.06, -r * 0.44)], st);
        }
        UiIcon::Copy => {
            let b = Rect::from_min_size(c + Vec2::new(-r * 0.72, -r * 0.78), Vec2::new(r * 1.0, r * 1.15));
            let f = Rect::from_min_size(c + Vec2::new(-r * 0.26, -r * 0.34), Vec2::new(r * 1.0, r * 1.15));
            p.rect_stroke(b, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            p.rect_stroke(f, CornerRadius::same(1), st, egui::StrokeKind::Inside);
        }
        UiIcon::Paste => {
            let clip = Rect::from_center_size(c + Vec2::new(0.0, -r * 0.72), Vec2::new(r * 0.65, r * 0.32));
            let board = Rect::from_center_size(c + Vec2::new(0.0, r * 0.12), Vec2::new(r * 1.25, r * 1.48));
            p.rect_stroke(clip, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            p.rect_stroke(board, CornerRadius::same(2), st, egui::StrokeKind::Inside);
            p.line_segment([c + Vec2::new(-r * 0.32, -r * 0.05), c + Vec2::new(r * 0.32, -r * 0.05)], st);
            p.line_segment([c + Vec2::new(-r * 0.32, r * 0.32), c + Vec2::new(r * 0.32, r * 0.32)], st);
        }
        UiIcon::Save => {
            // Floppy disk silhouette with chamfered top-right corner, shutter & label
            let l = c.x - r * 0.74;
            let ri = c.x + r * 0.74;
            let t = c.y - r * 0.74;
            let b = c.y + r * 0.74;
            let cut = r * 0.34;
            p.line_segment([Pos2::new(l, t), Pos2::new(ri - cut, t)], st);
            p.line_segment([Pos2::new(ri - cut, t), Pos2::new(ri, t + cut)], st);
            p.line_segment([Pos2::new(ri, t + cut), Pos2::new(ri, b)], st);
            p.line_segment([Pos2::new(ri, b), Pos2::new(l, b)], st);
            p.line_segment([Pos2::new(l, b), Pos2::new(l, t)], st);
            let shutter = Rect::from_min_max(
                Pos2::new(c.x - r * 0.42, t),
                Pos2::new(c.x + r * 0.22, t + r * 0.48),
            );
            p.rect_stroke(shutter, CornerRadius::ZERO, st, egui::StrokeKind::Inside);
            let lbl = Rect::from_min_max(
                Pos2::new(c.x - r * 0.42, c.y + r * 0.16),
                Pos2::new(c.x + r * 0.42, b),
            );
            p.rect_stroke(lbl, CornerRadius::ZERO, st, egui::StrokeKind::Inside);
        }
        UiIcon::Rename => {
            // Clean slanted pencil with nib triangle and eraser band
            let tip = c + Vec2::new(-r * 0.74, r * 0.74);
            let p1 = c + Vec2::new(-r * 0.54, r * 0.24);
            let p2 = c + Vec2::new(-r * 0.24, r * 0.54);
            let e1 = c + Vec2::new(r * 0.32, -r * 0.62);
            let e2 = c + Vec2::new(r * 0.62, -r * 0.32);
            p.line_segment([p1, e1], st);
            p.line_segment([p2, e2], st);
            p.line_segment([e1, e2], st);
            p.line_segment([p1, tip], st);
            p.line_segment([p2, tip], st);
            p.line_segment([p1, p2], st);
        }
        UiIcon::Insert => {
            p.line_segment([c + Vec2::new(-r * 0.7, 0.0), c + Vec2::new(r * 0.65, 0.0)], st);
            p.line_segment([c + Vec2::new(r * 0.18, -r * 0.52), c + Vec2::new(r * 0.68, 0.0)], st);
            p.line_segment([c + Vec2::new(r * 0.18, r * 0.52), c + Vec2::new(r * 0.68, 0.0)], st);
            p.line_segment([c + Vec2::new(-r * 0.75, -r * 0.65), c + Vec2::new(-r * 0.75, r * 0.65)], st);
        }
        UiIcon::Send => {
            p.line_segment([c + Vec2::new(-r * 0.75, 0.0), c + Vec2::new(r * 0.65, 0.0)], st);
            p.line_segment([c + Vec2::new(r * 0.15, -r * 0.58), c + Vec2::new(r * 0.72, 0.0)], st);
            p.line_segment([c + Vec2::new(r * 0.15, r * 0.58), c + Vec2::new(r * 0.72, 0.0)], st);
        }
        UiIcon::SidebarLeft => {
            let bx = Rect::from_center_size(c, Vec2::new(r * 1.65, r * 1.4));
            p.rect_stroke(bx, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            let split_x = bx.left() + bx.width() * 0.35;
            p.line_segment([Pos2::new(split_x, bx.top()), Pos2::new(split_x, bx.bottom())], st);
        }
        UiIcon::SidebarRight => {
            let bx = Rect::from_center_size(c, Vec2::new(r * 1.65, r * 1.4));
            p.rect_stroke(bx, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            let split_x = bx.right() - bx.width() * 0.35;
            p.line_segment([Pos2::new(split_x, bx.top()), Pos2::new(split_x, bx.bottom())], st);
        }
        UiIcon::PanelBottom => {
            let bx = Rect::from_center_size(c, Vec2::new(r * 1.65, r * 1.4));
            p.rect_stroke(bx, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            let split_y = bx.bottom() - bx.height() * 0.38;
            p.line_segment([Pos2::new(bx.left(), split_y), Pos2::new(bx.right(), split_y)], st);
        }
        UiIcon::NewFile => {
            // Folded dog-ear document with crisp bottom-right '+' badge
            let l = c.x - r * 0.68;
            let ri = c.x + r * 0.38;
            let t = c.y - r * 0.82;
            let b = c.y + r * 0.78;
            let fold = r * 0.36;
            p.line_segment([Pos2::new(l, t), Pos2::new(ri - fold, t)], st);
            p.line_segment([Pos2::new(ri - fold, t), Pos2::new(ri, t + fold)], st);
            p.line_segment([Pos2::new(ri - fold, t), Pos2::new(ri - fold, t + fold)], st);
            p.line_segment([Pos2::new(ri - fold, t + fold), Pos2::new(ri, t + fold)], st);
            p.line_segment([Pos2::new(ri, t + fold), Pos2::new(ri, c.y + r * 0.14)], st);
            p.line_segment([Pos2::new(l, t), Pos2::new(l, b)], st);
            p.line_segment([Pos2::new(l, b), Pos2::new(c.x + r * 0.12, b)], st);
            let pc = c + Vec2::new(r * 0.56, r * 0.52);
            p.line_segment([pc + Vec2::new(-r * 0.32, 0.0), pc + Vec2::new(r * 0.32, 0.0)], st);
            p.line_segment([pc + Vec2::new(0.0, -r * 0.32), pc + Vec2::new(0.0, r * 0.32)], st);
        }
        UiIcon::NewFolder | UiIcon::OpenFolder => {
            let tab = Rect::from_min_max(c + Vec2::new(-r * 0.85, -r * 0.66), c + Vec2::new(-r * 0.12, -r * 0.36));
            let body = Rect::from_min_max(c + Vec2::new(-r * 0.85, -r * 0.42), c + Vec2::new(r * 0.82, r * 0.66));
            p.rect_stroke(tab, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            if matches!(icon, UiIcon::NewFolder) {
                p.line_segment([body.left_top(), body.left_bottom()], st);
                p.line_segment([body.left_bottom(), Pos2::new(c.x + r * 0.1, body.bottom())], st);
                p.line_segment([body.left_top(), body.right_top()], st);
                p.line_segment([body.right_top(), Pos2::new(body.right(), c.y + r * 0.06)], st);
                let pc = c + Vec2::new(r * 0.56, r * 0.48);
                p.line_segment([pc + Vec2::new(-r * 0.32, 0.0), pc + Vec2::new(r * 0.32, 0.0)], st);
                p.line_segment([pc + Vec2::new(0.0, -r * 0.32), pc + Vec2::new(0.0, r * 0.32)], st);
            } else {
                p.rect_stroke(body, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            }
        }
        UiIcon::CollapseAll => {
            // Theme-independent Codicon Collapse All (exposed back L-shape + front square with '-')
            let back_tl = c + Vec2::new(-r * 0.72, -r * 0.74);
            let front = Rect::from_min_size(c + Vec2::new(-r * 0.32, -r * 0.32), Vec2::new(r * 1.12, r * 1.12));
            p.line_segment([back_tl, Pos2::new(c.x + r * 0.42, back_tl.y)], st);
            p.line_segment([back_tl, Pos2::new(back_tl.x, c.y + r * 0.42)], st);
            p.line_segment([Pos2::new(back_tl.x, c.y + r * 0.42), Pos2::new(front.left(), c.y + r * 0.42)], st);
            p.line_segment([Pos2::new(c.x + r * 0.42, back_tl.y), Pos2::new(c.x + r * 0.42, front.top())], st);
            p.rect_stroke(front, CornerRadius::same(1), st, egui::StrokeKind::Inside);
            p.line_segment([front.center() + Vec2::new(-r * 0.3, 0.0), front.center() + Vec2::new(r * 0.3, 0.0)], st);
        }
        UiIcon::ChevronRight => {
            p.line_segment([c + Vec2::new(-r * 0.28, -r * 0.52), c + Vec2::new(r * 0.3, 0.0)], st);
            p.line_segment([c + Vec2::new(r * 0.3, 0.0), c + Vec2::new(-r * 0.28, r * 0.52)], st);
        }
        UiIcon::ChevronDown => {
            p.line_segment([c + Vec2::new(-r * 0.52, -r * 0.24), c + Vec2::new(0.0, r * 0.32)], st);
            p.line_segment([c + Vec2::new(0.0, r * 0.32), c + Vec2::new(r * 0.52, -r * 0.24)], st);
        }
        UiIcon::ChevronUp => {
            p.line_segment([c + Vec2::new(-r * 0.52, r * 0.24), c + Vec2::new(0.0, -r * 0.32)], st);
            p.line_segment([c + Vec2::new(0.0, -r * 0.32), c + Vec2::new(r * 0.52, r * 0.24)], st);
        }
        UiIcon::MoreDots => {
            for dx in [-r * 0.68, 0.0, r * 0.68] {
                p.circle_filled(c + Vec2::new(dx, 0.0), (r * 0.16).max(1.2), color);
            }
        }
        UiIcon::Minimize => {
            p.line_segment([c + Vec2::new(-r * 0.65, 0.0), c + Vec2::new(r * 0.65, 0.0)], st);
        }
        UiIcon::Maximize => {
            let bx = Rect::from_center_size(c, Vec2::splat(r * 1.25));
            p.rect_stroke(bx, CornerRadius::same(1), st, egui::StrokeKind::Inside);
        }
        UiIcon::Sun => {
            p.circle_stroke(c, r * 0.45, st);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(ang.cos(), ang.sin());
                p.line_segment([c + dir * (r * 0.62), c + dir * (r * 0.92)], st);
            }
        }
        UiIcon::Moon => {
            // Theme-independent crescent moon arc (no hardcoded gray mask blob)
            let outer_r = r * 0.74;
            let segs = 16;
            let a_start = 0.45_f32;
            let a_end = std::f32::consts::TAU - 1.15_f32;
            for i in 0..segs {
                let a0 = a_start + (i as f32 / segs as f32) * (a_end - a_start);
                let a1 = a_start + ((i + 1) as f32 / segs as f32) * (a_end - a_start);
                p.line_segment(
                    [c + Vec2::new(a0.cos(), a0.sin()) * outer_r, c + Vec2::new(a1.cos(), a1.sin()) * outer_r],
                    st,
                );
            }
            let ic = c + Vec2::new(r * 0.32, -r * 0.24);
            let inner_r = r * 0.56;
            let ia_start = 1.65_f32;
            let ia_end = std::f32::consts::PI * 1.48;
            for i in 0..10 {
                let a0 = ia_start + (i as f32 / 10.0) * (ia_end - ia_start);
                let a1 = ia_start + ((i + 1) as f32 / 10.0) * (ia_end - ia_start);
                p.line_segment(
                    [ic + Vec2::new(a0.cos(), a0.sin()) * inner_r, ic + Vec2::new(a1.cos(), a1.sin()) * inner_r],
                    st,
                );
            }
        }
    }
}

/// Resolve file/folder badge label and color fallback when SVG pack is disabled/missing.
pub fn file_icon_spec(path: &Path, theme: IconThemeKind, palette: &ThemePalette) -> (&'static str, Color32) {
    if path.is_dir() {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
        let color = match theme {
            IconThemeKind::Minimal => palette.text_muted,
            _ => match name.as_str() {
                "src" => Color32::from_rgb(78, 201, 176),
                "tests" | "test" => Color32::from_rgb(106, 176, 76),
                "logo" | "assets" | "images" | "img" | "icons" => Color32::from_rgb(197, 134, 192),
                "docs" | "doc" => Color32::from_rgb(86, 156, 214),
                _ => Color32::from_rgb(144, 164, 174),
            },
        };
        return ("DIR", color);
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let (glyph, color) = match ext.as_str() {
        "rs" => ("RS", Color32::from_rgb(222, 130, 80)),
        "py" => ("PY", Color32::from_rgb(75, 160, 220)),
        "js" | "jsx" => ("JS", Color32::from_rgb(230, 200, 70)),
        "ts" | "tsx" => ("TS", Color32::from_rgb(60, 140, 210)),
        "c" | "h" => ("C", Color32::from_rgb(100, 150, 225)),
        "cpp" | "cc" | "hpp" => ("C+", Color32::from_rgb(100, 145, 235)),
        "go" => ("GO", Color32::from_rgb(70, 190, 210)),
        "java" => ("JV", Color32::from_rgb(220, 100, 90)),
        "sh" | "bash" => ("SH", Color32::from_rgb(120, 200, 120)),
        "html" | "htm" => ("HT", Color32::from_rgb(228, 110, 60)),
        "css" | "scss" => ("CS", Color32::from_rgb(80, 150, 230)),
        "json" => ("{}", Color32::from_rgb(203, 203, 65)),
        "toml" => ("TM", Color32::from_rgb(156, 175, 190)),
        "yml" | "yaml" => ("YM", Color32::from_rgb(203, 95, 110)),
        "md" => ("MD", Color32::from_rgb(81, 154, 226)),
        "sql" => ("SQ", Color32::from_rgb(220, 165, 65)),
        _ => ("TX", Color32::from_rgb(150, 155, 165)),
    };
    let final_col = if theme == IconThemeKind::Minimal {
        palette.text_muted
    } else {
        color
    };
    (glyph, final_col)
}

/// Draw the REAL `vscode-icons` SVG icon from `icons/icons/` (with graceful fallback to Material/Minimal).
pub fn draw_tree_icon_with_pack(
    ui: &mut egui::Ui,
    pack: &CustomIconPack,
    path: &Path,
    expanded: bool,
    icon_theme: IconThemeKind,
    palette: &ThemePalette,
) {
    let size = Vec2::new(16.0, 16.0);
    if icon_theme == IconThemeKind::Seti && pack.has_svg_pack() {
        let svg_name = vscode_svg_for_path(path, expanded);
        if let Some(tex) = pack.get_svg(ui.ctx(), svg_name) {
            ui.image((tex.id(), size));
            return;
        }
    }

    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    let (_, color) = file_icon_spec(path, icon_theme, palette);
    if path.is_dir() {
        let top_tab = Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, rect.top() + 2.5),
            Pos2::new(rect.left() + 7.5, rect.top() + 5.5),
        );
        let body = Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, rect.top() + 4.5),
            Pos2::new(rect.right() - 1.0, rect.bottom() - 2.0),
        );
        p.rect_filled(top_tab, CornerRadius::same(1), color);
        p.rect_filled(body, CornerRadius::same(2), color.linear_multiply(if expanded { 0.95 } else { 0.75 }));
    } else {
        let (glyph, _) = file_icon_spec(path, icon_theme, palette);
        let badge = Rect::from_center_size(rect.center(), Vec2::new(14.5, 13.0));
        if icon_theme == IconThemeKind::Minimal {
            let doc = Rect::from_center_size(rect.center(), Vec2::new(10.0, 12.0));
            p.rect_stroke(doc, CornerRadius::same(1), Stroke::new(1.1, palette.text_muted), egui::StrokeKind::Inside);
        } else {
            p.rect_filled(badge, CornerRadius::same(3), color.linear_multiply(0.22));
            p.rect_stroke(badge, CornerRadius::same(3), Stroke::new(1.0, color), egui::StrokeKind::Inside);
            p.text(
                badge.center(),
                egui::Align2::CENTER_CENTER,
                glyph,
                egui::FontId::new(7.2, egui::FontFamily::Monospace),
                color,
            );
        }
    }
}

include!(concat!(env!("OUT_DIR"), "/embedded_logo.rs"));

/// Compile-time embedded application logo texture.
pub fn load_embedded_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    if EMBEDDED_APP_LOGO.is_empty() {
        return None;
    }
    let img = image::load_from_memory(EMBEDDED_APP_LOGO).ok()?;
    // Pre-scale with Triangle filter so small 18–22px title-bar icons stay solid and crisp
    let scaled = if img.width() > 64 || img.height() > 64 {
        img.resize_exact(64, 64, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = scaled.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_image = ColorImage::from_rgba_unmultiplied(size, &rgba.into_raw());
    Some(ctx.load_texture("cube_app_logo", color_image, TextureOptions::LINEAR))
}

/// Compile-time embedded OS window/taskbar icon.
pub fn load_embedded_window_icon() -> Option<egui::IconData> {
    if EMBEDDED_APP_ICON.is_empty() {
        return None;
    }
    let img = image::load_from_memory(EMBEDDED_APP_ICON).ok()?.to_rgba8();
    let width = img.width();
    let height = img.height();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

/// Animated startup splash screen decoded from `logo/poster_loader.gif`.
/// Dropped immediately once finished so it uses 0 MB of RAM during normal editing.
pub struct StartupSplash {
    frames: Vec<(TextureHandle, std::time::Duration)>,
    aspect: f32,
    started_at: std::time::Instant,
    frame_idx: usize,
    last_switch: std::time::Instant,
    total_duration: std::time::Duration,
}

impl StartupSplash {
    pub fn load(ctx: &egui::Context) -> Option<Self> {
        use image::AnimationDecoder;
        if EMBEDDED_POSTER_GIF.is_empty() {
            return None;
        }
        let cursor = std::io::Cursor::new(EMBEDDED_POSTER_GIF);
        let decoder = image::codecs::gif::GifDecoder::new(cursor).ok()?;
        let mut frames = Vec::new();
        let mut aspect = 16.0 / 9.0;
        let mut total_ms: u64 = 0;

        for (i, frame_res) in decoder.into_frames().take(60).enumerate() {
            let Ok(frame) = frame_res else {
                continue;
            };
            let (num, den) = frame.delay().numer_denom_ms();
            let delay_ms = if den > 0 { (num / den).clamp(20, 250) } else { 50 } as u64;
            let buf = frame.into_buffer();
            let w = buf.width();
            let h = buf.height();
            if i == 0 && h > 0 {
                aspect = w as f32 / h as f32;
            }
            let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &buf.into_raw());
            let tex = ctx.load_texture(format!("cube_splash_{i}"), ci, TextureOptions::LINEAR);
            frames.push((tex, std::time::Duration::from_millis(delay_ms)));
            total_ms = total_ms.saturating_add(delay_ms);
        }

        if frames.is_empty() {
            return None;
        }
        let now = std::time::Instant::now();
        let total_duration = std::time::Duration::from_millis(total_ms.clamp(1800, 3200));
        Some(Self {
            frames,
            aspect,
            started_at: now,
            frame_idx: 0,
            last_switch: now,
            total_duration,
        })
    }

    /// Renders the centered splash screen overlay. Returns `true` when done (caller should drop it).
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        let elapsed = self.started_at.elapsed();
        let dismissed = ctx.input(|i| i.pointer.any_pressed() || i.keys_down.iter().next().is_some());
        if dismissed || elapsed >= self.total_duration {
            return true;
        }

        let current_delay = self.frames[self.frame_idx].1;
        if self.last_switch.elapsed() >= current_delay {
            self.frame_idx = (self.frame_idx + 1) % self.frames.len();
            self.last_switch = std::time::Instant::now();
        }
        ctx.request_repaint_after(self.frames[self.frame_idx].1.min(std::time::Duration::from_millis(33)));

        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("cube_startup_splash"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(10, 10, 12));

                let max_w = (screen.width() * 0.62).min(680.0).max(200.0);
                let max_h = (screen.height() * 0.62).min(460.0).max(160.0);
                let mut draw_w = max_w;
                let mut draw_h = draw_w / self.aspect.max(0.2);
                if draw_h > max_h {
                    draw_h = max_h;
                    draw_w = draw_h * self.aspect;
                }
                let img_rect = Rect::from_center_size(rect.center(), Vec2::new(draw_w, draw_h));
                let tex = &self.frames[self.frame_idx].0;
                ui.painter().image(
                    tex.id(),
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            });

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_pack_resolves_and_rasterizes() {
        let dirs = resolve_icon_base_dirs("icons");
        assert!(!dirs.is_empty(), "expected icons directory to resolve");

        let svg_dir = dirs
            .iter()
            .flat_map(|b| [b.join("icons"), b.join("vscode-icons-master").join("icons"), b.to_path_buf()])
            .find(|p| p.is_dir() && p.join("default_file.svg").is_file())
            .expect("expected SVG pack directory containing default_file.svg");

        for sample in [
            "default_file.svg",
            "default_folder.svg",
            "default_folder_opened.svg",
            "file_type_rust.svg",
            "file_type_python.svg",
            "file_type_js_official.svg",
            "file_type_typescript_official.svg",
        ] {
            let path = svg_dir.join(sample);
            assert!(path.is_file(), "missing expected SVG: {}", path.display());
            let data = std::fs::read(&path).expect("read svg");
            let opt = resvg::usvg::Options::default();
            let tree = resvg::usvg::Tree::from_data(&data, &opt).expect("parse svg");
            let mut pixmap = resvg::tiny_skia::Pixmap::new(32, 32).expect("pixmap");
            let size = tree.size();
            let scale = (32.0 / size.width().max(1.0)).min(32.0 / size.height().max(1.0));
            let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
            resvg::render(&tree, transform, &mut pixmap.as_mut());
            let has_opaque_pixels = pixmap.data().chunks_exact(4).any(|px| px[3] > 0);
            assert!(has_opaque_pixels, "SVG rasterized empty: {}", sample);
        }
    }
}
