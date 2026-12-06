//! Small reusable widgets: pill buttons, nav items, progress bars, spinner.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::theme::{self, DIM, RED, RED_HOVER, TEXT};

pub fn cr(r: f32) -> CornerRadius {
    CornerRadius::same(r.round().clamp(0.0, 255.0) as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pill {
    Primary,
    Secondary,
    Chip(bool),
}

/// Rounded pill button with a smooth hover fade. `min_w` is a minimum width.
pub fn pill(ui: &mut Ui, text: &str, kind: Pill, min_w: f32) -> Response {
    let font = theme::semibold(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let size = Vec2::new((galley.size().x + 30.0).max(min_w), 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    paint_pill(ui, rect, &resp, text, kind, 1.0);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn paint_pill(ui: &Ui, rect: Rect, resp: &Response, text: &str, kind: Pill, alpha: f32) {
    let h = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let (base, hover, fg) = match kind {
        Pill::Primary => (RED, RED_HOVER, Color32::WHITE),
        Pill::Secondary => (Color32::from_white_alpha(22), Color32::from_white_alpha(42), TEXT),
        Pill::Chip(true) => (RED, RED_HOVER, Color32::WHITE),
        Pill::Chip(false) => (Color32::from_white_alpha(16), Color32::from_white_alpha(34), DIM),
    };
    let fill = mix(base, hover, h).gamma_multiply(alpha);
    ui.painter().rect_filled(rect, cr(rect.height() / 2.0), fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, theme::semibold(13.0), fg.gamma_multiply(alpha));
}

/// Pill-shaped status/progress button used on cards (shows a fill that follows `frac`).
pub fn paint_busy_pill(ui: &Ui, rect: Rect, text: &str, frac: Option<f32>, alpha: f32) {
    let p = ui.painter();
    p.rect_filled(rect, cr(rect.height() / 2.0), Color32::from_white_alpha(18).gamma_multiply(alpha));
    if let Some(f) = frac {
        let w = (rect.width() * f).max(rect.height());
        let fill = Rect::from_min_size(rect.min, Vec2::new(w, rect.height()));
        p.rect_filled(fill, cr(rect.height() / 2.0), Color32::from_rgba_unmultiplied(236, 44, 56, 150).gamma_multiply(alpha));
    }
    p.text(rect.center(), Align2::CENTER_CENTER, text, theme::semibold(13.0), TEXT.gamma_multiply(alpha));
}

/// Sidebar navigation entry with animated highlight and accent bar.
pub fn nav_item(ui: &mut Ui, glyph: &str, label: &str, selected: bool, badge: Option<usize>) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.14);
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("sel"), selected, 0.22);
    let p = ui.painter();
    let k = (hov * 0.55).max(sel);
    if k > 0.01 {
        p.rect_filled(rect, cr(10.0), Color32::from_white_alpha((26.0 * k) as u8));
    }
    if sel > 0.01 {
        let h = 20.0 * sel;
        let bar = Rect::from_center_size(egui::pos2(rect.left() + 4.0, rect.center().y), Vec2::new(4.0, h));
        p.rect_filled(bar, cr(2.0), RED);
    }
    let col = mix(DIM, TEXT, hov.max(sel));
    p.text(egui::pos2(rect.left() + 26.0, rect.center().y), Align2::CENTER_CENTER, glyph, theme::icon(16.0), mix(col, RED, sel));
    p.text(egui::pos2(rect.left() + 50.0, rect.center().y), Align2::LEFT_CENTER, label, theme::semibold(14.0), col);
    if let Some(n) = badge.filter(|n| *n > 0) {
        let r = Rect::from_center_size(egui::pos2(rect.right() - 22.0, rect.center().y), Vec2::new(26.0, 20.0));
        p.rect_filled(r, cr(10.0), RED);
        p.text(r.center(), Align2::CENTER_CENTER, n.to_string(), theme::semibold(11.0), Color32::WHITE);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Smoothly animated progress bar drawn into `rect`. `None` = indeterminate shimmer.
pub fn progress_at(ui: &Ui, rect: Rect, id: Id, frac: Option<f32>) {
    let p = ui.painter();
    p.rect_filled(rect, cr(3.0), Color32::from_white_alpha(28));
    match frac {
        Some(f) => {
            let shown = ui.ctx().animate_value_with_time(id, f.clamp(0.0, 1.0), 0.3);
            let w = (rect.width() * shown).max(rect.height());
            p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(w, rect.height())), cr(3.0), RED);
        }
        None => {
            let t = ui.input(|i| i.time) as f32;
            let seg = rect.width() * 0.28;
            let x = rect.left() + ((t * 0.9).fract()) * (rect.width() + seg) - seg;
            let a = x.max(rect.left());
            let b = (x + seg).min(rect.right());
            if b > a {
                p.rect_filled(Rect::from_min_max(egui::pos2(a, rect.top()), egui::pos2(b, rect.bottom())), cr(3.0), RED);
            }
            ui.ctx().request_repaint();
        }
    }
}

/// Pill button at an explicit rectangle.
pub fn pill_at(ui: &mut Ui, rect: Rect, id: Id, text: &str, kind: Pill) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    paint_pill(ui, rect, &resp, text, kind, 1.0);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
/// Tiny rotating arc used while something loads.
pub fn spinner(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    let c = rect.center();
    let r = size * 0.4;
    let start = t * 5.0;
    let pts: Vec<egui::Pos2> = (0..=24)
        .map(|i| {
            let a = start + (i as f32 / 24.0) * 4.2;
            egui::pos2(c.x + r * a.cos(), c.y + r * a.sin())
        })
        .collect();
    ui.painter().add(egui::Shape::line(pts, Stroke::new(2.0, RED)));
    ui.ctx().request_repaint();
}

pub fn card_border(ui: &Ui, rect: Rect, color: Color32) {
    ui.painter().rect_stroke(rect, cr(14.0), Stroke::new(1.0, color), StrokeKind::Inside);
}

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

