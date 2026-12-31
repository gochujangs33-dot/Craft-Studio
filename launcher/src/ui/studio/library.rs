//! Select and persist the shared storage location before starting any worker.
use super::*;

impl Launcher {
    fn select_model_root(&mut self, selected: Option<PathBuf>) {
        let location = selected.map(|dir| {
            if dir.file_name().is_some_and(|name| name == "ArtCraftAI") {
                dir
            } else {
                dir.join("ArtCraftAI")
            }
        });
        let path = location
            .clone()
            .unwrap_or_else(|| apps::data_dir().join("ArtCraftAI"));
        if !path.is_absolute()
            || path.is_symlink()
            || !path.parent().is_some_and(Path::is_dir)
            || apps::overlaps(&path, &self.saves_dir)
            || apps::overlaps(&path, &self.custom_apps_dir)
            || self.entries.iter().any(|e| apps::overlaps(&path, &e.dir))
            || !apps::is_dir_writable(&path)
        {
            self.toast(
                if self.is_ko() {
                    "앱과 작업 폴더가 아닌 쓰기 가능한 위치를 선택하세요."
                } else {
                    "Choose a writable location separate from apps and projects."
                },
                ERR,
            );
            return;
        }
        let mut next = self.state.clone();
        next.model_root = location;
        if let Err(msg) = self.commit_paths(next) {
            self.toast(msg, ERR);
            return;
        }
        self.studio.result = None;
    }

    pub(in crate::ui) fn model_page(&mut self, ui: &mut egui::Ui) {
        let ko = self.is_ko();
        let t = |k, e| if ko { k } else { e };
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
                    if let Some(parent) = rfd::FileDialog::new().pick_folder() {
                        self.select_model_root(Some(parent));
                    }
                }
                if self.state.model_root.is_some() && ui.add_enabled(idle,egui::Button::new(t("기본 위치","Default"))).clicked(){
                    self.select_model_root(None);
                }
                let root = self.ai_root();
                ui.label(RichText::new(root.display().to_string()).color(MUTED));
            });
            ui.small(t("드라이브를 바꿔도 기존 파일은 이동하거나 지우지 않습니다. 모델 용량에 실행 환경은 포함되지 않습니다.","Changing the folder leaves existing files in place. Sizes exclude the runtime."));
            let shared = apps::fmt_size(ai::models()[0].shared_bytes(&ai::models()[1]));
            ui.small(if ko {
                format!("두 모델을 같은 위치에 설치하면 하드 링크 지원 드라이브에서 최대 {shared}를 절약할 수 있습니다.")
            } else {
                format!("Both models can share {shared} of verified weights in this folder on drives supporting hard links.")
            });
            ui.add_space(12.);
            let root = self.ai_root();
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
                            self.studio.start(root.clone(),&model.title,model.install_job(&root));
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
    pub(in crate::ui) fn ai_licenses(&mut self) {
        self.license_modal = Some((
            "Wan · Diffusers".into(),
            "Apache-2.0".into(),
            "https://github.com/huggingface/diffusers".into(),
            format!(
                "{}\n\n{}",
                include_str!("../../../../licenses/diffusers-NOTICE"),
                include_str!("../../../../licenses/diffusers-LICENSE")
            ),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_library_can_be_selected_directly_and_reset_without_moving_anything() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = Launcher::from_local(
            &egui::Context::default(),
            dir.path().into(),
            vec![],
            State::default(),
        );
        let library = dir.path().join("ArtCraftAI");
        std::fs::create_dir(&library).unwrap();
        let data = library.join("model");
        std::fs::write(&data, "retain").unwrap();
        for selected in [dir.path().to_owned(), library.clone()] {
            app.select_model_root(Some(selected));
            assert_eq!(app.ai_root(), library);
        }
        app.select_model_root(Some(app.saves_dir.clone()));
        assert_eq!(app.ai_root(), library);
        app.select_model_root(None);
        assert_eq!(app.ai_root(), apps::data_dir().join("ArtCraftAI"));
        assert_eq!(std::fs::read(data).unwrap(), b"retain");
    }
}
