use crate::icons::{circle_icon_btn, icon_btn, CustomIconPack, UiIcon};
use crate::settings::{AppSettings, LlmProvider};
use crate::theme::ThemePalette;
use eframe::egui::{self, CornerRadius, RichText, Stroke};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String, // "user" | "assistant" | "error"
    pub content: String,
}

pub enum LlmAction {
    InsertIntoEditor(String),
    OpenSettings,
}

pub struct LlmPanel {
    pub messages: Vec<ChatMessage>,
    pub prompt_input: String,
    pub attach_active_file: bool,
    pub is_loading: bool,
    pending_response: Arc<Mutex<Option<Result<String, String>>>>,
}

impl Default for LlmPanel {
    fn default() -> Self {
        Self {
            messages: vec![ChatMessage {
                role: "assistant".to_string(),
                content: "Hi! I'm your RustCode LLM Assistant. Configure your provider, model, and API key in Editor Settings (Ctrl+,) and ask me anything about your code.".to_string(),
            }],
            prompt_input: String::new(),
            attach_active_file: true,
            is_loading: false,
            pending_response: Arc::new(Mutex::new(None)),
        }
    }
}

impl LlmPanel {
    pub fn poll(&mut self) {
        let result = if let Ok(mut slot) = self.pending_response.lock() {
            slot.take()
        } else {
            None
        };

        if let Some(res) = result {
            self.is_loading = false;
            match res {
                Ok(reply) => self.messages.push(ChatMessage {
                    role: "assistant".to_string(),
                    content: reply,
                }),
                Err(err) => self.messages.push(ChatMessage {
                    role: "error".to_string(),
                    content: err,
                }),
            }
        }
    }

    pub fn send_prompt(
        &mut self,
        user_prompt: String,
        settings: &AppSettings,
        active_file_name: Option<&str>,
        active_file_content: Option<&str>,
        ctx: egui::Context,
    ) {
        let trimmed = user_prompt.trim();
        if trimmed.is_empty() || self.is_loading {
            return;
        }

        if settings.llm_provider != LlmProvider::Ollama && settings.llm_api_key.trim().is_empty() {
            self.messages.push(ChatMessage {
                role: "error".to_string(),
                content: "API key is not configured. Click the Settings gear icon (or press Ctrl+,) to add your API key in Editor Settings.".to_string(),
            });
            return;
        }

        let mut full_prompt = trimmed.to_string();
        if self.attach_active_file {
            if let (Some(fname), Some(content)) = (active_file_name, active_file_content) {
                let snippet: String = content.chars().take(12_000).collect();
                full_prompt = format!(
                    "Active file `{}`:\n```\n{}\n```\n\nUser request:\n{}",
                    fname, snippet, trimmed
                );
            }
        }

        self.messages.push(ChatMessage {
            role: "user".to_string(),
            content: trimmed.to_string(),
        });
        self.prompt_input.clear();
        self.is_loading = true;

        let provider = settings.llm_provider;
        let api_key = settings.llm_api_key.trim().to_string();
        let base_url = settings.llm_base_url.trim().to_string();
        let model = settings.llm_model.trim().to_string();
        let system_prompt = settings.llm_system_prompt.clone();
        let max_tokens = settings.llm_max_tokens;
        let temperature = settings.llm_temperature;
        let pending = Arc::clone(&self.pending_response);

        thread::spawn(move || {
            let res = call_llm_api(
                provider,
                &base_url,
                &api_key,
                &model,
                &system_prompt,
                &full_prompt,
                max_tokens,
                temperature,
            );
            if let Ok(mut slot) = pending.lock() {
                *slot = Some(res);
            }
            ctx.request_repaint();
        });
    }

    pub fn render(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        icon_pack: &CustomIconPack,
        settings: &AppSettings,
        active_file_name: Option<&str>,
        active_file_content: Option<&str>,
        ctx: &egui::Context,
    ) -> Option<LlmAction> {
        let mut action = None;

        ui.horizontal(|ui| {
            ui.label(RichText::new("CHAT").size(11.0).color(palette.text_bright));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_btn(ui, icon_pack, UiIcon::Settings, "Chat Settings", palette.text_muted, 13.0) {
                    action = Some(LlmAction::OpenSettings);
                }
                if icon_btn(ui, icon_pack, UiIcon::Plus, "New Chat", palette.text_muted, 13.0) {
                    self.messages.clear();
                    self.prompt_input.clear();
                }
            });
        });
        ui.separator();

        let chat_h = (ui.available_height() - 120.0).max(60.0);
        egui::ScrollArea::vertical()
            .id_salt("llm_chat_scroll")
            .max_height(chat_h)
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for msg in &self.messages {
                    if msg.role == "user" {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgb(43, 43, 43))
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .corner_radius(CornerRadius::same(8))
                                .show(ui, |ui| ui.add(egui::Label::new(&msg.content).wrap()));
                        });
                    } else if msg.role == "error" {
                        ui.label(RichText::new(format!("⚠ {}", msg.content)).color(palette.error));
                    } else {
                        // Odd-numbered parts sit between ``` fences
                        for (i, part) in msg.content.split("```").enumerate() {
                            if i % 2 == 0 {
                                if !part.trim().is_empty() {
                                    ui.label(RichText::new(part.trim()).color(palette.editor_fg));
                                }
                                continue;
                            }
                            let (lang, code) = part.split_once('\n').unwrap_or(("", part));
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgb(31, 31, 31))
                                .stroke(Stroke::new(1.0, palette.border))
                                .inner_margin(egui::Margin::same(8))
                                .corner_radius(CornerRadius::same(4))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(lang).small().color(palette.text_muted));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if icon_btn(ui, icon_pack, UiIcon::Insert, "Insert at Cursor", palette.text_muted, 12.0) {
                                                action = Some(LlmAction::InsertIntoEditor(code.trim_end().to_string()));
                                            }
                                            if icon_btn(ui, icon_pack, UiIcon::Copy, "Copy", palette.text_muted, 12.0) {
                                                ui.ctx().copy_text(code.to_string());
                                            }
                                        });
                                    });
                                    ui.label(RichText::new(code.trim_end()).monospace());
                                });
                        }
                        if ui.small_button("Copy response").clicked() {
                            ui.ctx().copy_text(msg.content.clone());
                        }
                    }
                    ui.add_space(12.0);
                }
                if self.is_loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Working...").color(palette.text_muted));
                    });
                }
            });

        let id = ui.make_persistent_id("chat_input");
        let focused = ui.memory(|m| m.has_focus(id));
        let border = if focused { egui::Color32::from_rgb(0, 120, 212) } else { egui::Color32::from_rgb(60, 60, 60) };
        egui::Frame::new()
            .fill(palette.input_bg)
            .stroke(Stroke::new(1.0, border))
            .inner_margin(egui::Margin::same(8))
            .corner_radius(CornerRadius::same(6))
            .show(ui, |ui| {
                if let Some(name) = active_file_name {
                    let chip = if self.attach_active_file { format!("📄 {name}  ✖") } else { format!("➕ {name}") };
                    if ui.small_button(chip).clicked() {
                        self.attach_active_file = !self.attach_active_file;
                    }
                }
                let shift_enter = egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter);
                ui.add(
                    egui::TextEdit::multiline(&mut self.prompt_input)
                        .id(id)
                        .desired_rows(2)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .return_key(shift_enter)
                        .hint_text("Ask a question about your code"),
                );
                let enter = focused && ui.input(|i| !i.modifiers.shift && i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&settings.llm_model).small().color(palette.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let clicked = circle_icon_btn(ui, icon_pack, UiIcon::Send, "Send (Enter)",
                            egui::Color32::from_rgb(0, 120, 212), egui::Color32::WHITE, 24.0, !self.is_loading);
                        if clicked || enter {
                            let prompt = self.prompt_input.clone();
                            self.send_prompt(prompt, settings, active_file_name, active_file_content, ctx.clone());
                        }
                    });
                });
            });

        action
    }
}

fn extract_code_or_all(text: &str) -> String {
    if let Some(start) = text.find("```") {
        let rest = &text[start + 3..];
        let body_start = rest.find('\n').map(|i| i + 1).unwrap_or(0);
        let body = &rest[body_start..];
        if let Some(end) = body.find("```") {
            return body[..end].trim().to_string();
        }
    }
    text.to_string()
}

#[allow(clippy::too_many_arguments)]
fn call_llm_api(
    provider: LlmProvider,
    base_url: &str,
    api_key: &str,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
    temperature: f32,
) -> Result<String, String> {
    if provider == LlmProvider::Anthropic {
        let body = json!({
            "model": model,
            "max_tokens": max_tokens,
            "system": system_prompt,
            "messages": [
                {"role": "user", "content": user_prompt}
            ]
        });

        let resp = ureq::post(base_url)
            .set("x-api-key", api_key)
            .set("anthropic-version", "2023-06-01")
            .set("Content-Type", "application/json")
            .send_json(body)
            .map_err(|e| format!("Anthropic request failed: {}", e))?;

        let val: Value = resp
            .into_json()
            .map_err(|e| format!("Invalid JSON response: {}", e))?;
        val.pointer("/content/0/text")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| format!("Unexpected Anthropic response: {}", val))
    } else {
        let body = json!({
            "model": model,
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": user_prompt}
            ],
            "max_tokens": max_tokens,
            "temperature": temperature
        });

        let mut req = ureq::post(base_url).set("Content-Type", "application/json");
        if !api_key.is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", api_key));
        }

        let resp = req
            .send_json(body)
            .map_err(|e| format!("LLM API request failed: {}", e))?;

        let val: Value = resp
            .into_json()
            .map_err(|e| format!("Invalid JSON response: {}", e))?;

        val.pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| format!("Unexpected LLM response: {}", val))
    }
}
