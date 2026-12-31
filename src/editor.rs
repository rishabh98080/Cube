use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_TEXT_FILE_BYTES: u64 = 2_000_000;

pub fn is_unsupported_binary_ext(ext: &str) -> bool {
    matches!(
        ext,
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "flv" | "wmv" | "m4v"
            | "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus"
            | "zip" | "tar" | "gz" | "xz" | "bz2" | "7z" | "rar" | "deb" | "rpm" | "iso"
            | "so" | "dll" | "exe" | "bin" | "o" | "a" | "wasm" | "class" | "pyc"
            | "ttf" | "otf" | "woff" | "woff2"
    )
}

#[derive(Debug, Clone)]
pub struct EditorTab {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub content: String,
    pub saved_content: String,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub breakpoints: BTreeSet<usize>,
    pub unsupported_reason: Option<String>,
}

impl EditorTab {
    pub fn new_untitled(id: u64, index: usize) -> Self {
        Self {
            id,
            path: None,
            title: format!("Untitled-{}", index),
            content: String::new(),
            saved_content: String::new(),
            cursor_line: 1,
            cursor_col: 1,
            breakpoints: BTreeSet::new(),
            unsupported_reason: None,
        }
    }

    pub fn from_file(id: u64, path: PathBuf) -> Result<Self, String> {
        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let file_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);

        // Guard videos, audio, archives, binaries — never read them into RAM!
        if is_unsupported_binary_ext(&ext) {
            let mb = file_size as f64 / (1024.0 * 1024.0);
            return Ok(Self {
                id,
                path: Some(path),
                title,
                content: String::new(),
                saved_content: String::new(),
                cursor_line: 1,
                cursor_col: 1,
                breakpoints: BTreeSet::new(),
                unsupported_reason: Some(format!(
                    "Can't read this format (.{ext}, {mb:.2} MB). Video, audio, archive, and binary files are skipped to keep Cube fast and prevent crashes."
                )),
            });
        }

        // Raster images & Office/PDF documents are rendered directly by BuiltinViewer from disk
        if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "pdf" | "docx" | "xlsx" | "pptx") {
            return Ok(Self {
                id,
                path: Some(path),
                title,
                content: String::new(),
                saved_content: String::new(),
                cursor_line: 1,
                cursor_col: 1,
                breakpoints: BTreeSet::new(),
                unsupported_reason: None,
            });
        }

        // Guard huge text/unknown files (> 2 MB) to prevent freezes/OOM
        if file_size > MAX_TEXT_FILE_BYTES {
            let mb = file_size as f64 / (1024.0 * 1024.0);
            return Ok(Self {
                id,
                path: Some(path),
                title,
                content: String::new(),
                saved_content: String::new(),
                cursor_line: 1,
                cursor_col: 1,
                breakpoints: BTreeSet::new(),
                unsupported_reason: Some(format!(
                    "Can't open this file ({mb:.2} MB exceeds the 2.00 MB text editor safety limit)."
                )),
            });
        }

        let bytes = fs::read(&path).map_err(|e| format!("Failed to open {}: {}", path.display(), e))?;
        let content = String::from_utf8(bytes)
            .unwrap_or_else(|e| String::from_utf8_lossy(&e.into_bytes()).to_string());
        Ok(Self {
            id,
            path: Some(path),
            title,
            saved_content: content.clone(),
            content,
            cursor_line: 1,
            cursor_col: 1,
            breakpoints: BTreeSet::new(),
            unsupported_reason: None,
        })
    }

    pub fn is_dirty(&self) -> bool {
        self.content != self.saved_content
    }

    pub fn save(&mut self) -> Result<PathBuf, String> {
        let path = self
            .path
            .clone()
            .ok_or_else(|| "Tab has no file path yet.".to_string())?;
        fs::write(&path, &self.content)
            .map_err(|e| format!("Failed to save {}: {}", path.display(), e))?;
        self.saved_content = self.content.clone();
        if let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_string()) {
            self.title = name;
        }
        Ok(path)
    }

    pub fn save_as(&mut self, path: PathBuf) -> Result<PathBuf, String> {
        self.path = Some(path);
        self.save()
    }

    pub fn extension(&self) -> Option<&str> {
        self.path
            .as_deref()
            .and_then(Path::extension)
            .and_then(|e| e.to_str())
    }

    pub fn toggle_breakpoint(&mut self, line: usize) {
        if line == 0 {
            return;
        }
        if !self.breakpoints.remove(&line) {
            self.breakpoints.insert(line);
        }
    }

    pub fn line_count(&self) -> usize {
        self.content.as_bytes().iter().filter(|&&b| b == b'\n').count() + 1
    }

    pub fn toggle_line_comments(&mut self, prefix: &str) {
        let mut lines: Vec<String> = self.content.split('\n').map(|l| l.to_string()).collect();
        let target_idx = self.cursor_line.saturating_sub(1);
        if target_idx < lines.len() {
            let line = &lines[target_idx];
            let trimmed = line.trim_start();
            let leading_len = line.len() - trimmed.len();
            let leading = line[..leading_len].to_string();
            if trimmed.starts_with(prefix) {
                let after = trimmed[prefix.len()..].strip_prefix(' ').unwrap_or(&trimmed[prefix.len()..]);
                lines[target_idx] = format!("{}{}", leading, after);
            } else {
                lines[target_idx] = format!("{}{} {}", leading, prefix, trimmed);
            }
            self.content = lines.join("\n");
        }
    }

    pub fn replace_all(&mut self, needle: &str, replacement: &str, case_sensitive: bool) -> usize {
        if needle.is_empty() {
            return 0;
        }
        if case_sensitive {
            let count = self.content.matches(needle).count();
            if count > 0 {
                self.content = self.content.replace(needle, replacement);
            }
            count
        } else {
            // Match on the original text: lowercasing can change byte lengths
            let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
            let pat: Vec<char> = needle.chars().map(lower).collect();
            let mut result = String::with_capacity(self.content.len());
            let (mut rest, mut count) = (self.content.as_str(), 0);
            while let Some(c) = rest.chars().next() {
                let mut chars = rest.chars();
                if pat.iter().all(|&p| chars.next().map(lower) == Some(p)) {
                    result.push_str(replacement);
                    rest = chars.as_str();
                    count += 1;
                } else {
                    result.push(c);
                    rest = &rest[c.len_utf8()..];
                }
            }
            if count > 0 {
                self.content = result;
            }
            count
        }
    }
}

pub fn line_col_from_char_idx(text: &str, char_idx: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;
    for (i, ch) in text.chars().enumerate() {
        if i >= char_idx {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

pub fn char_idx_to_byte_idx(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(text.len())
}

#[allow(dead_code)]
/// Auto-indent helper: returns the whitespace (and optional extra indent) to insert after Enter.
pub fn compute_auto_indent(prev_line: &str, tab_size: usize) -> String {
    let leading: String = prev_line
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    let trimmed = prev_line.trim_end();
    let should_indent = trimmed.ends_with('{')
        || trimmed.ends_with('(')
        || trimmed.ends_with('[')
        || trimmed.ends_with(':');
    if should_indent {
        let unit = if leading.contains('\t') {
            "\t".to_string()
        } else {
            " ".repeat(tab_size)
        };
        leading + &unit
    } else {
        leading
    }
}

/// Compute text to insert after pressing Enter (handles matching `{|}`, `(|)`, `[|]` split-line expansion).
/// Returns `(inserted_text, cursor_advance_chars)`.
pub fn compute_enter_edit(
    prev_line: &str,
    next_char: Option<char>,
    tab_size: usize,
    use_spaces: bool,
) -> (String, usize) {
    let leading: String = prev_line
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    let trimmed = prev_line.trim_end();
    let opener = trimmed.chars().last();
    let unit = if !use_spaces || leading.contains('\t') {
        "\t".to_string()
    } else {
        " ".repeat(tab_size)
    };

    let should_indent = matches!(opener, Some('{' | '(' | '[' | ':'));
    let inner = if should_indent {
        format!("{}{}", leading, unit)
    } else {
        leading.clone()
    };

    let is_split_pair = matches!(
        (opener, next_char),
        (Some('{'), Some('}')) | (Some('('), Some(')')) | (Some('['), Some(']'))
    );
    if is_split_pair {
        let adv = inner.chars().count();
        (format!("{}\n{}", inner, leading), adv)
    } else {
        let adv = inner.chars().count();
        (inner, adv)
    }
}

/// Insert spaces to the next `tab_size` tab stop (or a `\t` when `use_spaces` is false).
pub fn insert_tab_at_cursor(
    text: &mut String,
    cursor_char: usize,
    tab_size: usize,
    use_spaces: bool,
) -> usize {
    let byte_idx = char_idx_to_byte_idx(text, cursor_char);
    if !use_spaces {
        text.insert(byte_idx, '\t');
        return cursor_char + 1;
    }
    let line_start = text[..byte_idx].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let col = text[line_start..byte_idx].chars().count();
    let tab_w = tab_size.max(1);
    let spaces = tab_w - (col % tab_w);
    let indent_str = " ".repeat(spaces);
    text.insert_str(byte_idx, &indent_str);
    cursor_char + spaces
}

fn line_starts_for_char_range(text: &str, start_char: usize, end_char: usize) -> Vec<usize> {
    let total_chars = text.chars().count();
    let lo = start_char.min(end_char).min(total_chars);
    let hi = start_char.max(end_char).min(total_chars);
    let lo_byte = char_idx_to_byte_idx(text, lo);
    let mut hi_byte = char_idx_to_byte_idx(text, hi);

    // If selection ends cleanly at col 0 of a trailing line after `\n`, don't indent that trailing line
    if hi > lo && hi_byte > 0 && text.as_bytes().get(hi_byte - 1) == Some(&b'\n') {
        hi_byte -= 1;
    }

    let first_line_start = text[..lo_byte].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let mut starts = vec![first_line_start];
    let mut pos = first_line_start;
    while pos <= hi_byte {
        if let Some(rel_nl) = text[pos..].find('\n') {
            let nl = pos + rel_nl;
            if nl < hi_byte && nl + 1 <= text.len() {
                starts.push(nl + 1);
                pos = nl + 1;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    starts
}

/// Indent every line overlapping `[start_char, end_char]` and return adjusted `(start_char, end_char)`.
pub fn indent_lines_in_range(
    text: &mut String,
    start_char: usize,
    end_char: usize,
    tab_size: usize,
    use_spaces: bool,
) -> (usize, usize) {
    let unit = if use_spaces {
        " ".repeat(tab_size.max(1))
    } else {
        "\t".to_string()
    };
    let unit_chars = unit.chars().count();
    let starts = line_starts_for_char_range(text, start_char, end_char);
    let start_byte = char_idx_to_byte_idx(text, start_char.min(end_char));
    let mut new_start = start_char.min(end_char);
    let mut new_end = start_char.max(end_char);

    for &line_byte in starts.iter().rev() {
        let line_char = text[..line_byte].chars().count();
        text.insert_str(line_byte, &unit);
        if line_byte <= start_byte {
            new_start += unit_chars;
        }
        if line_char <= new_end {
            new_end += unit_chars;
        }
    }
    if start_char <= end_char {
        (new_start, new_end)
    } else {
        (new_end, new_start)
    }
}

/// Dedent every line overlapping `[start_char, end_char]` (works for single cursor too).
pub fn dedent_lines_in_range(
    text: &mut String,
    start_char: usize,
    end_char: usize,
    tab_size: usize,
) -> (usize, usize) {
    let tab_w = tab_size.max(1);
    let starts = line_starts_for_char_range(text, start_char, end_char);
    let lo_orig = start_char.min(end_char);
    let hi_orig = start_char.max(end_char);
    let mut new_lo = lo_orig;
    let mut new_hi = hi_orig;

    for &line_byte in starts.iter().rev() {
        let line_char = text[..line_byte].chars().count();
        let remove_len = if text[line_byte..].starts_with('\t') {
            1
        } else {
            text[line_byte..]
                .chars()
                .take(tab_w)
                .take_while(|c| *c == ' ')
                .count()
        };
        if remove_len > 0 {
            let rm_bytes = text[line_byte..]
                .char_indices()
                .nth(remove_len)
                .map(|(b, _)| b)
                .unwrap_or(text.len() - line_byte);
            text.drain(line_byte..line_byte + rm_bytes);
            if new_lo > line_char {
                new_lo = (new_lo - line_char).saturating_sub(remove_len) + line_char;
            }
            if new_hi > line_char {
                new_hi = (new_hi - line_char).saturating_sub(remove_len) + line_char;
            }
        }
    }
    if start_char <= end_char {
        (new_lo, new_hi)
    } else {
        (new_hi, new_lo)
    }
}

/// When typing a closing bracket (`}`, `]`, `)`) on a line whose prefix is purely whitespace,
/// dedent that line by one indent stop so the closing brace aligns with its block.
pub fn try_auto_dedent_closing(
    text: &mut String,
    cursor_char_after_closer: usize,
    tab_size: usize,
) -> Option<usize> {
    if cursor_char_after_closer == 0 {
        return None;
    }
    let byte_after = char_idx_to_byte_idx(text, cursor_char_after_closer);
    let closer_start = text[..byte_after].char_indices().last()?.0;
    let line_start = text[..closer_start].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let ws = &text[line_start..closer_start];
    if ws.is_empty() || !ws.chars().all(|c| c == ' ' || c == '\t') {
        return None;
    }
    let remove_chars = if ws.ends_with('\t') {
        1
    } else {
        let rem = ws.chars().count() % tab_size.max(1);
        if rem == 0 {
            tab_size.max(1).min(ws.chars().count())
        } else {
            rem
        }
    };
    let rm_start_byte = char_idx_to_byte_idx(
        text,
        text[..closer_start].chars().count() - remove_chars,
    );
    text.drain(rm_start_byte..closer_start);
    Some(cursor_char_after_closer.saturating_sub(remove_chars))
}

/// Return matching closing delimiter for auto-close brackets & quotes.
pub fn line_start_char_idx(text: &str, target_line_1_based: usize) -> usize {
    if target_line_1_based <= 1 {
        return 0;
    }
    let mut line = 1;
    for (ci, ch) in text.chars().enumerate() {
        if ch == '\n' {
            line += 1;
            if line == target_line_1_based {
                return ci + 1;
            }
        }
    }
    text.chars().count()
}

pub fn matching_closer(ch: char) -> Option<char> {
    match ch {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '"' => Some('"'),
        '\'' => Some('\''),
        '`' => Some('`'),
        _ => None,
    }
}

/// Extract the identifier prefix immediately before the cursor char index.
pub fn current_word_prefix(text: &str, cursor_char_idx: usize) -> String {
    let byte_idx = char_idx_to_byte_idx(text, cursor_char_idx);
    let before = &text[..byte_idx];
    let start = before
        .rfind(|c: char| !c.is_alphanumeric() && c != '_')
        .map(|i| i + before[i..].chars().next().map(|ch| ch.len_utf8()).unwrap_or(1))
        .unwrap_or(0);
    before[start..].to_string()
}

/// Collect lightweight VS Code–style autocomplete suggestions from language keywords + active buffer.
pub fn collect_suggestions(text: &str, ext: Option<&str>, prefix: &str) -> Vec<String> {
    if prefix.len() < 2 {
        return Vec::new();
    }
    let lower_p = prefix.to_lowercase();
    let keywords: &[&str] = match ext.unwrap_or("") {
        "rs" => &[
            "fn", "let", "mut", "pub", "struct", "enum", "impl", "trait", "match", "if", "else",
            "for", "while", "loop", "return", "use", "mod", "crate", "self", "Self", "Option",
            "Result", "Some", "None", "Ok", "Err", "Vec", "String", "println!", "format!", "async",
            "await", "where", "const", "static", "true", "false",
        ],
        "py" | "pyw" => &[
            "def", "class", "import", "from", "return", "if", "elif", "else", "for", "while",
            "try", "except", "finally", "with", "as", "pass", "break", "continue", "lambda",
            "print", "len", "range", "self", "True", "False", "None", "async", "await",
        ],
        "js" | "ts" | "jsx" | "tsx" => &[
            "function", "const", "let", "var", "return", "if", "else", "for", "while", "switch",
            "case", "import", "export", "from", "class", "extends", "async", "await", "try",
            "catch", "console", "document", "window", "Promise", "interface", "type", "true",
            "false", "null", "undefined",
        ],
        "c" | "cpp" | "cc" | "h" | "hpp" => &[
            "int", "float", "double", "char", "void", "bool", "const", "struct", "class", "public",
            "private", "return", "if", "else", "for", "while", "switch", "case", "include",
            "std", "vector", "string", "cout", "printf", "nullptr", "true", "false",
        ],
        "go" => &[
            "package", "import", "func", "var", "const", "type", "struct", "interface", "return",
            "if", "else", "for", "range", "switch", "case", "defer", "go", "chan", "select",
            "fmt", "Println", "error", "nil", "true", "false",
        ],
        "java" => &[
            "public", "private", "protected", "class", "interface", "static", "void", "int",
            "String", "boolean", "return", "if", "else", "for", "while", "try", "catch", "new",
            "System", "out", "println", "null", "true", "false",
        ],
        _ => &[
            "function", "return", "if", "else", "for", "while", "class", "const", "let", "import",
            "true", "false", "null",
        ],
    };

    let mut out: Vec<String> = Vec::new();
    for kw in keywords {
        if kw.to_lowercase().starts_with(&lower_p) && *kw != prefix && !out.contains(&kw.to_string()) {
            out.push((*kw).to_string());
        }
    }
    for word in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
        if word.len() >= 3
            && word.to_lowercase().starts_with(&lower_p)
            && word != prefix
            && !out.contains(&word.to_string())
        {
            out.push(word.to_string());
            if out.len() >= 10 {
                break;
            }
        }
    }
    out.truncate(8);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auto_indent_braces_and_colon() {
        assert_eq!(compute_auto_indent("    fn main() {", 4), "        ");
        assert_eq!(compute_auto_indent("  def foo():", 4), "      ");
        assert_eq!(compute_auto_indent("    let x = 1;", 4), "    ");
        assert_eq!(compute_auto_indent("", 4), "");

        let (ins, adv) = compute_enter_edit("    fn main() {", Some('}'), 4, true);
        assert_eq!(ins, "        \n    ");
        assert_eq!(adv, 8);
    }

    #[test]
    fn test_tab_indent_dedent_and_closing_dedent() {
        let mut s = "  let x = 1;".to_string();
        let next = insert_tab_at_cursor(&mut s, 2, 4, true);
        assert_eq!(s, "    let x = 1;");
        assert_eq!(next, 4);

        let mut lines = "a\n    b\n        c".to_string();
        let orig_len = lines.chars().count();
        let (a, b) = indent_lines_in_range(&mut lines, 0, orig_len, 4, true);
        assert_eq!(lines, "    a\n        b\n            c");
        let (a2, b2) = dedent_lines_in_range(&mut lines, a, b, 4);
        assert_eq!(lines, "a\n    b\n        c");
        assert_eq!((a2, b2), (0, orig_len));

        let mut brace = "fn main() {\n        }".to_string();
        let pos = brace.chars().count();
        let dedented = try_auto_dedent_closing(&mut brace, pos, 4).unwrap();
        assert_eq!(brace, "fn main() {\n    }");
        assert_eq!(dedented, brace.chars().count());
    }

    #[test]
    fn test_line_start_char_idx() {
        let s = "alpha\nbeta\ngamma";
        assert_eq!(line_start_char_idx(s, 1), 0);
        assert_eq!(line_start_char_idx(s, 2), 6);
        assert_eq!(line_start_char_idx(s, 3), 11);
    }

    #[test]
    fn test_replace_all_and_breakpoints() {
        let mut tab = EditorTab::new_untitled(1, 1);
        tab.content = "foo bar Foo".to_string();
        assert_eq!(tab.replace_all("foo", "baz", false), 2);
        assert_eq!(tab.content, "baz bar baz");
        tab.toggle_breakpoint(5);
        assert!(tab.breakpoints.contains(&5));
        tab.toggle_breakpoint(5);
        assert!(!tab.breakpoints.contains(&5));
    }
}
