use crate::icons::IconThemeKind;
use crate::theme::{CustomThemeColors, ThemeKind};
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
            LlmProvider::Gemini => "https://generativelanguage.googleapis.com/v1beta/models",
            LlmProvider::Ollama => "http://localhost:11434/v1/chat/completions",
            LlmProvider::Custom => "https://api.openai.com/v1/chat/completions",
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            LlmProvider::OpenAi => "gpt-4o-mini",
            LlmProvider::Anthropic => "claude-3-5-sonnet-20241022",
            LlmProvider::Gemini => "gemini-2.5-flash",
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

    pub fn preset_models(&self) -> &'static [&'static str] {
        match self {
            LlmProvider::OpenAi => &["gpt-4o-mini", "gpt-4o", "o3-mini", "gpt-4.1"],
            LlmProvider::Anthropic => &[
                "claude-3-5-sonnet-20241022",
                "claude-3-7-sonnet-20250219",
                "claude-3-5-haiku-20241022",
            ],
            LlmProvider::Gemini => &[
                "gemini-2.5-flash",
                "gemini-2.5-pro",
                "gemini-3-flash-preview",
                "gemini-2.5-flash-lite",
            ],
            LlmProvider::Ollama => &["llama3.2", "qwen2.5-coder:7b", "deepseek-r1:8b", "codellama"],
            LlmProvider::Custom => &["gpt-4o-mini", "deepseek-chat", "qwen-2.5-coder-32b"],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmProfile {
    pub id: String,
    pub name: String,
    pub provider: LlmProvider,
    pub api_key: String,
    pub base_url: String,
    pub model: String,
}

impl LlmProfile {
    pub fn default_profiles() -> Vec<Self> {
        vec![
            Self {
                id: "gemini-flash".to_string(),
                name: "Gemini 2.5 Flash (Agent)".to_string(),
                provider: LlmProvider::Gemini,
                api_key: String::new(),
                base_url: LlmProvider::Gemini.default_base_url().to_string(),
                model: LlmProvider::Gemini.default_model().to_string(),
            },
            Self {
                id: "openai-gpt4o-mini".to_string(),
                name: "OpenAI GPT-4o Mini".to_string(),
                provider: LlmProvider::OpenAi,
                api_key: String::new(),
                base_url: LlmProvider::OpenAi.default_base_url().to_string(),
                model: LlmProvider::OpenAi.default_model().to_string(),
            },
            Self {
                id: "anthropic-sonnet".to_string(),
                name: "Claude 3.5 Sonnet".to_string(),
                provider: LlmProvider::Anthropic,
                api_key: String::new(),
                base_url: LlmProvider::Anthropic.default_base_url().to_string(),
                model: LlmProvider::Anthropic.default_model().to_string(),
            },
            Self {
                id: "ollama-local".to_string(),
                name: "Ollama Local".to_string(),
                provider: LlmProvider::Ollama,
                api_key: String::new(),
                base_url: LlmProvider::Ollama.default_base_url().to_string(),
                model: LlmProvider::Ollama.default_model().to_string(),
            },
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeKind,
    pub custom_theme: CustomThemeColors,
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
    pub enable_llm_panel: bool,
    pub enable_browser_panel: bool,
    pub llm_provider: LlmProvider,
    pub llm_api_key: String,
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_system_prompt: String,
    pub llm_max_tokens: u32,
    pub llm_temperature: f32,
    pub llm_profiles: Vec<LlmProfile>,
    pub active_llm_profile_id: String,
    pub last_workspace: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        let default_shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        Self {
            theme: ThemeKind::DarkPlus,
            custom_theme: CustomThemeColors::default(),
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
            enable_llm_panel: false,
            enable_browser_panel: false,
            llm_provider: LlmProvider::OpenAi,
            llm_api_key: String::new(),
            llm_base_url: LlmProvider::OpenAi.default_base_url().to_string(),
            llm_model: LlmProvider::OpenAi.default_model().to_string(),
            llm_system_prompt: "You are an expert coding assistant integrated inside Cube (a VS Code clone). Give concise, accurate answers and clean code blocks.".to_string(),
            llm_max_tokens: 4096,
            llm_temperature: 0.2,
            llm_profiles: LlmProfile::default_profiles(),
            active_llm_profile_id: "openai-gpt4o-mini".to_string(),
            last_workspace: None,
        }
    }
}

impl AppSettings {
    pub fn config_dir() -> PathBuf {
        if let Some(dirs) = ProjectDirs::from("com", "cube", "Cube") {
            dirs.config_dir().to_path_buf()
        } else {
            PathBuf::from(".cube")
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
            if let Ok(mut settings) = serde_json::from_str::<AppSettings>(&content) {
                // Transparently upgrade retired Gemini compatibility URL / legacy models
                if settings.llm_provider == LlmProvider::Gemini {
                    if settings.llm_base_url.trim().is_empty()
                        || settings.llm_base_url.contains("openai/chat/completions")
                    {
                        settings.llm_base_url = LlmProvider::Gemini.default_base_url().to_string();
                    }
                    let m = settings.llm_model.trim();
                    if m.is_empty()
                        || m == "gemini-2.0-flash"
                        || m == "gemini-1.5-flash"
                        || m == "gemini-1.5-pro"
                    {
                        settings.llm_model = LlmProvider::Gemini.default_model().to_string();
                    }
                }
                settings.ensure_profiles_initialized();
                return settings;
            }
        }
        Self::default()
    }

    pub fn ensure_profiles_initialized(&mut self) {
        if self.llm_profiles.is_empty() {
            self.llm_profiles = LlmProfile::default_profiles();
        }
        // Keep existing single-profile config synced into matching provider slot on first upgrade
        if self.active_llm_profile_id.is_empty()
            || !self.llm_profiles.iter().any(|p| p.id == self.active_llm_profile_id)
        {
            if let Some(p) = self.llm_profiles.iter_mut().find(|p| p.provider == self.llm_provider) {
                p.api_key = self.llm_api_key.clone();
                p.base_url = self.llm_base_url.clone();
                p.model = self.llm_model.clone();
                self.active_llm_profile_id = p.id.clone();
            } else {
                let id = format!("custom-{}", self.llm_profiles.len() + 1);
                self.llm_profiles.push(LlmProfile {
                    id: id.clone(),
                    name: format!("{} ({})", self.llm_provider.label(), self.llm_model),
                    provider: self.llm_provider,
                    api_key: self.llm_api_key.clone(),
                    base_url: self.llm_base_url.clone(),
                    model: self.llm_model.clone(),
                });
                self.active_llm_profile_id = id;
            }
        }
    }

    pub fn sync_active_to_profile(&mut self) {
        self.ensure_profiles_initialized();
        if let Some(p) = self
            .llm_profiles
            .iter_mut()
            .find(|p| p.id == self.active_llm_profile_id)
        {
            p.provider = self.llm_provider;
            p.api_key = self.llm_api_key.clone();
            p.base_url = self.llm_base_url.clone();
            p.model = self.llm_model.clone();
        }
    }

    pub fn activate_llm_profile(&mut self, id: &str) -> bool {
        if let Some(p) = self.llm_profiles.iter().find(|p| p.id == id).cloned() {
            self.active_llm_profile_id = p.id;
            self.llm_provider = p.provider;
            self.llm_api_key = p.api_key;
            self.llm_base_url = p.base_url;
            self.llm_model = p.model;
            true
        } else {
            false
        }
    }

    pub fn add_llm_profile(
        &mut self,
        name: String,
        provider: LlmProvider,
        api_key: String,
        base_url: String,
        model: String,
    ) -> String {
        let base_slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let slug = base_slug.trim_matches('-');
        let id = format!(
            "{}-{}",
            if slug.is_empty() { "llm" } else { slug },
            self.llm_profiles.len() + 1
        );
        self.llm_profiles.push(LlmProfile {
            id: id.clone(),
            name: if name.trim().is_empty() {
                format!("{} ({})", provider.label(), model.trim())
            } else {
                name.trim().to_string()
            },
            provider,
            api_key: api_key.trim().to_string(),
            base_url: if base_url.trim().is_empty() {
                provider.default_base_url().to_string()
            } else {
                base_url.trim().to_string()
            },
            model: if model.trim().is_empty() {
                provider.default_model().to_string()
            } else {
                model.trim().to_string()
            },
        });
        self.activate_llm_profile(&id);
        id
    }

    pub fn remove_llm_profile(&mut self, id: &str) {
        if self.llm_profiles.len() <= 1 {
            return;
        }
        self.llm_profiles.retain(|p| p.id != id);
        if self.active_llm_profile_id == id {
            if let Some(first) = self.llm_profiles.first().cloned() {
                self.activate_llm_profile(&first.id);
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_llm_profiles_switch_and_sync() {
        let mut s = AppSettings::default();
        assert!(!s.enable_llm_panel);
        assert!(s.llm_profiles.len() >= 4);
        assert!(s.activate_llm_profile("gemini-flash"));
        assert_eq!(s.llm_provider, LlmProvider::Gemini);
        assert_eq!(s.llm_model, "gemini-2.5-flash");

        s.llm_api_key = "test-gemini-key".to_string();
        s.sync_active_to_profile();

        let added = s.add_llm_profile(
            "Fast Agent".to_string(),
            LlmProvider::OpenAi,
            "sk-fast".to_string(),
            String::new(),
            "gpt-4.1".to_string(),
        );
        assert_eq!(s.active_llm_profile_id, added);
        assert_eq!(s.llm_model, "gpt-4.1");

        assert!(s.activate_llm_profile("gemini-flash"));
        assert_eq!(s.llm_api_key, "test-gemini-key");

        s.remove_llm_profile(&added);
        assert!(!s.llm_profiles.iter().any(|p| p.id == added));
    }
}
