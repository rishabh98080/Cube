use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeKind {
    DarkPlus,
    LightPlus,
}

impl ThemeKind {
    pub fn label(&self) -> &'static str {
        match self {
            ThemeKind::DarkPlus => "Dark+ (Default Dark)",
            ThemeKind::LightPlus => "Light+ (Default Light)",
        }
    }

    pub fn toggle(&self) -> Self {
        match self {
            ThemeKind::DarkPlus => ThemeKind::LightPlus,
            ThemeKind::LightPlus => ThemeKind::DarkPlus,
        }
    }
}

/// Load clean standard system sans-serif and monospace fonts with graceful fallback.
pub fn configure_standard_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let sans_candidates = [
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for path in sans_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert("std_sans".to_owned(), Arc::new(FontData::from_owned(bytes)));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "std_sans".to_owned());
            break;
        }
    }

    let mono_candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf",
    ];
    for path in mono_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert("std_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "std_mono".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

#[derive(Debug, Clone)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub editor_bg: Color32,
    pub editor_fg: Color32,
    pub line_number: Color32,
    pub sidebar_bg: Color32,
    pub activity_bar_bg: Color32,
    pub activity_bar_fg: Color32,
    pub activity_bar_active: Color32,
    pub title_bar_bg: Color32,
    pub tab_active_bg: Color32,
    pub tab_inactive_bg: Color32,
    pub tab_border: Color32,
    pub panel_bg: Color32,
    pub card_bg: Color32,
    pub status_bar_bg: Color32,
    pub status_bar_fg: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub border: Color32,
    pub hover_bg: Color32,
    pub selection_bg: Color32,
    pub text_muted: Color32,
    pub text_bright: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub info: Color32,
    pub input_bg: Color32,
}

impl ThemePalette {
    pub fn for_kind(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::DarkPlus => Self::dark_plus(),
            ThemeKind::LightPlus => Self::light_plus(),
        }
    }

    pub fn dark_plus() -> Self {
        Self {
            is_dark: true,
            editor_bg: Color32::from_rgb(31, 31, 31), // #1f1f1f
            editor_fg: Color32::from_rgb(204, 204, 204), // #cccccc
            line_number: Color32::from_rgb(110, 118, 129), // #6e7681
            sidebar_bg: Color32::from_rgb(24, 24, 24), // #181818
            activity_bar_bg: Color32::from_rgb(24, 24, 24), // #181818
            activity_bar_fg: Color32::from_rgb(134, 134, 134), // #868686
            activity_bar_active: Color32::from_rgb(215, 215, 215), // #d7d7d7
            title_bar_bg: Color32::from_rgb(24, 24, 24), // #181818
            tab_active_bg: Color32::from_rgb(31, 31, 31), // #1f1f1f
            tab_inactive_bg: Color32::from_rgb(24, 24, 24), // #181818
            tab_border: Color32::from_rgb(43, 43, 43), // #2b2b2b
            panel_bg: Color32::from_rgb(24, 24, 24), // #181818
            card_bg: Color32::from_rgb(32, 32, 32), // #202020
            status_bar_bg: Color32::from_rgb(24, 24, 24), // #181818
            status_bar_fg: Color32::from_rgb(204, 204, 204), // #cccccc
            accent: Color32::from_rgb(0, 120, 212), // #0078d4
            accent_hover: Color32::from_rgb(2, 110, 193), // #026ec1
            border: Color32::from_rgb(43, 43, 43), // #2b2b2b
            hover_bg: Color32::from_rgb(42, 45, 46), // #2a2d2e
            selection_bg: Color32::from_rgb(38, 79, 120), // #264f78
            text_muted: Color32::from_rgb(157, 157, 157), // #9d9d9d
            text_bright: Color32::from_rgb(231, 231, 231), // #e7e7e7
            success: Color32::from_rgb(46, 160, 67), // #2ea043
            warning: Color32::from_rgb(204, 167, 0), // #cca700
            error: Color32::from_rgb(248, 81, 73), // #f85149
            info: Color32::from_rgb(55, 148, 255), // #3794ff
            input_bg: Color32::from_rgb(49, 49, 49), // #313131
        }
    }

    pub fn light_plus() -> Self {
        Self {
            is_dark: false,
            editor_bg: Color32::from_rgb(255, 255, 255),
            editor_fg: Color32::from_rgb(36, 41, 47),
            line_number: Color32::from_rgb(110, 119, 129),
            sidebar_bg: Color32::from_rgb(245, 246, 248),
            activity_bar_bg: Color32::from_rgb(235, 237, 240),
            activity_bar_fg: Color32::from_rgb(95, 105, 118),
            activity_bar_active: Color32::from_rgb(25, 28, 33),
            title_bar_bg: Color32::from_rgb(235, 237, 240),
            tab_active_bg: Color32::from_rgb(255, 255, 255),
            tab_inactive_bg: Color32::from_rgb(238, 240, 243),
            tab_border: Color32::from_rgb(218, 222, 228),
            panel_bg: Color32::from_rgb(248, 249, 251),
            card_bg: Color32::from_rgb(255, 255, 255),
            status_bar_bg: Color32::from_rgb(0, 102, 184),
            status_bar_fg: Color32::from_rgb(255, 255, 255),
            accent: Color32::from_rgb(0, 102, 184),
            accent_hover: Color32::from_rgb(0, 84, 155),
            border: Color32::from_rgb(212, 217, 224),
            hover_bg: Color32::from_rgb(227, 232, 240),
            selection_bg: Color32::from_rgb(173, 214, 255),
            text_muted: Color32::from_rgb(100, 109, 120),
            text_bright: Color32::from_rgb(22, 27, 34),
            success: Color32::from_rgb(9, 134, 88),
            warning: Color32::from_rgb(168, 118, 0),
            error: Color32::from_rgb(205, 49, 49),
            info: Color32::from_rgb(9, 105, 218),
            input_bg: Color32::from_rgb(255, 255, 255),
        }
    }

    pub fn apply_to_ctx(&self, ctx: &egui::Context) {
        let mut visuals = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        visuals.panel_fill = self.sidebar_bg;
        visuals.window_fill = self.sidebar_bg;
        visuals.extreme_bg_color = self.input_bg;
        visuals.faint_bg_color = self.hover_bg;
        visuals.override_text_color = Some(self.editor_fg);
        // Subtle translucent suggesting gray for hints/placeholders
        visuals.selection.bg_fill = self.selection_bg;
        visuals.selection.stroke = Stroke::new(1.0, self.accent);
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.window_corner_radius = CornerRadius::same(8);
        visuals.menu_corner_radius = CornerRadius::same(6);

        visuals.widgets.noninteractive.bg_fill = self.sidebar_bg;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.editor_fg);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

        // Image 2 style: sleek black default fill with crisp subtle border, brightening to accent blue on hover
        visuals.widgets.inactive.bg_fill = if self.is_dark {
            Color32::from_rgb(18, 20, 24) // crisp dark/black default fill
        } else {
            Color32::from_rgb(240, 243, 248)
        };
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.editor_fg);
        visuals.widgets.inactive.bg_stroke = Stroke::new(
            1.2,
            if self.is_dark {
                Color32::from_rgb(88, 98, 114) // crisp visible default border
            } else {
                Color32::from_rgb(168, 178, 194)
            },
        );
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

        visuals.widgets.hovered.bg_fill = if self.is_dark {
            Color32::from_rgb(36, 42, 52)
        } else {
            self.hover_bg
        };
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text_bright);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.4, self.accent);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, self.accent_hover);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);

        // Flat, compact controls like the workbench
        let w = &mut visuals.widgets;
        for v in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            v.corner_radius = CornerRadius::same(2);
            v.bg_stroke = Stroke::NONE;
            v.expansion = 0.0;
        }
        w.inactive.weak_bg_fill = if self.is_dark { Color32::from_rgb(49, 49, 49) } else { Color32::from_rgb(229, 229, 229) };
        w.hovered.weak_bg_fill = self.hover_bg;
        w.active.weak_bg_fill = self.accent;
        visuals.resize_corner_size = 8.0;
        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        // Generous spacious padding across menus, right-click context menus, sidebars & buttons
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(10.0, 3.0);
        style.spacing.menu_margin = egui::Margin::symmetric(4, 4);
        style.spacing.window_margin = egui::Margin::same(12);
        style.spacing.indent = 16.0;
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(13.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(13.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::new(14.0, FontFamily::Monospace),
        );
        ctx.set_style(style);
    }
}
