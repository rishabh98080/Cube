use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use serde::{Deserialize, Serialize};
use std::fs;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeKind {
    DarkPlus,
    LightPlus,
    Monokai,
    Dracula,
    OneDarkPro,
    Nord,
    SolarizedDark,
}

impl ThemeKind {
    pub fn all() -> &'static [ThemeKind] {
        &[
            ThemeKind::DarkPlus,
            ThemeKind::LightPlus,
            ThemeKind::Monokai,
            ThemeKind::Dracula,
            ThemeKind::OneDarkPro,
            ThemeKind::Nord,
            ThemeKind::SolarizedDark,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            ThemeKind::DarkPlus => "Dark+ (Default Dark)",
            ThemeKind::LightPlus => "Light+ (Default Light)",
            ThemeKind::Monokai => "Monokai",
            ThemeKind::Dracula => "Dracula",
            ThemeKind::OneDarkPro => "One Dark Pro",
            ThemeKind::Nord => "Nord",
            ThemeKind::SolarizedDark => "Solarized Dark",
        }
    }

    pub fn short_name(&self) -> &'static str {
        match self {
            ThemeKind::DarkPlus => "Dark+",
            ThemeKind::LightPlus => "Light+",
            ThemeKind::Monokai => "Monokai",
            ThemeKind::Dracula => "Dracula",
            ThemeKind::OneDarkPro => "One Dark Pro",
            ThemeKind::Nord => "Nord",
            ThemeKind::SolarizedDark => "Solarized Dark",
        }
    }

    pub fn toggle(&self) -> Self {
        match self {
            ThemeKind::LightPlus => ThemeKind::DarkPlus,
            _ => ThemeKind::LightPlus,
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
            ThemeKind::Monokai => Self::monokai(),
            ThemeKind::Dracula => Self::dracula(),
            ThemeKind::OneDarkPro => Self::one_dark_pro(),
            ThemeKind::Nord => Self::nord(),
            ThemeKind::SolarizedDark => Self::solarized_dark(),
        }
    }

    pub fn monokai() -> Self {
        Self {
            is_dark: true,
            editor_bg: Color32::from_rgb(39, 40, 34),
            editor_fg: Color32::from_rgb(248, 248, 242),
            line_number: Color32::from_rgb(144, 144, 138),
            sidebar_bg: Color32::from_rgb(30, 31, 28),
            activity_bar_bg: Color32::from_rgb(30, 31, 28),
            activity_bar_fg: Color32::from_rgb(144, 144, 138),
            activity_bar_active: Color32::from_rgb(248, 248, 242),
            title_bar_bg: Color32::from_rgb(30, 31, 28),
            tab_active_bg: Color32::from_rgb(39, 40, 34),
            tab_inactive_bg: Color32::from_rgb(30, 31, 28),
            tab_border: Color32::from_rgb(56, 57, 50),
            panel_bg: Color32::from_rgb(30, 31, 28),
            card_bg: Color32::from_rgb(46, 47, 40),
            status_bar_bg: Color32::from_rgb(65, 67, 57),
            status_bar_fg: Color32::from_rgb(248, 248, 242),
            accent: Color32::from_rgb(166, 226, 46),
            accent_hover: Color32::from_rgb(142, 200, 35),
            border: Color32::from_rgb(58, 60, 52),
            hover_bg: Color32::from_rgb(62, 61, 50),
            selection_bg: Color32::from_rgb(73, 72, 62),
            text_muted: Color32::from_rgb(152, 152, 144),
            text_bright: Color32::from_rgb(248, 248, 242),
            success: Color32::from_rgb(166, 226, 46),
            warning: Color32::from_rgb(230, 219, 116),
            error: Color32::from_rgb(249, 38, 114),
            info: Color32::from_rgb(102, 217, 239),
            input_bg: Color32::from_rgb(50, 51, 44),
        }
    }

    pub fn dracula() -> Self {
        Self {
            is_dark: true,
            editor_bg: Color32::from_rgb(40, 42, 54),
            editor_fg: Color32::from_rgb(248, 248, 242),
            line_number: Color32::from_rgb(98, 114, 164),
            sidebar_bg: Color32::from_rgb(33, 34, 44),
            activity_bar_bg: Color32::from_rgb(33, 34, 44),
            activity_bar_fg: Color32::from_rgb(98, 114, 164),
            activity_bar_active: Color32::from_rgb(248, 248, 242),
            title_bar_bg: Color32::from_rgb(33, 34, 44),
            tab_active_bg: Color32::from_rgb(40, 42, 54),
            tab_inactive_bg: Color32::from_rgb(33, 34, 44),
            tab_border: Color32::from_rgb(68, 71, 90),
            panel_bg: Color32::from_rgb(33, 34, 44),
            card_bg: Color32::from_rgb(47, 50, 64),
            status_bar_bg: Color32::from_rgb(25, 26, 33),
            status_bar_fg: Color32::from_rgb(248, 248, 242),
            accent: Color32::from_rgb(189, 147, 249),
            accent_hover: Color32::from_rgb(166, 120, 235),
            border: Color32::from_rgb(68, 71, 90),
            hover_bg: Color32::from_rgb(56, 59, 75),
            selection_bg: Color32::from_rgb(68, 71, 90),
            text_muted: Color32::from_rgb(139, 148, 184),
            text_bright: Color32::from_rgb(248, 248, 242),
            success: Color32::from_rgb(80, 250, 123),
            warning: Color32::from_rgb(241, 250, 140),
            error: Color32::from_rgb(255, 85, 85),
            info: Color32::from_rgb(139, 233, 253),
            input_bg: Color32::from_rgb(50, 53, 68),
        }
    }

    pub fn one_dark_pro() -> Self {
        Self {
            is_dark: true,
            editor_bg: Color32::from_rgb(40, 44, 52),
            editor_fg: Color32::from_rgb(171, 178, 191),
            line_number: Color32::from_rgb(92, 99, 112),
            sidebar_bg: Color32::from_rgb(33, 37, 43),
            activity_bar_bg: Color32::from_rgb(33, 37, 43),
            activity_bar_fg: Color32::from_rgb(127, 132, 142),
            activity_bar_active: Color32::from_rgb(215, 218, 224),
            title_bar_bg: Color32::from_rgb(33, 37, 43),
            tab_active_bg: Color32::from_rgb(40, 44, 52),
            tab_inactive_bg: Color32::from_rgb(33, 37, 43),
            tab_border: Color32::from_rgb(52, 58, 69),
            panel_bg: Color32::from_rgb(33, 37, 43),
            card_bg: Color32::from_rgb(44, 49, 58),
            status_bar_bg: Color32::from_rgb(33, 37, 43),
            status_bar_fg: Color32::from_rgb(171, 178, 191),
            accent: Color32::from_rgb(82, 139, 255),
            accent_hover: Color32::from_rgb(66, 120, 232),
            border: Color32::from_rgb(56, 62, 74),
            hover_bg: Color32::from_rgb(50, 56, 66),
            selection_bg: Color32::from_rgb(62, 68, 81),
            text_muted: Color32::from_rgb(127, 132, 142),
            text_bright: Color32::from_rgb(220, 223, 228),
            success: Color32::from_rgb(152, 195, 121),
            warning: Color32::from_rgb(229, 192, 123),
            error: Color32::from_rgb(224, 108, 117),
            info: Color32::from_rgb(97, 175, 239),
            input_bg: Color32::from_rgb(49, 54, 64),
        }
    }

    pub fn nord() -> Self {
        Self {
            is_dark: true,
            editor_bg: Color32::from_rgb(46, 52, 64),
            editor_fg: Color32::from_rgb(216, 222, 233),
            line_number: Color32::from_rgb(76, 86, 106),
            sidebar_bg: Color32::from_rgb(41, 46, 57),
            activity_bar_bg: Color32::from_rgb(41, 46, 57),
            activity_bar_fg: Color32::from_rgb(129, 161, 193),
            activity_bar_active: Color32::from_rgb(236, 239, 244),
            title_bar_bg: Color32::from_rgb(41, 46, 57),
            tab_active_bg: Color32::from_rgb(46, 52, 64),
            tab_inactive_bg: Color32::from_rgb(41, 46, 57),
            tab_border: Color32::from_rgb(59, 66, 82),
            panel_bg: Color32::from_rgb(41, 46, 57),
            card_bg: Color32::from_rgb(53, 60, 74),
            status_bar_bg: Color32::from_rgb(41, 46, 57),
            status_bar_fg: Color32::from_rgb(216, 222, 233),
            accent: Color32::from_rgb(136, 192, 208),
            accent_hover: Color32::from_rgb(112, 172, 190),
            border: Color32::from_rgb(59, 66, 82),
            hover_bg: Color32::from_rgb(59, 66, 82),
            selection_bg: Color32::from_rgb(67, 76, 94),
            text_muted: Color32::from_rgb(143, 155, 175),
            text_bright: Color32::from_rgb(236, 239, 244),
            success: Color32::from_rgb(163, 190, 140),
            warning: Color32::from_rgb(235, 203, 139),
            error: Color32::from_rgb(191, 97, 106),
            info: Color32::from_rgb(129, 161, 193),
            input_bg: Color32::from_rgb(59, 66, 82),
        }
    }

    pub fn solarized_dark() -> Self {
        Self {
            is_dark: true,
            editor_bg: Color32::from_rgb(0, 43, 54),
            editor_fg: Color32::from_rgb(147, 161, 161),
            line_number: Color32::from_rgb(88, 110, 117),
            sidebar_bg: Color32::from_rgb(0, 33, 43),
            activity_bar_bg: Color32::from_rgb(0, 33, 43),
            activity_bar_fg: Color32::from_rgb(101, 123, 131),
            activity_bar_active: Color32::from_rgb(238, 232, 213),
            title_bar_bg: Color32::from_rgb(0, 33, 43),
            tab_active_bg: Color32::from_rgb(0, 43, 54),
            tab_inactive_bg: Color32::from_rgb(0, 33, 43),
            tab_border: Color32::from_rgb(7, 54, 66),
            panel_bg: Color32::from_rgb(0, 33, 43),
            card_bg: Color32::from_rgb(7, 54, 66),
            status_bar_bg: Color32::from_rgb(0, 33, 43),
            status_bar_fg: Color32::from_rgb(147, 161, 161),
            accent: Color32::from_rgb(38, 139, 210),
            accent_hover: Color32::from_rgb(30, 118, 182),
            border: Color32::from_rgb(7, 54, 66),
            hover_bg: Color32::from_rgb(7, 54, 66),
            selection_bg: Color32::from_rgb(7, 54, 66),
            text_muted: Color32::from_rgb(101, 123, 131),
            text_bright: Color32::from_rgb(238, 232, 213),
            success: Color32::from_rgb(133, 153, 0),
            warning: Color32::from_rgb(181, 137, 0),
            error: Color32::from_rgb(220, 50, 47),
            info: Color32::from_rgb(42, 161, 152),
            input_bg: Color32::from_rgb(7, 54, 66),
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

        // Cohesive natural button & control styling with subtle 1px border (no harsh outlines)
        visuals.widgets.inactive.bg_fill = if self.is_dark {
            Color32::from_rgb(44, 47, 52)
        } else {
            Color32::from_rgb(234, 237, 242)
        };
        visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.editor_fg);
        visuals.widgets.inactive.bg_stroke = Stroke::new(
            1.0,
            if self.is_dark {
                Color32::from_rgb(68, 72, 80)
            } else {
                Color32::from_rgb(192, 198, 208)
            },
        );
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);
        visuals.widgets.inactive.expansion = 0.0;

        visuals.widgets.hovered.bg_fill = if self.is_dark {
            Color32::from_rgb(56, 60, 68)
        } else {
            Color32::from_rgb(222, 227, 235)
        };
        visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text_bright);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);
        visuals.widgets.hovered.expansion = 0.0;

        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.weak_bg_fill = self.accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, self.accent_hover);
        visuals.widgets.active.corner_radius = CornerRadius::same(4);
        visuals.widgets.active.expansion = 0.0;

        visuals.widgets.open.bg_fill = visuals.widgets.hovered.bg_fill;
        visuals.widgets.open.weak_bg_fill = visuals.widgets.hovered.bg_fill;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.open.corner_radius = CornerRadius::same(4);
        visuals.widgets.open.expansion = 0.0;

        visuals.resize_corner_size = 8.0;
        ctx.set_visuals(visuals);

        let mut style = (*ctx.style()).clone();
        // Clean balanced spacing across menus, sidebars, and compact action buttons
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(9.0, 4.0);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiple_themes_available_and_distinct() {
        let all = ThemeKind::all();
        assert!(all.len() >= 7);
        assert!(!ThemePalette::for_kind(ThemeKind::LightPlus).is_dark);
        for &k in all {
            if k != ThemeKind::LightPlus {
                assert!(ThemePalette::for_kind(k).is_dark);
            }
            assert!(!k.label().is_empty());
            assert!(!k.short_name().is_empty());
        }
    }
}
