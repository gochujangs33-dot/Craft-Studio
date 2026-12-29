# Craft-Studio (ArtCraft Studio)

> **무료 오픈소스 크리에이티브 & 오피스 프로그램 통합 런처 및 업데이트 관리자 (Windows 24종 · macOS 23종)**
> GitHub Repository: [https://github.com/gochujangs33-dot/Craft-Studio](https://github.com/gochujangs33-dot/Craft-Studio)

---

## 🌟 주요 기능 및 아키텍처

1. **하나의 런처에서 앱 실행**
   - 사진, 벡터, 영상, 오디오, 3D/CAD, 전자출판, 오피스, UI/UX 앱을 한곳에서 실행합니다. 처음에는 런처만 받습니다. 앱은 미설치 앱 목록에서 필요할 때 설치합니다.
2. **3M 스타일 '동일 위치 대체(In-place Replace)' 업데이트 지원**
   - 왼쪽 사이드바의 **[업데이트 센터]** 에서 통합 업데이트 관리자를 열 수 있습니다. 새 업데이트 개수가 배지로 표시됩니다.
   - 새 릴리스가 발견되면 별도의 설치 마법사 없이 기존 설치 폴더에 실행 파일 및 라이브러리를 **그대로 덮어쓰기 대체**합니다.
   - **사용자 작업 보존**: 사용자 프로젝트와 작업물이 저장되는 `SavedFiles/` 폴더는 앱 바이너리와 완전히 격리되어 있어 업데이트 시에도 유지됩니다.
3. **독립 다중 창(Multi-Window) 실행**
   - 외부 프로그램은 독립된 프로세스로 실행됩니다. AICraft와 CinemaCraft는 런처 안에서 열립니다.
4. **반응형 대시보드 & 모니터 해상도 자동 맞춤**
   - 실행 시 자동으로 창이 최대화(Maximized)되어 FHD, QHD, 4K, 노트북 모니터 및 윈도우 배율(125%/150%)에 상관없이 카드가 잘리지 않고 꽉 차게 정렬됩니다.
   - 마우스 커서를 올리는 즉시 대기 시간(`0.0초`) 없이 프로그램 상세 설명 툴팁이 팝업됩니다.
5. **다국어 완벽 지원 (한국어 / English)**
   - 윈도우 맑은 고딕(`malgun.ttf`) 폰트 엔진 내장으로 깨끗한 한글 렌더링을 제공하며, 사이드바 하단의 한국어/English 토글로 즉시 언어를 전환할 수 있습니다.
6. **오픈소스 커스텀 모드 지원 (`custom_apps/`)**
   - 사용자가 직접 코드를 수정한 프로그램은 `<exe_dir>/custom_apps/<id>/<id>.exe`에 넣으면 런처가 보라색 `[MOD]` 태그를 달고 우선 실행합니다.
   - 수정본이 감지된 앱은 업데이트 대상에서 제외합니다. 공식 버전으로 돌아가려면 수정본을 다른 위치로 옮긴 후 다시 스캔하세요.
7. **앱 삭제 및 재설치**
   - 설치된 앱 카드의 메뉴에서 앱을 삭제하고 업데이트를 차단할 수 있습니다. 작업 폴더와 수정본은 보존됩니다.
   - 삭제한 앱은 미설치 앱 목록에서 직접 선택해 복원할 수 있습니다. 모두 받기에서는 제외됩니다.

---

## 📁 프로그램 구성표 (Windows 24종 · macOS 23종)

| # | 프로그램 | 주요 기능 | 상용 대체 툴 | 지원 포맷 |
|:---:|:---|:---|:---|:---|
| **01** | **PhotoCraft** | 전문가급 래스터 이미지 및 사진 편집 | Adobe Photoshop | `.psd`, `.psb`, `.png`, `.jpg`, `.jpeg` |
| **02** | **VectorCraft** | 벡터 일러스트레이션 및 그래픽 디자인 | Adobe Illustrator | `.svg`, `.ai`, `.eps` |
| **03** | **FilmCraft** | 타임라인 비선형 영상 편집, 색보정 및 사운드 | Adobe Premiere Pro | `.prproj`, `.mp4`, `.mov`, `.mkv`, `.avi` |
| **04** | **LightCraft** | 비파괴 사진 라이브러리 관리 및 RAW 현상 | Adobe Lightroom | `.dng`, `.cr2`, `.cr3`, `.nef`, `.arw` |
| **05** | **PdfCraft** | PDF 열람, 페이지 편집, 주석 및 보안 보호 | Adobe Acrobat | `.pdf` |
| **06** | **EffectCraft** | 모션 그래픽, 시각 효과(VFX) 및 합성 | Adobe After Effects | `.aep`, `.lottie` |
| **07** | **DesignCraft** | 다단 페이지 레이아웃, 조판 및 전자 출판 | Adobe InDesign | `.idml`, `.indd`, `.indt`, `.designcraft` |
| **08** | **FigCraft** | UI/UX 인터페이스 디자인 및 프로토타이핑 | Figma | `.fig` |
| **09** | **TextureCraft** | 3D 텍스처 페인팅 및 PBR 텍스처링 | Substance 3D Painter | `.tcraft`, `.texturecraft`, `.spp`, `.obj`, `.fbx`, `.gltf` |
| **10** | **MaterialCraft** | 노드 기반 프로시저럴 PBR 머티리얼 디자이너 | Substance 3D Designer | `.materialcraft`, `.sbs`, `.sbsar` |
| **11** | **WordCraft** | 문서 작성, 스타일 서식 및 오피스 워드 프로세서 | Microsoft Word | `.docx`, `.doc`, `.rtf`, `.odt`, `.txt` |
| **12** | **SoundCraft** | 멀티트랙 오디오 녹음, 사운드 편집 및 믹싱 | Avid Pro Tools | `.wav`, `.mp3`, `.flac`, `.ogg`, `.aif` |
| **13** | **DeckCraft** | 슬라이드 쇼 및 프레젠테이션 제작 | Microsoft PowerPoint | `.pptx`, `.ppt`, `.odp`, `.key` |
| **14** | **CADCraft** | 2D/3D 컴퓨터 지원 도면 설계 및 제도(CAD) | Autodesk AutoCAD | `.dwg`, `.dxf` |
| **15** | **GridCraft** | 스프레드시트, 표 계산 수식 및 데이터 분석 | Microsoft Excel | `.xlsx`, `.xls`, `.csv`, `.ods`, `.tsv` |
| **16** | **Craft Anything** | 리버스 엔지니어링 및 AI 클린룸 개발 어시스턴트 | 리버스 엔지니어링 & AI 어시스턴트 | `.craft`, `.bin`, `.exe` |
| **17** | **SolidCraft** | 파라메트릭 3D CAD 및 솔리드 모델링 | SolidWorks® / Fusion 360® | `.solidcraft`, `.step`, `.stp`, `.stl`, `.obj` |
| **18** | **HopCraft** | HWP/HWPX 한글 문서 열람, 편집 및 PDF 변환 | 한컴오피스 한글(HWP) | `.hwp`, `.hwpx` |
| **19** | **CutCraft** | OpenCut 웹 앱 바로가기 | — | 인터넷 연결 필요 |
| **20** | [Subtitle Edit](https://github.com/SubtitleEdit/subtitleedit) | 자막 작성·싱크 조절·형식 변환 | — | `.srt`, `.ass`, `.ssa`, `.vtt` |
| **21** | [ScreenToGif](https://github.com/NickeManarin/ScreenToGif) | 화면 녹화·프레임 편집·GIF 내보내기 (Windows 전용) | — | `.stg` |
| **22** | **AICraft** | Freefield 기반 촬영 프리셋과 Wan 영상 생성 | — | 이미지 입력, MP4 출력 |
| **23** | **CinemaCraft** | Imagination Studio 기반 장면 구성과 영상 편집 | — | JSON 구성 저장, MP4 출력 |
| **24** | [CardCraft](./CardCraft) | 카드뉴스 제작 · 무료 한글 글꼴 35종 · 템플릿 12종 | — | .cardcraft, PNG, JPG, ZIP, MP4 또는 WebM |

---

## 🚀 빠른 시작 가이드

### 1. 일반 사용자 실행

#### Windows
[GitHub Releases](https://github.com/gochujangs33-dot/Craft-Studio/releases)에서 `ArtCraftStudio.exe`를 내려받아 쓰기 가능한 폴더에 넣고 실행합니다. `ArtCraftStudio-portable-x64.zip`은 같은 런처와 고지 문서를 담은 파일입니다.

일부 Intel 그래픽 환경의 Vulkan 시작 오류를 피하기 위해 Windows 런처는 TextureCraft를 DirectX 12로 실행합니다. 사용자가 `WGPU_BACKEND`를 지정한 경우 그 값을 유지합니다.

#### macOS (Apple Silicon / Intel)
`ArtCraftStudio-macos.dmg` 또는 `ArtCraftStudio-macos-universal.zip`에서 `ArtCraftStudio.app`을 응용 프로그램 폴더로 옮깁니다. 새 앱의 기본 설치 위치는 `~/Library/Application Support/ArtCraftStudio/apps/`이며, 기본 작업 폴더는 `~/Documents/ArtCraftStudio/SavedFiles/`입니다.

#### 앱 선택과 실행
1. 처음 실행하면 **미설치 앱**이 열립니다. 이름이나 확장자로 검색한 뒤 체크박스로 원하는 앱을 고르고 **선택 받기**를 누릅니다. 한 앱만 받으려면 그 행의 **받기**를 누르세요.
2. **모두 받기**는 검색어와 관계없이 이 플랫폼에서 사용할 수 있는 미설치 앱을 선택합니다. 기존 설치, 진행 중인 항목, 명시적으로 삭제한 앱은 건너뜁니다. 두 개씩 설치하며 실패한 앱은 개별 재시도할 수 있습니다.
3. 설치가 끝난 앱은 **설치된 앱**으로 이동합니다. 앱이 있는 상태로 다시 시작하면 이 화면이 열립니다. CutCraft는 선택 시 OpenCut 웹 바로가기를 추가합니다.
4. **라이선스**에서 런처와 24개 앱의 원문, 고지, 원본 저장소를 확인할 수 있습니다. Windows 전용 앱도 Mac의 라이선스 목록에 표시됩니다.

#### CardCraft
**미설치 앱 → CardCraft → 받기**를 눌러 설치 폴더를 선택하세요. 설치 시 약 26.5MB의 HTML 파일을 공식 릴리스에서 한 번 내려받습니다. 설치된 앱에서 **브라우저에서 열기**를 누르면 인터넷 연결 없이 사용할 수 있습니다. 원고와 사진은 브라우저에서 처리합니다. 자동 저장은 브라우저와 파일 위치에 따라 달라지므로 이동·재설치 전에는 **파일 → 프로젝트 저장**으로 작업을 보관하세요. 완성한 이미지는 브라우저의 다운로드 위치에 저장됩니다.

#### 설치 위치 및 선택형 AI 기능
- 앱 카드에서 예상 용량을 확인하고 앱마다 설치 폴더를 선택할 수 있습니다. **⋯ → 설치 위치 변경**에서 새로운 상위 폴더를 고르면 원본을 유지한 채 복사합니다. 이전 설치본이 있는 상위 폴더를 고르면 해당 설치본과 설정을 그대로 사용합니다. **기본값**으로 원래 설치 위치를 선택할 수 있습니다.
- 작업 파일 위치는 **환경설정**에서 지정합니다. 변경한 위치는 다음 저장부터 적용됩니다. AICraft와 CinemaCraft 사이를 전환할 때 작성 중인 장면은 메모리에만 유지되므로 창을 닫기 전에 **구성 저장**을 누르세요.
- AICraft와 CinemaCraft는 원본의 일부 기능을 담은 ArtCraft 전용판입니다. 프리셋 선택과 장면 구성 저장은 모델 없이 가능합니다.
- 영상 생성은 **AI 모델 관리**에서 저장 위치를 정하고 실행 환경과 원하는 모델을 각각 설치하세요. Python 3.11 또는 3.12를 권장합니다. **모두 받기**로는 모델이 설치되지 않습니다.
- Wan 2.2 TI2V-5B는 약 34.2GB, Wan 2.1 VACE-1.3B는 약 19.0GB입니다. 실행 환경과 임시 파일을 위한 공간이 추가로 필요합니다. 실제 처리 가능 여부와 속도는 GPU와 메모리에 따라 달라집니다.
- 같은 AI 저장 폴더에 두 번째 모델을 설치할 때 하드 링크를 지원하는 드라이브에서는 검증된 공통 가중치 세 파일을 공유해 최대 약 11.36GB를 절약합니다. 이미 설치한 두 모델의 파일은 자동으로 합치지 않습니다. 공유된 파일은 직접 편집하지 말고 **검사 및 복구**를 사용하세요.

---

## 📜 오픈소스 라이선스 및 고지

- **ArtCraft Studio 런처**: [Apache License 2.0](./LICENSE)
- [포함된 앱의 라이선스와 원저작자 고지](./THIRD_PARTY_NOTICES.md)
- ArtCraft Studio는 독립 통합 런처입니다. 라이선스 탭에서 앱별 라이선스 전문과 원본 저장소를 확인할 수 있습니다.

### 2. 개발 및 빌드 (Rust 환경)
```powershell
# 1. 런처 빌드 및 dist 번들 조립
powershell -ExecutionPolicy Bypass -File .\scripts\build-all.ps1

# 2. 독립형 포터블 ZIP 패키징 (Python 3)
python .\scripts\package.py

# 3. GitHub 릴리스 배포용 파일 준비 (release/launcher-assets)
powershell -ExecutionPolicy Bypass -File .\scripts\prepare-release-assets.ps1
```

전체 번들이 별도로 필요하면 `python scripts/package.py --full`로 `ArtCraftStudio-full-x64.zip`도 생성할 수 있습니다. macOS에서는 두 Rust 대상(`aarch64-apple-darwin`과 `x86_64-apple-darwin`)을 설치하고 `bash scripts/build-macos.sh`를 실행합니다.

포터블 ZIP은 `dist/SavedFiles`, `dist/custom_apps`, 앱의 `*CraftData` 설정 폴더와 이전 업데이트 백업을 제외합니다. 사용자 지정 저장 위치는 배포용 앱 폴더 밖에 두세요. 패키징 테스트는 `python -B -m unittest discover -s tests`로 실행합니다.

### 디스크 사용량 관리

- 일반 사용자는 런처에서 앱을 설치하면 됩니다. 개발용 다운로드 도구도 기본적으로 `dist/apps`에만 설치합니다.
- `python scripts/fetch_all_updates.py`는 버전 목록의 Windows 포터블 ZIP을 처리합니다. 별도 개발용 복사본이 필요하면 `--mirror`를, 새로 받은 ZIP을 보관하려면 `--keep-cache`를 추가합니다. macOS 일괄 다운로드 도구는 `KEEP_CACHE=1`일 때만 캐시를 유지합니다.
- Rust 빌드 산출물은 `cargo clean --manifest-path launcher/Cargo.toml`로 정리합니다. 다음 빌드에서 다시 생성됩니다. 개발 빌드의 디버그 심벌과 증분 컴파일은 기본으로 끕니다. 필요에 따라 `CARGO_PROFILE_DEV_DEBUG=2` 및 `CARGO_PROFILE_DEV_INCREMENTAL=true`로 켤 수 있습니다.
- 런처에 내장된 라이선스 원문은 빌드 시 압축되며, 앱별로 열어 볼 때 복원됩니다.

### 앱 연동 모듈

| 작업 | 수정할 파일 |
|---|---|
| 앱 스캔, 경로, 실행 파일 판별 | [install](./launcher/src/apps/install.rs) · [paths](./launcher/src/apps/paths.rs) · [executables](./launcher/src/apps/executables.rs) |
| 프로세스와 자동화 제어 | [process](./launcher/src/apps/process.rs) · [control](./launcher/src/apps/control.rs) |
| 버전 비교, 조회, 설치, 진행 상태 | [updater 하위 모듈](./launcher/src/updater/) |
| 앱 목록과 화면 구성 | [ui 하위 모듈](./launcher/src/ui/) |
| Windows와 macOS 파일 연결 | [assoc 하위 모듈](./launcher/src/assoc/) |
| 앱 이름, 설명, 실행 파일, 연결 확장자, Windows 전용 여부 | [registry.json](./registry.json) |
| 배포 버전과 다운로드 파일명 | [version.json](./version.json) |
| Windows용 포터블 파일 선택 | [WindowsPackages.psm1](./scripts/WindowsPackages.psm1) |
| 런처가 업데이트에 사용할 임시 스크립트와 모듈 준비 | [updater/scripts.rs](./launcher/src/updater/scripts.rs) |
| 설치 목록, 선택, 다운로드 대기열 | [ui/catalog.rs](./launcher/src/ui/catalog.rs) |
| 앱 삭제, 차단, 재설치 | [ui/app_management.rs](./launcher/src/ui/app_management.rs) |
| 라이선스 원문 검색 및 화면 표시 | [ui/licenses.rs](./launcher/src/ui/licenses.rs) |

설치 폴더에 사용자 설정을 기록하는 포터블 앱은 `registry.json`의 `bundle_files`에 배포할 파일만 나열합니다. 새 버전의 ZIP 구성이 바뀌면 이 목록과 [라이선스 고지](./THIRD_PARTY_NOTICES.md)를 함께 확인하세요.

```powershell
# 로컬 파일로 Windows 배포 파일 선택 규칙과 런처 모듈 검증
powershell -NoProfile -ExecutionPolicy Bypass -File .\tests\test_windows_packages.ps1
cargo test --locked --manifest-path launcher/Cargo.toml
```

---

## 🤖 AI 에이전트(Claude Code, Codex) 작업 안내

* 본 프로젝트는 Claude Code 및 Codex 등의 AI 에이전트가 완벽하게 연속 작업할 수 있도록 설계되었습니다.
* 세부 아키텍처 규칙, 불변 조건, 모듈 맵 및 확장 방법은 **[CLAUDE.md](./CLAUDE.md)** 및 **[AGENTS.md](./AGENTS.md)**에 표준화되어 있습니다.
