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
    Color, FontStyle, HighlightState, Highlighter, ScopeSelectors, StyleModifier, Theme,
    ThemeItem, ThemeSettings,
};
use syntect::parsing::{ParseState, SyntaxSet};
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

#[derive(Hash, PartialEq, Eq, Clone)]
struct LineCacheKey {
    syntax_name: String,
    extension: String,
    is_dark: bool,
}

#[derive(Clone)]
struct TokenRun {
    color: Color32,
    italics: bool,
    underline: bool,
    start: usize,
    end: usize,
}

#[derive(Clone)]
struct CachedLine {
    text_hash: u64,
    line_len: usize,
    parse_state: ParseState,
    highlight_state: HighlightState,
    runs: Vec<TokenRun>,
}

pub struct SyntaxHighlighter {
    ps: SyntaxSet,
    dark_theme: Theme,
    light_theme: Theme,
    cache: RefCell<HashMap<HighlightKey, Arc<egui::Galley>>>,
    line_cache: RefCell<Option<(LineCacheKey, Vec<CachedLine>)>>,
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
            line_cache: RefCell::new(None),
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
        if cache.len() >= 2 {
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

        let fallback_color = if is_dark {
            Color32::from_rgb(212, 212, 212)
        } else {
            Color32::from_rgb(36, 41, 47)
        };
        let font_id = FontId::new(font_size, FontFamily::Monospace);

        // Guard memory/CPU on huge files (> 250 KB): single plain-text LayoutJob section
        if text.len() > 250_000 {
            job.append(
                text,
                0.0,
                TextFormat {
                    font_id,
                    color: fallback_color,
                    ..Default::default()
                },
            );
            return job;
        }

        let syntax = self
            .ps
            .find_syntax_by_name(syntax_name)
            .or_else(|| extension.and_then(|ext| self.ps.find_syntax_by_extension(ext)))
            .or_else(|| {
                extension.and_then(|ext| {
                    let mapped = match ext.to_ascii_lowercase().as_str() {
                        "ts" | "tsx" | "jsx" | "mjs" | "cjs" => "js",
                        "toml" | "ini" | "cfg" | "conf" => "yaml",
                        "cc" | "cxx" | "hpp" | "hxx" => "cpp",
                        "cs" => "java",
                        "sh" | "zsh" | "bash" => "sh",
                        "pyw" => "py",
                        _ => return None,
                    };
                    self.ps.find_syntax_by_extension(mapped)
                })
            })
            .or_else(|| self.ps.find_syntax_by_first_line(text))
            .unwrap_or_else(|| self.ps.find_syntax_plain_text());

        let theme = if is_dark {
            &self.dark_theme
        } else {
            &self.light_theme
        };
        let highlighter = Highlighter::new(theme);

        let lc_key = LineCacheKey {
            syntax_name: syntax_name.to_string(),
            extension: extension.unwrap_or("").to_string(),
            is_dark,
        };
        let mut line_cache_ref = self.line_cache.borrow_mut();
        let reuse_lines = match line_cache_ref.as_ref() {
            Some((k, lines)) if *k == lc_key => lines.as_slice(),
            _ => &[],
        };

        let mut new_cached: Vec<CachedLine> = Vec::with_capacity(reuse_lines.len().max(64));
        let mut state_broken = false;
        let mut parse_state = ParseState::new(syntax);
        let mut highlight_state = HighlightState::new(&highlighter, Default::default());

        // Track merged run across lines to cut total LayoutJob sections sharply
        let mut pending_fmt: Option<(Color32, bool, bool)> = None;
        let mut pending_start = 0usize;
        let mut pending_end = 0usize;
        let mut byte_offset = 0usize;

        for (line_idx, line) in LinesWithEndings::from(text).enumerate() {
            let mut lh = DefaultHasher::new();
            line.hash(&mut lh);
            let line_hash = lh.finish();
            let line_len = line.len();

            if !state_broken {
                if let Some(prev) = reuse_lines.get(line_idx) {
                    if prev.text_hash == line_hash && prev.line_len == line_len {
                        // Reuse cached highlight runs & parser states — zero syntect work!
                        for run in &prev.runs {
                            let fmt = (run.color, run.italics, run.underline);
                            let abs_start = byte_offset + run.start;
                            let abs_end = byte_offset + run.end;
                            if pending_fmt == Some(fmt) {
                                pending_end = abs_end;
                            } else {
                                if let Some((c, it, ul)) = pending_fmt {
                                    job.append(
                                        &text[pending_start..pending_end],
                                        0.0,
                                        TextFormat {
                                            font_id: font_id.clone(),
                                            color: c,
                                            italics: it,
                                            underline: if ul { Stroke::new(1.0, c) } else { Stroke::NONE },
                                            ..Default::default()
                                        },
                                    );
                                }
                                pending_fmt = Some(fmt);
                                pending_start = abs_start;
                                pending_end = abs_end;
                            }
                        }
                        parse_state = prev.parse_state.clone();
                        highlight_state = prev.highlight_state.clone();
                        new_cached.push(prev.clone());
                        byte_offset += line_len;
                        continue;
                    }
                }
                state_broken = true;
            }

            let mut line_runs: Vec<TokenRun> = Vec::new();
            let mut hl = HighlightLines::from_state(theme, highlight_state.clone(), parse_state.clone());
            match hl.highlight_line(line, &self.ps) {
                Ok(ranges) => {
                    let mut local_off = 0usize;
                    for (style, slice) in ranges {
                        let color = Color32::from_rgb(
                            style.foreground.r,
                            style.foreground.g,
                            style.foreground.b,
                        );
                        let italics = style.font_style.contains(FontStyle::ITALIC);
                        let underline = style.font_style.contains(FontStyle::UNDERLINE);
                        let end_off = local_off + slice.len();
                        if let Some(last) = line_runs.last_mut() {
                            if last.color == color && last.italics == italics && last.underline == underline {
                                last.end = end_off;
                            } else {
                                line_runs.push(TokenRun {
                                    color,
                                    italics,
                                    underline,
                                    start: local_off,
                                    end: end_off,
                                });
                            }
                        } else {
                            line_runs.push(TokenRun {
                                color,
                                italics,
                                underline,
                                start: local_off,
                                end: end_off,
                            });
                        }
                        local_off = end_off;
                    }
                    let (new_hs, new_ps) = hl.state();
                    highlight_state = new_hs;
                    parse_state = new_ps;
                }
                Err(_) => {
                    line_runs.push(TokenRun {
                        color: fallback_color,
                        italics: false,
                        underline: false,
                        start: 0,
                        end: line_len,
                    });
                }
            }

            for run in &line_runs {
                let fmt = (run.color, run.italics, run.underline);
                let abs_start = byte_offset + run.start;
                let abs_end = byte_offset + run.end;
                if pending_fmt == Some(fmt) {
                    pending_end = abs_end;
                } else {
                    if let Some((c, it, ul)) = pending_fmt {
                        job.append(
                            &text[pending_start..pending_end],
                            0.0,
                            TextFormat {
                                font_id: font_id.clone(),
                                color: c,
                                italics: it,
                                underline: if ul { Stroke::new(1.0, c) } else { Stroke::NONE },
                                ..Default::default()
                            },
                        );
                    }
                    pending_fmt = Some(fmt);
                    pending_start = abs_start;
                    pending_end = abs_end;
                }
            }

            new_cached.push(CachedLine {
                text_hash: line_hash,
                line_len,
                parse_state: parse_state.clone(),
                highlight_state: highlight_state.clone(),
                runs: line_runs,
            });
            byte_offset += line_len;
        }

        if let Some((c, it, ul)) = pending_fmt {
            job.append(
                &text[pending_start..pending_end],
                0.0,
                TextFormat {
                    font_id,
                    color: c,
                    italics: it,
                    underline: if ul { Stroke::new(1.0, c) } else { Stroke::NONE },
                    ..Default::default()
                },
            );
        }

        // Keep line cache tightly bounded to stay well under 75-100 MB RAM
        if new_cached.len() <= 4_000 {
            *line_cache_ref = Some((lc_key, new_cached));
        } else {
            *line_cache_ref = None;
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
        author: Some("Cube".to_string()),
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
        author: Some("Cube".to_string()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn current_rss_kb() -> usize {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("VmRSS:"))
                    .and_then(|l| l.split_whitespace().nth(1))
                    .and_then(|v| v.parse::<usize>().ok())
            })
            .unwrap_or(0)
    }

    #[test]
    #[ignore]
    fn stress_typing_profile() {
        let hl = SyntaxHighlighter::new();
        let seed_line = "pub fn compute_item(value: usize, label: &str) -> Option<String> { if value > 10 { Some(format!(\"{}:{}\", label, value)) } else { None } }\n";

        // Medium file (200 lines) + 1,000 continuous keystrokes
        let mut buf: String = seed_line.repeat(200);
        let typed_stream = "fn extra_helper(x: i32) -> i32 { let result = x * 2 + 1; println!(\"val={}\", result); result }\n";
        let rss0 = current_rss_kb();
        println!("=== Stress Test: 200-line file (~{} bytes), initial RSS={} KB ===", buf.len(), rss0);
        let mut batch_start = Instant::now();
        let mut last_job_sections = 0usize;
        for step in 1..=1000usize {
            let ch = typed_stream.as_bytes()[(step - 1) % typed_stream.len()] as char;
            buf.push(ch);
            // Simulate editor hot path per keystroke: full highlight + suggestions + line/col + context-menu clone
            let job = hl.highlight_to_job(&buf, "Rust", Some("rs"), 18.0, true, 1400.0);
            last_job_sections = job.sections.len();
            let char_idx = buf.chars().count();
            let _ = crate::editor::line_col_from_char_idx(&buf, char_idx);
            let prefix = crate::editor::current_word_prefix(&buf, char_idx);
            if prefix.len() >= 2 {
                let _ = crate::editor::collect_suggestions(&buf, Some("rs"), &prefix);
            }
            if step % 200 == 0 {
                let elapsed_ms = batch_start.elapsed().as_secs_f64() * 1000.0;
                println!(
                    "step={:4} | bytes={:6} | sections={:5} | batch_200={:7.1} ms ({:5.2} ms/key) | RSS={} KB",
                    step,
                    buf.len(),
                    last_job_sections,
                    elapsed_ms,
                    elapsed_ms / 200.0,
                    current_rss_kb(),
                );
                batch_start = Instant::now();
            }
        }

        // Large file (2,000 lines) check: measure single-keystroke latency!
        let large_buf: String = seed_line.repeat(2000);
        let t0 = Instant::now();
        for _ in 0..10 {
            let job = hl.highlight_to_job(&large_buf, "Rust", Some("rs"), 18.0, true, 1400.0);
            last_job_sections = job.sections.len();
        }
        let per_key_ms = (t0.elapsed().as_secs_f64() * 1000.0) / 10.0;
        println!(
            "=== Large 2000-line file (~{} bytes, {} sections): highlight_to_job={:.2} ms/key | RSS={} KB ===",
            large_buf.len(),
            last_job_sections,
            per_key_ms,
            current_rss_kb()
        );
    }
}
