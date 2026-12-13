// Vorbesc GUI theme.
//
// The palette and widget styling follow the PdfCraft eframe/egui shell: a
// quiet paper-coloured workspace, white chrome bars and side panels, thin
// dividers, rounded cards and one blue accent for primary actions.

use eframe::egui::{self, Color32, CornerRadius, FontId, Stroke};

/// Colour and corner tokens shared by every widget drawn this frame.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub panel: Color32,
    pub pasteboard: Color32,
    pub card: Color32,
    pub border: Color32,
    pub divider: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub field: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    /// Fill of sliders rails and checkbox boxes (must contrast with cards).
    pub control: Color32,
    pub control_hover: Color32,
    pub radius: u8,
}

impl Tokens {
    pub fn dark() -> Self {
        Self {
            panel: Color32::from_rgb(0x2A, 0x2D, 0x32),
            pasteboard: Color32::from_rgb(0x1C, 0x1E, 0x22),
            card: Color32::from_rgb(0x24, 0x27, 0x2C),
            border: Color32::from_rgb(0x3A, 0x3F, 0x47),
            divider: Color32::from_rgb(0x30, 0x34, 0x3A),
            text: Color32::from_rgb(0xE8, 0xEA, 0xED),
            text_muted: Color32::from_rgb(0x9A, 0xA0, 0xA6),
            accent: Color32::from_rgb(0x6A, 0xA8, 0xFF),
            on_accent: Color32::from_rgb(0x0B, 0x12, 0x20),
            field: Color32::from_rgb(0x18, 0x1A, 0x1E),
            hover: Color32::from_rgb(0x31, 0x35, 0x3B),
            pressed: Color32::from_rgb(0x3A, 0x3F, 0x47),
            selected: Color32::from_rgb(0x1F, 0x35, 0x55),
            control: Color32::from_rgb(0x3B, 0x41, 0x49),
            control_hover: Color32::from_rgb(0x49, 0x50, 0x59),
            radius: 8,
        }
    }

    pub fn light() -> Self {
        Self {
            panel: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            pasteboard: Color32::from_rgb(0xF2, 0xF3, 0xF5),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            border: Color32::from_rgb(0xE0, 0xE2, 0xE6),
            divider: Color32::from_rgb(0xEC, 0xED, 0xEF),
            text: Color32::from_rgb(0x1F, 0x23, 0x28),
            text_muted: Color32::from_rgb(0x5F, 0x66, 0x72),
            accent: Color32::from_rgb(0x25, 0x63, 0xEB),
            on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            field: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            hover: Color32::from_rgb(0xF2, 0xF4, 0xF7),
            pressed: Color32::from_rgb(0xE7, 0xEA, 0xEE),
            selected: Color32::from_rgb(0xE8, 0xF0, 0xFE),
            control: Color32::from_rgb(0xE3, 0xE6, 0xEA),
            control_hover: Color32::from_rgb(0xD5, 0xD9, 0xDF),
            radius: 8,
        }
    }

    pub fn radius(&self) -> CornerRadius {
        CornerRadius::same(self.radius)
    }
}

/// Installs the palette and a complete egui style, returning the tokens so the
/// caller can cache them.
pub fn apply(ctx: &egui::Context, dark: bool) -> Tokens {
    let t = if dark {
        Tokens::dark()
    } else {
        Tokens::light()
    };
    let theme = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };

    // egui defaults to `ThemePreference::System`, and `set_visuals` only edits
    // the *currently active* theme slot. At startup the system theme is not
    // known yet (the fallback is dark), so the custom palette could land in the
    // slot the window then never displays. Selecting the theme explicitly keeps
    // the palette and the settings checkbox in sync.
    ctx.set_theme(theme);

    let mut visuals = match theme {
        egui::Theme::Dark => egui::Visuals::dark(),
        egui::Theme::Light => egui::Visuals::light(),
    };
    visuals.panel_fill = t.pasteboard;
    visuals.window_fill = t.panel;
    visuals.faint_bg_color = t.panel;
    visuals.extreme_bg_color = t.field;
    visuals.window_stroke = Stroke::new(1.0_f32, t.border);
    visuals.window_corner_radius = t.radius();
    visuals.menu_corner_radius = t.radius();
    visuals.selection.bg_fill = t.selected;
    visuals.selection.stroke = Stroke::new(1.0_f32, t.accent);
    visuals.hyperlink_color = t.accent;

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = t.card;
    widgets.noninteractive.weak_bg_fill = t.panel;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.divider);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.text);
    widgets.noninteractive.corner_radius = t.radius();
    // `bg_fill` paints slider rails and checkbox boxes; `weak_bg_fill` paints
    // buttons. They need different values to stay visible on cards and panels.
    widgets.inactive.bg_fill = t.control;
    widgets.inactive.weak_bg_fill = t.card;
    widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.border);
    widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);
    widgets.inactive.corner_radius = t.radius();
    widgets.hovered.bg_fill = t.control_hover;
    widgets.hovered.weak_bg_fill = t.hover;
    widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.border);
    widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.text);
    widgets.hovered.corner_radius = t.radius();
    widgets.active.bg_fill = t.selected;
    widgets.active.weak_bg_fill = t.pressed;
    widgets.active.bg_stroke = Stroke::new(1.0_f32, t.accent);
    widgets.active.fg_stroke = Stroke::new(1.0_f32, t.text);
    widgets.active.corner_radius = t.radius();
    widgets.open.bg_fill = t.control_hover;
    widgets.open.weak_bg_fill = t.hover;
    widgets.open.bg_stroke = Stroke::new(1.0_f32, t.border);
    widgets.open.fg_stroke = Stroke::new(1.0_f32, t.text);
    widgets.open.corner_radius = t.radius();

    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size = egui::vec2(30.0, 28.0);
        style.spacing.menu_margin = egui::Margin::same(6);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(13.5));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(13.5));
        style
            .text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(11.5));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, FontId::proportional(19.0));
        style
            .text_styles
            .insert(egui::TextStyle::Monospace, FontId::monospace(12.0));
    });

    t
}

/// A card-like frame used for grouped sections of the main window.
pub fn card(ui: &mut egui::Ui, t: &Tokens, contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(t.card)
        .stroke(Stroke::new(1.0_f32, t.border))
        .corner_radius(t.radius())
        .inner_margin(egui::Margin::same(12))
        .show(ui, contents);
}
