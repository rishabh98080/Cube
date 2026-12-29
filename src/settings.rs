use crate::icons::IconThemeKind;
use crate::theme::ThemeKind;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LlmProvider {
    OpenAi,
    Anthropic,
    Gemini,
    Ollama,
    Custom,
}

impl LlmProvider {
    pub fn label(&self) -> &'static str {
        match self {
            LlmProvider::OpenAi => "OpenAI",
            LlmProvider::Anthropic => "Anthropic (Claude)",
            LlmProvider::Gemini => "Google Gemini",
            LlmProvider::Ollama => "Ollama (Local)",
            LlmProvider::Custom => "OpenAI-Compatible Custom",
        }
    }

    pub fn default_base_url(&self) -> &'static str {
        match self {
            LlmProvider::OpenAi => "https://api.openai.com/v1/chat/completions",
            LlmProvider::Anthropic => "https://api.anthropic.com/v1/messages",
            LlmProvider::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
            LlmProvider::Ollama => "http://localhost:11434/v1/chat/completions",
            LlmProvider::Custom => "https://api.openai.com/v1/chat/completions",
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            LlmProvider::OpenAi => "gpt-4o-mini",
            LlmProvider::Anthropic => "claude-3-5-sonnet-20241022",
            LlmProvider::Gemini => "gemini-2.0-flash",
            LlmProvider::Ollama => "llama3.2",
            LlmProvider::Custom => "gpt-4o-mini",
        }
    }

    pub fn all() -> &'static [LlmProvider] {
        &[
            LlmProvider::OpenAi,
            LlmProvider::Anthropic,
            LlmProvider::Gemini,
            LlmProvider::Ollama,
            LlmProvider::Custom,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeKind,
    pub icon_theme: IconThemeKind,
    pub ui_zoom: f32,
    pub font_size: f32,
    pub tab_size: usize,
    pub use_spaces: bool,
    pub word_wrap: bool,
    pub show_line_numbers: bool,
    pub show_minimap: bool,
    pub auto_save: bool,
    pub auto_save_on_run: bool,
    pub clear_output_on_run: bool,
    pub terminal_shell: String,
    pub terminal_font_size: f32,
    pub llm_provider: LlmProvider,
    pub llm_api_key: String,
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_system_prompt: String,
    pub llm_max_tokens: u32,
    pub llm_temperature: f32,
    pub last_workspace: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        let default_shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        Self {
            theme: ThemeKind::DarkPlus,
            icon_theme: IconThemeKind::Seti,
            ui_zoom: 1.0,
            font_size: 18.0,
            tab_size: 4,
            use_spaces: true,
            word_wrap: false,
            show_line_numbers: true,
            show_minimap: false,
            auto_save: false,
            auto_save_on_run: true,
            clear_output_on_run: true,
            terminal_shell: default_shell,
            terminal_font_size: 15.0,
            llm_provider: LlmProvider::OpenAi,
            llm_api_key: String::new(),
            llm_base_url: LlmProvider::OpenAi.default_base_url().to_string(),
            llm_model: LlmProvider::OpenAi.default_model().to_string(),
            llm_system_prompt: "You are an expert coding assistant integrated inside RustCode (a VS Code clone). Give concise, accurate answers and clean code blocks.".to_string(),
            llm_max_tokens: 1024,
            llm_temperature: 0.2,
            last_workspace: None,
        }
    }
}

impl AppSettings {
    pub fn config_dir() -> PathBuf {
        if let Some(dirs) = ProjectDirs::from("com", "rustcode", "RustCode") {
            dirs.config_dir().to_path_buf()
        } else {
            PathBuf::from(".rustcode")
        }
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("settings.json")
    }

    pub fn extensions_dir() -> PathBuf {
        Self::config_dir().join("extensions")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(settings) = serde_json::from_str::<AppSettings>(&content) {
                return settings;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = Self::config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {}", e))?;
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize settings: {}", e))?;
        fs::write(Self::config_path(), json)
            .map_err(|e| format!("Failed to write settings.json: {}", e))?;
        Ok(())
    }
}
