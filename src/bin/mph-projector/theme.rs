//! Colours and metrics from the original `AppTheme.cs`, adapted for egui.

use eframe::egui::{self, Color32, FontFamily, FontId};

pub const ACCENT: Color32 = Color32::from_rgb(65, 105, 225);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(49, 84, 179);
pub const ACCENT_DARKER: Color32 = Color32::from_rgb(37, 66, 143);
pub const ACCENT_LIGHT: Color32 = Color32::from_rgb(232, 238, 255);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(53, 94, 208);
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(41, 78, 186);

pub const APP_BACKGROUND: Color32 = Color32::from_rgb(245, 247, 250);
pub const SURFACE: Color32 = Color32::WHITE;
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(240, 243, 248);
pub const BORDER: Color32 = Color32::from_rgb(217, 222, 231);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(231, 234, 240);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(31, 41, 55);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(102, 112, 133);
pub const TEXT_TERTIARY: Color32 = Color32::from_rgb(152, 162, 179);

pub const WARNING: Color32 = Color32::from_rgb(183, 121, 31);

pub const RIBBON_HOVER: Color32 = Color32::from_rgb(242, 245, 250);
pub const RIBBON_PRESSED: Color32 = Color32::from_rgb(228, 233, 242);
pub const RIBBON_TOGGLE_BG: Color32 = ACCENT_LIGHT;
pub const RIBBON_TOGGLE_BD: Color32 = ACCENT;
pub const RIBBON_TOGGLE_INK: Color32 = ACCENT_DARK;
pub const RIBBON_INK: Color32 = Color32::from_rgb(50, 62, 80);

pub const HEADER_BG: Color32 = Color32::from_rgb(22, 34, 52);
pub const HEADER_SUBTEXT: Color32 = Color32::from_rgb(178, 193, 214);
pub const HEADER_BUTTON: Color32 = Color32::from_rgb(39, 54, 78);
pub const HEADER_BUTTON_HOVER: Color32 = Color32::from_rgb(52, 70, 99);

pub const STATUS_BG: Color32 = ACCENT_DARK;

pub const TAB_HEIGHT: f32 = 34.0;
pub const CAPTION_HEIGHT: f32 = 18.0;

pub fn proportional(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("UI Bold".into()))
}

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = APP_BACKGROUND;
        style.visuals.window_fill = SURFACE;
        style.visuals.override_text_color = Some(TEXT_PRIMARY);
        style.visuals.selection.bg_fill = ACCENT_LIGHT;
        style.visuals.selection.stroke.color = ACCENT;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.interact_size.y = 26.0;
    });
}
