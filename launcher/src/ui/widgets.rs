//! Reusable widgets of the launcher design system: pills, buttons, navigation items,
//! segmented controls, badges, section headers and app tooltips.

#[allow(unused_imports)]
use super::*;

const PILL: u8 = 255;

/// Pill-shaped toggle chip. `active` = selected (brand tint), `outlined` = bordered idle state.
pub(super) fn chip(ui: &mut egui::Ui, text: &str, active: bool, outlined: bool) -> egui::Response {
    let (fg, bg, stroke) = if active {
        (INK, BRAND_SOFT, Stroke::new(1.0_f32, BRAND.gamma_multiply(0.7_f32)))
    } else if outlined {
        (MUTED, Color32::TRANSPARENT, Stroke::new(1.0_f32, LINE))
    } else {
        (MUTED, Color32::TRANSPARENT, Stroke::NONE)
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5_f32).color(fg))
            .fill(bg)
            .stroke(stroke)
            .corner_radius(PILL)
            .min_size(vec2(0.0_f32, 28.0_f32)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Filled call-to-action button in `color` (dark text on light accents, light text otherwise).
pub(super) fn primary_button(ui: &mut egui::Ui, text: &str, color: Color32, min_size: egui::Vec2) -> egui::Response {
    let luminance = 0.299 * color.r() as f32 + 0.587 * color.g() as f32 + 0.114 * color.b() as f32;
    let fg = if luminance > 150.0_f32 { BG } else { Color32::WHITE };
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0_f32).strong().color(fg))
            .fill(color)
            .stroke(Stroke::NONE)
            .corner_radius(R_MD)
            .min_size(min_size),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Quiet surface button for secondary actions.
pub(super) fn secondary_button(ui: &mut egui::Ui, text: &str, min_size: egui::Vec2) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5_f32).color(INK))
            .fill(FIELD)
            .stroke(Stroke::new(1.0_f32, LINE))
            .corner_radius(R_MD)
            .min_size(min_size),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Square icon-only button with a tooltip.
pub(super) fn icon_button(ui: &mut egui::Ui, icon: &str, tooltip: &str, active: bool) -> egui::Response {
    let (fill, stroke, fg) = if active {
        (BRAND_SOFT, Stroke::new(1.0_f32, BRAND.gamma_multiply(0.7_f32)), INK)
    } else {
        (FIELD, Stroke::new(1.0_f32, LINE), MUTED)
    };
    ui.add(
        egui::Button::new(RichText::new(icon).size(14.0_f32).color(fg))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(R_MD)
            .min_size(vec2(32.0_f32, 32.0_f32)),
    )
    .on_hover_text(tooltip)
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Full-width sidebar navigation row: icon, label, optional count badge and an active indicator.
pub(super) fn nav_item(ui: &mut egui::Ui, icon: &str, label: &str, active: bool, badge: Option<usize>) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0_f32), Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || active, 0.12_f32);
    let p = ui.painter();
    let bg = if active { BRAND_SOFT } else { lerp(Color32::TRANSPARENT, CARD_HOVER, t) };
    p.rect_filled(rect, R_MD, bg);
    if active {
        let bar = Rect::from_min_size(rect.left_top() + vec2(0.0_f32, 10.0_f32), vec2(3.0_f32, rect.height() - 20.0_f32));
        p.rect_filled(bar, 2.0_f32, BRAND);
    }
    let fg = if active { INK } else { lerp(MUTED, INK, t) };
    p.text(rect.left_center() + vec2(16.0_f32, 0.0_f32), Align2::LEFT_CENTER, icon, egui::FontId::proportional(15.0_f32), if active { BRAND } else { fg });
    p.text(rect.left_center() + vec2(44.0_f32, 0.0_f32), Align2::LEFT_CENTER, label, egui::FontId::proportional(13.5_f32), fg);
    if let Some(n) = badge {
        let txt = n.to_string();
        let w = 10.0_f32 + 7.0_f32 * txt.len() as f32;
        let r = Rect::from_center_size(rect.right_center() - vec2(12.0_f32 + w / 2.0_f32, 0.0_f32), vec2(w.max(20.0_f32), 18.0_f32));
        p.rect_filled(r, 9.0_f32, if active { BRAND } else { LINE_STRONG });
        p.text(r.center(), Align2::CENTER_CENTER, txt, egui::FontId::proportional(11.0_f32), if active { BG } else { INK });
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Segmented control (one pill track, one highlighted segment). Returns the clicked index.
pub(super) fn segmented(ui: &mut egui::Ui, labels: &[&str], selected: usize) -> Option<usize> {
    let mut clicked = None;
    Frame::new()
        .fill(FIELD)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(R_MD)
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0_f32;
            // Keep reading order left-to-right even inside a right-to-left toolbar row.
            let mut order: Vec<usize> = (0..labels.len()).collect();
            if ui.layout().main_dir() == egui::Direction::RightToLeft {
                order.reverse();
            }
            for i in order {
                let l = &labels[i];
                let on = i == selected;
                let resp = ui.add(
                    egui::Button::new(RichText::new(*l).size(12.5_f32).color(if on { INK } else { MUTED }))
                        .fill(if on { CARD_HOVER } else { Color32::TRANSPARENT })
                        .stroke(if on { Stroke::new(1.0_f32, LINE_STRONG) } else { Stroke::NONE })
                        .corner_radius(R_SM + 2)
                        .min_size(vec2(0.0_f32, 26.0_f32)),
                );
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    clicked = Some(i);
                }
            }
        });
    clicked
}

pub(super) fn link(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let r = ui.add(egui::Label::new(RichText::new(text).size(12.0_f32).color(BRAND)).sense(Sense::click()));
    if r.hovered() {
        ui.painter().line_segment(
            [r.rect.left_bottom() + vec2(0.0_f32, 1.0_f32), r.rect.right_bottom() + vec2(0.0_f32, 1.0_f32)],
            Stroke::new(1.0_f32, BRAND),
        );
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Small tinted tag (e.g. MOD, NEW, MY REPO).
pub(super) fn tag(ui: &mut egui::Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(0.16_f32))
        .corner_radius(R_SM)
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5_f32).strong().color(color));
        });
}

pub(super) fn number_badge(ui: &mut egui::Ui, n: u32, accent: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(28.0_f32, 20.0_f32), Sense::hover());
    ui.painter().rect_filled(r, R_SM, accent.gamma_multiply(0.18_f32));
    ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{n:02}"), mono(10.5_f32), accent);
}

pub(super) fn running_badge(ui: &mut egui::Ui, count: usize, accent: Color32, ko: bool) {
    let txt = if ko {
        if count > 1 { format!("실행 중 · {count}개 창") } else { "실행 중".to_string() }
    } else if count > 1 {
        format!("Running · {count}")
    } else {
        "Running".to_string()
    };
    Frame::new()
        .fill(OK.gamma_multiply(0.14_f32))
        .corner_radius(PILL)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0_f32;
                let (dot, _) = ui.allocate_exact_size(vec2(7.0_f32, 7.0_f32), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5_f32, OK);
                ui.label(RichText::new(txt).size(11.0_f32).strong().color(OK));
            });
        });
    let _ = accent;
}

pub(super) fn section_header(ui: &mut egui::Ui, title: &str, count: usize, ko: bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(15.0_f32).strong().color(INK));
        let cnt_str = if ko { format!("{count}개") } else { format!("{count}") };
        Frame::new()
            .fill(FIELD)
            .corner_radius(PILL)
            .inner_margin(Margin::symmetric(8, 1))
            .show(ui, |ui| {
                ui.label(RichText::new(cnt_str).size(11.0_f32).color(MUTED));
            });
    });
    ui.add_space(10.0_f32);
}

pub(super) fn show_app_tooltip(ui: &mut egui::Ui, e: &AppEntry, lang: &str, ko: bool) {
    let accent = hex(&e.meta.accent);
    ui.set_max_width(340.0_f32);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0_f32, 4.0_f32);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0_f32;
            let (p1, p2) = e.meta.display_parts();
            ui.label(RichText::new(&p1).size(16.0_f32).strong().color(INK));
            ui.label(RichText::new(&p2).size(16.0_f32).strong().color(accent));
            ui.add_space(8.0_f32);
            ui.label(RichText::new(e.meta.like(lang)).size(11.0_f32).color(MUTED));
        });
        ui.separator();
        ui.add_space(2.0_f32);
        ui.label(RichText::new(e.meta.description(lang)).size(12.0_f32).color(INK.gamma_multiply(0.9_f32)));
        if !e.meta.extensions.is_empty() {
            ui.add_space(6.0_f32);
            ui.horizontal_wrapped(|ui| {
                let fmt_hdr = if ko { "지원 포맷" } else { "Formats" };
                ui.label(RichText::new(fmt_hdr).size(11.0_f32).color(DIM));
                ui.label(RichText::new(format!(".{}", e.meta.extensions.join("  ."))).font(mono(10.0_f32)).color(MUTED));
            });
        }
    });
}

/// Rounded tooltip frame shared by card and table hover cards.
pub(super) fn tooltip_frame(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, LINE_STRONG))
        .corner_radius(R_MD)
        .inner_margin(Margin::same(14))
        .show(ui, add);
}
