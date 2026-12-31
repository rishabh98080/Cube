use crate::icons::{circle_icon_btn, icon_btn, paint_ui_icon, CustomIconPack, UiIcon};
use crate::settings::{AppSettings, LlmProvider};
use crate::theme::ThemePalette;
use eframe::egui::{self, CornerRadius, RichText, Stroke};
use serde_json::{json, Value};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

const MAX_AGENT_STEPS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentMode {
    Agent,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepStatus {
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone)]
pub struct AgentStep {
    pub tool: String,
    pub title: String,
    pub detail: String,
    pub status: StepStatus,
    pub file_path: Option<PathBuf>,
    pub expanded: bool,
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String, // "user" | "assistant" | "error"
    pub content: String,
    pub steps: Vec<AgentStep>,
    pub modified_files: Vec<PathBuf>,
    pub steps_expanded: bool,
}

impl ChatMessage {
    fn plain(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.to_string(),
            content: content.into(),
            steps: Vec::new(),
            modified_files: Vec::new(),
            steps_expanded: false,
        }
    }
}

pub enum LlmAction {
    InsertIntoEditor(String),
    OpenFile(PathBuf),
    SwitchProfile(String),
    SwitchModel(String),
    OpenSettings,
}

struct AgentRunProgress {
    steps: Vec<AgentStep>,
    modified_files: Vec<PathBuf>,
    pending_reloads: Vec<PathBuf>,
    live_status: String,
    final_result: Option<Result<String, String>>,
    live_steps_expanded: bool,
}

impl Default for AgentRunProgress {
    fn default() -> Self {
        Self {
            steps: Vec::new(),
            modified_files: Vec::new(),
            pending_reloads: Vec::new(),
            live_status: "Thinking...".to_string(),
            final_result: None,
            live_steps_expanded: true,
        }
    }
}

pub struct LlmPanel {
    pub messages: Vec<ChatMessage>,
    pub prompt_input: String,
    pub attach_active_file: bool,
    pub mode: AgentMode,
    pub is_loading: bool,
    last_composer_h: f32,
    progress: Arc<Mutex<AgentRunProgress>>,
    cancel_flag: Arc<AtomicBool>,
}

impl Default for LlmPanel {
    fn default() -> Self {
        Self {
            messages: vec![ChatMessage::plain(
                "assistant",
                "Hi! I'm your Cube Agent. In Agent mode I can explore your workspace, read & edit files, and run builds or tests to verify changes. Configure your API key in Settings (Ctrl+,).",
            )],
            prompt_input: String::new(),
            attach_active_file: true,
            mode: AgentMode::Agent,
            is_loading: false,
            last_composer_h: 124.0,
            progress: Arc::new(Mutex::new(AgentRunProgress::default())),
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl LlmPanel {
    /// Poll background agent progress and return any workspace files modified since last frame.
    pub fn poll(&mut self) -> Vec<PathBuf> {
        let mut reloads = Vec::new();
        let finished: Option<(Result<String, String>, Vec<AgentStep>, Vec<PathBuf>)> =
            if let Ok(mut p) = self.progress.lock() {
                if !p.pending_reloads.is_empty() {
                    reloads.append(&mut p.pending_reloads);
                }
                p.final_result.take().map(|res| {
                    let steps = std::mem::take(&mut p.steps);
                    let mods = std::mem::take(&mut p.modified_files);
                    (res, steps, mods)
                })
            } else {
                None
            };

        if let Some((res, steps, modified_files)) = finished {
            self.is_loading = false;
            match res {
                Ok(reply) => self.messages.push(ChatMessage {
                    role: "assistant".to_string(),
                    content: reply,
                    steps,
                    modified_files,
                    steps_expanded: false,
                }),
                Err(err) => self.messages.push(ChatMessage {
                    role: "error".to_string(),
                    content: err,
                    steps,
                    modified_files,
                    steps_expanded: true,
                }),
            }
        }
        reloads
    }

    pub fn stop_agent(&mut self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        if let Ok(mut p) = self.progress.lock() {
            p.live_status = "Cancelling...".to_string();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn send_prompt(
        &mut self,
        user_prompt: String,
        settings: &AppSettings,
        workspace_root: Option<&Path>,
        active_file_name: Option<&str>,
        active_file_content: Option<&str>,
        ctx: egui::Context,
    ) {
        let trimmed = user_prompt.trim();
        if trimmed.is_empty() || self.is_loading {
            return;
        }

        if settings.llm_provider != LlmProvider::Ollama && settings.llm_api_key.trim().is_empty() {
            self.messages.push(ChatMessage::plain(
                "error",
                "API key is not configured. Click the Settings gear icon (or press Ctrl+,) to add your API key.",
            ));
            return;
        }

        let mut full_prompt = trimmed.to_string();
        let mut context_notes = Vec::new();
        if let Some(root) = workspace_root {
            context_notes.push(format!("Workspace root: {}", root.display()));
        }
        if self.attach_active_file {
            if let (Some(fname), Some(content)) = (active_file_name, active_file_content) {
                let snippet: String = content.chars().take(12_000).collect();
                context_notes.push(format!("Active file `{}`:\n```\n{}\n```", fname, snippet));
            }
        }
        if !context_notes.is_empty() {
            full_prompt = format!("{}\n\nUser request:\n{}", context_notes.join("\n\n"), trimmed);
        }

        self.messages.push(ChatMessage::plain("user", trimmed));
        self.prompt_input.clear();
        self.is_loading = true;
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut p) = self.progress.lock() {
            *p = AgentRunProgress::default();
        }

        let mut history: Vec<(String, String)> = self
            .messages
            .iter()
            .filter(|m| m.role == "user" || m.role == "assistant")
            .rev()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|m| (m.role, m.content))
            .collect();

        if let Some(last) = history.last_mut() {
            last.1 = full_prompt;
        }

        let mode = self.mode;
        let provider = settings.llm_provider;
        let api_key = settings
            .llm_api_key
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();
        let base_url = settings.llm_base_url.trim().to_string();
        let model = settings.llm_model.trim().to_string();
        let system_prompt = settings.llm_system_prompt.clone();
        let max_tokens = if mode == AgentMode::Agent {
            settings.llm_max_tokens.max(2048)
        } else {
            settings.llm_max_tokens
        };
        let temperature = settings.llm_temperature;
        let root_buf = workspace_root.map(Path::to_path_buf);
        let progress = Arc::clone(&self.progress);
        let cancel = Arc::clone(&self.cancel_flag);

        thread::spawn(move || {
            let res = match mode {
                AgentMode::Ask => call_ask_api(
                    provider,
                    &base_url,
                    &api_key,
                    &model,
                    &system_prompt,
                    &history,
                    max_tokens,
                    temperature,
                ),
                AgentMode::Agent => run_agent_loop(
                    provider,
                    &base_url,
                    &api_key,
                    &model,
                    &system_prompt,
                    &history,
                    max_tokens,
                    temperature,
                    root_buf.as_deref(),
                    &progress,
                    &cancel,
                    &ctx,
                ),
            };
            if let Ok(mut p) = progress.lock() {
                p.final_result = Some(res);
            }
            ctx.request_repaint();
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        ui: &mut egui::Ui,
        palette: &ThemePalette,
        icon_pack: &CustomIconPack,
        settings: &AppSettings,
        workspace_root: Option<&Path>,
        active_file_name: Option<&str>,
        active_file_content: Option<&str>,
        ctx: &egui::Context,
    ) -> Option<LlmAction> {
        let mut action = None;

        // Top Agent Bar (Antigravity-style clean header + mode pill)
        ui.horizontal(|ui| {
            ui.label(RichText::new("AGENT").size(11.0).strong().color(palette.text_bright));
            ui.add_space(6.0);
            for (m, lbl) in [(AgentMode::Agent, "Agent"), (AgentMode::Ask, "Ask")] {
                let selected = self.mode == m;
                let fill = if selected {
                    palette.accent.linear_multiply(0.24)
                } else {
                    egui::Color32::TRANSPARENT
                };
                let stroke = if selected {
                    Stroke::new(1.0, palette.accent)
                } else {
                    Stroke::new(1.0, palette.border)
                };
                let btn = egui::Button::new(
                    RichText::new(lbl)
                        .size(11.0)
                        .color(if selected { palette.text_bright } else { palette.text_muted }),
                )
                .fill(fill)
                .stroke(stroke)
                .corner_radius(CornerRadius::same(4));
                if ui.add_enabled(!self.is_loading, btn).clicked() {
                    self.mode = m;
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_btn(ui, icon_pack, UiIcon::Settings, "Agent Settings", palette.text_muted, 13.0) {
                    action = Some(LlmAction::OpenSettings);
                }
                if icon_btn(ui, icon_pack, UiIcon::Plus, "New Conversation", palette.text_muted, 13.0)
                    && !self.is_loading
                {
                    self.messages.clear();
                    self.prompt_input.clear();
                }
            });
        });
        ui.separator();

        let chat_h = (ui.available_height() - self.last_composer_h - 10.0).max(80.0);
        egui::ScrollArea::vertical()
            .id_salt("llm_chat_scroll")
            .max_height(chat_h)
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let panel_w = ui.available_width();
                for msg in &mut self.messages {
                    if msg.role == "user" {
                        let bubble_fill = if palette.is_dark {
                            egui::Color32::from_rgb(34, 39, 48)
                        } else {
                            palette.hover_bg
                        };
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            egui::Frame::new()
                                .fill(bubble_fill)
                                .stroke(Stroke::new(1.0, palette.accent.linear_multiply(0.35)))
                                .inner_margin(egui::Margin::symmetric(12, 8))
                                .corner_radius(CornerRadius::same(12))
                                .show(ui, |ui| {
                                    ui.set_max_width((panel_w * 0.84).max(120.0));
                                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&msg.content).size(13.5).color(palette.text_bright),
                                            )
                                            .wrap(),
                                        );
                                    });
                                });
                        });
                    } else if msg.role == "error" {
                        if !msg.steps.is_empty() {
                            render_steps_timeline(
                                ui,
                                &mut msg.steps,
                                &mut msg.steps_expanded,
                                palette,
                                icon_pack,
                                &mut action,
                            );
                            ui.add_space(4.0);
                        }
                        render_error_card(ui, &msg.content, palette);
                    } else {
                        let resp_frame = egui::Frame::new()
                            .fill(palette.card_bg.linear_multiply(0.55))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .corner_radius(CornerRadius::same(8))
                            .show(ui, |ui| {
                                ui.set_width((panel_w - 20.0).max(120.0));
                                if !msg.steps.is_empty() {
                                    render_steps_timeline(
                                        ui,
                                        &mut msg.steps,
                                        &mut msg.steps_expanded,
                                        palette,
                                        icon_pack,
                                        &mut action,
                                    );
                                    ui.add_space(6.0);
                                }
                                render_assistant_markdown(ui, &msg.content, palette, icon_pack, &mut action);

                                if !msg.modified_files.is_empty() {
                                    ui.add_space(4.0);
                                    render_modified_files_strip(ui, &msg.modified_files, palette, icon_pack, &mut action);
                                }

                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if icon_btn(ui, icon_pack, UiIcon::Copy, "Copy response", palette.text_muted, 12.0) {
                                        ui.ctx().copy_text(msg.content.clone());
                                    }
                                    if icon_btn(ui, icon_pack, UiIcon::Insert, "Insert into editor", palette.text_muted, 12.0) {
                                        action = Some(LlmAction::InsertIntoEditor(extract_code_or_all(&msg.content)));
                                    }
                                });
                            });
                        ui.painter().vline(
                            resp_frame.response.rect.left() + 1.0,
                            resp_frame.response.rect.y_range(),
                            Stroke::new(2.0, palette.accent.linear_multiply(0.75)),
                        );
                    }
                    ui.add_space(10.0);
                }

                // Live streaming Antigravity step timeline while agent is executing
                if self.is_loading {
                    if let Ok(mut prog) = self.progress.lock() {
                        let status_text = prog.live_status.clone();
                        let p = &mut *prog;
                        if !p.steps.is_empty() {
                            render_steps_timeline(
                                ui,
                                &mut p.steps,
                                &mut p.live_steps_expanded,
                                palette,
                                icon_pack,
                                &mut action,
                            );
                            ui.add_space(6.0);
                        }
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(status_text).small().color(palette.text_muted));
                        });
                    }
                } else if self.messages.len() <= 1 && self.mode == AgentMode::Agent {
                    // Quick agent task starters when conversation is fresh
                    ui.add_space(4.0);
                    ui.label(RichText::new("Suggested tasks").small().color(palette.text_muted));
                    ui.add_space(4.0);
                    let mut picked_starter: Option<&'static str> = None;
                    ui.horizontal_wrapped(|ui| {
                        for (lbl, prompt) in [
                            ("Inspect workspace", "Explore the workspace structure and summarize the architecture and key files."),
                            ("Find & fix bugs", "Inspect the active file and related code for bugs or edge cases and fix any issues you find."),
                            ("Write tests", "Read the active file and add thorough unit tests covering its core behavior, then run tests."),
                        ] {
                            let b = egui::Button::new(RichText::new(lbl).small().color(palette.editor_fg))
                                .fill(palette.card_bg)
                                .stroke(Stroke::new(1.0, palette.border))
                                .corner_radius(CornerRadius::same(4));
                            if ui.add(b).clicked() {
                                picked_starter = Some(prompt);
                            }
                        }
                    });
                    if let Some(p) = picked_starter {
                        self.send_prompt(
                            p.to_string(),
                            settings,
                            workspace_root,
                            active_file_name,
                            active_file_content,
                            ctx.clone(),
                        );
                    }
                }
            });

        ui.add_space(6.0);
        let id = ui.make_persistent_id("chat_input");
        let focused = ui.memory(|m| m.has_focus(id));
        let border = if focused { palette.accent } else { palette.border };
        let composer_resp = egui::Frame::new()
            .fill(palette.input_bg)
            .stroke(Stroke::new(1.0, border))
            .inner_margin(egui::Margin::same(8))
            .corner_radius(CornerRadius::same(6))
            .show(ui, |ui| {
                if let Some(name) = active_file_name {
                    ui.horizontal(|ui| {
                        let (fill, stroke_col, text_col) = if self.attach_active_file {
                            (
                                palette.accent.linear_multiply(0.18),
                                palette.accent.linear_multiply(0.55),
                                palette.text_bright,
                            )
                        } else {
                            (palette.card_bg, palette.border, palette.text_muted)
                        };
                        let pill = egui::Frame::new()
                            .fill(fill)
                            .stroke(Stroke::new(1.0, stroke_col))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .corner_radius(CornerRadius::same(4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    let (ir, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                                    paint_ui_icon(
                                        ui.painter(),
                                        ir.center(),
                                        UiIcon::Attach,
                                        4.8,
                                        if self.attach_active_file { palette.accent } else { palette.text_muted },
                                    );
                                    ui.label(RichText::new(name).small().color(text_col));
                                    if self.attach_active_file {
                                        let (cr, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                                        paint_ui_icon(ui.painter(), cr.center(), UiIcon::Close, 4.0, palette.text_muted);
                                    }
                                });
                            });
                        let resp = pill.response.interact(egui::Sense::click());
                        let tip = if self.attach_active_file {
                            "Attached active file — click to detach"
                        } else {
                            "Click to attach active file context"
                        };
                        if resp.on_hover_text(tip).clicked() {
                            self.attach_active_file = !self.attach_active_file;
                        }
                    });
                    ui.add_space(4.0);
                }

                let shift_enter = egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter);
                ui.add(
                    egui::TextEdit::multiline(&mut self.prompt_input)
                        .id(id)
                        .desired_rows(2)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .return_key(shift_enter)
                        .hint_text(if self.mode == AgentMode::Agent {
                            "Ask Agent to inspect, edit, or run commands..."
                        } else {
                            "Ask a question about your code"
                        }),
                );
                let enter = focused && ui.input(|i| !i.modifiers.shift && i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    let active_profile_name = settings
                        .llm_profiles
                        .iter()
                        .find(|p| p.id == settings.active_llm_profile_id)
                        .map(|p| format!("{} ({})", p.name, p.model))
                        .unwrap_or_else(|| settings.llm_model.clone());
                    let switcher_w = (ui.available_width() - 36.0).clamp(110.0, 220.0);
                    egui::ComboBox::from_id_salt("agent_instant_model_switch")
                        .width(switcher_w)
                        .selected_text(RichText::new(&active_profile_name).small().color(palette.text_bright))
                        .show_ui(ui, |ui| {
                            if !settings.llm_profiles.is_empty() {
                                ui.label(RichText::new("Configured Profiles").size(10.5).strong().color(palette.text_muted));
                                for prof in &settings.llm_profiles {
                                    let key_hint = if prof.provider == LlmProvider::Ollama || !prof.api_key.trim().is_empty() {
                                        ""
                                    } else {
                                        " [No Key]"
                                    };
                                    let lbl = format!("{} — {}{}", prof.name, prof.model, key_hint);
                                    let selected = prof.id == settings.active_llm_profile_id
                                        && prof.model == settings.llm_model;
                                    if ui.selectable_label(selected, lbl).clicked() {
                                        action = Some(LlmAction::SwitchProfile(prof.id.clone()));
                                    }
                                }
                                ui.separator();
                            }
                            ui.label(
                                RichText::new(format!("{} Models", settings.llm_provider.label()))
                                    .size(10.5)
                                    .strong()
                                    .color(palette.text_muted),
                            );
                            for &preset in settings.llm_provider.preset_models() {
                                let selected = settings.llm_model == preset;
                                if ui.selectable_label(selected, preset).clicked() {
                                    action = Some(LlmAction::SwitchModel(preset.to_string()));
                                }
                            }
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.is_loading {
                            if circle_icon_btn(
                                ui,
                                icon_pack,
                                UiIcon::Stop,
                                "Stop Agent",
                                palette.error,
                                egui::Color32::WHITE,
                                24.0,
                                true,
                            ) {
                                self.stop_agent();
                            }
                        } else {
                            let clicked = circle_icon_btn(
                                ui,
                                icon_pack,
                                UiIcon::Send,
                                "Send (Enter)",
                                palette.accent,
                                egui::Color32::WHITE,
                                24.0,
                                !self.prompt_input.trim().is_empty(),
                            );
                            if clicked || enter {
                                let prompt = self.prompt_input.clone();
                                self.send_prompt(
                                    prompt,
                                    settings,
                                    workspace_root,
                                    active_file_name,
                                    active_file_content,
                                    ctx.clone(),
                                );
                            }
                        }
                    });
                });
            });
        self.last_composer_h = composer_resp.response.rect.height().max(96.0);

        action
    }
}

fn render_error_card(ui: &mut egui::Ui, msg: &str, palette: &ThemePalette) {
    egui::Frame::new()
        .fill(palette.error.linear_multiply(0.12))
        .stroke(Stroke::new(1.0, palette.error.linear_multiply(0.55)))
        .inner_margin(egui::Margin::symmetric(9, 7))
        .corner_radius(CornerRadius::same(6))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let (br, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter().circle_stroke(br.center(), 6.0, Stroke::new(1.2, palette.error));
                ui.painter().text(
                    br.center(),
                    egui::Align2::CENTER_CENTER,
                    "!",
                    egui::FontId::proportional(10.0),
                    palette.error,
                );
                ui.add(egui::Label::new(RichText::new(msg).color(palette.error)).wrap());
            });
        });
}

fn render_steps_timeline(
    ui: &mut egui::Ui,
    steps: &mut [AgentStep],
    expanded: &mut bool,
    palette: &ThemePalette,
    icon_pack: &CustomIconPack,
    action: &mut Option<LlmAction>,
) {
    let total = steps.len();
    egui::Frame::new()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .corner_radius(CornerRadius::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let hdr = ui.horizontal(|ui| {
                let chev = if *expanded { UiIcon::ChevronDown } else { UiIcon::ChevronRight };
                let (cr, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                paint_ui_icon(ui.painter(), cr.center(), chev, 4.0, palette.text_muted);
                ui.label(
                    RichText::new(format!("Thought & Actions ({})", total))
                        .small()
                        .strong()
                        .color(palette.text_muted),
                );
            });
            if hdr.response.interact(egui::Sense::click()).clicked() {
                *expanded = !*expanded;
            }

            if *expanded {
                ui.add_space(4.0);
                for step in steps.iter_mut() {
                    ui.horizontal(|ui| {
                        let icon = match step.tool.as_str() {
                            "read_file" | "search_files" | "list_dir" => UiIcon::Search,
                            "edit_file" | "write_file" => UiIcon::Rename,
                            "run_command" => UiIcon::Terminal,
                            _ => UiIcon::Sliders,
                        };
                        let status_col = match step.status {
                            StepStatus::Running => palette.accent,
                            StepStatus::Done => palette.success,
                            StepStatus::Failed => palette.error,
                        };
                        if step.status == StepStatus::Running {
                            ui.spinner();
                        } else {
                            let (ir, _) = ui.allocate_exact_size(egui::vec2(13.0, 13.0), egui::Sense::hover());
                            paint_ui_icon(ui.painter(), ir.center(), icon, 5.2, status_col);
                        }
                        let title_resp = ui.add(
                            egui::Label::new(
                                RichText::new(&step.title).small().color(palette.editor_fg),
                            )
                            .sense(egui::Sense::click())
                            .wrap(),
                        );
                        if title_resp.clicked() {
                            step.expanded = !step.expanded;
                        }
                        if let Some(p) = &step.file_path {
                            let fname = p
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| p.display().to_string());
                            let link = egui::Button::new(
                                RichText::new(fname).small().color(palette.accent),
                            )
                            .fill(palette.card_bg)
                            .stroke(Stroke::new(1.0, palette.border))
                            .corner_radius(CornerRadius::same(3));
                            if ui.add(link).on_hover_text(format!("Open {}", p.display())).clicked() {
                                *action = Some(LlmAction::OpenFile(p.clone()));
                            }
                        }
                    });
                    if step.expanded && !step.detail.trim().is_empty() {
                        ui.indent(&step.title, |ui| {
                            egui::Frame::new()
                                .fill(palette.editor_bg)
                                .stroke(Stroke::new(1.0, palette.border))
                                .inner_margin(egui::Margin::same(6))
                                .corner_radius(CornerRadius::same(4))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&step.detail)
                                                .monospace()
                                                .size(11.0)
                                                .color(palette.text_muted),
                                        )
                                        .wrap(),
                                    );
                                });
                        });
                    }
                }
            }
            let _ = icon_pack;
        });
}

fn render_modified_files_strip(
    ui: &mut egui::Ui,
    files: &[PathBuf],
    palette: &ThemePalette,
    icon_pack: &CustomIconPack,
    action: &mut Option<LlmAction>,
) {
    let _ = icon_pack;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Files touched:").small().color(palette.text_muted));
        for p in files {
            let fname = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| p.display().to_string());
            let b = egui::Button::new(RichText::new(fname).small().color(palette.accent))
                .fill(palette.card_bg)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(CornerRadius::same(4));
            if ui.add(b).on_hover_text(format!("Open {}", p.display())).clicked() {
                *action = Some(LlmAction::OpenFile(p.clone()));
            }
        }
    });
}

fn render_assistant_markdown(
    ui: &mut egui::Ui,
    content: &str,
    palette: &ThemePalette,
    icon_pack: &CustomIconPack,
    action: &mut Option<LlmAction>,
) {
    for (i, part) in content.split("```").enumerate() {
        if i % 2 == 0 {
            if !part.trim().is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(part.trim()).color(palette.editor_fg)).wrap(),
                );
            }
            continue;
        }
        let (lang, code) = part.split_once('\n').unwrap_or(("", part));
        let trimmed_code = code.trim_end();
        egui::Frame::new()
            .fill(palette.panel_bg)
            .stroke(Stroke::new(1.0, palette.border))
            .inner_margin(egui::Margin::same(8))
            .corner_radius(CornerRadius::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let label = if lang.trim().is_empty() { "code" } else { lang.trim() };
                    ui.label(RichText::new(label).small().color(palette.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_btn(ui, icon_pack, UiIcon::Insert, "Insert at Cursor", palette.text_muted, 12.0) {
                            *action = Some(LlmAction::InsertIntoEditor(trimmed_code.to_string()));
                        }
                        if icon_btn(ui, icon_pack, UiIcon::Copy, "Copy code", palette.text_muted, 12.0) {
                            ui.ctx().copy_text(trimmed_code.to_string());
                        }
                    });
                });
                ui.separator();
                ui.add(
                    egui::Label::new(
                        RichText::new(trimmed_code)
                            .monospace()
                            .size(12.0)
                            .color(palette.editor_fg),
                    )
                    .wrap(),
                );
            });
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

fn agent_system_prompt(user_sys: &str) -> String {
    format!(
        "{}\n\n\
You are an autonomous coding agent inside the Cube IDE.\n\
You have workspace tools: `list_dir`, `search_files`, `read_file`, `edit_file`, `write_file`, and `run_command`.\n\
Rules:\n\
1. Inspect files (`list_dir`, `search_files`, `read_file`) before editing.\n\
2. Prefer minimal, surgical `edit_file` changes over rewriting whole files.\n\
3. Verify edits by running checks/tests with `run_command` when relevant.\n\
4. Only state file paths, symbol names, and command outputs you directly observed.\n\
If your provider does not pass structured tool calls natively, you may emit a single fenced block:\n\
```tool_call\n{{\"tool\": \"read_file\", \"args\": {{\"path\": \"src/main.rs\"}}}}\n```",
        user_sys
    )
}

fn openai_tools_schema() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List files and subdirectories inside a workspace directory.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Relative or absolute directory path (default '.')." },
                        "recursive": { "type": "boolean", "description": "If true, list nested entries up to 200 items." }
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "search_files",
                "description": "Search workspace source files for a case-sensitive or substring text pattern.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Substring to search for." },
                        "path": { "type": "string", "description": "Optional directory or file path (default '.')." }
                    },
                    "required": ["query"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a line range from a workspace file with line numbers.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path to read." },
                        "start_line": { "type": "integer", "description": "1-based start line (default 1)." },
                        "end_line": { "type": "integer", "description": "1-based inclusive end line (default start_line + 150)." }
                    },
                    "required": ["path"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "Replace an exact unique string snippet in an existing workspace file.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path to edit." },
                        "target": { "type": "string", "description": "Exact existing text to replace." },
                        "replacement": { "type": "string", "description": "New text to replace target with." }
                    },
                    "required": ["path", "target", "replacement"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Create or overwrite a file in the workspace.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path to write." },
                        "content": { "type": "string", "description": "Full file content." }
                    },
                    "required": ["path", "content"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "run_command",
                "description": "Execute a shell command inside the workspace root directory (e.g., cargo check, cargo test, python3 script.py).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "Shell command string to execute via sh -c." }
                    },
                    "required": ["command"]
                }
            }
        }
    ])
}

fn anthropic_tools_schema() -> Value {
    let items = openai_tools_schema()
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|entry| {
            let f = &entry["function"];
            json!({
                "name": f["name"],
                "description": f["description"],
                "input_schema": f["parameters"],
            })
        })
        .collect::<Vec<_>>();
    Value::Array(items)
}

pub fn resolve_workspace_path(root: Option<&Path>, raw_path: &str) -> Result<PathBuf, String> {
    let base = root
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok())
        .ok_or_else(|| "No workspace folder open.".to_string())?;
    let trimmed = raw_path.trim();
    let candidate = if trimmed.is_empty() || trimmed == "." {
        base.clone()
    } else {
        let p = Path::new(trimmed);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            base.join(p)
        }
    };
    let normalized = normalize_path(&candidate);
    let norm_base = normalize_path(&base);
    if !normalized.starts_with(&norm_base) {
        return Err(format!(
            "Path `{}` escapes workspace root `{}`.",
            raw_path,
            norm_base.display()
        ));
    }
    Ok(normalized)
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c.as_os_str()),
        }
    }
    out
}

fn push_unique(list: &mut Vec<PathBuf>, p: PathBuf) {
    if !list.contains(&p) {
        list.push(p);
    }
}

struct ToolOutcome {
    title: String,
    output: String,
    ok: bool,
    file_path: Option<PathBuf>,
    modified: Option<PathBuf>,
}

fn execute_tool(name: &str, args: &Value, workspace_root: Option<&Path>) -> ToolOutcome {
    match name {
        "list_dir" => {
            let p_str = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
            let recursive = args.get("recursive").and_then(|v| v.as_bool()).unwrap_or(false);
            match resolve_workspace_path(workspace_root, p_str) {
                Ok(dir) => {
                    let mut lines = Vec::new();
                    collect_dir_listing(&dir, &dir, recursive, 0, &mut lines, 200);
                    let out = if lines.is_empty() {
                        "(empty directory)".to_string()
                    } else {
                        lines.join("\n")
                    };
                    ToolOutcome {
                        title: format!("Listed {}", p_str),
                        output: out,
                        ok: true,
                        file_path: None,
                        modified: None,
                    }
                }
                Err(e) => ToolOutcome {
                    title: format!("List {} failed", p_str),
                    output: e,
                    ok: false,
                    file_path: None,
                    modified: None,
                },
            }
        }
        "search_files" => {
            let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let p_str = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
            if query.is_empty() {
                return ToolOutcome {
                    title: "Search failed".to_string(),
                    output: "Missing `query` argument.".to_string(),
                    ok: false,
                    file_path: None,
                    modified: None,
                };
            }
            match resolve_workspace_path(workspace_root, p_str) {
                Ok(target) => {
                    let base = workspace_root.unwrap_or(&target);
                    let mut hits = Vec::new();
                    search_path_recursive(&target, base, query, 0, &mut hits, 60);
                    let out = if hits.is_empty() {
                        format!("No matches for `{}`.", query)
                    } else {
                        hits.join("\n")
                    };
                    ToolOutcome {
                        title: format!("Searched `{}` ({} hits)", query, if out.starts_with("No matches") { 0 } else { out.lines().count() }),
                        output: out,
                        ok: true,
                        file_path: None,
                        modified: None,
                    }
                }
                Err(e) => ToolOutcome {
                    title: format!("Search `{}` failed", query),
                    output: e,
                    ok: false,
                    file_path: None,
                    modified: None,
                },
            }
        }
        "read_file" => {
            let p_str = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let start = args.get("start_line").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as usize;
            let end_req = args
                .get("end_line")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize)
                .unwrap_or(start + 159);
            let end = end_req.min(start + 249);
            match resolve_workspace_path(workspace_root, p_str) {
                Ok(path) => match fs::read_to_string(&path) {
                    Ok(content) => {
                        let all_lines: Vec<&str> = content.lines().collect();
                        let total = all_lines.len();
                        let s_idx = start.saturating_sub(1).min(total);
                        let e_idx = end.min(total);
                        let formatted: String = all_lines[s_idx..e_idx]
                            .iter()
                            .enumerate()
                            .map(|(i, l)| format!("{}: {}", s_idx + i + 1, l))
                            .collect::<Vec<_>>()
                            .join("\n");
                        let header = format!("File {} ({} total lines, showing {}-{}):\n", p_str, total, start.min(total.max(1)), e_idx);
                        ToolOutcome {
                            title: format!("Read {} ({}-{})", p_str, start.min(total.max(1)), e_idx),
                            output: format!("{}{}", header, formatted),
                            ok: true,
                            file_path: Some(path),
                            modified: None,
                        }
                    }
                    Err(e) => ToolOutcome {
                        title: format!("Read {} failed", p_str),
                        output: format!("Failed to read `{}`: {}", p_str, e),
                        ok: false,
                        file_path: None,
                        modified: None,
                    },
                },
                Err(e) => ToolOutcome {
                    title: format!("Read {} failed", p_str),
                    output: e,
                    ok: false,
                    file_path: None,
                    modified: None,
                },
            }
        }
        "edit_file" => {
            let p_str = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let target = args.get("target").and_then(|v| v.as_str()).unwrap_or("");
            let replacement = args.get("replacement").and_then(|v| v.as_str()).unwrap_or("");
            match resolve_workspace_path(workspace_root, p_str) {
                Ok(path) => match fs::read_to_string(&path) {
                    Ok(content) => {
                        if target.is_empty() {
                            return ToolOutcome {
                                title: format!("Edit {} failed", p_str),
                                output: "`target` must not be empty.".to_string(),
                                ok: false,
                                file_path: Some(path),
                                modified: None,
                            };
                        }
                        let matches = content.matches(target).count();
                        if matches == 0 {
                            ToolOutcome {
                                title: format!("Edit {} failed", p_str),
                                output: "Target snippet was not found verbatim in file.".to_string(),
                                ok: false,
                                file_path: Some(path),
                                modified: None,
                            }
                        } else if matches > 1 {
                            ToolOutcome {
                                title: format!("Edit {} ambiguous", p_str),
                                output: format!("Target matched {} times; include more surrounding lines.", matches),
                                ok: false,
                                file_path: Some(path),
                                modified: None,
                            }
                        } else {
                            let updated = content.replacen(target, replacement, 1);
                            match fs::write(&path, updated) {
                                Ok(_) => ToolOutcome {
                                    title: format!("Edited {}", p_str),
                                    output: format!("Successfully updated `{}`.", p_str),
                                    ok: true,
                                    file_path: Some(path.clone()),
                                    modified: Some(path),
                                },
                                Err(e) => ToolOutcome {
                                    title: format!("Edit {} failed", p_str),
                                    output: format!("Write error: {}", e),
                                    ok: false,
                                    file_path: Some(path),
                                    modified: None,
                                },
                            }
                        }
                    }
                    Err(e) => ToolOutcome {
                        title: format!("Edit {} failed", p_str),
                        output: format!("Read error: {}", e),
                        ok: false,
                        file_path: None,
                        modified: None,
                    },
                },
                Err(e) => ToolOutcome {
                    title: format!("Edit {} failed", p_str),
                    output: e,
                    ok: false,
                    file_path: None,
                    modified: None,
                },
            }
        }
        "write_file" => {
            let p_str = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            match resolve_workspace_path(workspace_root, p_str) {
                Ok(path) => {
                    if let Some(parent) = path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    match fs::write(&path, content) {
                        Ok(_) => ToolOutcome {
                            title: format!("Wrote {} ({} bytes)", p_str, content.len()),
                            output: format!("Wrote `{}` ({} bytes).", p_str, content.len()),
                            ok: true,
                            file_path: Some(path.clone()),
                            modified: Some(path),
                        },
                        Err(e) => ToolOutcome {
                            title: format!("Write {} failed", p_str),
                            output: format!("Write failed: {}", e),
                            ok: false,
                            file_path: None,
                            modified: None,
                        },
                    }
                }
                Err(e) => ToolOutcome {
                    title: format!("Write {} failed", p_str),
                    output: e,
                    ok: false,
                    file_path: None,
                    modified: None,
                },
            }
        }
        "run_command" => {
            let cmd_str = args.get("command").and_then(|v| v.as_str()).unwrap_or("");
            if cmd_str.trim().is_empty() {
                return ToolOutcome {
                    title: "Run command failed".to_string(),
                    output: "Command is empty.".to_string(),
                    ok: false,
                    file_path: None,
                    modified: None,
                };
            }
            let cwd = workspace_root
                .map(Path::to_path_buf)
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_else(|| PathBuf::from("."));
            match Command::new("sh").arg("-c").arg(cmd_str).current_dir(&cwd).output() {
                Ok(out) => {
                    let code = out.status.code().unwrap_or(-1);
                    let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
                    let err_str = String::from_utf8_lossy(&out.stderr);
                    if !err_str.is_empty() {
                        if !combined.is_empty() {
                            combined.push('\n');
                        }
                        combined.push_str(&err_str);
                    }
                    let char_count = combined.chars().count();
                    let truncated = if char_count > 6000 {
                        let tail: String = combined.chars().skip(char_count - 6000).collect();
                        format!("...[truncated]...\n{}", tail)
                    } else {
                        combined
                    };
                    ToolOutcome {
                        title: format!("Ran `{}` (exit {})", cmd_str, code),
                        output: format!("Exit code: {}\n{}", code, truncated),
                        ok: out.status.success(),
                        file_path: None,
                        modified: None,
                    }
                }
                Err(e) => ToolOutcome {
                    title: format!("Run `{}` failed", cmd_str),
                    output: format!("Failed to spawn command: {}", e),
                    ok: false,
                    file_path: None,
                    modified: None,
                },
            }
        }
        _ => ToolOutcome {
            title: format!("Unknown tool `{}`", name),
            output: format!("Unsupported tool `{}`.", name),
            ok: false,
            file_path: None,
            modified: None,
        },
    }
}

fn collect_dir_listing(
    root: &Path,
    dir: &Path,
    recursive: bool,
    depth: usize,
    out: &mut Vec<String>,
    limit: usize,
) {
    if depth > 4 || out.len() >= limit {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if out.len() >= limit {
            return;
        }
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(name, ".git" | "target" | "node_modules") {
            continue;
        }
        let rel = p.strip_prefix(root).unwrap_or(&p).display().to_string();
        if p.is_dir() {
            out.push(format!("{}/", rel));
            if recursive {
                collect_dir_listing(root, &p, true, depth + 1, out, limit);
            }
        } else {
            out.push(rel);
        }
    }
}

fn search_path_recursive(
    target: &Path,
    base: &Path,
    query: &str,
    depth: usize,
    out: &mut Vec<String>,
    limit: usize,
) {
    if depth > 6 || out.len() >= limit {
        return;
    }
    if target.is_file() {
        if let Ok(content) = fs::read_to_string(target) {
            let rel = target.strip_prefix(base).unwrap_or(target).display();
            for (idx, line) in content.lines().enumerate() {
                if line.contains(query) {
                    out.push(format!("{}:{}: {}", rel, idx + 1, line.trim()));
                    if out.len() >= limit {
                        return;
                    }
                }
            }
        }
        return;
    }
    let Ok(rd) = fs::read_dir(target) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if out.len() >= limit {
            return;
        }
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(name, ".git" | "target" | "node_modules") {
            continue;
        }
        search_path_recursive(&p, base, query, depth + 1, out, limit);
    }
}

/// Fallback parser when an OpenAI-compatible/Ollama model emits ```tool_call {"tool":..,"args":..}``` as text.
pub fn parse_text_tool_call(text: &str) -> Option<(String, Value)> {
    let marker = "```tool_call";
    let start = text.find(marker)?;
    let after = &text[start + marker.len()..];
    let body_start = after.find('\n').map(|i| i + 1).unwrap_or(0);
    let rest = &after[body_start..];
    let end = rest.find("```")?;
    let val: Value = serde_json::from_str(rest[..end].trim()).ok()?;
    let tool = val.get("tool")?.as_str()?.to_string();
    let args = val.get("args").cloned().unwrap_or_else(|| json!({}));
    Some((tool, args))
}

fn format_http_error(prefix: &str, err: ureq::Error) -> (Option<u16>, String) {
    match err {
        ureq::Error::Status(code, resp) => {
            let raw = resp.into_string().unwrap_or_default();
            let detail = serde_json::from_str::<Value>(&raw)
                .ok()
                .and_then(|v| v.pointer("/error/message").and_then(|m| m.as_str()).map(|s| s.to_string()))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| raw.chars().take(280).collect());
            if detail.is_empty() {
                (Some(code), format!("{}: HTTP {}", prefix, code))
            } else {
                (Some(code), format!("{}: HTTP {} — {}", prefix, code, detail))
            }
        }
        other => (None, format!("{}: {}", prefix, other)),
    }
}

fn send_json_checked(req: ureq::Request, body: Value, prefix: &str) -> Result<Value, (Option<u16>, String)> {
    let resp = req.send_json(body).map_err(|e| format_http_error(prefix, e))?;
    resp.into_json()
        .map_err(|e| (None, format!("Invalid JSON response: {}", e)))
}

fn get_json_checked(req: ureq::Request, prefix: &str) -> Result<Value, (Option<u16>, String)> {
    let resp = req.call().map_err(|e| format_http_error(prefix, e))?;
    resp.into_json()
        .map_err(|e| (None, format!("Invalid JSON response: {}", e)))
}

pub fn gemini_models_root(base_url: &str) -> String {
    let b = base_url.trim().trim_end_matches('/');
    if b.is_empty() || b.contains("generativelanguage.googleapis.com") {
        if let Some(pos) = b.find("/v1") {
            let version_seg = b[pos + 1..].split('/').next().unwrap_or("v1beta");
            return format!("{}/{}/models", &b[..pos], version_seg);
        }
        return "https://generativelanguage.googleapis.com/v1beta/models".to_string();
    }
    b.to_string()
}

pub fn gemini_generate_url(base_url: &str, model: &str) -> String {
    let root = gemini_models_root(base_url);
    let clean_model = model.trim().trim_start_matches("models/");
    format!("{}/{}:generateContent", root, clean_model)
}

fn uppercase_schema_types(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, val) in map {
                if k == "type" {
                    if let Some(s) = val.as_str() {
                        out.insert(k.clone(), Value::String(s.to_ascii_uppercase()));
                        continue;
                    }
                }
                out.insert(k.clone(), uppercase_schema_types(val));
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(uppercase_schema_types).collect()),
        other => other.clone(),
    }
}

pub fn gemini_tools_schema() -> Value {
    let decls: Vec<Value> = openai_tools_schema()
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|entry| {
            let f = &entry["function"];
            json!({
                "name": f["name"],
                "description": f["description"],
                "parameters": uppercase_schema_types(&f["parameters"]),
            })
        })
        .collect();
    json!([{ "functionDeclarations": decls }])
}

pub fn select_best_gemini_model(list_json: &Value, avoid_model: &str) -> Option<String> {
    let avoid_short = avoid_model.trim().trim_start_matches("models/");
    let models = list_json.get("models")?.as_array()?;
    let mut candidates: Vec<(i32, String)> = Vec::new();
    for m in models {
        let Some(raw_name) = m.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let short = raw_name.trim_start_matches("models/").to_string();
        if short == avoid_short {
            continue;
        }
        let methods = m
            .get("supportedGenerationMethods")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if !methods.iter().any(|x| x.as_str() == Some("generateContent")) {
            continue;
        }
        let lower = short.to_ascii_lowercase();
        if !lower.contains("gemini")
            || lower.contains("embedding")
            || lower.contains("imagen")
            || lower.contains("veo")
            || lower.contains("tts")
            || lower.contains("aqa")
            || lower.contains("robotics")
        {
            continue;
        }
        let score = if lower.contains("gemini-3") && lower.contains("flash") {
            100
        } else if lower.contains("gemini-2.5-flash") && !lower.contains("lite") {
            95
        } else if lower.contains("gemini-2.5-flash") {
            90
        } else if lower.contains("flash") && !lower.contains("exp") {
            80
        } else if lower.contains("pro") {
            60
        } else {
            40
        };
        candidates.push((score, short));
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    candidates.into_iter().next().map(|(_, s)| s)
}

fn discover_active_gemini_model(base_url: &str, api_key: &str, avoid_model: &str) -> Result<String, String> {
    let url = gemini_models_root(base_url);
    let req = ureq::get(&url).set("x-goog-api-key", api_key);
    let val = get_json_checked(req, "Gemini ListModels").map_err(|(_, e)| e)?;
    select_best_gemini_model(&val, avoid_model)
        .ok_or_else(|| "No active Gemini `generateContent` model was returned for this API key.".to_string())
}

fn send_gemini_generate(
    base_url: &str,
    api_key: &str,
    model: &str,
    body: &Value,
) -> Result<Value, (Option<u16>, String)> {
    let url = gemini_generate_url(base_url, model);
    let req = ureq::post(&url)
        .set("Content-Type", "application/json")
        .set("x-goog-api-key", api_key);
    send_json_checked(req, body.clone(), "Gemini API failed")
}

#[allow(clippy::too_many_arguments)]
fn call_gemini_ask(
    base_url: &str,
    api_key: &str,
    model: &str,
    system_prompt: &str,
    history: &[(String, String)],
    max_tokens: u32,
    temperature: f32,
) -> Result<String, String> {
    let contents: Vec<Value> = history
        .iter()
        .map(|(role, content)| {
            let g_role = if role == "assistant" { "model" } else { "user" };
            json!({"role": g_role, "parts": [{"text": content}]})
        })
        .collect();
    let body = json!({
        "systemInstruction": { "parts": [{"text": system_prompt}] },
        "contents": contents,
        "generationConfig": {
            "maxOutputTokens": max_tokens,
            "temperature": temperature
        }
    });

    let val = match send_gemini_generate(base_url, api_key, model, &body) {
        Ok(v) => v,
        Err((Some(404), first_err)) => {
            if let Ok(alt) = discover_active_gemini_model(base_url, api_key, model) {
                send_gemini_generate(base_url, api_key, &alt, &body).map_err(|(_, e)| e)?
            } else {
                return Err(first_err);
            }
        }
        Err((_, e)) => return Err(e),
    };

    let parts = val
        .pointer("/candidates/0/content/parts")
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("Unexpected Gemini response: {}", val))?;
    let text: String = parts
        .iter()
        .filter_map(|p| p.get("text").and_then(|v| v.as_str()))
        .collect::<Vec<_>>()
        .join("\n");
    if text.is_empty() {
        Err(format!("Gemini returned no text: {}", val))
    } else {
        Ok(text)
    }
}

#[allow(clippy::too_many_arguments)]
fn call_ask_api(
    provider: LlmProvider,
    base_url: &str,
    api_key: &str,
    model: &str,
    system_prompt: &str,
    history: &[(String, String)],
    max_tokens: u32,
    temperature: f32,
) -> Result<String, String> {
    if provider == LlmProvider::Gemini {
        return call_gemini_ask(base_url, api_key, model, system_prompt, history, max_tokens, temperature);
    }
    if provider == LlmProvider::Anthropic {
        let msgs: Vec<Value> = history
            .iter()
            .map(|(role, content)| json!({"role": role, "content": content}))
            .collect();
        let body = json!({
            "model": model,
            "max_tokens": max_tokens,
            "system": system_prompt,
            "messages": msgs,
        });
        let req = ureq::post(base_url)
            .set("x-api-key", api_key)
            .set("anthropic-version", "2023-06-01")
            .set("Content-Type", "application/json");
        let val = send_json_checked(req, body, "Anthropic request failed").map_err(|(_, e)| e)?;
        val.pointer("/content/0/text")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| format!("Unexpected Anthropic response: {}", val))
    } else {
        let mut msgs = vec![json!({"role": "system", "content": system_prompt})];
        for (role, content) in history {
            msgs.push(json!({"role": role, "content": content}));
        }
        let body = json!({
            "model": model,
            "messages": msgs,
            "max_tokens": max_tokens,
            "temperature": temperature
        });
        let mut req = ureq::post(base_url).set("Content-Type", "application/json");
        if !api_key.is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", api_key));
        }
        let val = send_json_checked(req, body, "LLM API request failed").map_err(|(_, e)| e)?;
        val.pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| format!("Unexpected LLM response: {}", val))
    }
}

#[allow(clippy::too_many_arguments)]
fn run_agent_loop(
    provider: LlmProvider,
    base_url: &str,
    api_key: &str,
    model: &str,
    user_system_prompt: &str,
    history: &[(String, String)],
    max_tokens: u32,
    temperature: f32,
    workspace_root: Option<&Path>,
    progress: &Arc<Mutex<AgentRunProgress>>,
    cancel: &Arc<AtomicBool>,
    ctx: &egui::Context,
) -> Result<String, String> {
    let sys = agent_system_prompt(user_system_prompt);
    if provider == LlmProvider::Gemini {
        run_gemini_agent(
            base_url,
            api_key,
            model,
            &sys,
            history,
            max_tokens,
            temperature,
            workspace_root,
            progress,
            cancel,
            ctx,
        )
    } else if provider == LlmProvider::Anthropic {
        run_anthropic_agent(
            base_url,
            api_key,
            model,
            &sys,
            history,
            max_tokens,
            workspace_root,
            progress,
            cancel,
            ctx,
        )
    } else {
        run_openai_agent(
            base_url,
            api_key,
            model,
            &sys,
            history,
            max_tokens,
            temperature,
            workspace_root,
            progress,
            cancel,
            ctx,
        )
    }
}

fn record_step_start(
    progress: &Arc<Mutex<AgentRunProgress>>,
    tool: &str,
    title: &str,
    ctx: &egui::Context,
) -> usize {
    let idx = if let Ok(mut p) = progress.lock() {
        p.live_status = title.to_string();
        p.steps.push(AgentStep {
            tool: tool.to_string(),
            title: title.to_string(),
            detail: String::new(),
            status: StepStatus::Running,
            file_path: None,
            expanded: false,
        });
        p.steps.len() - 1
    } else {
        0
    };
    ctx.request_repaint();
    idx
}

fn record_step_finish(
    progress: &Arc<Mutex<AgentRunProgress>>,
    idx: usize,
    outcome: &ToolOutcome,
    ctx: &egui::Context,
) {
    if let Ok(mut p) = progress.lock() {
        if let Some(st) = p.steps.get_mut(idx) {
            st.title = outcome.title.clone();
            st.detail = outcome.output.clone();
            st.status = if outcome.ok { StepStatus::Done } else { StepStatus::Failed };
            st.file_path = outcome.file_path.clone();
        }
        if let Some(mod_path) = &outcome.modified {
            push_unique(&mut p.modified_files, mod_path.clone());
            push_unique(&mut p.pending_reloads, mod_path.clone());
        }
        p.live_status = "Thinking...".to_string();
    }
    ctx.request_repaint();
}

#[allow(clippy::too_many_arguments)]
fn run_openai_agent(
    base_url: &str,
    api_key: &str,
    model: &str,
    system_prompt: &str,
    history: &[(String, String)],
    max_tokens: u32,
    temperature: f32,
    workspace_root: Option<&Path>,
    progress: &Arc<Mutex<AgentRunProgress>>,
    cancel: &Arc<AtomicBool>,
    ctx: &egui::Context,
) -> Result<String, String> {
    let tools = openai_tools_schema();
    let mut msgs = vec![json!({"role": "system", "content": system_prompt})];
    for (role, content) in history {
        msgs.push(json!({"role": role, "content": content}));
    }

    for _step in 0..MAX_AGENT_STEPS {
        if cancel.load(Ordering::Relaxed) {
            return Err("Agent run stopped by user.".to_string());
        }
        let body = json!({
            "model": model,
            "messages": msgs,
            "tools": tools,
            "tool_choice": "auto",
            "max_tokens": max_tokens,
            "temperature": temperature
        });
        let mut req = ureq::post(base_url).set("Content-Type", "application/json");
        if !api_key.is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", api_key));
        }
        let val = send_json_checked(req, body, "LLM API request failed").map_err(|(_, e)| e)?;
        let msg = val
            .pointer("/choices/0/message")
            .ok_or_else(|| format!("Unexpected LLM response: {}", val))?;

        let text_content = msg.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let tool_calls = msg.get("tool_calls").and_then(|v| v.as_array()).cloned().unwrap_or_default();

        if !tool_calls.is_empty() {
            msgs.push(msg.clone());
            for tc in tool_calls {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Agent run stopped by user.".to_string());
                }
                let call_id = tc.get("id").and_then(|v| v.as_str()).unwrap_or("call_0").to_string();
                let name = tc.pointer("/function/name").and_then(|v| v.as_str()).unwrap_or("");
                let raw_args = tc.pointer("/function/arguments").and_then(|v| v.as_str()).unwrap_or("{}");
                let args: Value = serde_json::from_str(raw_args).unwrap_or_else(|_| json!({}));
                let step_idx = record_step_start(progress, name, &format!("Running {}...", name), ctx);
                let outcome = execute_tool(name, &args, workspace_root);
                record_step_finish(progress, step_idx, &outcome, ctx);
                msgs.push(json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "content": outcome.output,
                }));
            }
            continue;
        }

        // Fallback for models that emit ```tool_call {...}``` in plain text
        if let Some((name, args)) = parse_text_tool_call(&text_content) {
            msgs.push(json!({"role": "assistant", "content": text_content}));
            let step_idx = record_step_start(progress, &name, &format!("Running {}...", name), ctx);
            let outcome = execute_tool(&name, &args, workspace_root);
            record_step_finish(progress, step_idx, &outcome, ctx);
            msgs.push(json!({
                "role": "user",
                "content": format!("Tool `{}` result:\n{}", name, outcome.output),
            }));
            continue;
        }

        return Ok(text_content);
    }

    Err(format!("Agent reached the {} step limit without a final reply.", MAX_AGENT_STEPS))
}

#[allow(clippy::too_many_arguments)]
fn run_anthropic_agent(
    base_url: &str,
    api_key: &str,
    model: &str,
    system_prompt: &str,
    history: &[(String, String)],
    max_tokens: u32,
    workspace_root: Option<&Path>,
    progress: &Arc<Mutex<AgentRunProgress>>,
    cancel: &Arc<AtomicBool>,
    ctx: &egui::Context,
) -> Result<String, String> {
    let tools = anthropic_tools_schema();
    let mut msgs: Vec<Value> = history
        .iter()
        .map(|(role, content)| json!({"role": role, "content": content}))
        .collect();

    for _step in 0..MAX_AGENT_STEPS {
        if cancel.load(Ordering::Relaxed) {
            return Err("Agent run stopped by user.".to_string());
        }
        let body = json!({
            "model": model,
            "max_tokens": max_tokens,
            "system": system_prompt,
            "tools": tools,
            "messages": msgs,
        });
        let req = ureq::post(base_url)
            .set("x-api-key", api_key)
            .set("anthropic-version", "2023-06-01")
            .set("Content-Type", "application/json");
        let val = send_json_checked(req, body, "Anthropic request failed").map_err(|(_, e)| e)?;
        let blocks = val
            .get("content")
            .and_then(|v| v.as_array())
            .ok_or_else(|| format!("Unexpected Anthropic response: {}", val))?;

        let mut text_parts = Vec::new();
        let mut tool_results = Vec::new();
        for b in blocks {
            match b.get("type").and_then(|v| v.as_str()).unwrap_or("") {
                "text" => {
                    if let Some(t) = b.get("text").and_then(|v| v.as_str()) {
                        text_parts.push(t.to_string());
                    }
                }
                "tool_use" => {
                    if cancel.load(Ordering::Relaxed) {
                        return Err("Agent run stopped by user.".to_string());
                    }
                    let id = b.get("id").and_then(|v| v.as_str()).unwrap_or("tu_0");
                    let name = b.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let args = b.get("input").cloned().unwrap_or_else(|| json!({}));
                    let step_idx = record_step_start(progress, name, &format!("Running {}...", name), ctx);
                    let outcome = execute_tool(name, &args, workspace_root);
                    record_step_finish(progress, step_idx, &outcome, ctx);
                    tool_results.push(json!({
                        "type": "tool_result",
                        "tool_use_id": id,
                        "content": outcome.output,
                        "is_error": !outcome.ok,
                    }));
                }
                _ => {}
            }
        }

        if !tool_results.is_empty() {
            msgs.push(json!({"role": "assistant", "content": blocks}));
            msgs.push(json!({"role": "user", "content": tool_results}));
            continue;
        }

        return Ok(text_parts.join("\n"));
    }

    Err(format!("Agent reached the {} step limit without a final reply.", MAX_AGENT_STEPS))
}

#[allow(clippy::too_many_arguments)]
fn run_gemini_agent(
    base_url: &str,
    api_key: &str,
    initial_model: &str,
    system_prompt: &str,
    history: &[(String, String)],
    max_tokens: u32,
    temperature: f32,
    workspace_root: Option<&Path>,
    progress: &Arc<Mutex<AgentRunProgress>>,
    cancel: &Arc<AtomicBool>,
    ctx: &egui::Context,
) -> Result<String, String> {
    let tools = gemini_tools_schema();
    let mut active_model = initial_model.trim().to_string();
    let mut contents: Vec<Value> = history
        .iter()
        .map(|(role, content)| {
            let g_role = if role == "assistant" { "model" } else { "user" };
            json!({"role": g_role, "parts": [{"text": content}]})
        })
        .collect();

    for step in 0..MAX_AGENT_STEPS {
        if cancel.load(Ordering::Relaxed) {
            return Err("Agent run stopped by user.".to_string());
        }
        let body = json!({
            "systemInstruction": { "parts": [{"text": system_prompt}] },
            "contents": contents,
            "tools": tools,
            "generationConfig": {
                "maxOutputTokens": max_tokens,
                "temperature": temperature
            }
        });
        let val = match send_gemini_generate(base_url, api_key, &active_model, &body) {
            Ok(v) => v,
            Err((Some(404), first_err)) if step == 0 => {
                let disc_idx = record_step_start(
                    progress,
                    "list_dir",
                    &format!("Model `{}` returned 404; finding active Gemini model...", active_model),
                    ctx,
                );
                match discover_active_gemini_model(base_url, api_key, &active_model) {
                    Ok(found_model) => {
                        let note = ToolOutcome {
                            title: format!("Switched to active Gemini model `{}`", found_model),
                            output: format!("Resolved `{}` -> `{}` via ListModels.", active_model, found_model),
                            ok: true,
                            file_path: None,
                            modified: None,
                        };
                        record_step_finish(progress, disc_idx, &note, ctx);
                        active_model = found_model;
                        send_gemini_generate(base_url, api_key, &active_model, &body)
                            .map_err(|(_, e)| e)?
                    }
                    Err(e) => {
                        let fail_note = ToolOutcome {
                            title: "Model auto-discovery failed".to_string(),
                            output: e,
                            ok: false,
                            file_path: None,
                            modified: None,
                        };
                        record_step_finish(progress, disc_idx, &fail_note, ctx);
                        return Err(first_err);
                    }
                }
            }
            Err((_, e)) => return Err(e),
        };

        let cand_content = val
            .pointer("/candidates/0/content")
            .cloned()
            .ok_or_else(|| format!("Unexpected Gemini response: {}", val))?;
        let parts = cand_content
            .get("parts")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut text_parts = Vec::new();
        let mut func_calls = Vec::new();
        for p in &parts {
            if let Some(t) = p.get("text").and_then(|v| v.as_str()) {
                if !t.trim().is_empty() {
                    text_parts.push(t.to_string());
                }
            }
            if let Some(fc) = p.get("functionCall") {
                func_calls.push(fc.clone());
            }
        }

        if !func_calls.is_empty() {
            contents.push(json!({"role": "model", "parts": parts}));
            let mut fn_responses = Vec::new();
            for fc in func_calls {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Agent run stopped by user.".to_string());
                }
                let name = fc.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                let step_idx = record_step_start(progress, name, &format!("Running {}...", name), ctx);
                let outcome = execute_tool(name, &args, workspace_root);
                record_step_finish(progress, step_idx, &outcome, ctx);
                fn_responses.push(json!({
                    "functionResponse": {
                        "name": name,
                        "response": { "result": outcome.output }
                    }
                }));
            }
            contents.push(json!({"role": "user", "parts": fn_responses}));
            continue;
        }

        let joined = text_parts.join("\n");
        if let Some((name, args)) = parse_text_tool_call(&joined) {
            contents.push(json!({"role": "model", "parts": [{"text": joined}]}));
            let step_idx = record_step_start(progress, &name, &format!("Running {}...", name), ctx);
            let outcome = execute_tool(&name, &args, workspace_root);
            record_step_finish(progress, step_idx, &outcome, ctx);
            contents.push(json!({
                "role": "user",
                "parts": [{"text": format!("Tool `{}` result:\n{}", name, outcome.output)}]
            }));
            continue;
        }

        return Ok(joined);
    }

    Err(format!("Agent reached the {} step limit without a final reply.", MAX_AGENT_STEPS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_path_prevents_escape() {
        let root = Path::new("/tmp/cube_test_ws");
        assert!(resolve_workspace_path(Some(root), "src/main.rs").is_ok());
        assert!(resolve_workspace_path(Some(root), "../etc/passwd").is_err());
    }

    #[test]
    fn tool_write_read_edit_and_search_roundtrip() {
        let dir = std::env::temp_dir().join("cube_agent_tool_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let w = execute_tool(
            "write_file",
            &json!({"path": "hello.txt", "content": "line1\nhello world\nline3\n"}),
            Some(&dir),
        );
        assert!(w.ok);
        assert!(w.modified.is_some());

        let e = execute_tool(
            "edit_file",
            &json!({"path": "hello.txt", "target": "hello world", "replacement": "hello agent"}),
            Some(&dir),
        );
        assert!(e.ok);

        let r = execute_tool("read_file", &json!({"path": "hello.txt", "start_line": 1, "end_line": 5}), Some(&dir));
        assert!(r.ok);
        assert!(r.output.contains("hello agent"));

        let s = execute_tool("search_files", &json!({"query": "agent"}), Some(&dir));
        assert!(s.ok);
        assert!(s.output.contains("hello.txt:2: hello agent"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_text_fallback_tool_call() {
        let sample = "Let me check.\n```tool_call\n{\"tool\": \"read_file\", \"args\": {\"path\": \"Cargo.toml\"}}\n```";
        let parsed = parse_text_tool_call(sample).expect("parse tool call");
        assert_eq!(parsed.0, "read_file");
        assert_eq!(parsed.1["path"], "Cargo.toml");
    }

    #[test]
    fn gemini_urls_and_model_selection() {
        assert_eq!(
            gemini_generate_url("https://generativelanguage.googleapis.com/v1beta/openai/chat/completions", "gemini-2.5-flash"),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent"
        );
        assert_eq!(
            gemini_models_root("https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"),
            "https://generativelanguage.googleapis.com/v1beta/models"
        );
        let list = json!({
            "models": [
                {"name": "models/text-embedding-004", "supportedGenerationMethods": ["embedContent"]},
                {"name": "models/gemini-2.0-flash", "supportedGenerationMethods": ["generateContent"]},
                {"name": "models/gemini-2.5-flash", "supportedGenerationMethods": ["generateContent"]},
                {"name": "models/gemini-3-flash-preview", "supportedGenerationMethods": ["generateContent"]}
            ]
        });
        assert_eq!(
            select_best_gemini_model(&list, "gemini-2.0-flash").as_deref(),
            Some("gemini-3-flash-preview")
        );
        let schema = gemini_tools_schema();
        assert!(schema[0]["functionDeclarations"].as_array().unwrap().len() >= 6);
    }
}
