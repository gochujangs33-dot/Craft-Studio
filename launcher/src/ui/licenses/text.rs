//! Lookup and format notices for installed and uninstalled apps.

use super::*;

impl Launcher {
    pub(super) fn load_license_text(ko: bool, exe_dir: &Path, id: &str, lic_label: &str, app_dir: &Path) -> String {
        let mut out = String::new();
        let summary = if id == "cardcraft" {
            if ko {
                "CardCraft 자체 코드 · Apache-2.0\n한글 글꼴 35종 · SIL OFL 1.1\nLucide/Feather 아이콘 · ISC 및 MIT\nfflate · MIT\n커피 예시 사진은 AI로 생성했습니다. 외부 구성요소의 권리 및 고지는 아래 원문을 따릅니다."
            } else {
                "CardCraft code · Apache-2.0\n35 Korean fonts · SIL OFL 1.1\nLucide/Feather · ISC and MIT\nfflate · MIT\nThe sample coffee photo was AI-generated. See the original notices below."
            }
        } else if id == "solidcraft" {
            if ko {
                "• 코드 라이선스: MIT 또는 Apache-2.0 중 선택 가능 (개인·기업 상업적 사용/수정/재배포 허용)\n\
                 • 브랜드 라이선스(LICENSE-BRAND): SolidCraft 이름·로고·앱 아이콘·UI 아이콘 아트워크는 별도 브랜드 조항이 적용됩니다.\n\
                 • 재배포 시 원저작자 저작권 고지, LICENSE-MIT / LICENSE-APACHE / NOTICE 파일을 유지해야 합니다."
            } else {
                "• Code license: Dual-licensed under MIT OR Apache-2.0 (free for personal & commercial use).\n\
                 • Brand license (LICENSE-BRAND): SolidCraft name, logo, app icon, and UI icon artwork are covered separately.\n\
                 • Redistribution must retain copyright notices, LICENSE-MIT / LICENSE-APACHE, and NOTICE files."
            }
        } else if lic_label == "Apache-2.0" {
            if ko { "Apache-2.0 · 라이선스와 관련 고지를 유지하고 변경된 파일에 수정 사실을 표시하세요." }
            else { "Apache-2.0 · Retain the license and relevant notices. Mark modified files." }
        } else if lic_label == "MS-PL" {
            if ko {
                "Microsoft Public License (MS-PL)\n배포할 때 기존 저작권, 특허, 상표 및 출처 고지를 유지해야 합니다. 소스는 MS-PL 전문을 포함해 같은 라이선스로, 실행 파일은 MS-PL에 부합하는 조건으로 배포해야 합니다."
            } else {
                "Microsoft Public License (MS-PL)\nRetain existing copyright, patent, trademark and attribution notices. Distribute source under MS-PL with the full license and binaries under compatible terms."
            }
        } else if lic_label == "MIT" {
            if ko {
                "• 라이선스: MIT License (개인·기업 상업적 사용, 수정, 재배포 무료 허용)\n\
                 • 의무 사항: 복사·재배포 시 원저작자 저작권 표시와 MIT 라이선스 전문을 함께 포함해야 합니다."
            } else {
                "• License: MIT License (free for personal & commercial use, modification, and redistribution).\n\
                 • Condition: Include the copyright notice and MIT permission notice in all copies."
            }
        } else if ko {
            "• 라이선스: MIT OR Apache-2.0 듀얼 라이선스 (둘 중 하나를 선택해 적용 가능)\n\
             • 개인·기업 상업적 사용, 수정, 재배포가 모두 무료로 허용되며 Apache-2.0은 명시적 특허 라이선스를 포함합니다.\n\
             • 재배포 시 저작권 표시, LICENSE 전문 및 NOTICE 파일을 함께 포함해야 합니다."
        } else {
            "• License: Dual-licensed under MIT OR Apache-2.0 (at your option).\n\
             • Free for personal & commercial use, modification, and redistribution; Apache-2.0 includes an explicit patent grant.\n\
             • Retain copyright notices, LICENSE files, and NOTICE when redistributing."
        };
        out.push_str(summary);
        out.push_str("\n\n");

        let lic_dirs = [
            exe_dir.join("LICENSES"),
            exe_dir.join("../Resources/LICENSES"),
            exe_dir.join("licenses"),
        ];
        let mut sections: Vec<(String, String)> = Vec::new();
        let candidates = [
            "LICENSE-MIT",
            "LICENSE-APACHE",
            "LICENSE-BRAND",
            "LICENSE",
            "LICENSE.txt",
            "NOTICE",
        ];
        for fname in candidates {
            let mut found: Option<String> = None;
            let p1 = app_dir.join(fname);
            if p1.is_file() {
                found = std::fs::read_to_string(&p1).ok();
            }
            if found.is_none() {
                for ld in &lic_dirs {
                    let p2 = ld.join(format!("{id}-{fname}"));
                    if p2.is_file() {
                        found = std::fs::read_to_string(&p2).ok();
                        break;
                    }
                }
            }
            if let Some(content) = found {
                let trimmed = content.trim();
                if !trimmed.is_empty() {
                    sections.push((fname.to_string(), trimmed.to_string()));
                }
            }
        }

        // The app can be uninstalled or the EXE copied without its LICENSES folder.
        let prefix = format!("{id}-");
        for &(file, body) in BUNDLED {
            if let Some(title) = file.strip_prefix(&prefix) {
                if !sections.iter().any(|(key, _)| key == title) {
                    let bytes = miniz_oxide::inflate::decompress_to_vec_zlib(body)
                        .expect("build-time license archive");
                    sections.push((title.to_owned(), String::from_utf8(bytes).expect("UTF-8 license")));
                }
            }
        }

        if sections.is_empty() {
            if ko {
                out.push_str("(로컬 앱 폴더에서 라이선스 원문 파일을 찾지 못했습니다. 아래 'GitHub 저장소 열기' 버튼으로 원본 저장소의 LICENSE 파일을 확인하세요.)");
            } else {
                out.push_str("(No local LICENSE file found in the app directory. Click 'Open GitHub Repo' below to view the upstream LICENSE.)");
            }
        } else {
            for (title, body) in sections {
                out.push_str(&format!(
                    "==================== {title} ====================\n{body}\n\n"
                ));
            }
        }
        out
    }
}
