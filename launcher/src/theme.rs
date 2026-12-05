//! Modern dark design system: layered surfaces, rounded shapes, soft shadows and a brand accent.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Visuals};
use std::sync::Arc;

// Surfaces, from back to front. A cool near-black base with layered panels gives depth
// without heavy borders (Fluent / Windows 11-style dark theme).
pub const BG: Color32 = Color32::from_rgb(0x0E, 0x10, 0x14);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x12, 0x14, 0x19);
pub const PANEL: Color32 = Color32::from_rgb(0x16, 0x19, 0x1F);
pub const CARD: Color32 = Color32::from_rgb(0x16, 0x19, 0x20);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x1C, 0x20, 0x29);
pub const FIELD: Color32 = Color32::from_rgb(0x1A, 0x1D, 0x24);
pub const LINE: Color32 = Color32::from_rgb(0x25, 0x29, 0x32);
pub const LINE_STRONG: Color32 = Color32::from_rgb(0x34, 0x39, 0x45);

// Text
pub const INK: Color32 = Color32::from_rgb(0xEE, 0xF0, 0xF4);
pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0xA0, 0xAE);
pub const DIM: Color32 = Color32::from_rgb(0x66, 0x6C, 0x7A);

// Brand & status
pub const BRAND: Color32 = Color32::from_rgb(0x7C, 0x8C, 0xFF);
pub const BRAND_SOFT: Color32 = Color32::from_rgb(0x23, 0x28, 0x45);
pub const OK: Color32 = Color32::from_rgb(0x3E, 0xD5, 0x98);
pub const WARN: Color32 = Color32::from_rgb(0xF5, 0xC0, 0x40);
pub const ERR: Color32 = Color32::from_rgb(0xF2, 0x55, 0x5A);

// Shape scale
pub const R_SM: u8 = 6;
pub const R_MD: u8 = 10;
pub const R_LG: u8 = 14;

pub fn hex(s: &str) -> Color32 {
    let s = s.trim_start_matches('#');
    match u32::from_str_radix(s, 16) {
        Ok(v) if s.len() == 6 => Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8),
        _ => INK,
    }
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0_f32, 1.0_f32);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn apply(ctx: &egui::Context) {
    // Force Dark theme preference across all platforms (prevents macOS Light Mode from overriding tooltips/popups)
    ctx.options_mut(|opt| {
        opt.theme_preference = egui::ThemePreference::Dark;
    });

    // ------------------------------------------------ fonts (Korean support)
    let mut fonts = FontDefinitions::default();
    let font_paths = [
        // macOS fonts
        "/System/Library/Fonts/AppleSDGothicNeo.ttc",
        "/System/Library/Fonts/Supplemental/AppleGothic.ttf",
        "/Library/Fonts/AppleSDGothicNeo.ttc",
        // Windows fonts
        "C:\\Windows\\Fonts\\malgun.ttf",
        "C:\\Windows\\Fonts\\malgunbd.ttf",
        "C:\\Windows\\Fonts\\gulim.ttc",
    ];
    for p in font_paths {
        if let Ok(data) = std::fs::read(p) {
            fonts.font_data.insert("korean_font".to_owned(), Arc::new(FontData::from_owned(data)));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "korean_font".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("korean_font".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);

    // ------------------------------------------------ visuals
    let mut v = Visuals::dark();
    v.dark_mode = true;
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = FIELD;
    v.faint_bg_color = Color32::from_rgb(0x13, 0x16, 0x1B);
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.window_corner_radius = CornerRadius::same(R_LG);
    v.menu_corner_radius = CornerRadius::same(R_MD);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 32,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    v.selection.bg_fill = BRAND.gamma_multiply(0.35_f32);
    v.selection.stroke = Stroke::new(1.0_f32, BRAND);
    v.hyperlink_color = BRAND;
    v.override_text_color = Some(INK);
    v.striped = true;

    let w = &mut v.widgets;
    for wv in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        wv.corner_radius = CornerRadius::same(R_SM + 2);
        wv.expansion = 0.0_f32;
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, MUTED);
    w.inactive.bg_fill = FIELD;
    w.inactive.weak_bg_fill = FIELD;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
    w.hovered.bg_fill = Color32::from_rgb(0x22, 0x26, 0x30);
    w.hovered.weak_bg_fill = w.hovered.bg_fill;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    w.hovered.fg_stroke = Stroke::new(1.0_f32, INK);
    w.active.bg_fill = Color32::from_rgb(0x2A, 0x2F, 0x3B);
    w.active.weak_bg_fill = w.active.bg_fill;
    w.active.bg_stroke = Stroke::new(1.0_f32, BRAND);
    w.active.fg_stroke = Stroke::new(1.0_f32, INK);
    w.open = w.hovered;
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        s.interaction.tooltip_delay = 0.0_f32;
        s.spacing.item_spacing = egui::vec2(8.0_f32, 6.0_f32);
        s.spacing.button_padding = egui::vec2(12.0_f32, 6.0_f32);
        s.spacing.interact_size.y = 28.0_f32;
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.window_margin = egui::Margin::same(16);
        s.text_styles.insert(TextStyle::Body, FontId::proportional(13.0_f32));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(13.0_f32));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(11.0_f32));
        s.text_styles.insert(TextStyle::Heading, FontId::proportional(22.0_f32));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(11.0_f32));
    });
}
