//! Visual identity: colours, fonts and egui style. Dark, glassy, red accent.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Visuals,
};

pub const RED: Color32 = Color32::from_rgb(236, 44, 56);
pub const RED_HOVER: Color32 = Color32::from_rgb(255, 84, 96);
pub const GREEN: Color32 = Color32::from_rgb(96, 210, 130);
pub const AMBER: Color32 = Color32::from_rgb(244, 190, 80);

pub const TEXT: Color32 = Color32::from_rgb(240, 240, 246);
pub const DIM: Color32 = Color32::from_rgb(178, 178, 192);
pub const FAINT: Color32 = Color32::from_rgb(112, 112, 128);

// Translucent "glass" surfaces so the acrylic backdrop shows through.
pub const SURFACE: Color32 = Color32::from_rgba_premultiplied(14, 14, 14, 14);
pub const SURFACE_HOVER: Color32 = Color32::from_rgba_premultiplied(24, 24, 24, 24);
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);
pub const SIDEBAR: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 150);

pub const ICON_SEARCH: &str = "\u{E721}";
pub const ICON_HOME: &str = "\u{E80F}";
pub const ICON_APPS: &str = "\u{E71D}";
pub const ICON_SYNC: &str = "\u{E895}";
pub const ICON_DOWNLOAD: &str = "\u{E896}";
pub const ICON_CLOSE: &str = "\u{E711}";
pub const ICON_LINK: &str = "\u{E71B}";
pub const ICON_REFRESH: &str = "\u{E72C}";
pub const ICON_CODE: &str = "\u{E943}";
pub const ICON_AI: &str = "\u{E99A}";
pub const ICON_INFO: &str = "\u{E946}";

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn icon(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

fn system_font(file: &str) -> Option<Vec<u8>> {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    std::fs::read(format!(r"{dir}\Fonts\{file}")).ok()
}

pub fn apply(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let defaults: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();

    let mut reg: Vec<String> = Vec::new();
    let mut semi: Vec<String> = Vec::new();
    if let Some(b) = system_font("segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), Arc::new(FontData::from_owned(b)));
        reg.push("segoe".into());
        semi.push("segoe".into());
    }
    if let Some(b) = system_font("seguisb.ttf") {
        fonts.font_data.insert("segoe-semibold".into(), Arc::new(FontData::from_owned(b)));
        semi.insert(0, "segoe-semibold".into());
    }
    reg.extend(defaults.iter().cloned());
    semi.extend(defaults.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, reg);
    fonts.families.insert(FontFamily::Name("semibold".into()), semi);

    let mut icons: Vec<String> = Vec::new();
    for (name, file) in [("icons-fluent", "SegoeIcons.ttf"), ("icons-mdl2", "segmdl2.ttf")] {
        if let Some(b) = system_font(file) {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
            icons.push(name.into());
        }
    }
    icons.extend(defaults);
    fonts.families.insert(FontFamily::Name("icons".into()), icons);
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(TextStyle::Body, regular(14.0));
    style.text_styles.insert(TextStyle::Button, regular(14.0));
    style.text_styles.insert(TextStyle::Small, regular(12.0));
    style.text_styles.insert(TextStyle::Heading, semibold(26.0));
    style.text_styles.insert(TextStyle::Monospace, regular(13.0));
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.spacing.scroll.floating_width = 6.0;

    let mut v = Visuals::dark();
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = Color32::from_rgb(24, 24, 30);
    v.extreme_bg_color = Color32::TRANSPARENT;
    v.faint_bg_color = Color32::TRANSPARENT;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = RED_HOVER;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(236, 44, 56, 90);
    v.selection.stroke = Stroke::new(1.0, RED);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.bg_fill = SURFACE;
    v.widgets.hovered.bg_fill = SURFACE_HOVER;
    v.widgets.active.bg_fill = SURFACE_HOVER;
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.hovered.weak_bg_fill = SURFACE;
    v.widgets.active.weak_bg_fill = SURFACE_HOVER;
    v.text_cursor.stroke = Stroke::new(2.0, RED);
    style.visuals = v;
    ctx.set_style(style);
}



