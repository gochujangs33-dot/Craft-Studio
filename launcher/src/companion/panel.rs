//! Assistant panel rendering: embedded widget, docked per-app viewport and the chat UI.

#[allow(unused_imports)]
use super::*;

impl CompanionState {
    /// Renders the AI companion embedded directly inside the application's window layout
    #[allow(dead_code)]
    pub fn render_embedded(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        app_name: &str,
        entries: &[AppEntry],
        saves_base: &Path,
        temp_dir: &Path,
        open_action: &mut Option<(String, PathBuf)>,
    ) {
        if let Some((app_id, file)) = self.poll_response(ctx, &[], app_name) {
            *open_action = Some((app_id, file));
        }

        // Handle dropped image files
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for df in dropped {
            if let Some(p) = df.path {
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
                if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
                    self.load_image_file(ctx, &p);
                    break;
                }
            }
        }

        if self.is_minimized {
            self.render_minimized(ui, app_name, ctx);
        } else {
            self.render_full(ui, ctx, entries, saves_base, temp_dir, open_action, app_name, &[]);
        }
    }

        /// Captures the target app's current viewport via Win32 PrintWindow and attaches it to the prompt (Attach View)
    pub fn attach_current_view(&mut self, ctx: &egui::Context, target_hwnd: isize, temp_dir: &Path) -> bool {
        if let Some(rgba) = crate::apps::capture_app_viewport(target_hwnd) {
            let _ = std::fs::create_dir_all(temp_dir);
            let filename = format!("attached_view_{}.png", now_secs());
            let img_path = temp_dir.join(filename);
            let rgba_save = rgba.clone();
            let path_save = img_path.clone();
            std::thread::spawn(move || {
                let _ = rgba_save.save(&path_save);
            });

            let thumb = image::imageops::thumbnail(&rgba, 240, 240);
            let size = [thumb.width() as usize, thumb.height() as usize];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(size, thumb.as_flat_samples().as_slice());
            let tex = ctx.load_texture(format!("attached_view_{}", now_secs()), color_img, Default::default());

            self.working_image = Some(rgba.clone());
            self.working_preview = Some(tex.clone());
            self.pending_image = Some((rgba, tex, img_path));
            self.status_msg = Some("📷 현재 뷰포트 화면이 첨부되었습니다.".to_string());
            true
        } else {
            false
        }
    }

    /// Renders the SolidCraft-style native Assistant docked seamlessly at the rightmost boundary
    pub fn render_for_app(
        &mut self,
        ctx: &egui::Context,
        app_id: &str,
        app_name: &str,
        pids: &[u32],
        entries: &[AppEntry],
        saves_base: &Path,
        temp_dir: &Path,
        open_action: &mut Option<(String, PathBuf)>,
        app_info: Option<(isize, [f32; 4])>,
    ) {
        // SolidCraft has its own native built-in Assistant; Craft Anything is an AI app
        if app_id.eq_ignore_ascii_case("solidcraft") || app_id.eq_ignore_ascii_case("craft-anything") {
            return;
        }

        if let Some((app_id, file)) = self.poll_response(ctx, pids, app_name) {
            *open_action = Some((app_id, file));
        }

        if !self.is_open {
            return;
        }

        let vp_id = ViewportId::from_hash_of(format!("companion_dock_{app_id}"));
        let ppp = ctx.pixels_per_point().max(0.1);
        let tb_title = format!("{app_name} Toolbar");
        let companion_title = format!("{app_name} Assistant");

        ctx.request_repaint_after(std::time::Duration::from_millis(32));

        // `app_info` comes from the caller, which already enumerated windows this frame.
        let (target_hwnd, raw_app_rect) = match app_info {
            Some((hwnd, rect)) => (hwnd, rect),
            None => {
                crate::apps::sync_companion_window(&tb_title, 0, false, -15000, -15000, 1, 1);
                crate::apps::sync_companion_window(&companion_title, 0, false, -15000, -15000, 1, 1);
                return;
            }
        };

        let is_target_minimized = crate::apps::is_window_iconic(target_hwnd);
        if is_target_minimized {
            crate::apps::sync_companion_window(&tb_title, target_hwnd, false, -15000, -15000, 1, 1);
            crate::apps::sync_companion_window(&companion_title, target_hwnd, false, -15000, -15000, 1, 1);
            return;
        }

        // Side-by-side split docking: shrinks the target app window by 320px from the right when Assistant is open
        // so that native right-hand sidebars (e.g. PhotoCraft's Color / Properties / Layers) are never covered.
        // Automatically restores the target app window to full width when Assistant is minimized/closed.
        let dock_w_pt = 320.0_f32;
        let dock_w_px = (dock_w_pt * ppp).round() as i32;
        let (_app_rect, dock_rect) = crate::apps::apply_window_split_dock(
            target_hwnd,
            dock_w_px,
            !self.is_minimized,
            raw_app_rect,
        );

        // 1. Top toolbar overlay is completely disabled per user preference:
        // AI Assistant is invoked and toggled exclusively via the global Ctrl + Shift + A shortcut.
        crate::apps::sync_companion_window(&tb_title, target_hwnd, false, -15000, -15000, 1, 1);

        // 2. Rightmost Split-Docked Assistant Panel
        // Keep the viewport alive inside eframe even when minimized (parked offscreen at -15000,-15000)
        // so that reopening via Ctrl+Shift+A or Toolbar button is instantaneous and never dropped by winit.
        let (x, y, width, height) = if self.is_minimized {
            (-15000.0_f32, -15000.0_f32, dock_w_pt, 240.0_f32)
        } else {
            let dx = dock_rect[0] / ppp;
            let dy = dock_rect[1] / ppp;
            let dw = ((dock_rect[2] - dock_rect[0]) / ppp).max(280.0_f32);
            let dh = ((dock_rect[3] - dock_rect[1]) / ppp).max(220.0_f32);
            (dx, dy, dw, dh)
        };

        let dock_x_px = if self.is_minimized { -15000 } else { dock_rect[0].round() as i32 };
        let dock_y_px = if self.is_minimized { -15000 } else { dock_rect[1].round() as i32 };
        let dock_w_actual_px = if self.is_minimized { 320 } else { (dock_rect[2] - dock_rect[0]).round() as i32 };
        let dock_h_actual_px = if self.is_minimized { 240 } else { (dock_rect[3] - dock_rect[1]).round() as i32 };

        let builder = ViewportBuilder::default()
            .with_title(companion_title.clone())
            .with_inner_size([width, height])
            .with_min_inner_size([280.0_f32, 200.0_f32])
            .with_max_inner_size([width, 3000.0_f32])
            .with_resizable(false)
            .with_visible(true)
            .with_decorations(false)
            .with_transparent(false)
            .with_position([x, y]);

        ctx.show_viewport_immediate(vp_id, builder, |ctx, _class| {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
            if self.last_dock_pos != Some([x, y]) {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
                self.last_dock_pos = Some([x, y]);
            }
            if self.last_dock_size != Some([width, height]) {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(width, height)));
                self.last_dock_size = Some([width, height]);
            }

            crate::apps::sync_companion_window(
                &companion_title,
                target_hwnd,
                true,
                dock_x_px,
                dock_y_px,
                dock_w_actual_px,
                dock_h_actual_px,
            );

            if self.is_minimized {
                return;
            }

            // Handle drag-and-drop files
            let dropped = ctx.input(|i| i.raw.dropped_files.clone());
            for df in dropped {
                if let Some(p) = df.path {
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
                    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
                        self.load_image_file(ctx, &p);
                        break;
                    }
                }
            }

            // SolidCraft native dark palette (#18181B / #1E2028 background, #2B2E3B border)
            let bg_color = Color32::from_rgb(0x18, 0x18, 0x1B);
            let border_color = Color32::from_rgb(0x27, 0x27, 0x2A);

            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(bg_color)
                        .stroke(Stroke::new(1.0_f32, border_color))
                        .corner_radius(0.0_f32)
                        .inner_margin(Margin { left: 0, right: 0, top: 0, bottom: 6 }),
                )
                .show(ctx, |ui| {
                    self.render_solidcraft_acp_panel(ui, ctx, entries, saves_base, temp_dir, open_action, app_name, pids, target_hwnd);
                });
        });
    }

    #[allow(dead_code)]
    fn render_minimized(&mut self, ui: &mut Ui, app_name: &str, _ctx: &egui::Context) {
        let _ = (ui, app_name);
    }

    fn render_full(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        entries: &[AppEntry],
        saves_base: &Path,
        temp_dir: &Path,
        open_action: &mut Option<(String, PathBuf)>,
        app_name: &str,
        pids: &[u32],
    ) {
        self.render_solidcraft_acp_panel(ui, ctx, entries, saves_base, temp_dir, open_action, app_name, pids, 0);
    }

    /// Renders the 100% SolidCraft-native Assistant UI panel (ACP standard specification)
    fn render_solidcraft_acp_panel(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        _entries: &[AppEntry],
        saves_base: &Path,
        temp_dir: &Path,
        open_action: &mut Option<(String, PathBuf)>,
        app_name: &str,
        _pids: &[u32],
        target_hwnd: isize,
    ) {
        let header_bg = Color32::from_rgb(0x18, 0x18, 0x1B);
        let border_stroke = Color32::from_rgb(0x27, 0x27, 0x2A);
        let accent_blue = Color32::from_rgb(0x25, 0x63, 0xEB); // SolidCraft Primary Blue

        // -------------------------------------------------------------
        // 1. [상단 헤더 바] Top Header Bar
        // -------------------------------------------------------------
        Frame::new()
            .fill(header_bg)
            .stroke(Stroke::new(1.0_f32, border_stroke))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Left: Sidebar icon (drawn via painter so no missing font glyph) + Assistant Title + Status
                    let (icon_rect, _) = ui.allocate_exact_size(vec2(14.0_f32, 12.0_f32), egui::Sense::hover());
                    let stroke_col = Color32::from_rgb(0xA1, 0xA1, 0xAA);
                    ui.painter().rect_stroke(icon_rect, 2.0_f32, Stroke::new(1.2_f32, stroke_col), egui::StrokeKind::Inside);
                    let div_x = icon_rect.left() + 5.0_f32;
                    ui.painter().line_segment(
                        [egui::pos2(div_x, icon_rect.top()), egui::pos2(div_x, icon_rect.bottom())],
                        Stroke::new(1.2_f32, stroke_col),
                    );
                    ui.add_space(3.0_f32);
                    ui.label(RichText::new("Assistant").strong().size(13.0_f32).color(Color32::WHITE));
                    ui.add_space(4.0_f32);

                    let status_txt = if self.is_connected {
                        format!("● {}", self.selected_agent)
                    } else {
                        "Not connected".to_string()
                    };
                    let status_col = if self.is_connected {
                        Color32::from_rgb(0x4A, 0xDE, 0x80)
                    } else {
                        Color32::from_rgb(0x71, 0x71, 0x7A)
                    };
                    ui.label(RichText::new(status_txt).size(11.0_f32).color(status_col));

                    // Right: Actions (+ / ⚙ / — / ✕)
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("✕").size(11.5_f32).color(Color32::from_rgb(0xA1, 0xA1, 0xAA))).frame(false))
                            .on_hover_text("Close Assistant (Ctrl+Shift+A)")
                            .clicked()
                        {
                            self.is_minimized = true;
                        }

                        if ui.add(egui::Button::new(RichText::new("—").size(11.5_f32).color(Color32::from_rgb(0xA1, 0xA1, 0xAA))).frame(false))
                            .on_hover_text("Minimize")
                            .clicked()
                        {
                            self.is_minimized = true;
                        }

                        let gear_col = if self.show_settings_panel { accent_blue } else { Color32::from_rgb(0xA1, 0xA1, 0xAA) };
                        if ui.add(egui::Button::new(RichText::new("⚙").size(12.0_f32).color(gear_col)).frame(false))
                            .on_hover_text("Preferences > AI")
                            .clicked()
                        {
                            self.show_settings_panel = !self.show_settings_panel;
                        }

                        if ui.add(egui::Button::new(RichText::new("+").size(13.0_f32).color(Color32::from_rgb(0xA1, 0xA1, 0xAA))).frame(false))
                            .on_hover_text("New conversation")
                            .clicked()
                        {
                            self.messages.clear();
                            self.pending_image = None;
                            self.working_image = None;
                            self.working_preview = None;
                            self.status_msg = Some("새 대화 세션이 시작되었습니다.".to_string());
                        }
                    });
                });
            });

        // -------------------------------------------------------------
        // 2. [에이전트 연결 컨트롤 섹션] Agent Connection Controls
        // -------------------------------------------------------------
        Frame::new()
            .fill(Color32::from_rgb(0x14, 0x14, 0x17))
            .stroke(Stroke::new(1.0_f32, border_stroke))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    // Dropdown combo
                    let combo_w = ui.available_width();
                    egui::ComboBox::from_id_salt("acp_agent_select")
                        .selected_text(RichText::new(&self.selected_agent).size(12.0_f32).color(Color32::WHITE))
                        .width(combo_w - 8.0_f32)
                        .show_ui(ui, |ui| {
                            for agent in &["No agent found", "Claude Code", "Codex", "Google Antigravity", "OpenCode", "xAI Grok"] {
                                if ui.selectable_value(&mut self.selected_agent, agent.to_string(), *agent).clicked() {
                                    if *agent != "No agent found" {
                                        self.show_acp_install_guide = false;
                                    }
                                }
                            }
                        });

                    ui.add_space(6.0_f32);

                    // Connect / Disconnect button
                    let btn_txt = if self.is_connected { "Disconnect" } else { "Connect" };
                    let btn_bg = if self.is_connected { Color32::from_rgb(0x37, 0x41, 0x51) } else { accent_blue };
                    let connect_btn = ui.add_sized(
                        [ui.available_width(), 26.0_f32],
                        egui::Button::new(RichText::new(btn_txt).strong().size(12.0_f32).color(Color32::WHITE)).fill(btn_bg),
                    );
                    if connect_btn.clicked() {
                        if self.is_connected {
                            self.is_connected = false;
                            self.status_msg = Some("에이전트 연결이 해제되었습니다.".to_string());
                        } else {
                            if self.selected_agent == "No agent found" {
                                self.selected_agent = "Google Antigravity".to_string();
                            }
                            self.is_connected = true;
                            self.show_acp_install_guide = false;
                            self.status_msg = Some(format!("{} 에이전트에 연결되었습니다.", self.selected_agent));
                        }
                    }

                    ui.add_space(6.0_f32);

                    // Row: Agent label + Add agent... + Refresh
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Agent").size(11.0_f32).color(Color32::from_rgb(0x71, 0x71, 0x7A)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(egui::Button::new(RichText::new("Refresh").size(11.0_f32).color(Color32::from_rgb(0x93, 0xC5, 0xFD))).frame(false))
                                .on_hover_text("Refresh installed agents")
                                .clicked()
                            {
                                self.status_msg = Some("에이전트 목록을 새로고침했습니다.".to_string());
                            }
                            ui.add_space(4.0_f32);
                            if ui.add(egui::Button::new(RichText::new("Add agent...").size(11.0_f32).color(Color32::from_rgb(0x93, 0xC5, 0xFD))).frame(false))
                                .on_hover_text("Add custom agent")
                                .clicked()
                            {
                                self.show_settings_panel = true;
                            }
                        });
                    });

                    // Collapsible ACP agent install guide
                    if !self.is_connected {
                        ui.add_space(6.0_f32);
                        let guide_lbl = if self.show_acp_install_guide {
                            "▼ NO CODING AGENT FOUND. INSTALL ONE OF THESE:"
                        } else {
                            "▶ NO CODING AGENT FOUND. INSTALL ONE OF THESE:"
                        };
                        if ui.add(egui::Button::new(RichText::new(guide_lbl).font(egui::FontId::monospace(9.5_f32)).color(Color32::from_rgb(0xA1, 0xA1, 0xAA))).frame(false)).clicked() {
                            self.show_acp_install_guide = !self.show_acp_install_guide;
                        }

                        if self.show_acp_install_guide {
                            ui.add_space(4.0_f32);
                            let acp_items = [
                                ("Claude Code", "npm install -g @agentclientprotocol/claude-agent-acp"),
                                ("Codex", "npm install -g @agentclientprotocol/codex-acp"),
                                ("Google Antigravity", "download the Antigravity ACP server for your system (see agentclientprotocol.com/registry), unzip it and put agy_acp_server.exe on your PATH"),
                                ("OpenCode", "npm install -g opencode-ai"),
                                ("xAI Grok", "npm install -g @agentclientprotocol/grok-acp"),
                            ];

                            for (agent_name, cmd) in acp_items {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(agent_name).size(11.0_f32).strong().color(Color32::from_rgb(0xE4, 0xE4, 0xE7)));
                                    if ui.add(egui::Button::new(RichText::new("Copy").size(10.0_f32).color(Color32::from_rgb(0x60, 0xA5, 0xFA))).frame(false)).clicked() {
                                        Self::copy_text_to_clipboard(cmd);
                                        self.status_msg = Some(format!("{agent_name} 설치 명령어가 복사되었습니다."));
                                    }
                                });
                                ui.label(RichText::new(cmd).font(egui::FontId::monospace(9.0_f32)).color(Color32::from_rgb(0x71, 0x71, 0x7A)));
                                ui.add_space(3.0_f32);
                            }
                        }
                    }
                });
            });

        // Preferences panel view
        if self.show_settings_panel {
            Frame::new()
                .fill(Color32::from_rgb(0x18, 0x1A, 0x22))
                .stroke(Stroke::new(1.0_f32, border_stroke))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Preferences > AI").strong().size(11.5_f32).color(Color32::WHITE));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Done").clicked() {
                                    self.show_settings_panel = false;
                                }
                            });
                        });
                        ui.add_space(4.0_f32);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Agent Provider:").size(10.5_f32).color(TEXT_MUTED));
                            egui::ComboBox::from_id_salt("pref_provider_select")
                                .selected_text(self.provider.label())
                                .width(160.0_f32)
                                .show_ui(ui, |ui| {
                                    if ui.selectable_value(&mut self.provider, AiProvider::Gemini, "Google Gemini").clicked() {
                                        self.model_name = "gemini-2.5-flash".to_string();
                                        self.base_url = "https://generativelanguage.googleapis.com".to_string();
                                    }
                                    if ui.selectable_value(&mut self.provider, AiProvider::Claude, "Anthropic Claude").clicked() {
                                        self.model_name = "claude-sonnet-4-20250514".to_string();
                                        self.base_url = "https://api.anthropic.com".to_string();
                                    }
                                    if ui.selectable_value(&mut self.provider, AiProvider::OpenAi, "OpenAI / 호환 API").clicked() {
                                        self.model_name = "gpt-4o".to_string();
                                        self.base_url = "https://api.openai.com/v1".to_string();
                                    }
                                    if ui.selectable_value(&mut self.provider, AiProvider::Ollama, "Ollama (로컬)").clicked() {
                                        self.model_name = "llama3.2".to_string();
                                        self.base_url = "http://127.0.0.1:11434".to_string();
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Model: ").size(10.5_f32).color(TEXT_MUTED));
                            ui.add(egui::TextEdit::singleline(&mut self.model_name).desired_width(170.0_f32));
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Base URL:").size(10.5_f32).color(TEXT_MUTED));
                            ui.add(egui::TextEdit::singleline(&mut self.base_url).desired_width(170.0_f32));
                        });
                        if self.provider != AiProvider::Ollama {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("API Key: ").size(10.5_f32).color(TEXT_MUTED));
                                ui.add(egui::TextEdit::singleline(&mut self.api_key).password(true).desired_width(170.0_f32));
                            });
                        }
                        ui.checkbox(&mut self.require_approval, RichText::new("Require approval before applying edits").size(10.5_f32));
                    });
                });
        }

        // -------------------------------------------------------------
        // 3. [중앙 영역] Center Area (Empty State or Conversation History)
        // -------------------------------------------------------------
        let input_area_height = 118.0_f32;
        let middle_height = (ui.available_height() - input_area_height).max(100.0_f32);

        let mut do_restore: Option<(PathBuf, PathBuf)> = None;

        ScrollArea::vertical()
            .max_height(middle_height)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if !self.is_connected && self.messages.is_empty() {
                    // --- SolidCraft Native Empty State View ---
                    ui.add_space(28.0_f32);
                    ui.vertical_centered(|ui| {
                        // Blue chat bubble icon
                        Frame::new()
                            .fill(Color32::from_rgb(0x1D, 0x4E, 0xD8))
                            .corner_radius(20.0_f32)
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.label(RichText::new("💬").size(20.0_f32).color(Color32::WHITE));
                            });

                        ui.add_space(10.0_f32);
                        ui.label(RichText::new("Set up an assistant").strong().size(15.0_f32).color(Color32::WHITE));
                        ui.add_space(6.0_f32);

                        let desc = format!("{app_name} talks to a coding agent installed on this computer. Pick one in Preferences > AI.");
                        ui.label(RichText::new(desc).size(11.0_f32).color(Color32::from_rgb(0x94, 0xA3, 0xB8)));
                        ui.add_space(14.0_f32);

                        if ui.add_sized(
                            [140.0_f32, 28.0_f32],
                            egui::Button::new(RichText::new("Open Preferences").strong().size(11.5_f32).color(Color32::WHITE))
                                .fill(accent_blue)
                                .corner_radius(4.0_f32),
                        ).clicked() {
                            self.show_settings_panel = true;
                        }
                    });
                } else {
                    // --- Conversation Messages View ---
                    ui.spacing_mut().item_spacing.y = 8.0_f32;

                    // Approval request banner
                    let mut approval_action: Option<bool> = None;
                    if let Some(ref pending) = self.pending_approval {
                        let pending_label = pending.label.clone();
                        Frame::new()
                            .fill(Color32::from_rgb(0x27, 0x20, 0x12))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xF5, 0x9E, 0x0B)))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(format!("⏳ Allow the agent to do this? ({pending_label})")).strong().size(11.0_f32).color(Color32::from_rgb(0xFB, 0xBF, 0x24)));
                                    ui.add_space(4.0_f32);
                                    ui.horizontal(|ui| {
                                        if ui.button(RichText::new("Allow").size(10.5_f32).strong().color(Color32::from_rgb(0x4A, 0xDE, 0x80))).clicked() {
                                            approval_action = Some(true);
                                        }
                                        if ui.button(RichText::new("Deny").size(10.5_f32).color(Color32::from_rgb(0xF8, 0x71, 0x71))).clicked() {
                                            approval_action = Some(false);
                                        }
                                    });
                                });
                            });
                    }
                    if let Some(allow) = approval_action {
                        if allow {
                            if let Some(act) = self.pending_approval.take() {
                                if !live_open_via_rpc(&act.app_id, &act.file_path) {
                                    *open_action = Some((act.app_id, act.file_path));
                                }
                            }
                        } else {
                            self.pending_approval = None;
                        }
                    }

                    for msg in &self.messages {
                        match msg.role {
                            Role::User => {
                                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                    Frame::new()
                                        .fill(Color32::from_rgb(0x1E, 0x29, 0x3B))
                                        .corner_radius(6.0_f32)
                                        .inner_margin(Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_max_width(260.0_f32);
                                            ui.vertical(|ui| {
                                                if let Some(tex) = &msg.image_preview {
                                                    ui.image((tex.id(), vec2(100.0_f32, 75.0_f32)));
                                                    ui.add_space(4.0_f32);
                                                }
                                                ui.label(RichText::new(&msg.text).color(Color32::WHITE).size(12.0_f32));
                                            });
                                        });
                                });
                            }
                            Role::Assistant => {
                                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                                    Frame::new()
                                        .fill(Color32::from_rgb(0x18, 0x18, 0x1E))
                                        .stroke(Stroke::new(1.0_f32, border_stroke))
                                        .corner_radius(6.0_f32)
                                        .inner_margin(Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_max_width(280.0_f32);
                                            ui.vertical(|ui| {
                                                ui.label(RichText::new(&msg.text).color(Color32::from_rgb(0xEE, 0xEE, 0xF2)).size(12.0_f32));

                                                if let Some(action) = &msg.action_result {
                                                    ui.add_space(6.0_f32);
                                                    ui.horizontal(|ui| {
                                                        ui.label(RichText::new(format!("⚡ {}", action.label)).font(egui::FontId::monospace(10.0_f32)).color(Color32::from_rgb(0x4A, 0xDE, 0x80)));

                                                        // One-click Undo
                                                        if let Some(orig) = &action.original_path {
                                                            if orig.exists() {
                                                                if ui.button(RichText::new("↩ Undo").size(10.0_f32).color(Color32::from_rgb(0xFB, 0xBF, 0x24))).on_hover_text("이 메시지에서 에이전트가 바꾼 모든 것을 한 번에 실행 취소").clicked() {
                                                                    do_restore = Some((orig.clone(), action.file_path.clone()));
                                                                }
                                                            }
                                                        }
                                                    });
                                                }
                                            });
                                        });
                                });
                            }
                            Role::System => {
                                ui.label(RichText::new(&msg.text).font(egui::FontId::monospace(9.5_f32)).color(TEXT_MUTED));
                            }
                        }
                    }

                    if self.is_busy {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new("Agent working...").font(egui::FontId::monospace(10.5_f32)).color(TEXT_MUTED));
                        });
                    }
                }
            });

        if let Some((backup, target)) = do_restore {
            if let Ok(orig_dyn) = image::open(&backup) {
                let rgba = orig_dyn.to_rgba8();
                if rgba.save(&target).is_ok() {
                    photocraft_live_reload_document(&target);
                    self.status_msg = Some("↩ 실행 취소 완료: 이전 상태로 원복되었습니다.".to_string());
                }
            }
        }

        ui.add_space(4.0_f32);

        // -------------------------------------------------------------
        // 4. [하단 프롬프트 입력 박스] SolidCraft 2-stage/3-stage Composer
        // -------------------------------------------------------------
        let mut send_triggered = false;

        Frame::new()
            .fill(Color32::from_rgb(0x13, 0x14, 0x18))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x27, 0x2A, 0x34)))
            .corner_radius(8.0_f32)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    // 1단 (상단): Multi-line text edit
                    let hint = match app_name.to_lowercase().as_str() {
                        "photocraft" => "Ask the agent to edit the image...",
                        "wordcraft" => "Ask the agent to edit the document...",
                        _ => "Ask the agent to change the design...",
                    };
                    let text_resp = ui.add(
                        egui::TextEdit::multiline(&mut self.input_text)
                            .hint_text(hint)
                            .frame(false)
                            .desired_rows(2)
                            .desired_width(ui.available_width()),
                    );

                    ui.add_space(4.0_f32);

                    // 2단 (중간): + button, Edits ▾ dropdown, circular send button ↑
                    ui.horizontal(|ui| {
                        // + attach button
                        if ui.add(egui::Button::new(RichText::new("+").size(13.0_f32).color(Color32::from_rgb(0xA1, 0xA1, 0xAA))).frame(false))
                            .on_hover_text("Attach file or image")
                            .clicked()
                        {
                            if target_hwnd != 0 {
                                self.attach_current_view(ctx, target_hwnd, temp_dir);
                            }
                        }

                        // Edits dropdown
                        egui::ComboBox::from_id_salt("composer_edit_mode")
                            .selected_text(RichText::new(&self.edit_mode).size(10.5_f32).color(Color32::from_rgb(0xD4, 0xD4, 0xD8)))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.edit_mode, "Edits".to_string(), "Edits");
                                ui.selectable_value(&mut self.edit_mode, "Questions".to_string(), "Questions");
                                ui.selectable_value(&mut self.edit_mode, "Planning".to_string(), "Planning");
                            });

                        // Right: Circular send button ↑ (or ■ stop button when busy)
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.is_busy {
                                if ui.add(egui::Button::new(RichText::new("■").size(12.0_f32).color(Color32::from_rgb(0xEF, 0x44, 0x44))).frame(false))
                                    .on_hover_text("Stop agent")
                                    .clicked()
                                {
                                    self.is_busy = false;
                                }
                            } else {
                                let has_text = !self.input_text.trim().is_empty();
                                let send_bg = if has_text { accent_blue } else { Color32::from_rgb(0x37, 0x41, 0x51) };
                                let send_btn = ui.add(
                                    egui::Button::new(RichText::new("↑").strong().size(13.0_f32).color(Color32::WHITE))
                                        .fill(send_bg)
                                        .corner_radius(12.0_f32),
                                );
                                if send_btn.clicked() {
                                    send_triggered = true;
                                }
                            }
                        });
                    });

                    ui.add_space(2.0_f32);
                    ui.separator();
                    ui.add_space(2.0_f32);

                    // 3단 (하단 컨텍스트 바): Checkbox [Attach view], [Attach selection], and badge [Full context]
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.attach_view, RichText::new("Attach view").size(10.0_f32).color(Color32::from_rgb(0xA1, 0xA1, 0xAA)))
                            .on_hover_text("Send a picture of the current view with the message");
                        ui.checkbox(&mut self.attach_selection, RichText::new("Attach selection").size(10.0_f32).color(Color32::from_rgb(0x71, 0x71, 0x7A)))
                            .on_hover_text("Send selected elements/layers with the message");

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            Frame::new()
                                .fill(Color32::from_rgb(0x1F, 0x24, 0x30))
                                .corner_radius(3.0_f32)
                                .inner_margin(Margin::symmetric(4, 1))
                                .show(ui, |ui| {
                                    ui.label(RichText::new("Full context").font(egui::FontId::monospace(8.5_f32)).color(Color32::from_rgb(0x94, 0xA3, 0xB8)));
                                });
                        });
                    });

                    // Send on Enter (when not holding Shift)
                    if text_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift) {
                        send_triggered = true;
                    }
                });
            });

        // Trigger send
        if send_triggered && !self.is_busy && (!self.input_text.trim().is_empty() || self.pending_image.is_some()) {
            if self.attach_view && self.pending_image.is_none() && target_hwnd != 0 {
                self.attach_current_view(ctx, target_hwnd, temp_dir);
            }
            if !self.is_connected {
                self.is_connected = true;
                if self.selected_agent == "No agent found" {
                    self.selected_agent = "Google Antigravity".to_string();
                }
            }
            self.send(saves_base);
        }
    }
}
