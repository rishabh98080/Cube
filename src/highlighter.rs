use eframe::egui::{
    self,
    text::{LayoutJob, TextFormat},
    Color32, FontFamily, FontId, Stroke,
};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::str::FromStr;
use std::sync::Arc;
use syntect::easy::HighlightLines;
use syntect::highlighting::{
    Color, FontStyle, ScopeSelectors, StyleModifier, Theme, ThemeItem, ThemeSettings,
};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

#[derive(Hash, PartialEq, Eq, Clone)]
struct HighlightKey {
    text_hash: u64,
    text_len: usize,
    syntax_name: String,
    extension: String,
    font_bits: u32,
    is_dark: bool,
    wrap_bits: u32,
}

pub struct SyntaxHighlighter {
    ps: SyntaxSet,
    dark_theme: Theme,
    light_theme: Theme,
    cache: RefCell<HashMap<HighlightKey, Arc<egui::Galley>>>,
}

impl Default for SyntaxHighlighter {
    fn default() -> Self {
        Self::new()
    }
}

impl SyntaxHighlighter {
    pub fn new() -> Self {
        Self {
            ps: SyntaxSet::load_defaults_newlines(),
            dark_theme: build_vscode_dark_plus_theme(),
            light_theme: build_vscode_light_plus_theme(),
            cache: RefCell::new(HashMap::new()),
        }
    }

    /// Cached Galley layout: avoids running `syntect` + `fonts.layout_job` 60 times/sec on unchanged text!
    #[allow(clippy::too_many_arguments)]
    pub fn layout_cached(
        &self,
        ui: &egui::Ui,
        text: &str,
        syntax_name: &str,
        extension: Option<&str>,
        font_size: f32,
        is_dark: bool,
        wrap_width: f32,
    ) -> Arc<egui::Galley> {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let key = HighlightKey {
            text_hash: hasher.finish(),
            text_len: text.len(),
            syntax_name: syntax_name.to_string(),
            extension: extension.unwrap_or("").to_string(),
            font_bits: font_size.to_bits(),
            is_dark,
            wrap_bits: wrap_width.to_bits(),
        };

        if let Some(galley) = self.cache.borrow().get(&key) {
            return Arc::clone(galley);
        }

        let job = self.highlight_to_job(text, syntax_name, extension, font_size, is_dark, wrap_width);
        let galley = ui.fonts(|f| f.layout_job(job));

        let mut cache = self.cache.borrow_mut();
        if cache.len() >= 16 {
            cache.clear();
        }
        cache.insert(key, Arc::clone(&galley));
        galley
    }

    pub fn highlight_to_job(
        &self,
        text: &str,
        syntax_name: &str,
        extension: Option<&str>,
        font_size: f32,
        is_dark: bool,
        wrap_width: f32,
    ) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.wrap.max_width = wrap_width;

        let syntax = self
            .ps
            .find_syntax_by_name(syntax_name)
            .or_else(|| extension.and_then(|ext| self.ps.find_syntax_by_extension(ext)))
            .or_else(|| self.ps.find_syntax_by_first_line(text))
            .unwrap_or_else(|| self.ps.find_syntax_plain_text());

        let theme = if is_dark {
            &self.dark_theme
        } else {
            &self.light_theme
        };
        let mut h = HighlightLines::new(syntax, theme);
        let font_id = FontId::new(font_size, FontFamily::Monospace);

        for line in LinesWithEndings::from(text) {
            match h.highlight_line(line, &self.ps) {
                Ok(ranges) => {
                    for (style, slice) in ranges {
                        let fg = Color32::from_rgb(
                            style.foreground.r,
                            style.foreground.g,
                            style.foreground.b,
                        );
                        let italics = style.font_style.contains(FontStyle::ITALIC);
                        let underline = style.font_style.contains(FontStyle::UNDERLINE);
                        job.append(
                            slice,
                            0.0,
                            TextFormat {
                                font_id: font_id.clone(),
                                color: fg,
                                italics,
                                underline: if underline {
                                    Stroke::new(1.0, fg)
                                } else {
                                    Stroke::NONE
                                },
                                ..Default::default()
                            },
                        );
                    }
                }
                Err(_) => {
                    job.append(
                        line,
                        0.0,
                        TextFormat {
                            font_id: font_id.clone(),
                            color: if is_dark {
                                Color32::from_rgb(212, 212, 212)
                            } else {
                                Color32::from_rgb(36, 41, 47)
                            },
                            ..Default::default()
                        },
                    );
                }
            }
        }

        job
    }
}

fn c(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

fn rule(scope: &str, fg: Color, font_style: Option<FontStyle>) -> ThemeItem {
    ThemeItem {
        scope: ScopeSelectors::from_str(scope).unwrap_or_default(),
        style: StyleModifier {
            foreground: Some(fg),
            background: None,
            font_style,
        },
    }
}

fn build_vscode_dark_plus_theme() -> Theme {
    Theme {
        name: Some("VS Code Dark+".to_string()),
        author: Some("RustCode".to_string()),
        settings: ThemeSettings {
            foreground: Some(c(204, 204, 204)), // #CCCCCC
            background: Some(c(31, 31, 31)),    // #1F1F1F
            caret: Some(c(255, 255, 255)),
            selection: Some(c(38, 79, 120)),
            ..Default::default()
        },
        scopes: vec![
            // Comments — muted green italic
            rule("comment, punctuation.definition.comment", c(106, 153, 85), Some(FontStyle::ITALIC)),
            // Strings — warm terracotta
            rule("string, punctuation.definition.string", c(206, 145, 120), None),
            // Escape sequences & regex
            rule("constant.character.escape, string.regexp", c(215, 186, 125), None),
            // Numbers — soft mint green
            rule("constant.numeric", c(181, 206, 168), None),
            // Booleans / language constants — VS Code blue
            rule("constant.language, variable.language", c(86, 156, 214), None),
            // Storage / declaration keywords (fn, let, pub, struct, impl, def, class, const)
            rule("storage.type, storage.modifier, keyword.declaration", c(86, 156, 214), None),
            // Control flow keywords (if, else, match, for, while, return, await) — purple
            rule("keyword.control, keyword.other.using", c(197, 134, 192), None),
            // Other keywords & operators
            rule("keyword, keyword.operator.word", c(86, 156, 214), None),
            rule("keyword.operator", c(212, 212, 212), None),
            // Functions & methods — warm yellow
            rule("entity.name.function, support.function, variable.function", c(220, 220, 170), None),
            // Macros & attributes — bright yellow / teal
            rule("support.macro, entity.name.macro, meta.annotation, meta.attribute", c(78, 201, 176), None),
            // Types, structs, enums, classes — teal/cyan
            rule("entity.name.type, entity.name.class, entity.name.struct, entity.name.enum, support.type, support.class, storage.type.built-in", c(78, 201, 176), None),
            // Parameters & properties — light sky blue
            rule("variable.parameter, variable.other.member, meta.object-literal.key, support.type.property-name", c(156, 220, 254), None),
            // HTML/XML tags & Markdown headings
            rule("entity.name.tag", c(86, 156, 214), None),
            rule("entity.other.attribute-name", c(156, 220, 254), None),
            rule("markup.heading", c(86, 156, 214), Some(FontStyle::BOLD)),
            rule("markup.bold", c(212, 212, 212), Some(FontStyle::BOLD)),
            rule("markup.italic", c(212, 212, 212), Some(FontStyle::ITALIC)),
            rule("markup.raw, markup.inline.raw", c(206, 145, 120), None),
        ],
    }
}

fn build_vscode_light_plus_theme() -> Theme {
    Theme {
        name: Some("VS Code Light+".to_string()),
        author: Some("RustCode".to_string()),
        settings: ThemeSettings {
            foreground: Some(c(36, 41, 47)),
            background: Some(c(255, 255, 255)),
            caret: Some(c(0, 0, 0)),
            selection: Some(c(173, 214, 255)),
            ..Default::default()
        },
        scopes: vec![
            rule("comment, punctuation.definition.comment", c(0, 128, 0), Some(FontStyle::ITALIC)),
            rule("string, punctuation.definition.string", c(163, 21, 21), None),
            rule("constant.character.escape", c(238, 0, 0), None),
            rule("constant.numeric", c(9, 134, 88), None),
            rule("constant.language, variable.language", c(0, 0, 255), None),
            rule("storage.type, storage.modifier, keyword.declaration", c(0, 0, 255), None),
            rule("keyword.control", c(175, 0, 219), None),
            rule("keyword, keyword.operator.word", c(0, 0, 255), None),
            rule("entity.name.function, support.function, variable.function", c(121, 94, 38), None),
            rule("support.macro, entity.name.macro, meta.annotation, meta.attribute", c(38, 127, 153), None),
            rule("entity.name.type, entity.name.class, entity.name.struct, entity.name.enum, support.type, support.class", c(38, 127, 153), None),
            rule("variable.parameter, variable.other.member, support.type.property-name", c(0, 16, 128), None),
            rule("entity.name.tag", c(128, 0, 0), None),
            rule("entity.other.attribute-name", c(255, 0, 0), None),
            rule("markup.heading", c(0, 0, 255), Some(FontStyle::BOLD)),
            rule("markup.raw, markup.inline.raw", c(163, 21, 21), None),
        ],
    }
}
