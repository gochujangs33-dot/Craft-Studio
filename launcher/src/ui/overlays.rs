//! Overlays: drag-and-drop hint and toasts.

#[allow(unused_imports)]
use super::*;

impl Launcher {

    pub(super) fn drop_overlay(&self, ctx: &egui::Context) {
        let hovering: Vec<String> = ctx.input(|i| {
            i.raw.hovered_files.iter().filter_map(|f| f.path.as_ref()).map(|p| p.display().to_string()).collect()
        });
        if hovering.is_empty() && !ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            return;
        }
        let ko = self.is_ko();
        let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("drop")));
        let r = ctx.screen_rect();
        p.rect_filled(r, 0.0_f32, Color32::from_black_alpha(190));
        p.rect_filled(r.shrink(24.0_f32), R_LG, BRAND.gamma_multiply(0.06_f32));
        p.rect_stroke(r.shrink(24.0_f32), R_LG, Stroke::new(2.0_f32, BRAND.gamma_multiply(0.8_f32)), StrokeKind::Inside);
        p.text(r.center() - vec2(0.0_f32, 52.0_f32), Align2::CENTER_CENTER, "⬇", egui::FontId::proportional(34.0_f32), BRAND);
        let drop_title = if ko { "파일을 여기에 놓아 실행" } else { "Drop to open" };
        let drop_sub = if ko { "해당 확장자를 지원하는 Craft 앱으로 즉시 열립니다" } else { "The file opens in the matching Craft app" };
        p.text(r.center() - vec2(0.0_f32, 12.0_f32), Align2::CENTER_CENTER, drop_title, egui::FontId::proportional(20.0_f32), INK);
        p.text(
            r.center() + vec2(0.0_f32, 14.0_f32),
            Align2::CENTER_CENTER,
            drop_sub,
            egui::FontId::proportional(13.0_f32),
            MUTED,
        );
    }

    pub(super) fn toasts_ui(&mut self, ctx: &egui::Context) {
        self.toasts.retain(|t| t.2.elapsed() < Duration::from_secs(6));
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(Id::new("toasts"))
            .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0_f32, -40.0_f32))
            .order(Order::Tooltip)
            .interactable(false)
            .show(ctx, |ui| {
                for (msg, color, born) in &self.toasts {
                    let a = (1.0_f32 - (born.elapsed().as_secs_f32() - 5.2_f32).max(0.0_f32) / 0.8_f32).clamp(0.0_f32, 1.0_f32);
                    Frame::new()
                        .fill(PANEL.gamma_multiply(a))
                        .stroke(Stroke::new(1.0_f32, LINE_STRONG.gamma_multiply(a)))
                        .corner_radius(R_MD)
                        .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha((110.0_f32 * a) as u8) })
                        .inner_margin(Margin::symmetric(16, 11))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(8.0_f32, 8.0_f32), Sense::hover());
                                ui.painter().circle_filled(r.center(), 4.0_f32, color.gamma_multiply(a));
                                ui.label(RichText::new(msg).color(INK.gamma_multiply(a)));
                            });
                        });
                    ui.add_space(6.0_f32);
                }
            });
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}
