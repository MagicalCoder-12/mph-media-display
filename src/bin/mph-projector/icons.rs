//! Small vector icons on a 24-unit grid, drawn with egui shapes so the ribbon
//! does not depend on an icon font or emoji.

use eframe::egui::{pos2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Paste,
    Cut,
    Copy,
    Cloud,
    Pair,
    FontUp,
    FontDown,
    Shadow,
    Clear,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignJustify,
    Sun,
    Image,
    Video,
    Screen,
    Logo,
    HideText,
    Black,
    Help,
    Keyboard,
    Library,
    Backup,
    Refresh,
    Star,
    Freeze,
    ChevronUp,
    ChevronDown,
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let scale = (rect.width().min(rect.height()) / 24.0).max(0.3);
    let origin = rect.center() - eframe::egui::vec2(12.0 * scale, 12.0 * scale);
    let p = |x: f32, y: f32| Pos2::new(origin.x + x * scale, origin.y + y * scale);
    let stroke = Stroke::new((1.8 * scale).max(1.0), color);
    let thin = Stroke::new((1.5 * scale).max(1.0), color);

    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([p(a.0, a.1), p(b.0, b.1)], stroke);
    };
    let polyline = |points: &[(f32, f32)]| {
        for pair in points.windows(2) {
            painter.line_segment([p(pair[0].0, pair[0].1), p(pair[1].0, pair[1].1)], stroke);
        }
    };

    match icon {
        Icon::Paste => {
            let board = Rect::from_min_max(p(5.0, 4.0), p(19.0, 21.0));
            painter.rect_stroke(board, 2.0, thin, StrokeKind::Inside);
            painter.rect_filled(Rect::from_min_max(p(8.0, 2.0), p(16.0, 6.0)), 1.5, color);
            for y in [11.0, 14.5, 18.0] {
                let end = if y > 17.0 { 15.0 } else { 17.0 };
                painter.line_segment([p(8.5, y), p(end, y)], thin);
            }
        }
        Icon::Cut => {
            painter.line_segment([p(6.0, 6.0), p(18.0, 18.0)], thin);
            painter.line_segment([p(18.0, 6.0), p(6.0, 18.0)], thin);
            painter.circle_stroke(p(5.0, 5.0), 2.8 * scale, thin);
            painter.circle_stroke(p(5.0, 19.0), 2.8 * scale, thin);
        }
        Icon::Copy => {
            painter.rect_stroke(
                Rect::from_min_max(p(4.0, 3.0), p(15.0, 18.0)),
                1.5,
                thin,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(9.0, 7.0), p(20.0, 22.0)),
                1.5,
                thin,
                StrokeKind::Inside,
            );
            for y in [12.0, 15.5, 18.5] {
                painter.line_segment([p(12.0, y), p(17.0, y)], thin);
            }
        }
        Icon::Cloud => {
            painter.circle_stroke(p(9.0, 12.0), 4.0 * scale, stroke);
            painter.circle_stroke(p(15.0, 11.0), 5.0 * scale, stroke);
            painter.line_segment([p(8.0, 17.0), p(17.0, 17.0)], stroke);
            line((12.0, 14.0), (12.0, 21.0));
            polyline(&[(9.5, 18.5), (12.0, 21.0), (14.5, 18.5)]);
        }
        Icon::Pair => {
            painter.circle_stroke(p(8.0, 12.0), 4.0 * scale, stroke);
            painter.circle_stroke(p(16.0, 12.0), 4.0 * scale, stroke);
            line((10.0, 12.0), (14.0, 12.0));
        }
        Icon::FontUp | Icon::FontDown => {
            painter.text(
                p(5.0, 17.0),
                eframe::egui::Align2::LEFT_BOTTOM,
                "A",
                eframe::egui::FontId::proportional(17.0 * scale),
                color,
            );
            let tip = if matches!(icon, Icon::FontUp) {
                3.5
            } else {
                20.5
            };
            line(
                (
                    19.0,
                    if matches!(icon, Icon::FontUp) {
                        9.0
                    } else {
                        15.0
                    },
                ),
                (19.0, tip),
            );
            polyline(&[
                (
                    16.8,
                    if matches!(icon, Icon::FontUp) {
                        6.0
                    } else {
                        18.0
                    },
                ),
                (19.0, tip),
                (
                    21.2,
                    if matches!(icon, Icon::FontUp) {
                        6.0
                    } else {
                        18.0
                    },
                ),
            ]);
        }
        Icon::Shadow => {
            let text =
                eframe::egui::FontId::new(18.0 * scale, eframe::egui::FontFamily::Proportional);
            painter.text(
                p(8.0, 12.0),
                eframe::egui::Align2::CENTER_CENTER,
                "A",
                text.clone(),
                Color32::from_black_alpha(80),
            );
            painter.text(
                p(10.5, 11.0),
                eframe::egui::Align2::CENTER_CENTER,
                "A",
                text,
                color,
            );
            line((17.0, 4.0), (17.0, 8.0));
            line((15.0, 6.0), (19.0, 6.0));
        }
        Icon::Clear => {
            let text =
                eframe::egui::FontId::new(17.0 * scale, eframe::egui::FontFamily::Proportional);
            painter.text(
                p(10.5, 10.5),
                eframe::egui::Align2::CENTER_CENTER,
                "A",
                text,
                color,
            );
            painter.line_segment(
                [p(13.0, 17.0), p(21.0, 20.0)],
                Stroke::new((2.2 * scale).max(1.0), Color32::from_rgb(198, 40, 40)),
            );
        }
        Icon::AlignLeft => {
            for (y, x2) in [(5.0, 20.0), (10.0, 14.0), (15.0, 20.0), (20.0, 16.0)] {
                painter.line_segment([p(4.0, y), p(x2, y)], stroke);
            }
        }
        Icon::AlignCenter => {
            for (y, x1, x2) in [
                (5.0, 4.0, 20.0),
                (10.0, 7.0, 17.0),
                (15.0, 4.0, 20.0),
                (20.0, 6.0, 18.0),
            ] {
                painter.line_segment([p(x1, y), p(x2, y)], stroke);
            }
        }
        Icon::AlignRight => {
            for (y, x1) in [(5.0, 4.0), (10.0, 10.0), (15.0, 4.0), (20.0, 8.0)] {
                painter.line_segment([p(x1, y), p(20.0, y)], stroke);
            }
        }
        Icon::AlignJustify => {
            for y in [5.0, 10.0, 15.0, 20.0] {
                painter.line_segment([p(4.0, y), p(20.0, y)], stroke);
            }
        }
        Icon::Sun => {
            painter.circle_stroke(p(12.0, 12.0), 4.2 * scale, stroke);
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::TAU / 8.0;
                let (sin, cos) = angle.sin_cos();
                painter.line_segment(
                    [
                        p(12.0 + cos * 6.8, 12.0 + sin * 6.8),
                        p(12.0 + cos * 9.6, 12.0 + sin * 9.6),
                    ],
                    thin,
                );
            }
        }
        Icon::Image => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.0, 5.0), p(21.0, 19.0)),
                2.0,
                thin,
                StrokeKind::Inside,
            );
            painter.circle_filled(p(8.0, 9.0), 1.8 * scale, color);
            polyline(&[
                (5.0, 17.0),
                (10.0, 12.0),
                (14.0, 16.0),
                (17.0, 13.0),
                (20.0, 17.0),
            ]);
        }
        Icon::Video => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.0, 6.0), p(16.0, 18.0)),
                2.0,
                thin,
                StrokeKind::Inside,
            );
            polyline(&[(16.0, 10.0), (21.0, 7.0), (21.0, 17.0), (16.0, 14.0)]);
            painter.line_segment([p(16.0, 10.0), p(16.0, 14.0)], thin);
        }
        Icon::Screen => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.0, 4.0), p(21.0, 17.0)),
                2.0,
                stroke,
                StrokeKind::Inside,
            );
            line((12.0, 17.0), (12.0, 21.0));
            line((8.0, 21.0), (16.0, 21.0));
            polyline(&[(10.0, 8.0), (10.0, 14.0), (15.0, 11.0), (10.0, 8.0)]);
        }
        Icon::Logo => {
            paint_star(painter, p(12.0, 12.0), 8.5 * scale, color);
            painter.circle_stroke(p(12.0, 12.0), 9.5 * scale, thin);
        }
        Icon::HideText => {
            for (y, x2) in [(7.0, 19.0), (12.0, 17.0), (17.0, 15.0)] {
                painter.line_segment([p(5.0, y), p(x2, y)], thin);
            }
            painter.line_segment([p(4.0, 4.0), p(20.0, 20.0)], stroke);
        }
        Icon::Black => {
            painter.rect_filled(Rect::from_min_max(p(4.0, 4.0), p(20.0, 20.0)), 2.0, color);
        }
        Icon::Help => {
            painter.circle_stroke(p(12.0, 12.0), 9.0 * scale, stroke);
            painter.text(
                p(12.0, 11.5),
                eframe::egui::Align2::CENTER_CENTER,
                "?",
                eframe::egui::FontId::proportional(14.0 * scale),
                color,
            );
        }
        Icon::Keyboard => {
            painter.rect_stroke(
                Rect::from_min_max(p(2.0, 6.0), p(22.0, 19.0)),
                2.0,
                thin,
                StrokeKind::Inside,
            );
            for x in [6.0, 9.5, 13.0, 16.5] {
                painter.rect_filled(
                    Rect::from_min_size(p(x, 9.0), eframe::egui::vec2(2.0 * scale, 2.0 * scale)),
                    0.5,
                    color,
                );
            }
            line((7.0, 15.0), (17.0, 15.0));
        }
        Icon::Library => {
            for (x, top) in [(5.0, 5.0), (10.0, 7.0), (15.0, 4.0)] {
                painter.rect_stroke(
                    Rect::from_min_max(p(x, top), p(x + 3.5, 20.0)),
                    1.0,
                    thin,
                    StrokeKind::Inside,
                );
            }
            line((20.0, 8.0), (20.0, 20.0));
        }
        Icon::Backup => {
            painter.rect_stroke(
                Rect::from_min_max(p(4.0, 4.0), p(20.0, 20.0)),
                2.0,
                thin,
                StrokeKind::Inside,
            );
            polyline(&[(12.0, 7.0), (12.0, 16.0)]);
            polyline(&[(9.0, 10.0), (12.0, 7.0), (15.0, 10.0)]);
        }
        Icon::Refresh => {
            let center = p(12.0, 12.0);
            let radius = 7.5 * scale;
            let mut previous = None;
            for step in 0..40 {
                let angle = -0.5 + step as f32 * (std::f32::consts::TAU * 0.82 / 40.0);
                let point = pos2(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                );
                if let Some(last) = previous {
                    painter.line_segment([last, point], stroke);
                }
                previous = Some(point);
            }
            polyline(&[(15.0, 4.8), (18.0, 7.5), (14.4, 8.8)]);
        }
        Icon::Star => paint_star(painter, p(12.0, 12.0), 9.0 * scale, color),
        Icon::Freeze => {
            // Six-arm snowflake with small branches.
            for i in 0..6 {
                let angle = i as f32 * std::f32::consts::TAU / 6.0;
                let (sin, cos) = angle.sin_cos();
                let tip = (12.0 + cos * 8.5, 12.0 + sin * 8.5);
                line((12.0, 12.0), tip);
                for branch in [5.2, 7.0] {
                    let base = (12.0 + cos * branch, 12.0 + sin * branch);
                    let left_angle = angle + 0.65;
                    let right_angle = angle - 0.65;
                    let len = 2.4;
                    painter.line_segment(
                        [
                            p(base.0, base.1),
                            p(
                                base.0 + left_angle.cos() * len,
                                base.1 + left_angle.sin() * len,
                            ),
                        ],
                        thin,
                    );
                    painter.line_segment(
                        [
                            p(base.0, base.1),
                            p(
                                base.0 + right_angle.cos() * len,
                                base.1 + right_angle.sin() * len,
                            ),
                        ],
                        thin,
                    );
                }
            }
        }
        Icon::ChevronUp => {
            polyline(&[(6.0, 15.0), (12.0, 9.0), (18.0, 15.0)]);
        }
        Icon::ChevronDown => {
            polyline(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]);
        }
    }
}

pub fn paint_star(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let points = [
        pos2(center.x, center.y - radius),
        pos2(center.x + radius * 0.28, center.y - radius * 0.28),
        pos2(center.x + radius, center.y),
        pos2(center.x + radius * 0.28, center.y + radius * 0.28),
        pos2(center.x, center.y + radius),
        pos2(center.x - radius * 0.28, center.y + radius * 0.28),
        pos2(center.x - radius, center.y),
        pos2(center.x - radius * 0.28, center.y - radius * 0.28),
    ];
    painter.add(eframe::egui::Shape::convex_polygon(
        points.to_vec(),
        color,
        Stroke::NONE,
    ));
}
