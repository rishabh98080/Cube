use crate::theme::ThemePalette;
use eframe::egui::{self, Color32, ColorImage, CornerRadius, FontId, RichText, Stroke, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Lightweight pure-Rust built-in viewer/previewer for:
/// - Images: `.png`, `.jpg`, `.jpeg`, `.webp`, `.svg`
/// - Docs: `.md`, `.pdf`, `.docx`, `.xlsx`, `.pptx`
/// - Data/Web: `.csv`, `.html`, `.htm`, `.json`
#[derive(Default)]
pub struct BuiltinViewer {
    tex_cache: HashMap<PathBuf, (TextureHandle, [usize; 2])>,
    pub zoom: f32,
}

impl BuiltinViewer {
    pub fn new() -> Self {
        Self {
            tex_cache: HashMap::new(),
            zoom: 1.0,
        }
    }

    pub fn is_image_ext(ext: &str) -> bool {
        matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "svg")
    }

    #[allow(dead_code)]
    pub fn is_previewable_ext(ext: &str) -> bool {
        matches!(
            ext,
            "png" | "jpg" | "jpeg" | "webp" | "svg" | "md" | "markdown" | "csv" | "pdf" | "docx" | "xlsx" | "pptx" | "html" | "htm"
        )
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

        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Image Preview ({})", ext.to_uppercase())).strong().color(palette.text_bright));
            ui.separator();
            if ui.small_button("−").clicked() {
                self.zoom = (self.zoom - 0.15).max(0.2);
            }
            ui.label(RichText::new(format!("{:.0}%", self.zoom * 100.0)).small().color(palette.text_muted));
            if ui.small_button("+").clicked() {
                self.zoom = (self.zoom + 0.15).min(4.0);
            }
            if ui.small_button("Fit").clicked() {
                self.zoom = 1.0;
            }
            if let Some((_, [w, h])) = self.tex_cache.get(path) {
                ui.separator();
                ui.label(RichText::new(format!("{w} × {h} px")).small().color(palette.text_muted));
            }
        });
        ui.separator();

        if let Some((tex, [w, h])) = self.tex_cache.get(path) {
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                let avail_w = (ui.available_width() - 24.0).max(120.0);
                let base_scale = if (*w as f32) > avail_w {
                    avail_w / (*w as f32)
                } else {
                    1.0
                };
                let draw_size = egui::vec2(
                    (*w as f32) * base_scale * self.zoom,
                    (*h as f32) * base_scale * self.zoom,
                );
                ui.image((tex.id(), draw_size));
            });
        } else {
            ui.label(RichText::new(format!("Unable to decode image: {}", path.display())).color(palette.error));
        }
    }

    pub fn render_markdown(ui: &mut egui::Ui, content: &str, palette: &ThemePalette) {
        egui::ScrollArea::vertical()
            .id_salt("md_preview_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(6.0);
                let mut in_code = false;
                let mut code_buf = String::new();
                for line in content.lines() {
                    if line.trim_start().starts_with("```") {
                        if in_code {
                            egui::Frame::new()
                                .fill(palette.card_bg)
                                .stroke(Stroke::new(1.0, palette.border))
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .corner_radius(CornerRadius::same(4))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(code_buf.trim_end())
                                                .font(FontId::monospace(13.0))
                                                .color(palette.editor_fg),
                                        )
                                        .selectable(true)
                                        .wrap(),
                                    );
                                });
                            code_buf.clear();
                            in_code = false;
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
                        ui.label(RichText::new(h).size(15.5).strong().color(palette.text_bright));
                    } else if let Some(h) = t.strip_prefix("## ") {
                        ui.label(RichText::new(h).size(18.5).strong().color(palette.text_bright));
                    } else if let Some(h) = t.strip_prefix("# ") {
                        ui.label(RichText::new(h).size(22.5).strong().color(palette.text_bright));
                        ui.separator();
                    } else if t == "---" || t == "***" {
                        ui.separator();
                    } else if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
                        ui.horizontal_top(|ui| {
                            ui.add_space(10.0);
                            ui.label(RichText::new("•").color(palette.accent));
                            ui.add(egui::Label::new(RichText::new(item).color(palette.editor_fg)).wrap());
                        });
                    } else if let Some(q) = t.strip_prefix("> ") {
                        ui.label(RichText::new(q).italics().color(palette.text_muted));
                    } else {
                        ui.add(egui::Label::new(RichText::new(line).color(palette.editor_fg)).wrap());
                    }
                }
            });
    }

    pub fn render_csv(ui: &mut egui::Ui, content: &str, palette: &ThemePalette) {
        egui::ScrollArea::both()
            .id_salt("csv_preview_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("csv_table_grid")
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for (r_idx, line) in content.lines().take(250).enumerate() {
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
    }

    pub fn render_document(ui: &mut egui::Ui, path: &Path, palette: &ThemePalette) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} Viewer", ext.to_uppercase())).strong().color(palette.text_bright));
            ui.separator();
            if ui.small_button("Open in System App").clicked() {
                let _ = std::process::Command::new("xdg-open").arg(path).spawn();
            }
        });
        ui.separator();

        egui::ScrollArea::vertical()
            .id_salt("doc_preview_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                match ext.as_str() {
                    "pdf" => {
                        let meta = std::fs::metadata(path).ok();
                        let size_kb = meta.map(|m| m.len() / 1024).unwrap_or(0);
                        ui.label(RichText::new(format!("PDF Document — {size_kb} KB")).color(palette.text_bright));
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Use \"Open in System App\" above or open this file:// URL in the integrated wry WebView for full rendered pages.")
                                .small()
                                .color(palette.text_muted),
                        );
                    }
                    "docx" => {
                        let text = extract_office_xml_text(path, "word/document.xml");
                        ui.add(egui::Label::new(RichText::new(text).color(palette.editor_fg)).selectable(true).wrap());
                    }
                    "xlsx" => {
                        let text = extract_office_xml_text(path, "xl/sharedStrings.xml");
                        ui.add(egui::Label::new(RichText::new(text).color(palette.editor_fg)).selectable(true).wrap());
                    }
                    "pptx" => {
                        let text = extract_pptx_slides(path);
                        ui.add(egui::Label::new(RichText::new(text).color(palette.editor_fg)).selectable(true).wrap());
                    }
                    _ => {
                        ui.label(RichText::new("Unsupported preview format.").color(palette.text_muted));
                    }
                }
            });
    }
}

fn load_raster_texture(ctx: &egui::Context, path: &Path) -> Option<(TextureHandle, [usize; 2])> {
    let img = image::open(path).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let ci = ColorImage::from_rgba_unmultiplied(size, &img.into_raw());
    let tex = ctx.load_texture(format!("img_{}", path.display()), ci, TextureOptions::LINEAR);
    Some((tex, size))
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

#[allow(dead_code)]
fn _unused_color_check() -> Color32 {
    Color32::WHITE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_supported_preview_extensions() {
        for ext in ["png", "jpg", "webp", "svg", "md", "csv", "pdf", "docx", "xlsx", "pptx", "html"] {
            assert!(BuiltinViewer::is_previewable_ext(ext), "missing {ext}");
        }
        assert!(BuiltinViewer::is_image_ext("svg"));
        assert!(!BuiltinViewer::is_image_ext("pdf"));
    }

    #[test]
    fn strips_office_xml_tags() {
        assert_eq!(strip_xml_tags("<w:p><w:r><w:t>Hello</w:t></w:r><w:t>World</w:t></w:p>"), "Hello World");
    }
}
