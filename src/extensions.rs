use crate::settings::AppSettings;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtensionSource {
    BuiltIn,
    CustomJson,
    VsCodeVsix,
}

impl ExtensionSource {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            ExtensionSource::BuiltIn => "Built-in",
            ExtensionSource::CustomJson => "Custom",
            ExtensionSource::VsCodeVsix => "VS Code (.vsix)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageSnippet {
    pub prefix: String,
    pub body: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageExtension {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    pub file_extensions: Vec<String>,
    pub exact_filenames: Vec<String>,
    pub syntax_name: String,
    pub comment_prefix: String,
    pub run_command: Option<String>,
    pub badge: String,
    pub source: ExtensionSource,
    #[serde(default)]
    pub snippets: Vec<LanguageSnippet>,
    #[serde(default)]
    pub contributed_themes: Vec<String>,
}

impl LanguageExtension {
    pub fn matches_path(&self, path: &Path) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
            let lower_name = file_name.to_lowercase();
            if self
                .exact_filenames
                .iter()
                .any(|f| f.to_lowercase() == lower_name)
            {
                return true;
            }
        }
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let lower_ext = ext.to_lowercase();
            return self
                .file_extensions
                .iter()
                .any(|e| e.trim_start_matches('.').to_lowercase() == lower_ext);
        }
        false
    }

    pub fn build_run_command(&self, path: &Path) -> Option<String> {
        let template = self.run_command.as_ref()?.trim();
        if template.is_empty() {
            return None;
        }
        let file = path.to_string_lossy();
        let dir = path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".to_string());
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "out".to_string());
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_default();
        let output = format!("{}/{}", dir, stem);

        Some(
            template
                .replace("{file}", &shell_quote(&file))
                .replace("{dir}", &shell_quote(&dir))
                .replace("{stem}", &stem)
                .replace("{ext}", &ext)
                .replace("{output}", &shell_quote(&output)),
        )
    }
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionRegistry {
    pub extensions: Vec<LanguageExtension>,
}

impl Default for ExtensionRegistry {
    fn default() -> Self {
        Self {
            extensions: built_in_extensions(),
        }
    }
}

impl ExtensionRegistry {
    pub fn storage_path() -> std::path::PathBuf {
        AppSettings::config_dir().join("extensions.json")
    }

    pub fn load() -> Self {
        let path = Self::storage_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(mut reg) = serde_json::from_str::<ExtensionRegistry>(&content) {
                // Ensure any new built-ins are present
                for builtin in built_in_extensions() {
                    if !reg.extensions.iter().any(|e| e.id == builtin.id) {
                        reg.extensions.push(builtin);
                    }
                }
                return reg;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = AppSettings::config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {}", e))?;
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize extensions: {}", e))?;
        fs::write(Self::storage_path(), json)
            .map_err(|e| format!("Failed to save extensions.json: {}", e))?;
        Ok(())
    }

    pub fn detect_for_path(&self, path: Option<&Path>) -> Option<&LanguageExtension> {
        let path = path?;
        // Prefer non-built-in (user/VSIX) overrides first, then built-in
        if let Some(ext) = self
            .extensions
            .iter()
            .rev()
            .find(|e| e.source != ExtensionSource::BuiltIn && e.matches_path(path))
        {
            return Some(ext);
        }
        self.extensions.iter().find(|e| e.matches_path(path))
    }

    pub fn language_name_for_path(&self, path: Option<&Path>) -> String {
        self.detect_for_path(path)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| "Plain Text".to_string())
    }

    pub fn comment_prefix_for_path(&self, path: Option<&Path>) -> &str {
        self.detect_for_path(path)
            .map(|e| e.comment_prefix.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("//")
    }

    pub fn import_vsix(&mut self, vsix_path: &Path) -> Result<String, String> {
        let file = File::open(vsix_path)
            .map_err(|e| format!("Failed to open .vsix file: {}", e))?;
        let mut archive = ZipArchive::new(file)
            .map_err(|e| format!("Invalid .vsix archive (not a zip): {}", e))?;

        let mut package_json_content = String::new();
        let mut found = false;
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("Error reading zip entry: {}", e))?;
            let name = entry.name().to_string();
            if name == "extension/package.json" || name == "package.json" {
                entry
                    .read_to_string(&mut package_json_content)
                    .map_err(|e| format!("Failed to read package.json: {}", e))?;
                found = true;
                break;
            }
        }

        if !found {
            return Err("No extension/package.json found inside .vsix archive.".to_string());
        }

        let ext = parse_vscode_package_json(&package_json_content)?;
        let summary = format!(
            "Imported VS Code extension '{}' v{} ({} file ext, {} themes)",
            ext.name,
            ext.version,
            ext.file_extensions.len(),
            ext.contributed_themes.len()
        );

        // Save metadata copy to extensions directory
        let _ = fs::create_dir_all(AppSettings::extensions_dir());

        if let Some(existing) = self.extensions.iter_mut().find(|e| e.id == ext.id) {
            *existing = ext;
        } else {
            self.extensions.push(ext);
        }
        let _ = self.save();
        Ok(summary)
    }

    pub fn import_extension_folder(&mut self, folder: &Path) -> Result<String, String> {
        let pkg_path = folder.join("package.json");
        let content = fs::read_to_string(&pkg_path)
            .map_err(|e| format!("Could not read {}: {}", pkg_path.display(), e))?;
        let ext = parse_vscode_package_json(&content)?;
        let summary = format!(
            "Imported VS Code extension '{}' v{} from folder",
            ext.name, ext.version
        );
        if let Some(existing) = self.extensions.iter_mut().find(|e| e.id == ext.id) {
            *existing = ext;
        } else {
            self.extensions.push(ext);
        }
        let _ = self.save();
        Ok(summary)
    }

    pub fn add_custom_extension(
        &mut self,
        name: String,
        file_exts: String,
        syntax_name: String,
        run_cmd: String,
        comment: String,
    ) -> Result<String, String> {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return Err("Extension name cannot be empty.".to_string());
        }
        let exts: Vec<String> = file_exts
            .split(',')
            .map(|s| s.trim().trim_start_matches('.').to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if exts.is_empty() {
            return Err("Provide at least one file extension (e.g. rs, py, zig).".to_string());
        }
        let id = format!("custom.{}", clean_name.to_lowercase().replace(' ', "-"));
        let badge = exts[0].to_uppercase();
        let ext = LanguageExtension {
            id: id.clone(),
            name: clean_name.to_string(),
            publisher: "local".to_string(),
            version: "1.0.0".to_string(),
            description: format!("Custom language extension for .{}", exts.join(", .")),
            enabled: true,
            file_extensions: exts,
            exact_filenames: vec![],
            syntax_name: if syntax_name.trim().is_empty() {
                clean_name.to_string()
            } else {
                syntax_name.trim().to_string()
            },
            comment_prefix: if comment.trim().is_empty() {
                "//".to_string()
            } else {
                comment.trim().to_string()
            },
            run_command: if run_cmd.trim().is_empty() {
                None
            } else {
                Some(run_cmd.trim().to_string())
            },
            badge: if badge.len() > 3 {
                badge[..3].to_string()
            } else {
                badge
            },
            source: ExtensionSource::CustomJson,
            snippets: vec![],
            contributed_themes: vec![],
        };
        if let Some(existing) = self.extensions.iter_mut().find(|e| e.id == id) {
            *existing = ext;
        } else {
            self.extensions.push(ext);
        }
        self.save()?;
        Ok(format!("Added custom extension '{}'", clean_name))
    }
}

fn parse_vscode_package_json(raw: &str) -> Result<LanguageExtension, String> {
    let val: Value = serde_json::from_str(raw)
        .map_err(|e| format!("Invalid package.json JSON: {}", e))?;

    let publisher = val
        .get("publisher")
        .and_then(|v| v.as_str())
        .unwrap_or("vscode")
        .to_string();
    let pkg_name = val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("extension")
        .to_string();
    let display_name = val
        .get("displayName")
        .and_then(|v| v.as_str())
        .filter(|s| !s.starts_with('%'))
        .unwrap_or(&pkg_name)
        .to_string();
    let version = val
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("0.0.1")
        .to_string();
    let description = val
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("Imported VS Code extension")
        .to_string();

    let mut file_extensions = Vec::new();
    let mut exact_filenames = Vec::new();
    let mut syntax_name = "Plain Text".to_string();
    let mut contributed_themes = Vec::new();

    if let Some(contributes) = val.get("contributes") {
        if let Some(langs) = contributes.get("languages").and_then(|v| v.as_array()) {
            for lang in langs {
                if syntax_name == "Plain Text" {
                    if let Some(id) = lang.get("id").and_then(|v| v.as_str()) {
                        syntax_name = id.to_string();
                    }
                }
                if let Some(exts) = lang.get("extensions").and_then(|v| v.as_array()) {
                    for e in exts.iter().filter_map(|v| v.as_str()) {
                        let clean = e.trim_start_matches('.').to_lowercase();
                        if !clean.is_empty() && !file_extensions.contains(&clean) {
                            file_extensions.push(clean);
                        }
                    }
                }
                if let Some(names) = lang.get("filenames").and_then(|v| v.as_array()) {
                    for n in names.iter().filter_map(|v| v.as_str()) {
                        exact_filenames.push(n.to_string());
                    }
                }
            }
        }
        if let Some(themes) = contributes.get("themes").and_then(|v| v.as_array()) {
            for theme in themes {
                if let Some(label) = theme.get("label").and_then(|v| v.as_str()) {
                    contributed_themes.push(label.to_string());
                }
            }
        }
    }

    let badge = file_extensions
        .first()
        .map(|s| s.to_uppercase())
        .map(|s| if s.len() > 3 { s[..3].to_string() } else { s })
        .unwrap_or_else(|| "EXT".to_string());

    Ok(LanguageExtension {
        id: format!("{}.{}", publisher, pkg_name),
        name: display_name,
        publisher,
        version,
        description,
        enabled: true,
        file_extensions,
        exact_filenames,
        syntax_name,
        comment_prefix: "//".to_string(),
        run_command: None,
        badge,
        source: ExtensionSource::VsCodeVsix,
        snippets: vec![],
        contributed_themes,
    })
}

pub fn built_in_extensions() -> Vec<LanguageExtension> {
    vec![
        LanguageExtension {
            id: "rustcode.rust".into(),
            name: "Rust".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and rustc/cargo runner for Rust (.rs).".into(),
            enabled: true,
            file_extensions: vec!["rs".into()],
            exact_filenames: vec![],
            syntax_name: "Rust".into(),
            comment_prefix: "//".into(),
            run_command: Some("rustc {file} -o {output} && {output}".into()),
            badge: "RS".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![LanguageSnippet {
                prefix: "fnmain".into(),
                body: "fn main() {\n    println!(\"Hello, world!\");\n}".into(),
                description: "Main function".into(),
            }],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.python".into(),
            name: "Python".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and python3 runner for Python (.py).".into(),
            enabled: true,
            file_extensions: vec!["py".into(), "pyw".into()],
            exact_filenames: vec![],
            syntax_name: "Python".into(),
            comment_prefix: "#".into(),
            run_command: Some("python3 {file}".into()),
            badge: "PY".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![LanguageSnippet {
                prefix: "ifmain".into(),
                body: "if __name__ == \"__main__\":\n    main()".into(),
                description: "Main guard".into(),
            }],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.javascript".into(),
            name: "JavaScript".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and Node.js runner for JavaScript (.js, .mjs, .cjs, .jsx).".into(),
            enabled: true,
            file_extensions: vec!["js".into(), "mjs".into(), "cjs".into(), "jsx".into()],
            exact_filenames: vec![],
            syntax_name: "JavaScript".into(),
            comment_prefix: "//".into(),
            run_command: Some("node {file}".into()),
            badge: "JS".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.typescript".into(),
            name: "TypeScript".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and runner for TypeScript (.ts, .tsx).".into(),
            enabled: true,
            file_extensions: vec!["ts".into(), "tsx".into()],
            exact_filenames: vec![],
            syntax_name: "JavaScript".into(),
            comment_prefix: "//".into(),
            run_command: Some("npx ts-node {file} || node --experimental-strip-types {file}".into()),
            badge: "TS".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.c".into(),
            name: "C".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and gcc compile & run for C (.c, .h).".into(),
            enabled: true,
            file_extensions: vec!["c".into(), "h".into()],
            exact_filenames: vec![],
            syntax_name: "C".into(),
            comment_prefix: "//".into(),
            run_command: Some("gcc {file} -o {output} -lm && {output}".into()),
            badge: "C".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.cpp".into(),
            name: "C++".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and g++ compile & run for C++ (.cpp, .cc, .cxx, .hpp).".into(),
            enabled: true,
            file_extensions: vec!["cpp".into(), "cc".into(), "cxx".into(), "hpp".into()],
            exact_filenames: vec![],
            syntax_name: "C++".into(),
            comment_prefix: "//".into(),
            run_command: Some("g++ -std=c++17 {file} -o {output} && {output}".into()),
            badge: "C++".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.java".into(),
            name: "Java".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and javac/java runner for Java (.java).".into(),
            enabled: true,
            file_extensions: vec!["java".into()],
            exact_filenames: vec![],
            syntax_name: "Java".into(),
            comment_prefix: "//".into(),
            run_command: Some("cd {dir} && javac {file} && java {stem}".into()),
            badge: "JAV".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.go".into(),
            name: "Go".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and `go run` support for Go (.go).".into(),
            enabled: true,
            file_extensions: vec!["go".into()],
            exact_filenames: vec![],
            syntax_name: "Go".into(),
            comment_prefix: "//".into(),
            run_command: Some("go run {file}".into()),
            badge: "GO".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.shell".into(),
            name: "Shell Script".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and bash runner for shell scripts (.sh, .bash, .zsh).".into(),
            enabled: true,
            file_extensions: vec!["sh".into(), "bash".into(), "zsh".into()],
            exact_filenames: vec![],
            syntax_name: "Bourne Again Shell (bash)".into(),
            comment_prefix: "#".into(),
            run_command: Some("bash {file}".into()),
            badge: "SH".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.html".into(),
            name: "HTML".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and browser launcher for HTML (.html, .htm).".into(),
            enabled: true,
            file_extensions: vec!["html".into(), "htm".into()],
            exact_filenames: vec![],
            syntax_name: "HTML".into(),
            comment_prefix: "<!--".into(),
            run_command: Some("xdg-open {file}".into()),
            badge: "HTM".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.css".into(),
            name: "CSS".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting for stylesheets (.css, .scss).".into(),
            enabled: true,
            file_extensions: vec!["css".into(), "scss".into()],
            exact_filenames: vec![],
            syntax_name: "CSS".into(),
            comment_prefix: "/*".into(),
            run_command: None,
            badge: "CSS".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.json".into(),
            name: "JSON".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting and JSON validator runner (.json, .jsonc).".into(),
            enabled: true,
            file_extensions: vec!["json".into(), "jsonc".into()],
            exact_filenames: vec![],
            syntax_name: "JSON".into(),
            comment_prefix: "//".into(),
            run_command: Some("python3 -m json.tool {file}".into()),
            badge: "JSN".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.toml".into(),
            name: "TOML".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting for TOML configs (.toml, Cargo.toml).".into(),
            enabled: true,
            file_extensions: vec!["toml".into()],
            exact_filenames: vec!["Cargo.toml".into()],
            syntax_name: "TOML".into(),
            comment_prefix: "#".into(),
            run_command: None,
            badge: "TML".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.yaml".into(),
            name: "YAML".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting for YAML configs (.yml, .yaml).".into(),
            enabled: true,
            file_extensions: vec!["yml".into(), "yaml".into()],
            exact_filenames: vec![],
            syntax_name: "YAML".into(),
            comment_prefix: "#".into(),
            run_command: None,
            badge: "YML".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.markdown".into(),
            name: "Markdown".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting for Markdown documents (.md, .markdown).".into(),
            enabled: true,
            file_extensions: vec!["md".into(), "markdown".into()],
            exact_filenames: vec![],
            syntax_name: "Markdown".into(),
            comment_prefix: "<!--".into(),
            run_command: None,
            badge: "MD".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
        LanguageExtension {
            id: "rustcode.sql".into(),
            name: "SQL".into(),
            publisher: "rustcode".into(),
            version: "1.0.0".into(),
            description: "Syntax highlighting for SQL files (.sql).".into(),
            enabled: true,
            file_extensions: vec!["sql".into()],
            exact_filenames: vec![],
            syntax_name: "SQL".into(),
            comment_prefix: "--".into(),
            run_command: None,
            badge: "SQL".into(),
            source: ExtensionSource::BuiltIn,
            snippets: vec![],
            contributed_themes: vec![],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_language_and_build_command() {
        let reg = ExtensionRegistry::default();
        let py = reg.detect_for_path(Some(Path::new("/tmp/hello.py"))).unwrap();
        assert_eq!(py.name, "Python");
        let cmd = py.build_run_command(Path::new("/tmp/hello.py")).unwrap();
        assert!(cmd.contains("python3"));
        assert!(cmd.contains("/tmp/hello.py"));

        let rs = reg.detect_for_path(Some(Path::new("src/main.rs"))).unwrap();
        assert_eq!(rs.name, "Rust");
        assert!(rs.build_run_command(Path::new("src/main.rs")).unwrap().contains("rustc"));
    }
}
