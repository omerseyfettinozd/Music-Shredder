//! Design tokens and shared widgets. Every color, size and radius used by the
//! UI lives here; `app.rs` must not hardcode visual values.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Response, RichText, Sense, Stroke,
    StrokeKind, TextStyle, Ui, Vec2,
};

// ── Color: neutral surfaces (darkest → lightest) ──────────────────────────
pub const BG_APP: Color32 = Color32::from_rgb(10, 11, 14);
pub const BG_PANEL: Color32 = Color32::from_rgb(17, 19, 24);
pub const BG_RAISED: Color32 = Color32::from_rgb(24, 27, 34);
pub const BG_HOVER: Color32 = Color32::from_rgb(33, 37, 46);
pub const BG_SUNKEN: Color32 = Color32::from_rgb(12, 13, 17);
pub const LINE: Color32 = Color32::from_rgb(38, 42, 52);
pub const LINE_STRONG: Color32 = Color32::from_rgb(58, 64, 78);

// ── Color: text ────────────────────────────────────────────────────────────
pub const TEXT: Color32 = Color32::from_rgb(236, 238, 242);
pub const TEXT_DIM: Color32 = Color32::from_rgb(154, 161, 174);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(98, 106, 120);

// ── Color: brand + semantic ───────────────────────────────────────────────
pub const ACCENT: Color32 = Color32::from_rgb(255, 122, 69);
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(20, 12, 8);
pub const OK: Color32 = Color32::from_rgb(74, 222, 128);
pub const WARN: Color32 = Color32::from_rgb(250, 204, 21);
pub const DANGER: Color32 = Color32::from_rgb(248, 113, 113);

// ── Color: one hue per stem, used for waveforms and labels ────────────────
pub fn stem_color(name: &str) -> Color32 {
    match name {
        "vocals" => Color32::from_rgb(244, 114, 182),
        "instrumental" => Color32::from_rgb(167, 139, 250),
        "drums" => Color32::from_rgb(251, 191, 36),
        "bass" => Color32::from_rgb(56, 189, 248),
        "guitar" => Color32::from_rgb(251, 146, 60),
        "piano" => Color32::from_rgb(45, 212, 191),
        "other" => Color32::from_rgb(52, 211, 153),
        _ => TEXT_DIM,
    }
}

// ── Type scale ────────────────────────────────────────────────────────────
pub const FS_CAPTION: f32 = 11.0;
pub const FS_BODY: f32 = 13.0;
pub const FS_TITLE: f32 = 15.0;
pub const FS_DISPLAY: f32 = 22.0;

// ── Spacing scale ─────────────────────────────────────────────────────────
pub const SP_1: f32 = 4.0;
pub const SP_2: f32 = 8.0;
pub const SP_3: f32 = 12.0;
pub const SP_4: f32 = 16.0;
pub const SP_5: f32 = 24.0;

// ── Radius ────────────────────────────────────────────────────────────────
pub const R_CONTROL: u8 = 6;
pub const R_CARD: u8 = 10;

// ── Sizes ─────────────────────────────────────────────────────────────────
pub const CONTROL_H: f32 = 32.0;
pub const SIDEBAR_W: f32 = 320.0;
pub const STEM_ROW_H: f32 = 58.0;

pub fn install(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(FS_CAPTION, FontFamily::Proportional),
        ),
        (
            TextStyle::Body,
            FontId::new(FS_BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(FS_BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(FS_TITLE, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(FS_CAPTION, FontFamily::Monospace),
        ),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(SP_2, SP_2);
    style.spacing.button_padding = Vec2::new(SP_3, SP_1 + 2.0);
    style.spacing.interact_size.y = CONTROL_H - 8.0;
    style.spacing.slider_rail_height = 4.0;

    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = BG_APP;
    v.window_fill = BG_PANEL;
    v.extreme_bg_color = BG_SUNKEN;
    v.faint_bg_color = BG_RAISED;
    v.override_text_color = None;
    v.selection.bg_fill = ACCENT.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    v.window_corner_radius = CornerRadius::same(R_CARD);
    for (w, fill, stroke) in [
        (&mut v.widgets.noninteractive, BG_PANEL, LINE),
        (&mut v.widgets.inactive, BG_RAISED, LINE),
        (&mut v.widgets.hovered, BG_HOVER, LINE_STRONG),
        (&mut v.widgets.active, BG_HOVER, ACCENT),
        (&mut v.widgets.open, BG_HOVER, LINE_STRONG),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, stroke);
        w.corner_radius = CornerRadius::same(R_CONTROL);
    }
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    ctx.set_style(style);
}

// ── Shared widgets ────────────────────────────────────────────────────────

pub fn section_label(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(FS_CAPTION)
            .strong()
            .color(TEXT_FAINT),
    );
}

pub fn caption(text: impl Into<String>) -> RichText {
    RichText::new(text.into()).size(FS_CAPTION).color(TEXT_DIM)
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(CornerRadius::same(R_CARD))
        .inner_margin(Margin::same(SP_3 as i8))
}

/// Primary call-to-action button (one per screen).
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool, width: f32) -> Response {
    let fill = if enabled { ACCENT } else { BG_RAISED };
    let fg = if enabled { ACCENT_TEXT } else { TEXT_FAINT };
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).size(FS_BODY).strong().color(fg))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(R_CONTROL))
            .min_size(Vec2::new(width, CONTROL_H + 6.0)),
    )
}

pub fn ghost_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(FS_BODY).color(TEXT))
            .fill(BG_RAISED)
            .stroke(Stroke::new(1.0_f32, LINE))
            .corner_radius(CornerRadius::same(R_CONTROL))
            .min_size(Vec2::new(0.0, CONTROL_H - 4.0)),
    )
}

/// Small square toggle (M / S buttons in the mixer).
pub fn toggle_chip(ui: &mut Ui, text: &str, on: bool, on_color: Color32, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let fill = if on {
        on_color
    } else if resp.hovered() {
        BG_HOVER
    } else {
        BG_RAISED
    };
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(R_CONTROL - 2),
        fill,
        Stroke::new(1.0_f32, if on { on_color } else { LINE }),
        StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        FontId::proportional(FS_CAPTION),
        if on { ACCENT_TEXT } else { TEXT_DIM },
    );
    resp.on_hover_text(tip)
}

/// Option card with a title and a one-line description (quality, stems).
pub fn option_card(ui: &mut Ui, title: &str, blurb: &str, selected: bool, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::click());
    let fill = if selected {
        ACCENT.gamma_multiply(0.10)
    } else if resp.hovered() {
        BG_HOVER
    } else {
        BG_RAISED
    };
    let stroke = if selected { ACCENT } else { LINE };
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(R_CONTROL + 2),
        fill,
        Stroke::new(1.0_f32, stroke),
        StrokeKind::Inside,
    );
    let dot = egui::pos2(rect.left() + SP_3 + 4.0, rect.center().y);
    p.circle(
        dot,
        5.0,
        BG_SUNKEN,
        Stroke::new(1.0_f32, if selected { ACCENT } else { LINE_STRONG }),
    );
    if selected {
        p.circle_filled(dot, 2.5, ACCENT);
    }
    let x = rect.left() + SP_3 * 2.0 + 8.0;
    p.text(
        egui::pos2(x, rect.top() + 8.0),
        egui::Align2::LEFT_TOP,
        title,
        FontId::proportional(FS_BODY),
        if selected { TEXT } else { TEXT_DIM },
    );
    p.text(
        egui::pos2(x, rect.bottom() - 8.0),
        egui::Align2::LEFT_BOTTOM,
        blurb,
        FontId::proportional(FS_CAPTION),
        TEXT_FAINT,
    );
    resp
}

/// Segmented control: equal-width buttons, one selected.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, &str)],
    enabled: bool,
) -> bool {
    let mut changed = false;
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, CONTROL_H), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(R_CONTROL + 2),
        BG_SUNKEN,
        Stroke::new(1.0_f32, LINE),
        StrokeKind::Inside,
    );
    let seg_w = (rect.width() - 4.0) / options.len() as f32;
    for (i, (opt, label)) in options.iter().enumerate() {
        let r = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 2.0 + seg_w * i as f32, rect.top() + 2.0),
            Vec2::new(seg_w, rect.height() - 4.0),
        );
        let id = ui.id().with(("seg", i, label));
        let resp = ui.interact(
            r,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let sel = *value == *opt;
        if sel {
            ui.painter()
                .rect_filled(r, CornerRadius::same(R_CONTROL), BG_HOVER);
        } else if resp.hovered() && enabled {
            ui.painter()
                .rect_filled(r, CornerRadius::same(R_CONTROL), BG_RAISED);
        }
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            FontId::proportional(FS_BODY),
            if sel { TEXT } else { TEXT_DIM },
        );
        if resp.clicked() && !sel {
            *value = *opt;
            changed = true;
        }
    }
    changed
}

pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
}

pub fn thin_progress(ui: &mut Ui, fraction: f32, color: Color32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 4.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(2), BG_HOVER);
    let mut fill = rect;
    fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
    p.rect_filled(fill, CornerRadius::same(2), color);
}

pub fn fmt_time(seconds: f32) -> String {
    let s = seconds.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn formats_time() {
        assert_eq!(super::fmt_time(0.0), "0:00");
        assert_eq!(super::fmt_time(125.7), "2:05");
    }
}
