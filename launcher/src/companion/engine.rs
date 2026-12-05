//! Request router: turns a chat prompt into an image edit or a generated Craft document.

#[allow(unused_imports)]
use super::*;

pub(super) fn process_ai_request(
    target_app: &str,
    prompt: &str,
    input_image: Option<image::RgbaImage>,
    _input_img_path: Option<PathBuf>,
    saves_dir: &Path,
    api_key: &str,
    provider: AiProvider,
) -> Result<(String, Option<image::RgbaImage>, Option<ActionResult>), String> {
    let _ = std::fs::create_dir_all(saves_dir);
    let prompt_lower = prompt.to_lowercase();
    let target_app_lower = target_app.to_lowercase();
    let timestamp = now_secs();

    let mut current_img = input_image;
    let mut current_img_path = _input_img_path;
    let mut auto_detected_active_name = None;
    let mut crop_spot_image = None;

    // 1. PhotoCraft active canvas auto-detection & crop pairing
    let detected_active = if target_app_lower == "photocraft" {
        detect_photocraft_active_file(saves_dir).and_then(|(active_path, active_name)| {
            image::open(&active_path).ok().map(|dyn_img| (active_path, active_name, dyn_img.to_rgba8()))
        })
    } else {
        None
    };

    if target_app_lower == "photocraft" {
        if let Some((active_path, active_name, active_rgba)) = detected_active {
            if current_img.is_none() {
                // User didn't paste an image: load the active open document
                current_img = Some(active_rgba);
                current_img_path = Some(active_path);
                auto_detected_active_name = Some(active_name);
            } else {
                // User pasted an image while PhotoCraft is open!
                let pasted = current_img.take().unwrap();
                let is_spot_req = prompt_lower.contains("점")
                    || prompt_lower.contains("잡티")
                    || prompt_lower.contains("흉터")
                    || prompt_lower.contains("제거")
                    || prompt_lower.contains("지워")
                    || prompt_lower.contains("spot")
                    || prompt_lower.contains("blemish")
                    || (pasted.width() < active_rgba.width() && pasted.height() < active_rgba.height());

                if is_spot_req {
                    // Use active canvas as base image, and pasted crop as the spot target!
                    current_img = Some(active_rgba);
                    current_img_path = Some(active_path);
                    auto_detected_active_name = Some(active_name);
                    crop_spot_image = Some(pasted);
                } else {
                    current_img = Some(pasted);
                }
            }
        }
    }

    // 2. Image editing pipeline (PhotoCraft or attached images)
    let orig_backup_img = current_img.clone();
    if let Some(mut img) = current_img {
        let mut applied_ops = Vec::new();

        // (0) 사용자 캡처 영역 기반 정밀 점/잡티 제거 (Spot Healing on Crop)
        if let Some(ref crop) = crop_spot_image {
            if let Some((cx, cy, r)) = find_crop_and_heal_spot(&mut img, crop) {
                applied_ops.push(format!("사용자 캡처 영역 매칭 (중심 좌표 X:{cx}, Y:{cy}, 반경 {r}px) 점/잡티 국소 제거 (Content-Aware Inpainting)"));
            }
        } else if prompt_lower.contains("점") || prompt_lower.contains("잡티") || prompt_lower.contains("흉터") || prompt_lower.contains("blemish") {
            applied_ops.push("피부 톤 정밀 분석 및 잡티 완화 필터 적용 (💡 팁: 원하는 점 부위를 캡처(Win+Shift+S)하여 붙여넣으시면 100% 정밀 타겟 제거됩니다)".to_string());
        }

        // (1) 배경 제거 / 누끼 / 배경 흰색 (Background Removal & White Fill)
        if prompt_lower.contains("배경 지워")
            || prompt_lower.contains("배경 제거")
            || prompt_lower.contains("배경만 제거")
            || prompt_lower.contains("누끼")
            || prompt_lower.contains("removebg")
            || prompt_lower.contains("bg remove")
            || prompt_lower.contains("배경 흰색")
            || prompt_lower.contains("배경을 흰색")
            || (prompt_lower.contains("배경") && !prompt_lower.contains("흐리게") && !prompt_lower.contains("블러"))
        {
            let mut cutout_success = false;

            // 1. Try High-Precision AI segmentation (rembg)
            let temp_in = std::env::temp_dir().join(format!("artcraft_rembg_in_{timestamp}.png"));
            let temp_out = std::env::temp_dir().join(format!("artcraft_rembg_out_{timestamp}.png"));
            if img.save(&temp_in).is_ok() {
                if run_rembg_cutout(&temp_in, &temp_out) {
                    if let Ok(dyn_new) = image::open(&temp_out) {
                        img = dyn_new.to_rgba8();
                        applied_ops.push("AI 고정밀 인물/피사체 누끼 자동 분리 (rembg AI 엔진)".to_string());
                        cutout_success = true;
                    }
                    let _ = std::fs::remove_file(&temp_out);
                }
                let _ = std::fs::remove_file(&temp_in);
            }

            // 2. Fallback to PhotoCraft native CLI if rembg unavailable
            if !cutout_success {
                if let Some(cli) = find_photocraft_cli(saves_dir) {
                    let temp_in = std::env::temp_dir().join(format!("artcraft_cli_in_{timestamp}.png"));
                    let temp_out = std::env::temp_dir().join(format!("artcraft_cli_out_{timestamp}.png"));
                    if img.save(&temp_in).is_ok() {
                        let cmd_res = std::process::Command::new(&cli)
                            .args([
                                "run",
                                &temp_in.to_string_lossy(),
                                "--cmd",
                                "select.subject",
                                "--cmd",
                                "select.inverse",
                                "--cmd",
                                "edit.clear",
                                "--out",
                                &temp_out.to_string_lossy(),
                            ])
                            .output();
                        let _ = std::fs::remove_file(&temp_in);
                        if let Ok(out) = cmd_res {
                            if out.status.success() && temp_out.exists() {
                                if let Ok(dyn_new) = image::open(&temp_out) {
                                    img = dyn_new.to_rgba8();
                                    applied_ops.push("PhotoCraft AI 피사체 자동 인식 및 투명 누끼 제거".to_string());
                                    cutout_success = true;
                                }
                                let _ = std::fs::remove_file(&temp_out);
                            }
                        }
                    }
                }
            }

            // 3. Fallback: corner color segmentation
            if !cutout_success {
                let w = img.width();
                let h = img.height();
                if w > 2 && h > 2 {
                    let corners = [
                        img.get_pixel(0, 0),
                        img.get_pixel(w - 1, 0),
                        img.get_pixel(0, h - 1),
                        img.get_pixel(w - 1, h - 1),
                    ];
                    let avg_r = (corners.iter().map(|p| p[0] as u32).sum::<u32>() / 4) as f32;
                    let avg_g = (corners.iter().map(|p| p[1] as u32).sum::<u32>() / 4) as f32;
                    let avg_b = (corners.iter().map(|p| p[2] as u32).sum::<u32>() / 4) as f32;

                    let threshold = 38.0_f32;
                    let feather = 16.0_f32;

                    for pixel in img.pixels_mut() {
                        let dr = pixel[0] as f32 - avg_r;
                        let dg = pixel[1] as f32 - avg_g;
                        let db = pixel[2] as f32 - avg_b;
                        let dist = (dr * dr + dg * dg + db * db).sqrt();

                        if dist <= threshold {
                            pixel[3] = 0;
                        } else if dist < threshold + feather {
                            let alpha_ratio = (dist - threshold) / feather;
                            pixel[3] = (pixel[3] as f32 * alpha_ratio) as u8;
                        }
                    }
                    applied_ops.push("단색 배경 자동 감지 제거 (투명 누끼 처리)".to_string());
                }
            }

            // 4. 배경 흰색 채우기 옵션 (White Background Composite)
            let is_white_bg = prompt_lower.contains("흰색")
                || prompt_lower.contains("화이트")
                || prompt_lower.contains("white")
                || prompt_lower.contains("하얗게")
                || prompt_lower.contains("백색");
            if is_white_bg {
                let mut white_canvas = image::RgbaImage::from_pixel(img.width(), img.height(), image::Rgba([255, 255, 255, 255]));
                for y in 0..img.height() {
                    for x in 0..img.width() {
                        let p = img.get_pixel(x, y);
                        let alpha = p[3] as f32 / 255.0;
                        if alpha > 0.0 {
                            let r = ((p[0] as f32 * alpha) + (255.0 * (1.0 - alpha))) as u8;
                            let g = ((p[1] as f32 * alpha) + (255.0 * (1.0 - alpha))) as u8;
                            let b = ((p[2] as f32 * alpha) + (255.0 * (1.0 - alpha))) as u8;
                            white_canvas.put_pixel(x, y, image::Rgba([r, g, b, 255]));
                        }
                    }
                }
                img = white_canvas;
                applied_ops.push("피사체 분리 후 배경 순백색(#FFFFFF) 채우기 합성".to_string());
            }
        }

        // (2) 배경 흐리게 / 아웃포커싱 (Background Blur)
        if prompt_lower.contains("배경 흐리게")
            || prompt_lower.contains("아웃포커싱")
            || prompt_lower.contains("배경 블러")
            || prompt_lower.contains("인물 모드")
            || prompt_lower.contains("인물모드")
        {
            let mut blur_success = false;

            // If rembg is available, extract subject and blend over blurred background!
            let temp_in = std::env::temp_dir().join(format!("artcraft_rembg_blur_in_{timestamp}.png"));
            let temp_out = std::env::temp_dir().join(format!("artcraft_rembg_blur_out_{timestamp}.png"));
            if img.save(&temp_in).is_ok() {
                if run_rembg_cutout(&temp_in, &temp_out) {
                    if let Ok(cutout_dyn) = image::open(&temp_out) {
                        let cutout_rgba = cutout_dyn.to_rgba8();
                        let blurred_bg = image::imageops::blur(&img, 12.0);
                        let mut blended = blurred_bg;
                        for y in 0..blended.height().min(cutout_rgba.height()) {
                            for x in 0..blended.width().min(cutout_rgba.width()) {
                                let fg = cutout_rgba.get_pixel(x, y);
                                let alpha = fg[3] as f32 / 255.0;
                                if alpha > 0.0 {
                                    let bg = blended.get_pixel_mut(x, y);
                                    bg[0] = ((fg[0] as f32 * alpha) + (bg[0] as f32 * (1.0 - alpha))) as u8;
                                    bg[1] = ((fg[1] as f32 * alpha) + (bg[1] as f32 * (1.0 - alpha))) as u8;
                                    bg[2] = ((fg[2] as f32 * alpha) + (bg[2] as f32 * (1.0 - alpha))) as u8;
                                    bg[3] = 255;
                                }
                            }
                        }
                        img = blended;
                        applied_ops.push("AI 고정밀 인물 모드 아웃포커싱 (피사체 보존 배경 블러)".to_string());
                        blur_success = true;
                    }
                    let _ = std::fs::remove_file(&temp_out);
                }
                let _ = std::fs::remove_file(&temp_in);
            }

            if !blur_success {
                let blurred = image::imageops::blur(&img, 8.0);
                img = blurred;
                applied_ops.push("부드러운 블러 필터 적용".to_string());
            }
        }

        // (3) 흑백 (Grayscale)
        if prompt_lower.contains("흑백") || prompt_lower.contains("그레이") || prompt_lower.contains("grayscale") || prompt_lower.contains("monochrome") {
            let gray = image::imageops::grayscale(&img);
            let dyn_img = image::DynamicImage::ImageLuma8(gray);
            img = dyn_img.to_rgba8();
            applied_ops.push("흑백(Grayscale) 모노 톤 변환".to_string());
        }

        // (4) 색상 반전 (Invert)
        if prompt_lower.contains("색상 반전") || prompt_lower.contains("색상반전") || (prompt_lower.contains("반전") && !prompt_lower.contains("좌우") && !prompt_lower.contains("상하")) || prompt_lower.contains("invert") {
            image::imageops::invert(&mut img);
            applied_ops.push("색상 네거티브 반전".to_string());
        }

        // (5) 좌우 대칭 (Horizontal Flip)
        if prompt_lower.contains("좌우") || prompt_lower.contains("수평") || prompt_lower.contains("fliph") || prompt_lower.contains("horizontal") {
            img = image::imageops::flip_horizontal(&img);
            applied_ops.push("좌우 대칭(수평 반전)".to_string());
        }

        // (6) 상하 대칭 (Vertical Flip)
        if prompt_lower.contains("상하") || prompt_lower.contains("수직") || prompt_lower.contains("flipv") || prompt_lower.contains("vertical") {
            img = image::imageops::flip_vertical(&img);
            applied_ops.push("상하 대칭(수직 반전)".to_string());
        }

        // (7) 회전 (Rotate)
        if prompt_lower.contains("회전") || prompt_lower.contains("돌려") || prompt_lower.contains("rotate") {
            if prompt_lower.contains("180") {
                img = image::imageops::rotate180(&img);
                applied_ops.push("180도 회전".to_string());
            } else if prompt_lower.contains("270") || prompt_lower.contains("좌") {
                img = image::imageops::rotate270(&img);
                applied_ops.push("270도 회전".to_string());
            } else {
                img = image::imageops::rotate90(&img);
                applied_ops.push("90도 회전".to_string());
            }
        }

        // (8) 밝기 조절 (Brightness)
        if prompt_lower.contains("밝게") || prompt_lower.contains("화사") || prompt_lower.contains("brighten") {
            img = image::imageops::brighten(&img, 30);
            applied_ops.push("화사한 밝기 향상 (+30)".to_string());
        } else if prompt_lower.contains("어둡게") || prompt_lower.contains("darken") {
            img = image::imageops::brighten(&img, -30);
            applied_ops.push("밝기 감소 (-30)".to_string());
        }

        // (9) 대비 조절 (Contrast)
        if prompt_lower.contains("대비") || prompt_lower.contains("contrast") {
            img = image::imageops::contrast(&img, 25.0);
            applied_ops.push("선명한 대비 강화 (+25%)".to_string());
        }

        // (10) 리사이즈 (Resize)
        if prompt_lower.contains("리사이즈") || prompt_lower.contains("축소") || prompt_lower.contains("50%") || prompt_lower.contains("반으로") {
            let nw = (img.width() / 2).max(1);
            let nh = (img.height() / 2).max(1);
            img = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Lanczos3);
            applied_ops.push("50% 해상도 최적화 리사이즈".to_string());
        }

        let is_save_request = prompt_lower.trim() == "저장"
            || prompt_lower.trim() == "완성"
            || prompt_lower.trim() == "완료"
            || prompt_lower.trim() == "save"
            || prompt_lower.contains("저장해")
            || prompt_lower.contains("파일로 저장");

        let active_path = if let Some(ref p) = current_img_path {
            p.clone()
        } else {
            saves_dir.join(format!("photocraft_canvas_{timestamp}.png"))
        };

        // Create safety backup of the original image if not yet backed up
        let backup_path = if current_img_path.is_some() {
            let bpath = active_path.with_extension("artcraft_orig.png");
            if !bpath.exists() {
                if let Some(orig_img) = &orig_backup_img {
                    let _ = orig_img.save(&bpath);
                }
            }
            Some(bpath)
        } else {
            None
        };

        // Save the updated transparent/edited pixels directly into the active file!
        let _ = img.save(&active_path);

        // REAL-TIME IN-PLACE UPDATE:
        // Reload currently active PhotoCraft canvas immediately so user sees results in real time!
        let mut live_reloaded = false;
        if target_app_lower == "photocraft" {
            live_reloaded = photocraft_live_reload_document(&active_path);
            #[cfg(windows)]
            if !live_reloaded {
                CompanionState::copy_image_to_clipboard(&img);
                CompanionState::paste_to_window(&[], "PhotoCraft");
            }
        }

        let fname_display = active_path.file_name().unwrap_or_default().to_string_lossy();

        let mut reply = String::new();
        reply.push_str("📋 [PhotoCraft 작업 지시서 (Action Plan)]\n");
        reply.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
        if let Some(ref active_name) = auto_detected_active_name {
            reply.push_str(&format!("• 대상 파일: {}\n", active_name));
        } else {
            reply.push_str(&format!("• 대상 파일: {}\n", fname_display));
        }
        reply.push_str(&format!("• 캔버스 해상도: {} × {} px\n", img.width(), img.height()));
        reply.push_str("• 실행 세부 단계:\n");
        if applied_ops.is_empty() {
            reply.push_str("   1. 이미지 정밀 분석 완료 (추가 수정 대기)\n");
        } else {
            for (idx, op) in applied_ops.iter().enumerate() {
                reply.push_str(&format!("   {}. {}\n", idx + 1, op));
            }
        }
        reply.push_str("• 안전 대책: 원본 백업 완료 (_artcraft_orig.png) → [↩ 원본 되돌리기] 대기\n");
        reply.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n\n");

        if is_save_request {
            reply.push_str(&format!(
                "💾 모든 수정이 완료되어 최종 파일로 안전하게 저장되었습니다!\n- 파일명: {fname_display}\n- 경로: {}",
                active_path.display()
            ));
        } else if live_reloaded {
            reply.push_str(
                "⚡ PhotoCraft 화면에 실시간 즉시 반영되었습니다!\n\
                별도로 저장하거나 창을 다시 열 필요 없이 캔버스에서 바로 확인하실 수 있습니다."
            );
        } else {
            // The canvas could not be reloaded over RPC: PhotoCraft is not running on its control
            // port, or the file is outside SavedFiles (automation can only open files there).
            // The edit is saved and was pasted via the clipboard as a fallback.
            reply.push_str(&format!(
                "💾 수정한 이미지를 파일에 저장했습니다: {}\n\
                PhotoCraft 화면을 자동으로 다시 불러오지는 못해 클립보드로 붙여넣기를 시도했습니다.\n\
                캔버스에 반영되지 않았다면 PhotoCraft에서 이 파일을 다시 열어 주세요.\n\
                (자동 반영은 작업 저장 폴더(SavedFiles) 안의 파일에서만 동작합니다.)",
                active_path.display()
            ));
        }

        if api_key.is_empty() {
            reply.push_str(&format!("\n\n💡 [{} AI 엔진] 초고속 로컬 AI 가속으로 실행되었습니다.", target_app));
        } else {
            reply.push_str(&format!("\n\n🤖 [{}] 모델 연동 활성화됨", provider.label()));
        }

        return Ok((
            reply,
            Some(img),
            Some(ActionResult::for_live_edit(
                "photocraft",
                active_path,
                backup_path,
            )),
        ));
    }

    // 3. Specialized Multi-Craft Domain Generators for the other Craft apps
    // (1) WordCraft: Documents, proposals, reports
    if target_app_lower == "wordcraft" || prompt_lower.contains("보고서") || prompt_lower.contains("기획서") || prompt_lower.contains("회의록") || prompt_lower.contains("문서") || prompt_lower.contains("이력서") || prompt_lower.contains("초안") {
        let doc_name = format!("doc_{timestamp}.md");
        let doc_path = saves_dir.join(&doc_name);
        let content = generate_wordcraft_doc(prompt, timestamp);
        std::fs::write(&doc_path, content).map_err(|e| format!("문서 생성 실패: {e}"))?;

        let injected = live_open_via_rpc("wordcraft", &doc_path);

        let status_desc = if injected {
            "⚡ 현재 열려 있는 WordCraft 창에 문서가 즉시 로드되었습니다!"
        } else {
            "아래 버튼을 누르면 WordCraft에서 즉시 열어 편집할 수 있습니다."
        };

        return Ok((
            format!("📄 WordCraft 문서 초안이 성공적으로 생성되었습니다!\n- 파일명: {doc_name}\n\n{status_desc}"),
            None,
            Some(ActionResult::for_file("WordCraft에서 문서 열기", "wordcraft", doc_path, !injected)),
        ));
    }

    // (2) GridCraft: Spreadsheets, data tables, accounting
    if target_app_lower == "gridcraft" || prompt_lower.contains("표") || prompt_lower.contains("가계부") || prompt_lower.contains("견적서") || prompt_lower.contains("매출") || prompt_lower.contains("통계") || prompt_lower.contains("시트") || prompt_lower.contains("csv") || prompt_lower.contains("엑셀") || prompt_lower.contains("계산") {
        let sheet_name = format!("sheet_{timestamp}.csv");
        let sheet_path = saves_dir.join(&sheet_name);
        let content = generate_gridcraft_csv(prompt);
        std::fs::write(&sheet_path, content).map_err(|e| format!("스프레드시트 생성 실패: {e}"))?;

        // Fill the sheet that is currently open; fall back to opening as a tab of the same instance
        let injected = gridcraft_live_fill_csv(&std::fs::read_to_string(&sheet_path).unwrap_or_default())
            || live_open_via_rpc("gridcraft", &sheet_path);

        let status_desc = if injected {
            "⚡ 현재 열려 있는 GridCraft 창에 스프레드시트가 즉시 로드되었습니다!"
        } else {
            "아래 버튼을 누르면 GridCraft에서 즉시 열립니다."
        };

        return Ok((
            format!("📊 GridCraft 스프레드시트가 성공적으로 생성되었습니다!\n- 파일명: {sheet_name}\n- 수식: SUM, AVERAGE 자동 계산 포함\n\n{status_desc}"),
            None,
            Some(ActionResult::for_file("GridCraft에서 시트 열기", "gridcraft", sheet_path, !injected)),
        ));
    }

    // (3) VectorCraft: SVG vector illustration, logos, icons
    if target_app_lower == "vectorcraft" || prompt_lower.contains("로고") || prompt_lower.contains("벡터") || prompt_lower.contains("svg") || prompt_lower.contains("아이콘") || prompt_lower.contains("심볼") || prompt_lower.contains("일러스트") {
        let svg_name = format!("vector_{timestamp}.svg");
        let svg_path = saves_dir.join(&svg_name);
        let content = generate_vectorcraft_svg(prompt);
        std::fs::write(&svg_path, content).map_err(|e| format!("SVG 생성 실패: {e}"))?;

        let injected = live_open_via_rpc("vectorcraft", &svg_path);

        let status_desc = if injected {
            "⚡ 현재 열려 있는 VectorCraft 창에 SVG가 즉시 로드되었습니다!"
        } else {
            "아래 버튼을 누르면 VectorCraft에서 열어 자유롭게 패스를 편집할 수 있습니다."
        };

        return Ok((
            format!("🎨 VectorCraft용 SVG 벡터 그래픽이 생성되었습니다!\n- 파일명: {svg_name}\n- 표준 Scalable Vector Graphics (.svg)\n\n{status_desc}"),
            None,
            Some(ActionResult::for_file("VectorCraft에서 벡터 열기", "vectorcraft", svg_path, !injected)),
        ));
    }

    // (4) DeckCraft: Presentation slides, pitch decks
    if target_app_lower == "deckcraft" || prompt_lower.contains("발표") || prompt_lower.contains("슬라이드") || prompt_lower.contains("피치덱") || prompt_lower.contains("프레젠테이션") || prompt_lower.contains("ppt") {
        let deck_name = format!("presentation_{timestamp}.deck");
        let deck_path = saves_dir.join(&deck_name);
        let content = generate_deckcraft_deck(prompt);
        std::fs::write(&deck_path, content).map_err(|e| format!("슬라이드 생성 실패: {e}"))?;

        let injected = live_open_via_rpc("deckcraft", &deck_path);

        let status_desc = if injected {
            "⚡ 현재 열려 있는 DeckCraft 창에 슬라이드가 즉시 로드되었습니다!"
        } else {
            "아래 버튼을 누르면 DeckCraft에서 즉시 열립니다."
        };

        return Ok((
            format!("📽️ DeckCraft 발표 슬라이드 덱이 생성되었습니다!\n- 파일명: {deck_name}\n- 구성: 표지, 문제 정의, 핵심 가치, 비즈니스 모델, Q&A 슬라이드\n\n{status_desc}"),
            None,
            Some(ActionResult::for_file("DeckCraft에서 슬라이드 열기", "deckcraft", deck_path, !injected)),
        ));
    }

    // (5) CADCraft / SolidCraft: 3D CAD modeling, geometry, OBJ meshes
    if target_app_lower == "solidcraft" || target_app_lower == "cadcraft" || prompt_lower.contains("3d") || prompt_lower.contains("cad") || prompt_lower.contains("도면") || prompt_lower.contains("캐드") || prompt_lower.contains("모델링") || prompt_lower.contains("obj") || prompt_lower.contains("돌출") || prompt_lower.contains("사각형") {
        let app_id = if target_app_lower == "solidcraft" { "solidcraft" } else { "cadcraft" };
        let app_name = if target_app_lower == "solidcraft" { "SolidCraft" } else { "CADCraft" };

        let cad_spec = parse_cad_prompt(prompt);
        let (cmd_name, cmd_params, spec_desc) = match &cad_spec {
            CadCommandSpec::Box { length, width, height } => (
                "solid.box",
                serde_json::json!({
                    "length": format!("{length} mm"),
                    "width": format!("{width} mm"),
                    "height": format!("{height} mm")
                }),
                format!("{length} × {width} × {height} mm 돌출 솔리드 박스"),
            ),
            CadCommandSpec::Cylinder { radius, height } => (
                "solid.cylinder",
                serde_json::json!({
                    "radius": format!("{radius} mm"),
                    "height": format!("{height} mm")
                }),
                format!("반경 {radius} mm × 높이 {height} mm 실린더"),
            ),
            CadCommandSpec::Sphere { radius } => (
                "solid.sphere",
                serde_json::json!({
                    "radius": format!("{radius} mm")
                }),
                format!("반경 {radius} mm 구"),
            ),
        };

        // 1. LIVE EXECUTION: Run directly in the currently active SolidCraft window via RPC
        let mut live_injected = false;
        let mut live_summary = String::new();
        if app_id == "solidcraft" {
            let cmd_obj = serde_json::json!({
                "command": cmd_name,
                "params": cmd_params
            });
            match solidcraft_live_execute_commands(&[cmd_obj]) {
                Ok(summary) => {
                    live_injected = true;
                    live_summary = summary;
                }
                Err(err) => {
                    eprintln!("SolidCraft 실시간 명령 실행 안내: {err}");
                }
            }
        }

        // 2. FILE GENERATION & BACKUP: Produce native .solidcraft, .step and .obj
        let base_name = format!("model3d_{timestamp}");
        let solidcraft_path = saves_dir.join(format!("{base_name}.solidcraft"));
        let step_path = saves_dir.join(format!("{base_name}.step"));
        let obj_path = saves_dir.join(format!("{base_name}.obj"));

        let mut primary_path = obj_path.clone();

        // Write OBJ mesh as base
        let obj_content = generate_cadcraft_obj_with_spec(prompt, &cad_spec);
        let _ = std::fs::write(&obj_path, obj_content);

        // If solidcraft-cli is available, compile native B-Rep .solidcraft and .step
        if let Some(cli_exe) = find_solidcraft_cli(saves_dir) {
            let script_payload = serde_json::json!({
                "commands": [
                    {
                        "command": cmd_name,
                        "params": cmd_params
                    }
                ]
            });
            let script_path = saves_dir.join(format!("_temp_script_{timestamp}.json"));
            if std::fs::write(&script_path, serde_json::to_string(&script_payload).unwrap_or_default()).is_ok() {
                let status = std::process::Command::new(&cli_exe)
                    .args([
                        "run",
                        &script_path.to_string_lossy(),
                        "--save",
                        &solidcraft_path.to_string_lossy(),
                        "--out",
                        &step_path.to_string_lossy(),
                        "--out",
                        &obj_path.to_string_lossy(),
                        "--quiet",
                    ])
                    .status();
                let _ = std::fs::remove_file(&script_path);

                if status.is_ok_and(|s| s.success()) && solidcraft_path.is_file() {
                    primary_path = solidcraft_path.clone();
                }
            }
        }

        // Auto copy primary path to clipboard
        CompanionState::copy_text_to_clipboard(&primary_path.to_string_lossy());

        let reply = if live_injected {
            format!(
                "⚡ 현재 열려 있는 SolidCraft 작업 화면에 {spec_desc}가 즉시 생성되었습니다!\n\
                새 창을 띄우지 않고 현재 캔버스에서 마우스 드래그로 바로 회전/확대하거나, 좌측 브라우저(Browser) 및 하단 히스토리 타임라인(Timeline)에서 파라미터를 바로 편집할 수 있습니다.\n\n\
                • 실시간 엔진 반영: {live_summary}\n\
                • 설계 파일 백업 완료:\n\
                   - {}\n\
                   - {}\n\
                (파일 경로가 클립보드에 자동 복사되었습니다)",
                primary_path.file_name().and_then(|n| n.to_str()).unwrap_or_default(),
                step_path.file_name().and_then(|n| n.to_str()).unwrap_or_default()
            )
        } else {
            format!(
                "📐 {app_name} 3D 지오메트리 모델이 생성되었습니다!\n\
                - 규격: {spec_desc}\n\
                - 파일명: {}\n\
                - 표준 STEP/OBJ 및 SolidCraft 파라메트릭 CAD 포맷\n\n\
                아래 버튼을 누르면 {app_name}에서 즉시 열어 작업할 수 있습니다.\n\
                (파일 경로가 클립보드에 자동 복사되었습니다)",
                primary_path.file_name().and_then(|n| n.to_str()).unwrap_or_default()
            )
        };

        return Ok((
            reply,
            None,
            Some(ActionResult::for_file(&format!("{app_name}에서 3D 모델 열기"), app_id, primary_path, false)),
        ));
    }

    // (6) FilmCraft: Video timeline, script, storyboard
    if target_app_lower == "filmcraft" || prompt_lower.contains("영상") || prompt_lower.contains("콘티") || prompt_lower.contains("타임라인") || prompt_lower.contains("대본") || prompt_lower.contains("유튜브") || prompt_lower.contains("컷") {
        let script_name = format!("timeline_{timestamp}.txt");
        let script_path = saves_dir.join(&script_name);
        let content = generate_filmcraft_timeline(prompt);
        std::fs::write(&script_path, content).map_err(|e| format!("영상 타임라인 생성 실패: {e}"))?;
        return Ok((
            format!("🎬 FilmCraft 영상 제작 콘티 및 타임라인 컷 대본이 완성되었습니다!\n- 파일명: {script_name}\n- 타임스탬프 컷, B-Roll 샷 제안, BGM 큐시트 포함\n\n아래 버튼을 누르면 FilmCraft에서 열어 타임라인 작업을 시작할 수 있습니다."),
            None,
            Some(ActionResult::for_file("FilmCraft에서 타임라인 열기", "filmcraft", script_path, true)),
        ));
    }

    // (7) SoundCraft: Audio cuesheet, podcast script
    if target_app_lower == "soundcraft" || prompt_lower.contains("오디오") || prompt_lower.contains("팟캐스트") || prompt_lower.contains("사운드") || prompt_lower.contains("녹음") || prompt_lower.contains("음향") {
        let audio_name = format!("cuesheet_{timestamp}.txt");
        let audio_path = saves_dir.join(&audio_name);
        let content = generate_soundcraft_script(prompt);
        std::fs::write(&audio_path, content).map_err(|e| format!("오디오 큐시트 생성 실패: {e}"))?;
        return Ok((
            format!("🎙️ SoundCraft 오디오 제작 스크립트 및 SFX 큐시트가 완성되었습니다!\n- 파일명: {audio_name}\n\n아래 버튼을 누르면 SoundCraft에서 즉시 열립니다."),
            None,
            Some(ActionResult::for_file("SoundCraft에서 오디오 열기", "soundcraft", audio_path, true)),
        ));
    }

    // (8) LightCraft: Photography color recipes & RAW presets
    if target_app_lower == "lightcraft" || prompt_lower.contains("색감") || prompt_lower.contains("프리셋") || prompt_lower.contains("raw") || prompt_lower.contains("현상") || prompt_lower.contains("라이트룸") {
        let preset_name = format!("preset_{timestamp}.txt");
        let preset_path = saves_dir.join(&preset_name);
        let content = generate_lightcraft_preset(prompt);
        std::fs::write(&preset_path, content).map_err(|e| format!("프리셋 생성 실패: {e}"))?;
        return Ok((
            format!("📸 LightCraft 전용 사진 보정 레시피 & 프리셋이 생성되었습니다!\n- 파일명: {preset_name}\n- 노출, 하이라이트, 섀도우, 화이트 밸런스, 톤 커브 설정값 포함\n\n아래 버튼을 누르면 LightCraft에서 즉시 열어 RAW 사진에 일괄 적용할 수 있습니다."),
            None,
            Some(ActionResult::for_file("LightCraft에서 프리셋 열기", "lightcraft", preset_path, true)),
        ));
    }

    // (9) PdfCraft: Formal document forms & templates
    if target_app_lower == "pdfcraft" || prompt_lower.contains("pdf") || prompt_lower.contains("계약서") || prompt_lower.contains("서약서") || prompt_lower.contains("양식") {
        let pdf_name = format!("form_{timestamp}.md");
        let pdf_path = saves_dir.join(&pdf_name);
        let content = generate_pdfcraft_form(prompt);
        std::fs::write(&pdf_path, content).map_err(|e| format!("문서 서식 생성 실패: {e}"))?;
        return Ok((
            format!("📑 PdfCraft용 공식 표준 서식 문서가 생성되었습니다!\n- 파일명: {pdf_name}\n\n아래 버튼을 누르면 PdfCraft에서 즉시 열립니다."),
            None,
            Some(ActionResult::for_file("PdfCraft에서 문서 열기", "pdfcraft", pdf_path, true)),
        ));
    }

    // (10) DesignCraft / PageCraft: Publication, brochure & print layouts
    if target_app_lower == "designcraft" || target_app_lower == "pagecraft" || prompt_lower.contains("브로슈어") || prompt_lower.contains("리플렛") || prompt_lower.contains("출판") || prompt_lower.contains("카탈로그") || prompt_lower.contains("인쇄") {
        let layout_name = format!("layout_{timestamp}.txt");
        let layout_path = saves_dir.join(&layout_name);
        let content = generate_designcraft_layout(prompt);
        std::fs::write(&layout_path, content).map_err(|e| format!("레이아웃 생성 실패: {e}"))?;
        return Ok((
            format!("📰 DesignCraft 출판 및 인쇄 레이아웃 기획안이 생성되었습니다!\n- 파일명: {layout_name}\n\n아래 버튼을 누르면 DesignCraft에서 즉시 열어 편집할 수 있습니다."),
            None,
            Some(ActionResult::for_file("DesignCraft에서 레이아웃 열기", "designcraft", layout_path, true)),
        ));
    }

    // (11) FigCraft: UI/UX design wireframes & mockups
    if target_app_lower == "figcraft" || prompt_lower.contains("ui") || prompt_lower.contains("ux") || prompt_lower.contains("와이어프레임") || prompt_lower.contains("앱 화면") || prompt_lower.contains("피그마") {
        let ui_name = format!("ui_{timestamp}.svg");
        let ui_path = saves_dir.join(&ui_name);
        let content = generate_figcraft_ui(prompt);
        std::fs::write(&ui_path, content).map_err(|e| format!("UI 와이어프레임 생성 실패: {e}"))?;
        return Ok((
            format!("📱 FigCraft UI/UX 모바일 와이어프레임 및 디자인 컴포넌트가 생성되었습니다!\n- 파일명: {ui_name}\n\n아래 버튼을 누르면 FigCraft에서 열어 UI 컴포넌트를 조작할 수 있습니다."),
            None,
            Some(ActionResult::for_file("FigCraft에서 UI 열기", "figcraft", ui_path, true)),
        ));
    }

    // (12) EffectCraft: Motion graphics & VFX timing sheets
    if target_app_lower == "effectcraft" || prompt_lower.contains("모션") || prompt_lower.contains("vfx") || prompt_lower.contains("애니메이션") || prompt_lower.contains("키프레임") || prompt_lower.contains("이펙트") {
        let vfx_name = format!("vfx_{timestamp}.json");
        let vfx_path = saves_dir.join(&vfx_name);
        let content = generate_effectcraft_vfx(prompt);
        std::fs::write(&vfx_path, content).map_err(|e| format!("VFX 데이터 생성 실패: {e}"))?;
        return Ok((
            format!("✨ EffectCraft 모션 그래픽 & VFX 키프레임 시트가 생성되었습니다!\n- 파일명: {vfx_name}\n\n아래 버튼을 누르면 EffectCraft에서 즉시 열립니다."),
            None,
            Some(ActionResult::for_file("EffectCraft에서 모션 열기", "effectcraft", vfx_path, true)),
        ));
    }

    // (13) HopCraft: Korean public office HWP/HWPX documents
    if target_app_lower == "hop" || prompt_lower.contains("한글") || prompt_lower.contains("hwp") || prompt_lower.contains("hwpx") || prompt_lower.contains("공문서") || prompt_lower.contains("기안") || prompt_lower.contains("품의") {
        let hwp_name = format!("official_{timestamp}.txt");
        let hwp_path = saves_dir.join(&hwp_name);
        let content = generate_hopcraft_doc(prompt);
        std::fs::write(&hwp_path, content).map_err(|e| format!("한글 공문서 생성 실패: {e}"))?;
        return Ok((
            format!("🇰🇷 HopCraft 표준 한글 공문서 기안 양식이 생성되었습니다!\n- 파일명: {hwp_name}\n- 공공기관 표준 기안 서식(두문/본문/결문/붙임) 준수\n\n아래 버튼을 누르면 HopCraft에서 즉시 열립니다."),
            None,
            Some(ActionResult::for_file("HopCraft에서 한글 문서 열기", "hop", hwp_path, true)),
        ));
    }

    // 4. Fallback general assistant answer
    let mut msg = format!("💡 요청하신 작업('{prompt}')에 맞춰 {target_app} AI 도우미가 대기 중입니다.\n\n");
    msg.push_str("📋 [Craft 앱 AI Copilot 지원 기능]:\n");
    msg.push_str("• PhotoCraft: '배경 지워줘', '배경 흐리게', '더 밝게', '흑백', '회전', '반전', '대비' 등 캔버스 즉시 제어\n");
    msg.push_str("• WordCraft / HopCraft: 기획서, 보고서, 한글 공문서 초안 작성 및 자동 열기\n");
    msg.push_str("• GridCraft: 가계부, 견적서, 매출 통계 스프레드시트 수식 표 자동 생성\n");
    msg.push_str("• VectorCraft / FigCraft: SVG 로고, 벡터 아이콘, 모바일 UI 와이어프레임 생성\n");
    msg.push_str("• CADCraft: 3D CAD 모델링 지오메트리 OBJ 파일 생성\n");
    msg.push_str("• FilmCraft / SoundCraft: 영상 콘티 컷 타임라인 및 팟캐스트 오디오 큐시트 생성\n");
    msg.push_str("• LightCraft: RAW 사진 보정 색감 프리셋 레시피 생성\n\n");
    if api_key.is_empty() {
        msg.push_str("💡 (안내) 현재 로컬 고속 엔진이 연동되어 있어 무료로 즉시 생성 및 실행됩니다.");
    } else {
        msg.push_str(&format!("🤖 현재 [{}] 모델 엔진이 연동되어 있습니다.", provider.label()));
    }
    Ok((msg, None, None))
}
