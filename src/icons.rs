// Small line icons drawn with the egui painter.
//
// PdfCraft's shell uses a Lucide-style icon rail and a compact menu bar. Vorbesc
// takes the same visual language without pulling another SVG stack into the
// build: every icon here is a handful of strokes drawn at the button's centre.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Response, Sense, Stroke, StrokeKind, Ui,
    Vec2,
};

use crate::theme::Tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Icon {
    Menu,
    Chat,
    Speaker,
    PanelRight,
    Sun,
    Moon,
    Settings,
    Info,
    Refresh,
    Send,
    Stop,
    Trash,
    Copy,
    Close,
    Play,
    Note,
    Plus,
    Folder,
    Save,
    SaveAs,
    Link,
    HorizontalRule,
    Table,
}

/// A square chrome button with a painted line icon.
pub fn icon_button(ui: &mut Ui, t: &Tokens, icon: Icon, selected: bool, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    let fill = if selected {
        t.selected
    } else if response.hovered() {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect.shrink(2.0), CornerRadius::same(7), fill);
    }
    let color = if selected {
        t.accent
    } else if response.hovered() {
        t.text
    } else {
        t.text_muted
    };
    paint(ui.painter(), rect.shrink(8.0), icon, color, t.panel, 1.7);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// A compact version of [`icon_button`] for tight vertical toolbars.
pub fn icon_button_small(ui: &mut Ui, t: &Tokens, icon: Icon, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect.shrink(1.0), CornerRadius::same(6), t.hover);
    }
    let color = if response.hovered() {
        t.text
    } else {
        t.text_muted
    };
    paint(ui.painter(), rect.shrink(7.0), icon, color, t.panel, 1.6);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// The brand mark: a rounded accent square with the initial.
pub fn brand(ui: &mut Ui, t: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(7), t.accent);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "V",
        FontId::proportional(15.0),
        t.on_accent,
    );
}

fn paint(
    painter: &egui::Painter,
    rect: egui::Rect,
    icon: Icon,
    color: Color32,
    background: Color32,
    width: f32,
) {
    let stroke = Stroke::new(width, color);
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.5;
    let at = |x: f32, y: f32| Pos2::new(center.x + x * radius, center.y + y * radius);
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        painter.line_segment([at(x1, y1), at(x2, y2)], stroke);
    };
    let arc = |from: f32, to: f32, r: f32, cx: f32, cy: f32| {
        let steps = 18;
        let points: Vec<Pos2> = (0..=steps)
            .map(|step| {
                let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
                at(cx + angle.cos() * r, cy + angle.sin() * r)
            })
            .collect();
        painter.add(egui::Shape::line(points, stroke));
    };

    match icon {
        Icon::Menu => {
            for y in [-0.55, 0.0, 0.55] {
                line(-0.85, y, 0.85, y);
            }
        }
        Icon::Chat => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.9, -0.75), at(0.9, 0.4)),
                CornerRadius::same(3),
                stroke,
                StrokeKind::Inside,
            );
            painter.add(egui::Shape::line(
                vec![at(-0.3, 0.4), at(-0.45, 0.9), at(0.15, 0.4)],
                stroke,
            ));
        }
        Icon::Speaker => {
            painter.rect_filled(
                egui::Rect::from_min_max(at(-0.85, -0.32), at(-0.35, 0.32)),
                1.0,
                color,
            );
            painter.add(egui::Shape::convex_polygon(
                vec![at(-0.35, -0.62), at(0.25, 0.0), at(-0.35, 0.62)],
                color,
                Stroke::NONE,
            ));
            arc(-55.0, 55.0, 0.55, 0.22, 0.0);
            arc(-55.0, 55.0, 0.88, 0.22, 0.0);
        }
        Icon::PanelRight => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.9, -0.75), at(0.9, 0.75)),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            line(0.3, -0.75, 0.3, 0.75);
            painter.rect_filled(
                egui::Rect::from_min_max(at(0.38, -0.65), at(0.78, 0.65)),
                1.0,
                color.gamma_multiply(0.35),
            );
        }
        Icon::Sun => {
            painter.circle_stroke(center, radius * 0.4, stroke);
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::TAU / 8.0;
                let inner = 0.6;
                let outer = 0.95;
                line(
                    angle.cos() * inner,
                    angle.sin() * inner,
                    angle.cos() * outer,
                    angle.sin() * outer,
                );
            }
        }
        Icon::Moon => {
            arc(35.0, 325.0, 0.92, 0.0, 0.0);
            arc(320.0, 40.0, 0.62, 0.38, 0.0);
        }
        Icon::Settings => {
            painter.circle_stroke(center, radius * 0.34, stroke);
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::TAU / 8.0;
                line(
                    angle.cos() * 0.55,
                    angle.sin() * 0.55,
                    angle.cos() * 0.9,
                    angle.sin() * 0.9,
                );
            }
        }
        Icon::Info => {
            painter.circle_stroke(center, radius * 0.9, stroke);
            painter.circle_filled(at(0.0, -0.42), width * 0.75, color);
            line(0.0, -0.08, 0.0, 0.5);
        }
        Icon::Refresh => {
            arc(35.0, 325.0, 0.78, 0.0, 0.0);
            painter.add(egui::Shape::convex_polygon(
                vec![at(0.55, -0.55), at(0.95, -0.15), at(0.45, -0.05)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Send => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at(0.9, -0.75),
                    at(-0.75, 0.1),
                    at(-0.1, 0.3),
                    at(0.15, 0.85),
                ],
                background,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    at(0.9, -0.75),
                    at(-0.75, 0.1),
                    at(-0.1, 0.3),
                    at(0.15, 0.85),
                ],
                Color32::TRANSPARENT,
                stroke,
            ));
            line(0.9, -0.75, -0.1, 0.3);
        }
        Icon::Stop => {
            painter.rect_filled(
                egui::Rect::from_min_max(at(-0.55, -0.55), at(0.55, 0.55)),
                CornerRadius::same(2),
                color,
            );
        }
        Icon::Trash => {
            line(-0.62, -0.45, 0.62, -0.45);
            line(-0.35, -0.45, -0.35, -0.75);
            line(0.35, -0.45, 0.35, -0.75);
            painter.add(egui::Shape::line(
                vec![
                    at(-0.5, -0.45),
                    at(-0.38, 0.8),
                    at(0.38, 0.8),
                    at(0.5, -0.45),
                ],
                stroke,
            ));
        }
        Icon::Copy => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.8, -0.8), at(0.35, 0.35)),
                CornerRadius::same(1),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.35, -0.35), at(0.8, 0.8)),
                CornerRadius::same(1),
                stroke,
                StrokeKind::Inside,
            );
        }
        Icon::Close => {
            line(-0.65, -0.65, 0.65, 0.65);
            line(0.65, -0.65, -0.65, 0.65);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![at(-0.55, -0.7), at(0.75, 0.0), at(-0.55, 0.7)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Note => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.65, -0.85), at(0.65, 0.85)),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            for y in [-0.42, -0.08, 0.26] {
                line(-0.35, y, 0.35, y);
            }
        }
        Icon::Plus => {
            line(-0.7, 0.0, 0.7, 0.0);
            line(0.0, -0.7, 0.0, 0.7);
        }
        Icon::Folder => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.85, -0.55), at(0.85, 0.7)),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            line(-0.85, -0.2, 0.85, -0.2);
        }
        Icon::Save => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.8, -0.8), at(0.8, 0.8)),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.4, -0.8), at(0.4, -0.25)),
                CornerRadius::same(1),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.5, 0.1), at(0.5, 0.8)),
                CornerRadius::same(1),
                stroke,
                StrokeKind::Inside,
            );
        }
        Icon::SaveAs => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.9, -0.85), at(0.45, 0.5)),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.55, -0.85), at(0.1, -0.35)),
                CornerRadius::same(1),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.62, 0.0), at(0.17, 0.5)),
                CornerRadius::same(1),
                stroke,
                StrokeKind::Inside,
            );
            line(0.5, 0.55, 0.95, 0.55);
            line(0.725, 0.325, 0.725, 0.775);
        }
        Icon::Link => {
            arc(110.0, 310.0, 0.42, -0.28, 0.0);
            arc(-70.0, 130.0, 0.42, 0.28, 0.0);
            line(-0.2, 0.0, 0.2, 0.0);
        }
        Icon::HorizontalRule => {
            line(-0.85, 0.0, 0.85, 0.0);
        }
        Icon::Table => {
            painter.rect_stroke(
                egui::Rect::from_min_max(at(-0.85, -0.7), at(0.85, 0.7)),
                CornerRadius::same(2),
                stroke,
                StrokeKind::Inside,
            );
            line(-0.85, -0.25, 0.85, -0.25);
            line(0.0, -0.7, 0.0, 0.7);
        }
    }
}
