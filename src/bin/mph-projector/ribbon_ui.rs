//! Custom Word-style ribbon widgets painted on top of egui.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::icons::{paint_icon, Icon};
use crate::theme;

fn widget_colors(
    _ui: &Ui,
    hovered: bool,
    pressed: bool,
    toggled: bool,
    enabled: bool,
) -> (Color32, Color32, Option<Color32>) {
    if !enabled {
        return (Color32::TRANSPARENT, theme::TEXT_TERTIARY, None);
    }
    if toggled {
        let fill = if pressed {
            theme::RIBBON_PRESSED
        } else if hovered {
            Color32::from_rgb(223, 231, 255)
        } else {
            theme::RIBBON_TOGGLE_BG
        };
        return (
            fill,
            theme::RIBBON_TOGGLE_INK,
            Some(theme::RIBBON_TOGGLE_BD),
        );
    }
    if pressed {
        (theme::RIBBON_PRESSED, theme::TEXT_PRIMARY, None)
    } else if hovered {
        (theme::RIBBON_HOVER, theme::TEXT_PRIMARY, None)
    } else {
        (Color32::TRANSPARENT, theme::RIBBON_INK, None)
    }
}

fn paint_button_surface(
    ui: &Ui,
    rect: Rect,
    hovered: bool,
    pressed: bool,
    toggled: bool,
    enabled: bool,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let (fill, _, border) = widget_colors(ui, hovered, pressed, toggled, enabled);
    let painter = ui.painter();
    if fill != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(4), fill);
    }
    if let Some(border) = border {
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
    }
}

pub fn tab_button(ui: &mut Ui, label: &str, active: bool) -> bool {
    let width = (label.chars().count() as f32 * 8.5 + 38.0).max(78.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, theme::TAB_HEIGHT), Sense::click());
    let hovered = response.hovered();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if active {
            painter.rect_filled(
                Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.max.y - 1.0)),
                CornerRadius::same(0),
                theme::RIBBON_HOVER,
            );
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(rect.min.x + 6.0, rect.max.y - 3.0),
                    egui::pos2(rect.max.x - 6.0, rect.max.y),
                ),
                CornerRadius::same(2),
                theme::ACCENT,
            );
        } else if hovered {
            painter.rect_filled(
                Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.max.y - 1.0)),
                CornerRadius::same(0),
                theme::RIBBON_HOVER,
            );
        }
        let color = if active {
            theme::ACCENT
        } else if hovered {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        };
        let font = if active {
            theme::bold(14.0)
        } else {
            theme::proportional(14.0)
        };
        painter.text(
            egui::pos2(rect.center().x, rect.center().y - 1.5),
            Align2::CENTER_CENTER,
            label,
            font,
            color,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub fn large_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    width: f32,
    tooltip: &str,
    toggled: bool,
    accent: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 64.0), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let painter = ui.painter();
    let (fill, ink) = if accent {
        let fill = if pressed {
            theme::ACCENT_PRESSED
        } else if hovered {
            theme::ACCENT_HOVER
        } else {
            theme::ACCENT
        };
        (fill, Color32::WHITE)
    } else {
        let (fill, _, _) = widget_colors(ui, hovered, pressed, toggled, true);
        (
            fill,
            if toggled {
                theme::RIBBON_TOGGLE_INK
            } else {
                theme::RIBBON_INK
            },
        )
    };
    if ui.is_rect_visible(rect) {
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(5), fill);
        }
        if toggled && !accent {
            painter.rect_stroke(
                rect,
                CornerRadius::same(5),
                Stroke::new(1.0, theme::RIBBON_TOGGLE_BD),
                StrokeKind::Inside,
            );
        }
        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.center().x, rect.min.y + 24.0),
            Vec2::splat(24.0),
        );
        paint_icon(painter, icon_rect, icon, ink);
        painter.text(
            egui::pos2(rect.center().x, rect.max.y - 13.0),
            Align2::CENTER_CENTER,
            label,
            theme::proportional(11.0),
            ink,
        );
    }
    let clicked = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked();
    clicked
}

pub fn compact_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    width: f32,
    tooltip: &str,
    toggled: bool,
) -> bool {
    compact_button_styled(ui, Some(icon), label, width, 27.0, tooltip, toggled, false)
}

#[allow(clippy::too_many_arguments)]
pub fn compact_button_styled(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    width: f32,
    height: f32,
    tooltip: &str,
    toggled: bool,
    accent: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let (fill, ink) = if accent {
        let fill = if pressed {
            theme::ACCENT_PRESSED
        } else if hovered {
            theme::ACCENT_HOVER
        } else {
            theme::ACCENT
        };
        (fill, Color32::WHITE)
    } else {
        let (fill, ink, _) = widget_colors(ui, hovered, pressed, toggled, true);
        (fill, ink)
    };
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(4), fill);
        }
        if toggled && !accent {
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0, theme::RIBBON_TOGGLE_BD),
                StrokeKind::Inside,
            );
        }
        let mut text_x = rect.min.x + 8.0;
        if let Some(icon) = icon {
            let icon_rect = Rect::from_center_size(
                egui::pos2(rect.min.x + 15.0, rect.center().y),
                Vec2::splat(15.0),
            );
            paint_icon(painter, icon_rect, icon, ink);
            text_x = rect.min.x + 26.0;
        }
        painter.text(
            egui::pos2(text_x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            theme::proportional(11.5),
            ink,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}

pub fn text_toggle(
    ui: &mut Ui,
    label: &str,
    tooltip: &str,
    toggled: bool,
    width: f32,
    height: f32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    paint_button_surface(ui, rect, hovered, pressed, toggled, true);
    if ui.is_rect_visible(rect) {
        let (_, ink, _) = widget_colors(ui, hovered, pressed, toggled, true);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme::proportional(11.5),
            ink,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}

pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, toggled: bool, size: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    paint_button_surface(ui, rect, hovered, pressed, toggled, true);
    if ui.is_rect_visible(rect) {
        let (_, ink, _) = widget_colors(ui, hovered, pressed, toggled, true);
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat((size - 10.0).max(12.0)));
        paint_icon(ui.painter(), icon_rect, icon, ink);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}

pub fn header_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    accent: bool,
    toggled: bool,
    tooltip: &str,
) -> bool {
    let width = (label.chars().count() as f32 * 6.8 + 42.0).max(76.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let (fill, ink) = if accent {
        let fill = if pressed {
            theme::ACCENT_PRESSED
        } else if hovered {
            theme::ACCENT_HOVER
        } else {
            theme::ACCENT
        };
        (fill, Color32::WHITE)
    } else if toggled {
        (
            if hovered {
                theme::ACCENT_HOVER
            } else {
                theme::ACCENT
            },
            Color32::WHITE,
        )
    } else {
        (
            if hovered {
                theme::HEADER_BUTTON_HOVER
            } else {
                theme::HEADER_BUTTON
            },
            Color32::from_rgb(228, 235, 247),
        )
    };
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(5), fill);
        let icon_rect = Rect::from_center_size(
            egui::pos2(rect.min.x + 17.0, rect.center().y),
            Vec2::splat(16.0),
        );
        paint_icon(painter, icon_rect, icon, ink);
        painter.text(
            egui::pos2(rect.min.x + 30.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            theme::proportional(11.5),
            ink,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WindowControl {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Minimize, maximize and close buttons drawn in the app title bar.
pub fn window_button(ui: &mut Ui, control: WindowControl) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(44.0, 30.0), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let idle_ink = Color32::from_rgb(214, 224, 240);
    let (fill, ink) = if control == WindowControl::Close {
        if pressed {
            (Color32::from_rgb(158, 30, 20), Color32::WHITE)
        } else if hovered {
            (Color32::from_rgb(196, 43, 28), Color32::WHITE)
        } else {
            (Color32::TRANSPARENT, idle_ink)
        }
    } else if hovered {
        (theme::HEADER_BUTTON_HOVER, Color32::WHITE)
    } else {
        (Color32::TRANSPARENT, idle_ink)
    };
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(3), fill);
        }
        let center = rect.center();
        let stroke = Stroke::new(1.3, ink);
        match control {
            WindowControl::Minimize => {
                painter.line_segment(
                    [
                        egui::pos2(center.x - 6.0, center.y + 0.5),
                        egui::pos2(center.x + 6.0, center.y + 0.5),
                    ],
                    stroke,
                );
            }
            WindowControl::Maximize => {
                painter.rect_stroke(
                    Rect::from_center_size(center, Vec2::splat(11.0)),
                    CornerRadius::same(0),
                    stroke,
                    StrokeKind::Inside,
                );
            }
            WindowControl::Restore => {
                painter.rect_stroke(
                    Rect::from_min_size(
                        egui::pos2(center.x - 3.0, center.y - 5.0),
                        Vec2::splat(9.0),
                    ),
                    CornerRadius::same(0),
                    stroke,
                    StrokeKind::Inside,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x - 6.0, center.y - 2.0),
                        egui::pos2(center.x - 6.0, center.y + 5.0),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x - 6.0, center.y + 5.0),
                        egui::pos2(center.x + 2.0, center.y + 5.0),
                    ],
                    stroke,
                );
            }
            WindowControl::Close => {
                painter.line_segment(
                    [
                        egui::pos2(center.x - 5.0, center.y - 5.0),
                        egui::pos2(center.x + 5.0, center.y + 5.0),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        egui::pos2(center.x + 5.0, center.y - 5.0),
                        egui::pos2(center.x - 5.0, center.y + 5.0),
                    ],
                    stroke,
                );
            }
        }
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub fn pill_button(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let width = (label.chars().count() as f32 * 6.8 + 26.0).max(76.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
    let hovered = response.hovered();
    let (fill, ink, border) = if selected {
        (theme::ACCENT, Color32::WHITE, theme::ACCENT)
    } else if hovered {
        (
            Color32::from_rgb(238, 242, 248),
            theme::TEXT_PRIMARY,
            theme::BORDER,
        )
    } else {
        (Color32::WHITE, theme::TEXT_PRIMARY, theme::BORDER)
    };
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(5), fill);
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            if selected {
                theme::bold(11.5)
            } else {
                theme::proportional(11.5)
            },
            ink,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub fn swatch_button(
    ui: &mut Ui,
    color: Color32,
    selected: bool,
    tooltip: &str,
    show_letter: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    let hovered = response.hovered();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let inner = rect.shrink(if selected { 3.0 } else { 4.0 });
        painter.rect_filled(inner, CornerRadius::same(5), color);
        let stroke = if selected {
            Stroke::new(2.0, theme::ACCENT)
        } else if hovered {
            Stroke::new(1.5, theme::TEXT_SECONDARY)
        } else {
            Stroke::new(1.0, theme::BORDER)
        };
        painter.rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(6),
            stroke,
            StrokeKind::Inside,
        );
        if show_letter {
            let ink = if color.r() as u32 + color.g() as u32 + color.b() as u32 > 420 {
                Color32::from_rgb(31, 41, 55)
            } else {
                Color32::WHITE
            };
            painter.text(
                inner.center(),
                Align2::CENTER_CENTER,
                "A",
                FontId::proportional(15.0),
                ink,
            );
        }
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
}

pub fn group_caption(ui: &Ui, rect: Rect, caption: &str) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    ui.painter().text(
        egui::pos2(rect.center().x, rect.max.y - 4.0),
        Align2::CENTER_BOTTOM,
        caption,
        FontId::proportional(10.0),
        theme::TEXT_TERTIARY,
    );
}

pub fn group_separator(ui: &Ui, rect: Rect) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let x = rect.max.x - 0.5;
    ui.painter().line_segment(
        [
            egui::pos2(x, rect.min.y + 10.0),
            egui::pos2(x, rect.max.y - 22.0),
        ],
        Stroke::new(1.0, theme::BORDER_SUBTLE),
    );
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(12))
}
