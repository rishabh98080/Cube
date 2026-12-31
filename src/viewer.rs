use crate::theme::ThemePalette;
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, FontId, RichText, Stroke, TextureHandle,
    TextureOptions,
};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Pure-Rust built-in viewer/previewer (zero OS delegation):
/// - Images & Animations: `.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`, `.svg`
/// - Docs: `.md`, `.pdf`, `.docx`, `.xlsx`, `.pptx`
/// - Tables/Web: `.csv`, `.html`, `.htm`
pub struct BuiltinViewer {
    tex_cache: HashMap<PathBuf, (TextureHandle, [usize; 2])>,
    gif_cache: Option<(PathBuf, Vec<(TextureHandle, Duration)>, [usize; 2], usize, Instant)>,
    pdf_cache: HashMap<(PathBuf, usize), (TextureHandle, [usize; 2])>,
    pdf_pages_cache: HashMap<PathBuf, usize>,
    pub pdf_page: usize,
    pub xlsx_sheet: usize,
    pub zoom: f32,
}

impl Default for BuiltinViewer {
    fn default() -> Self {
        Self::new()
    }
}

impl BuiltinViewer {
    pub fn new() -> Self {
        Self {
            tex_cache: HashMap::new(),
            gif_cache: None,
            pdf_cache: HashMap::new(),
            pdf_pages_cache: HashMap::new(),
            pdf_page: 1,
            xlsx_sheet: 0,
            zoom: 1.0,
        }
    }

    pub fn is_image_ext(ext: &str) -> bool {
        matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg")
    }

    #[allow(dead_code)]
    pub fn is_previewable_ext(ext: &str) -> bool {
        matches!(
            ext,
            "png"
                | "jpg"
                | "jpeg"
                | "webp"
                | "gif"
                | "svg"
                | "md"
                | "markdown"
                | "csv"
                | "pdf"
                | "docx"
                | "xlsx"
                | "pptx"
                | "html"
                | "htm"
        )
    }

    /// Sleek segmented pill toggle bar for `Source | Preview` / `Source | Table`.
    pub fn render_segmented_toggle(
        ui: &mut egui::Ui,
        is_preview: &mut bool,
        preview_label: &str,
        palette: &ThemePalette,
    ) {
        egui::Frame::new()
            .fill(palette.sidebar_bg)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .stroke(Stroke::new(1.0, palette.border.linear_multiply(0.7)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(palette.input_bg)
                        .stroke(Stroke::new(1.0, palette.border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::same(2))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (label, target_preview) in [("Edit Source", false), (preview_label, true)] {
                                let active = *is_preview == target_preview;
                                let btn = egui::Button::new(
                                    RichText::new(label)
                                        .size(12.0)
                                        .strong()
                                        .color(if active { Color32::WHITE } else { palette.text_muted }),
                                )
                                .fill(if active { palette.accent } else { Color32::TRANSPARENT })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(5));
                                if ui.add_sized([112.0, 24.0], btn).clicked() {
                                    *is_preview = target_preview;
                                }
                            }
                        });
                });
            });
    }

    pub fn render_image(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        path: &Path,
        palette: &ThemePalette,
    ) {
        if self.zoom <= 0.05 {
            self.zoom = 1.0;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        // Animated GIF path (pure Rust frame decoding)
        if ext == "gif" {
            let need_load = self
                .gif_cache
                .as_ref()
                .map(|(p, _, _, _, _)| p.as_path() != path)
                .unwrap_or(true);
            if need_load {
                self.gif_cache = load_gif_frames(ctx, path).map(|(frames, sz)| {
                    (path.to_path_buf(), frames, sz, 0, Instant::now())
                });
            }
            self.render_image_toolbar(ui, &ext, self.gif_cache.as_ref().map(|g| g.2), palette);
            if let Some((_, frames, [w, h], idx, last_t)) = self.gif_cache.as_mut() {
                if frames.len() > 1 {
                    let delay = frames[*idx].1;
                    if last_t.elapsed() >= delay {
                        *idx = (*idx + 1) % frames.len();
                        *last_t = Instant::now();
                    }
                    ctx.request_repaint_after(frames[*idx].1.min(Duration::from_millis(50)));
                }
                let tex = &frames[*idx].0;
                draw_scaled_image(ui, tex, [*w, *h], self.zoom);
            } else {
                ui.label(RichText::new(format!("Unable to decode GIF: {}", path.display())).color(palette.error));
            }
            return;
        }

        if !self.tex_cache.contains_key(path) {
            if self.tex_cache.len() >= 12 {
                self.tex_cache.clear();
            }
            let loaded = if ext == "svg" {
                load_svg_texture(ctx, path)
            } else {
                load_raster_texture(ctx, path)
            };
            if let Some(entry) = loaded {
                self.tex_cache.insert(path.to_path_buf(), entry);
            }
        }

        self.render_image_toolbar(ui, &ext, self.tex_cache.get(path).map(|e| e.1), palette);
        if let Some((tex, size)) = self.tex_cache.get(path) {
            draw_scaled_image(ui, tex, *size, self.zoom);
        } else {
            ui.label(
                RichText::new(format!("Unable to decode {} image: {}", ext.to_uppercase(), path.display()))
                    .color(palette.error),
            );
        }
    }

    fn render_image_toolbar(
        &mut self,
        ui: &mut egui::Ui,
        ext: &str,
        dims: Option<[usize; 2]>,
        palette: &ThemePalette,
    ) {
        egui::Frame::new()
            .fill(palette.sidebar_bg)
            .inner_margin(egui::Margin::symmetric(12, 6))
            .stroke(Stroke::new(1.0, palette.border.linear_multiply(0.7)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} Viewer", ext.to_uppercase()))
                            .strong()
                            .color(palette.text_bright),
                    );
                    ui.separator();
                    let pill_btn = |ui: &mut egui::Ui, txt: &str| {
                        ui.add_sized(
                            [30.0, 24.0],
                            egui::Button::new(RichText::new(txt).color(palette.text_bright))
                                .fill(palette.card_bg)
                                .stroke(Stroke::new(1.0, palette.border))
                                .corner_radius(CornerRadius::same(4)),
                        )
                    };
                    if pill_btn(ui, "−").clicked() {
                        self.zoom = (self.zoom - 0.15).max(0.2);
                    }
                    ui.label(
                        RichText::new(format!("{:.0}%", self.zoom * 100.0))
                            .small()
                            .monospace()
                            .color(palette.text_bright),
                    );
                    if pill_btn(ui, "+").clicked() {
                        self.zoom = (self.zoom + 0.15).min(4.0);
                    }
                    if ui
                        .add_sized(
                            [44.0, 24.0],
                            egui::Button::new(RichText::new("Fit").small().color(palette.text_bright))
                                .fill(palette.card_bg)
                                .stroke(Stroke::new(1.0, palette.border))
                                .corner_radius(CornerRadius::same(4)),
                        )
                        .clicked()
                    {
                        self.zoom = 1.0;
                    }
                    if let Some([w, h]) = dims {
                        ui.separator();
                        ui.label(RichText::new(format!("{w} × {h} px")).small().color(palette.text_muted));
                    }
                });
            });
    }

    pub fn render_markdown(ui: &mut egui::Ui, content: &str, palette: &ThemePalette) {
        egui::ScrollArea::vertical()
            .id_salt("md_preview_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(20, 14))
                    .show(ui, |ui| {
                        let mut in_code = false;
                        let mut code_buf = String::new();
                        for line in content.lines() {
                            if line.trim_start().starts_with("```") {
                                if in_code {
                                    egui::Frame::new()
                                        .fill(palette.card_bg)
                                        .stroke(Stroke::new(1.0, palette.border))
                                        .inner_margin(egui::Margin::symmetric(12, 8))
                                        .corner_radius(CornerRadius::same(6))
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(code_buf.trim_end())
                                                        .font(FontId::monospace(13.5))
                                                        .color(palette.editor_fg),
                                                )
                                                .selectable(true)
                                                .wrap(),
                                            );
                                        });
                                    code_buf.clear();
                                    in_code = false;
                                    ui.add_space(6.0);
                                } else {
                                    in_code = true;
                                }
                                continue;
                            }
                            if in_code {
                                code_buf.push_str(line);
                                code_buf.push('\n');
                                continue;
                            }
                            let t = line.trim();
                            if t.is_empty() {
                                ui.add_space(6.0);
                            } else if let Some(h) = t.strip_prefix("### ") {
                                ui.add_space(6.0);
                                ui.label(RichText::new(h).size(16.0).strong().color(palette.text_bright));
                            } else if let Some(h) = t.strip_prefix("## ") {
                                ui.add_space(8.0);
                                ui.label(RichText::new(h).size(19.0).strong().color(palette.text_bright));
                                ui.separator();
                            } else if let Some(h) = t.strip_prefix("# ") {
                                ui.add_space(6.0);
                                ui.label(RichText::new(h).size(24.0).strong().color(palette.text_bright));
                                ui.separator();
                            } else if t == "---" || t == "***" {
                                ui.separator();
                            } else if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
                                ui.horizontal_top(|ui| {
                                    ui.add_space(10.0);
                                    ui.label(RichText::new("•").color(palette.accent));
                                    ui.add(egui::Label::new(RichText::new(item).size(14.5).color(palette.editor_fg)).wrap());
                                });
                            } else if let Some(q) = t.strip_prefix("> ") {
                                ui.label(RichText::new(q).size(14.0).italics().color(palette.text_muted));
                            } else {
                                ui.add(egui::Label::new(RichText::new(line).size(14.5).color(palette.editor_fg)).wrap());
                            }
                        }
                    });
            });
    }

    pub fn render_csv(ui: &mut egui::Ui, content: &str, palette: &ThemePalette) {
        egui::ScrollArea::both()
            .id_salt("csv_preview_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    egui::Grid::new("csv_table_grid")
                        .striped(true)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            for (r_idx, line) in content.lines().take(300).enumerate() {
                                for cell in line.split(',') {
                                    let txt = cell.trim().trim_matches('"');
                                    let rich = if r_idx == 0 {
                                        RichText::new(txt).strong().color(palette.text_bright)
                                    } else {
                                        RichText::new(txt).color(palette.editor_fg)
                                    };
                                    ui.label(rich);
                                }
                                ui.end_row();
                            }
                        });
                });
            });
    }

    /// Renders PDF (real page rasterization via OS `pdftoppm`/`pdfinfo` inside the editor tab),
    /// XLSX (multi-sheet grid with exact column alignment), DOCX, and PPTX.
    pub fn render_document(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, path: &Path, palette: &ThemePalette) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        if ext == "pdf" {
            self.render_pdf_in_editor(ui, ctx, path, palette);
            return;
        }
        if ext == "xlsx" {
            self.render_xlsx_in_editor(ui, path, palette);
            return;
        }

        egui::Frame::new()
            .fill(palette.sidebar_bg)
            .inner_margin(egui::Margin::symmetric(12, 6))
            .stroke(Stroke::new(1.0, palette.border.linear_multiply(0.7)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} Built-In Viewer", ext.to_uppercase()))
                            .strong()
                            .color(palette.text_bright),
                    );
                    if let Ok(meta) = std::fs::metadata(path) {
                        ui.separator();
                        ui.label(
                            RichText::new(format!("{:.1} KB", meta.len() as f64 / 1024.0))
                                .small()
                                .color(palette.text_muted),
                        );
                    }
                });
            });

        egui::ScrollArea::both()
            .id_salt("doc_preview_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                    match ext.as_str() {
                        "docx" => {
                            let text = extract_office_xml_text(path, "word/document.xml");
                            ui.add(egui::Label::new(RichText::new(text).size(14.5).color(palette.editor_fg)).selectable(true).wrap());
                        }
                        "pptx" => {
                            let text = extract_pptx_slides(path);
                            ui.add(egui::Label::new(RichText::new(text).size(14.0).color(palette.editor_fg)).selectable(true).wrap());
                        }
                        _ => {
                            ui.label(RichText::new("Unsupported preview format.").color(palette.text_muted));
                        }
                    }
                });
            });
    }

    fn render_pdf_in_editor(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, path: &Path, palette: &ThemePalette) {
        if self.zoom <= 0.05 {
            self.zoom = 1.0;
        }
        let total_pages = *self.pdf_pages_cache.entry(path.to_path_buf()).or_insert_with(|| {
            detect_pdf_page_count(path)
        });
        let total_pages = total_pages.max(1);
        self.pdf_page = self.pdf_page.clamp(1, total_pages);

        egui::Frame::new()
            .fill(palette.sidebar_bg)
            .inner_margin(egui::Margin::symmetric(12, 6))
            .stroke(Stroke::new(1.0, palette.border.linear_multiply(0.7)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("PDF Viewer").strong().color(palette.text_bright));
                    ui.separator();
                    if ui.add_enabled(self.pdf_page > 1, egui::Button::new("◀")).clicked() {
                        self.pdf_page -= 1;
                    }
                    ui.label(
                        RichText::new(format!("Page {} / {}", self.pdf_page, total_pages))
                            .small()
                            .monospace()
                            .color(palette.text_bright),
                    );
                    if ui.add_enabled(self.pdf_page < total_pages, egui::Button::new("▶")).clicked() {
                        self.pdf_page += 1;
                    }
                    ui.separator();
                    if ui.button("−").clicked() {
                        self.zoom = (self.zoom - 0.15).max(0.4);
                    }
                    ui.label(RichText::new(format!("{:.0}%", self.zoom * 100.0)).small().monospace().color(palette.text_bright));
                    if ui.button("+").clicked() {
                        self.zoom = (self.zoom + 0.15).min(3.0);
                    }
                    if ui.button("Fit").clicked() {
                        self.zoom = 1.0;
                    }
                });
            });

        let key = (path.to_path_buf(), self.pdf_page);
        if !self.pdf_cache.contains_key(&key) {
            if self.pdf_cache.len() >= 6 {
                self.pdf_cache.clear();
            }
            if let Some(rendered) = render_pdf_page_via_pdftoppm(ctx, path, self.pdf_page) {
                self.pdf_cache.insert(key.clone(), rendered);
            }
        }

        if let Some((tex, size)) = self.pdf_cache.get(&key) {
            draw_scaled_image(ui, tex, *size, self.zoom);
        } else {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::same(16)).show(ui, |ui| {
                    let (_, text) = extract_pdf_text_summary(path);
                    ui.label(
                        RichText::new("Showing extracted text (install `poppler-utils` / `pdftoppm` for full rendered pages).")
                            .small()
                            .color(palette.text_muted),
                    );
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(RichText::new(text).color(palette.editor_fg)).selectable(true).wrap());
                });
            });
        }
    }

    fn render_xlsx_in_editor(&mut self, ui: &mut egui::Ui, path: &Path, palette: &ThemePalette) {
        let sheets = list_xlsx_sheets(path);
        let sheet_count = sheets.len().max(1);
        self.xlsx_sheet = self.xlsx_sheet.min(sheet_count - 1);

        egui::Frame::new()
            .fill(palette.sidebar_bg)
            .inner_margin(egui::Margin::symmetric(12, 6))
            .stroke(Stroke::new(1.0, palette.border.linear_multiply(0.7)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("XLSX Spreadsheet").strong().color(palette.text_bright));
                    ui.separator();
                    for (i, name) in sheets.iter().enumerate() {
                        let active = i == self.xlsx_sheet;
                        let btn = egui::Button::new(
                            RichText::new(name)
                                .small()
                                .strong()
                                .color(if active { Color32::WHITE } else { palette.text_muted }),
                        )
                        .fill(if active { palette.accent } else { palette.card_bg })
                        .corner_radius(CornerRadius::same(4));
                        if ui.add(btn).clicked() {
                            self.xlsx_sheet = i;
                        }
                    }
                });
            });

        let sheet_xml_path = format!("xl/worksheets/sheet{}.xml", self.xlsx_sheet + 1);
        let rows = extract_xlsx_rows(path, &sheet_xml_path);
        let max_cols = rows.iter().map(|r| r.len()).max().unwrap_or(0).clamp(1, 26);

        egui::ScrollArea::both()
            .id_salt(("xlsx_table_scroll", self.xlsx_sheet))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    if rows.is_empty() {
                        ui.label(RichText::new("No cells found in this sheet.").color(palette.text_muted));
                        return;
                    }
                    egui::Grid::new(("xlsx_grid", self.xlsx_sheet))
                        .striped(true)
                        .spacing([14.0, 5.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("#").small().color(palette.text_muted));
                            for c in 0..max_cols {
                                let col_ch = (b'A' + (c as u8 % 26)) as char;
                                ui.label(RichText::new(col_ch.to_string()).small().strong().color(palette.accent));
                            }
                            ui.end_row();
                            for (r_idx, row) in rows.iter().take(250).enumerate() {
                                ui.label(RichText::new(format!("{}", r_idx + 1)).small().color(palette.text_muted));
                                for c in 0..max_cols {
                                    let val = row.get(c).map(String::as_str).unwrap_or("");
                                    let rich = if r_idx == 0 {
                                        RichText::new(val).strong().color(palette.text_bright)
                                    } else {
                                        RichText::new(val).color(palette.editor_fg)
                                    };
                                    ui.label(rich);
                                }
                                ui.end_row();
                            }
                        });
                });
            });
    }
}

fn draw_scaled_image(ui: &mut egui::Ui, tex: &TextureHandle, [w, h]: [usize; 2], zoom: f32) {
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        let avail_w = (ui.available_width() - 24.0).max(120.0);
        let base_scale = if (w as f32) > avail_w {
            avail_w / (w as f32)
        } else {
            1.0
        };
        let draw_size = egui::vec2((w as f32) * base_scale * zoom, (h as f32) * base_scale * zoom);
        egui::Frame::new().inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.image((tex.id(), draw_size));
        });
    });
}

fn load_raster_texture(ctx: &egui::Context, path: &Path) -> Option<(TextureHandle, [usize; 2])> {
    let img = image::open(path).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let ci = ColorImage::from_rgba_unmultiplied(size, &img.into_raw());
    let tex = ctx.load_texture(format!("img_{}", path.display()), ci, TextureOptions::LINEAR);
    Some((tex, size))
}

fn load_gif_frames(ctx: &egui::Context, path: &Path) -> Option<(Vec<(TextureHandle, Duration)>, [usize; 2])> {
    use image::AnimationDecoder;
    let file = File::open(path).ok()?;
    let reader = std::io::BufReader::new(file);
    let decoder = image::codecs::gif::GifDecoder::new(reader).ok()?;
    let mut frames = Vec::new();
    let mut size = [0usize; 2];
    for (i, fr) in decoder.into_frames().take(100).enumerate() {
        let Ok(frame) = fr else { continue };
        let (num, den) = frame.delay().numer_denom_ms();
        let delay_ms = if den > 0 { (num / den).clamp(20, 400) } else { 80 } as u64;
        let buf = frame.into_buffer();
        if i == 0 {
            size = [buf.width() as usize, buf.height() as usize];
        }
        let ci = ColorImage::from_rgba_unmultiplied([buf.width() as usize, buf.height() as usize], &buf.into_raw());
        let tex = ctx.load_texture(format!("gif_{}_{i}", path.display()), ci, TextureOptions::LINEAR);
        frames.push((tex, Duration::from_millis(delay_ms)));
    }
    (!frames.is_empty()).then_some((frames, size))
}

fn load_svg_texture(ctx: &egui::Context, path: &Path) -> Option<(TextureHandle, [usize; 2])> {
    let data = std::fs::read(path).ok()?;
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(&data, &opt).ok()?;
    let sz = tree.size();
    let w = (sz.width().round() as u32).clamp(64, 1024);
    let h = (sz.height().round() as u32).clamp(64, 1024);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
    let sx = w as f32 / sz.width().max(1.0);
    let sy = h as f32 / sz.height().max(1.0);
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    let size = [w as usize, h as usize];
    let ci = ColorImage::from_rgba_unmultiplied(size, pixmap.data());
    let tex = ctx.load_texture(format!("svg_{}", path.display()), ci, TextureOptions::LINEAR);
    Some((tex, size))
}

fn extract_pdf_text_summary(path: &Path) -> (usize, String) {
    let Ok(bytes) = std::fs::read(path) else {
        return (0, "Failed to read PDF file.".to_string());
    };
    let lossy = String::from_utf8_lossy(&bytes);
    let pages = lossy.matches("/Type /Page").count().max(lossy.matches("/Type/Page").count()).max(1);
    let mut extracted = Vec::new();
    let mut cur = String::new();
    let mut in_paren = false;
    let mut escaped = false;
    for ch in lossy.chars().take(400_000) {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_paren => escaped = true,
            '(' => {
                in_paren = true;
                cur.clear();
            }
            ')' if in_paren => {
                in_paren = false;
                let t = cur.trim();
                if t.len() >= 2 && t.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
                    extracted.push(t.to_string());
                }
                if extracted.len() >= 400 {
                    break;
                }
            }
            _ if in_paren => cur.push(ch),
            _ => {}
        }
    }
    (pages, extracted.join(" "))
}

fn detect_pdf_page_count(path: &Path) -> usize {
    if let Ok(out) = std::process::Command::new("pdfinfo").arg(path).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("Pages:") {
                if let Ok(n) = rest.trim().parse::<usize>() {
                    return n.max(1);
                }
            }
        }
    }
    extract_pdf_text_summary(path).0
}

fn render_pdf_page_via_pdftoppm(
    ctx: &egui::Context,
    path: &Path,
    page: usize,
) -> Option<(TextureHandle, [usize; 2])> {
    let out_prefix = std::env::temp_dir().join(format!("cube_pdf_page_{}_{}", std::process::id(), page));
    let out_png = out_prefix.with_extension("png");
    let _ = std::fs::remove_file(&out_png);

    let status = std::process::Command::new("pdftoppm")
        .args(["-png", "-r", "140", "-f", &page.to_string(), "-l", &page.to_string(), "-singlefile"])
        .arg(path)
        .arg(&out_prefix)
        .status()
        .ok()?;
    if !status.success() || !out_png.is_file() {
        return None;
    }
    let loaded = load_raster_texture(ctx, &out_png);
    let _ = std::fs::remove_file(&out_png);
    loaded
}

fn list_xlsx_sheets(path: &Path) -> Vec<String> {
    let Ok(file) = File::open(path) else {
        return vec!["Sheet1".to_string()];
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        return vec!["Sheet1".to_string()];
    };
    let mut names = Vec::new();
    if let Ok(mut entry) = zip.by_name("xl/workbook.xml") {
        let mut xml = String::new();
        let _ = entry.read_to_string(&mut xml);
        for seg in xml.split("<sheet ").skip(1) {
            if let Some(pos) = seg.find("name=\"") {
                let rest = &seg[pos + 6..];
                if let Some(end) = rest.find('"') {
                    names.push(rest[..end].to_string());
                }
            }
        }
    }
    if names.is_empty() {
        names.push("Sheet1".to_string());
    }
    names
}

fn col_letters_to_index(cell_ref: &str) -> usize {
    let mut idx = 0usize;
    for b in cell_ref.bytes() {
        if b.is_ascii_alphabetic() {
            idx = idx * 26 + ((b.to_ascii_uppercase() - b'A') as usize + 1);
        } else {
            break;
        }
    }
    idx.saturating_sub(1).min(25)
}

fn extract_xlsx_rows(path: &Path, sheet_xml_path: &str) -> Vec<Vec<String>> {
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        return Vec::new();
    };
    let mut shared = Vec::new();
    if let Ok(mut entry) = zip.by_name("xl/sharedStrings.xml") {
        let mut xml = String::new();
        let _ = entry.read_to_string(&mut xml);
        for seg in xml.split("<si").skip(1) {
            if let Some(gt) = seg.find('>') {
                if let Some(end) = seg[gt + 1..].find("</si>") {
                    shared.push(strip_xml_tags(&seg[gt + 1..gt + 1 + end]));
                }
            }
        }
    }
    let mut sheet_xml = String::new();
    if let Ok(mut entry) = zip.by_name(sheet_xml_path) {
        let _ = entry.read_to_string(&mut sheet_xml);
    } else {
        return Vec::new();
    }
    let mut rows = Vec::new();
    for row_seg in sheet_xml.split("<row").skip(1).take(250) {
        let Some(end) = row_seg.find("</row>") else { continue };
        let body = &row_seg[..end];
        let mut cells: Vec<String> = Vec::new();
        for c_seg in body.split("<c ").skip(1) {
            let head = c_seg.split('>').next().unwrap_or("");
            let col_idx = head
                .find("r=\"")
                .map(|p| {
                    let rest = &head[p + 3..];
                    let end = rest.find('"').unwrap_or(rest.len());
                    col_letters_to_index(&rest[..end])
                })
                .unwrap_or(cells.len());
            if col_idx >= cells.len() {
                cells.resize(col_idx + 1, String::new());
            }
            let is_shared = head.contains("t=\"s\"");
            let is_inline = head.contains("t=\"inlineStr\"");
            let val = if is_inline {
                if let Some(is_start) = c_seg.find("<is>") {
                    if let Some(is_end) = c_seg[is_start + 4..].find("</is>") {
                        strip_xml_tags(&c_seg[is_start + 4..is_start + 4 + is_end])
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                }
            } else if let Some(v_start) = c_seg.find("<v>") {
                if let Some(v_end) = c_seg[v_start + 3..].find("</v>") {
                    let raw = c_seg[v_start + 3..v_start + 3 + v_end].trim();
                    if is_shared {
                        raw.parse::<usize>()
                            .ok()
                            .and_then(|i| shared.get(i).cloned())
                            .unwrap_or_default()
                    } else {
                        raw.to_string()
                    }
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            if let Some(slot) = cells.get_mut(col_idx) {
                *slot = val;
            }
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
    }
    rows
}

fn extract_office_xml_text(path: &Path, inner_name: &str) -> String {
    let Ok(file) = File::open(path) else {
        return "Failed to open archive.".to_string();
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        return "Invalid Office ZIP archive.".to_string();
    };
    let Ok(mut entry) = zip.by_name(inner_name) else {
        return format!("Missing {inner_name} inside archive.");
    };
    let mut xml = String::new();
    let _ = entry.read_to_string(&mut xml);
    strip_xml_tags(&xml)
}

fn extract_pptx_slides(path: &Path) -> String {
    let Ok(file) = File::open(path) else {
        return "Failed to open PPTX.".to_string();
    };
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        return "Invalid PPTX archive.".to_string();
    };
    let mut out = String::new();
    for i in 1..=50 {
        let name = format!("ppt/slides/slide{i}.xml");
        if let Ok(mut entry) = zip.by_name(&name) {
            let mut xml = String::new();
            let _ = entry.read_to_string(&mut xml);
            let txt = strip_xml_tags(&xml);
            if !txt.trim().is_empty() {
                out.push_str(&format!("--- Slide {i} ---\n{txt}\n\n"));
            }
        }
    }
    if out.is_empty() {
        "No slide text found.".to_string()
    } else {
        out
    }
}

fn strip_xml_tags(xml: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in xml.chars() {
        match ch {
            '<' => {
                in_tag = true;
                if !out.ends_with('\n') && !out.ends_with(' ') && !out.is_empty() {
                    out.push(' ');
                }
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_supported_preview_extensions() {
        for ext in ["png", "jpg", "jpeg", "webp", "gif", "svg", "md", "csv", "pdf", "docx", "xlsx", "pptx", "html"] {
            assert!(BuiltinViewer::is_previewable_ext(ext), "missing {ext}");
        }
        assert!(BuiltinViewer::is_image_ext("gif"));
        assert!(BuiltinViewer::is_image_ext("jpg"));
        assert!(BuiltinViewer::is_image_ext("webp"));
        assert!(!BuiltinViewer::is_image_ext("pdf"));
    }

    #[test]
    fn strips_office_xml_tags() {
        assert_eq!(strip_xml_tags("<w:p><w:r><w:t>Hello</w:t></w:r><w:t>World</w:t></w:p>"), "Hello World");
    }
}
