//! A local, opt-in model library, shared by the two in-process creative tools.
use super::*;
use crate::ai::{self, Event};
use serde_json::json;

#[derive(Default)]
pub(super) struct Studio {
    editor: Option<Editor>,
    paused: bool,
    worker: Option<std::sync::mpsc::Receiver<Event>>,
    progress: f32,
    detail: String,
    result: Option<Result<String, String>>,
    task: String,
}

#[derive(Default)]
struct Editor {
    id: String,
    name: String,
    saves: PathBuf,
    edition: ai::Edition,
    prompt: String,
    selections: Vec<usize>,
    plan: usize,
    shot: usize,
    model: usize,
    image: Option<PathBuf>,
    video: Option<PathBuf>,
    mask: Option<PathBuf>,
}

impl Studio {
    pub(super) fn busy_for(&self, id: &str) -> bool {
        self.editor.as_ref().is_some_and(|s| s.id == id)
    }
    fn start(&mut self, root: PathBuf, name: &str, job: serde_json::Value) {
        if self.worker.is_some() {
            return;
        }
        self.result = None;
        self.task = name.into();
        self.progress = 0.;
        self.detail.clear();
        self.worker = Some(ai::run(root, job));
    }
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.worker else { return };
        ctx.request_repaint_after(Duration::from_millis(300));
        loop {
            match rx.try_recv() {
                Ok(Event::Progress(n, t)) => {
                    self.progress = n;
                    self.detail = t;
                }
                Ok(Event::End(r)) => {
                    self.result = Some(r);
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => {
                    self.result = Some(Err("Worker stopped".into()));
                    break;
                }
            }
        }
        self.worker = None;
    }
    fn status(&self, ui: &mut egui::Ui, ko: bool) {
        if self.worker.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(&self.task);
            });
            if self.progress > 0. {
                ui.add(egui::ProgressBar::new(self.progress).show_percentage());
            }
            ui.small(&self.detail);
        }
        if let Some(result) = &self.result {
            match result {
                Ok(s) => ui.colored_label(
                    OK,
                    format!(
                        "{} · {}  {s}",
                        self.task,
                        if ko { "완료" } else { "Complete" }
                    ),
                ),
                Err(e) => ui.colored_label(ERR, format!("{} · {e}", self.task)),
            };
        }
    }
}

impl Launcher {
    pub(super) fn ai_root(&self) -> PathBuf {
        self.state
            .model_root
            .clone()
            .unwrap_or_else(|| apps::data_dir().join("ArtCraftAI"))
    }
    pub(super) fn model_page(&mut self, ui: &mut egui::Ui) {
        let ko = self.is_ko();
        let t = |k, e| if ko { k } else { e };
        let root = self.ai_root();
        let idle = self.studio.worker.is_none();
        ScrollArea::vertical().id_salt("model_manager").show(ui,|ui|{
            ui.heading(t("AI 모델 관리","AI Models"));
            if self.studio.paused && ui.button(t("작성 중인 장면으로 돌아가기","Resume scene")).clicked() {
                self.studio.paused=false;
            }
            ui.label(t("AICraft와 CinemaCraft에서 함께 사용합니다. 앱을 설치해도 모델은 자동으로 받지 않습니다.","Shared by AICraft and CinemaCraft. App installation never downloads models."));
            ui.add_space(12.);
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(idle,egui::Button::new(t("저장 위치 선택…","Storage location…"))).clicked(){
                    if let Some(parent)=rfd::FileDialog::new().pick_folder(){
                        let path=parent.join("ArtCraftAI");
                        if apps::overlaps(&path,&self.saves_dir) || apps::overlaps(&path,&self.custom_apps_dir) ||
                            self.entries.iter().any(|e|apps::overlaps(&path,&e.dir)) || !apps::is_dir_writable(&parent) {
                            self.toast(t("앱과 작업 폴더가 아닌 쓰기 가능한 위치를 선택하세요.","Choose a writable location separate from apps and projects."),ERR);
                        }else{self.state.model_root=Some(path);self.studio.result=None;}
                    }
                }
                ui.label(RichText::new(root.display().to_string()).color(MUTED));
            });
            ui.small(t("드라이브를 바꿔도 기존 파일은 이동하거나 지우지 않습니다. 모델 용량에 실행 환경은 포함되지 않습니다.","Changing the folder leaves existing files in place. Sizes exclude the runtime."));
            ui.add_space(12.);
            let ready=ai::ready(&root);
            ui.horizontal_wrapped(|ui|{
                ui.strong("Diffusers · PyTorch");
                if ready {ui.colored_label(OK,t("설치됨","Installed")); }
                if ui.add_enabled(idle,egui::Button::new(if ready {t("환경 복구","Repair")}else{t("실행 환경 설치","Install runtime")})).clicked(){
                    self.studio.start(root.clone(),"Diffusers",json!({"action":"setup"}));
                }
            });
            ui.label(t("Python 3.11 또는 3.12 권장 · 선택한 위치에 별도 환경을 만듭니다. 영상 생성은 고용량 GPU 메모리가 필요합니다.","Python 3.11 or 3.12 recommended. Uses an isolated environment. Rendering needs significant GPU memory."));
            ui.hyperlink_to(t("Python 다운로드","Download Python"),"https://www.python.org/downloads/");
            ui.add_space(12.);
            for model in ai::models(){
                Frame::new().fill(CARD).inner_margin(Margin::same(14)).corner_radius(R_MD).show(ui,|ui|{
                    ui.set_width(ui.available_width());
                    let ready=model.ready(&root);
                    ui.horizontal_wrapped(|ui|{
                        ui.strong(&model.title);
                        ui.label(RichText::new(apps::fmt_size(model.bytes())).color(BRAND));
                        if ready {ui.colored_label(OK,t("설치됨","Installed")); }
                        if ui.add_enabled(idle,egui::Button::new(if ready {t("검사 및 복구","Verify / repair")}else{t("선택 설치","Install model")})).clicked(){
                            self.studio.start(root.clone(),&model.title,json!({"action":"install","model":model}));
                        }
                        ui.hyperlink_to("Apache-2.0",format!("https://huggingface.co/{}",model.repo));
                    });
                    ui.label(if model.id=="wan5" {t("텍스트 또는 사진으로 영상 생성","Text or photo to video")}else{t("참조 이미지와 마스크로 영상 편집","Video editing with a reference image and mask")});
                });
                ui.add_space(8.);
            }
            self.studio.status(ui,ko);
            if ui.button(t("AI 라이선스와 출처","AI licenses and credits")).clicked(){self.ai_licenses();}
        });
    }
    pub(super) fn ai_licenses(&mut self) {
        self.license_modal = Some((
            "Wan · Diffusers".into(),
            "Apache-2.0".into(),
            "https://github.com/huggingface/diffusers".into(),
            format!(
                "{}\n\n{}",
                include_str!("../../../licenses/diffusers-NOTICE"),
                include_str!("../../../licenses/diffusers-LICENSE")
            ),
        ));
    }
    pub(super) fn open_studio(&mut self, i: usize) {
        let e = &self.entries[i];
        let Some(edition) = std::fs::read(e.dir.join("studio.json"))
            .ok()
            .and_then(|v| serde_json::from_slice::<ai::Edition>(&v).ok())
        else {
            self.toast(
                if self.is_ko() {
                    "설치 드라이브와 프리셋을 확인하세요."
                } else {
                    "Check the installed presets and drive."
                },
                ERR,
            );
            return;
        };
        self.studio.paused = false;
        if self
            .studio
            .editor
            .as_ref()
            .is_some_and(|d| d.id == e.meta.id)
        {
            return;
        }
        self.studio.editor = Some(Editor {
            id: e.meta.id.clone(),
            name: e.meta.name(),
            saves: e.save_dir.clone(),
            selections: vec![0; edition.groups.len()],
            edition,
            ..Default::default()
        });
    }
    pub(super) fn studio_window(&mut self, ctx: &egui::Context) {
        self.studio.poll(ctx);
        if self.studio.paused {
            return;
        }
        let Some(mut editor) = self.studio.editor.take() else {
            return;
        };
        let root = self.ai_root();
        let ko = self.is_ko();
        let t = |k, e| if ko { k } else { e };
        let mut open = true;
        let mut manage = false;
        egui::Window::new(editor.name.clone()).id(Id::new("video-studio")).open(&mut open)
            .default_size(vec2(660.,600.)).vscroll(true).show(ctx,|ui|{
            editor.controls(ui,ko);
            let prompt=editor.compose();
            ui.add_space(6.);
            ui.label(RichText::new(&prompt).size(12.).color(MUTED));
            let model=&ai::models()[editor.model];
            let can_render=ai::ready(&root) && model.ready(&root);
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(self.studio.worker.is_none(),egui::Button::new(t("구성 저장","Save plan"))).clicked(){
                    self.studio.task=editor.name.clone();
                    self.studio.result=Some(editor.save().map_err(|e|e.to_string()));
                }
                if ui.button(t("프롬프트 복사","Copy prompt")).clicked(){ctx.copy_text(prompt.clone());}
                if ui.button(t("AI 모델 관리","AI Models")).clicked(){manage=true;}
                if ui.add_enabled(can_render && !editor.prompt.trim().is_empty() && self.studio.worker.is_none(),
                    egui::Button::new(t("영상 생성","Render video"))).clicked(){
                    let file=editor.saves.join(format!("{}-{}.mp4",model.id,timestamp()));
                    self.studio.start(root.clone(),&editor.name,json!({"action":"render","model":model,
                        "image":editor.image,"video":editor.video,"mask":editor.mask,"prompt":prompt,"output":file}));
                }
            });
            if !can_render {ui.small(t("먼저 AI 모델 관리에서 실행 환경과 선택한 모델을 설치하세요.","Install the runtime and selected model in AI Models before rendering."));}
            self.studio.status(ui,ko);
        });
        if open {
            self.studio.editor = Some(editor);
        }
        if manage {
            self.studio.paused = true;
            self.tab = Tab::Models;
            self.filter = Filter::All;
        }
    }
}

fn timestamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

impl Editor {
    fn compose(&self) -> String {
        let mut parts = vec![self.prompt.trim().to_string()];
        for (i, g) in self.edition.groups.iter().enumerate() {
            if let Some(v) = g.options.get(self.selections[i].wrapping_sub(1)) {
                parts.push(v.text.trim().into());
            }
        }
        if let Some(shot) = self
            .edition
            .plans
            .get(self.plan)
            .and_then(|p| p.shots.get(self.shot))
        {
            parts.push(shot.text.clone());
        }
        parts.join(", ")
    }
    fn save(&self) -> std::io::Result<String> {
        std::fs::create_dir_all(&self.saves)?;
        let file = self.saves.join(format!("{}-{}.json", self.id, timestamp()));
        let plan = self.edition.plans.get(self.plan).map(|p| {
            p.shots
                .iter()
                .map(|s| json!({"shot":s.label,"direction":s.text}))
                .collect::<Vec<_>>()
        });
        std::fs::write(
            &file,
            serde_json::to_vec_pretty(
                &json!({"prompt":self.compose(),"shots":plan,"image":self.image,
            "video":self.video,"mask":self.mask,"model":ai::models()[self.model].title}),
            )?,
        )?;
        Ok(file.display().to_string())
    }
    fn controls(&mut self, ui: &mut egui::Ui, ko: bool) {
        let t = |k, e| if ko { k } else { e };
        ui.small(if self.id == "aicraft" {
            "Freefield · ArtCraft Edition"
        } else {
            "Imagination Studio · Keys & Sam Wasserman · ArtCraft Edition"
        });
        ui.add(
            TextEdit::multiline(&mut self.prompt)
                .desired_width(f32::INFINITY)
                .desired_rows(3)
                .hint_text(t(
                    "장면과 움직임을 설명하세요",
                    "Describe the scene and motion",
                )),
        );
        if !self.edition.plans.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.strong(t("장면 구성", "Coverage"));
                let old = self.plan;
                egui::ComboBox::from_id_salt("plan")
                    .selected_text(&self.edition.plans[self.plan].label)
                    .show_ui(ui, |ui| {
                        for (i, p) in self.edition.plans.iter().enumerate() {
                            ui.selectable_value(&mut self.plan, i, &p.label);
                        }
                    });
                if old != self.plan {
                    self.shot = 0;
                }
                for (i, s) in self.edition.plans[self.plan].shots.iter().enumerate() {
                    ui.selectable_value(&mut self.shot, i, &s.label)
                        .on_hover_text(&s.text);
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (idx, g) in self.edition.groups.iter().enumerate() {
                let chosen = &mut self.selections[idx];
                let text = g
                    .options
                    .get(chosen.wrapping_sub(1))
                    .map(|v| v.label.as_str())
                    .unwrap_or(&g.name);
                egui::ComboBox::from_id_salt(("look", idx))
                    .width(156.)
                    .selected_text(text)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(chosen, 0, &g.name);
                        for (i, v) in g.options.iter().enumerate() {
                            ui.selectable_value(chosen, i + 1, &v.label)
                                .on_hover_text(&v.text);
                        }
                    });
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (i, m) in ai::models().iter().enumerate() {
                ui.selectable_value(&mut self.model, i, &m.title);
            }
        });
        pick(
            ui,
            t("참조 사진", "Image"),
            &mut self.image,
            &["png", "jpg", "jpeg", "webp"],
        );
        if self.model == 1 {
            pick(
                ui,
                t("원본 영상", "Video"),
                &mut self.video,
                &["mp4", "mov", "mkv"],
            );
            pick(
                ui,
                t("마스크 영상", "Mask"),
                &mut self.mask,
                &["mp4", "mov", "mkv"],
            );
            ui.small(t(
                "처음 최대 49프레임 · 마스크의 흰색 영역을 다시 생성합니다.",
                "First 49 frames at most · White mask areas are regenerated.",
            ));
        }
    }
}
fn pick(ui: &mut egui::Ui, label: &str, path: &mut Option<PathBuf>, ext: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        if ui.button(label).clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter(label, ext).pick_file() {
                *path = Some(p);
            }
        }
        if let Some(p) = path.as_ref() {
            ui.label(p.file_name().unwrap_or_default().to_string_lossy())
                .on_hover_text(p.display().to_string());
            if ui.small_button("×").clicked() {
                *path = None;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn studio_presets_and_shots_save_without_models() {
        for id in ["aicraft", "cinemacraft"] {
            let home = tempfile::tempdir().unwrap();
            ai::install(home.path(), id).unwrap();
            let edition: ai::Edition = serde_json::from_slice(
                &std::fs::read(ai::installed(home.path(), id).unwrap()).unwrap(),
            )
            .unwrap();
            let editor = Editor {
                id: id.into(),
                saves: home.path().into(),
                prompt: "camera test".into(),
                selections: vec![1; edition.groups.len()],
                edition,
                ..Default::default()
            };
            assert!(editor.compose().len() > 20);
            let plan: serde_json::Value =
                serde_json::from_slice(&std::fs::read(editor.save().unwrap()).unwrap()).unwrap();
            assert_eq!(plan["prompt"], editor.compose());
            assert_eq!(plan["shots"].is_array(), id == "cinemacraft");
            assert!(!home.path().join("runtime").exists());
        }
    }
}
