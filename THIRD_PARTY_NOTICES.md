# ArtCraft Studio — 오픈소스 라이선스 및 고지 (Third-Party Notices)

## 1. ArtCraft Studio 런처 라이선스 및 상표권 고지

- **ArtCraft Studio (Craft-Studio) 런처 및 스크립트**: **Apache License 2.0** ([LICENSE](./LICENSE))
- **독립 프로젝트 고지 (Non-Affiliation / Trademark Notice)**:
  - **ArtCraft Studio**는 아래 오픈소스 애플리케이션들을 한곳에서 실행·관리하기 위해 제작된 **독립 통합 런처 및 배포 번들**입니다.
  - 본 프로젝트는 `storytold`, `tangency-labs`, `golbin (Edward Kim)`, `OpenCut-app`의 공식 제품이 아니며, 각 프로젝트의 명칭·로고·상표권은 해당 원저작자에게 귀속됩니다.
  - 본 문서에 언급된 상용 제품명(Adobe®, Microsoft®, Autodesk®, SolidWorks®, 한컴오피스® 등)은 기능 비교를 위한 참고 표기이며 각 소유자의 등록 상표입니다.

---

## 2. 포함된 오픈소스 소프트웨어 목록 (19종)

아래 모든 소프트웨어는 허용적(Permissive) 오픈소스 라이선스(`Apache-2.0`, `MIT`)로 배포되며, 각 원저작자의 저작권 및 라이선스 조건을 따릅니다.

| # | 프로그램 | 원저작자 / 공식 저장소 | 라이선스 | 원본 변경 여부 |
|---:|---|---|---|---|
| 1 | **PhotoCraft** | [storytold/photocraft](https://github.com/storytold/photocraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 2 | **VectorCraft** | [storytold/vectorcraft](https://github.com/storytold/vectorcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 3 | **FilmCraft** | [storytold/filmcraft](https://github.com/storytold/filmcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 4 | **LightCraft** | [storytold/lightcraft](https://github.com/storytold/lightcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 5 | **PdfCraft** | [storytold/pdfcraft](https://github.com/storytold/pdfcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 6 | **EffectCraft** | [storytold/effectcraft](https://github.com/storytold/effectcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 7 | **DesignCraft** | [storytold/designcraft](https://github.com/storytold/designcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 8 | **FigCraft** | [storytold/figcraft](https://github.com/storytold/figcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 9 | **TextureCraft** | [storytold/texturecraft](https://github.com/storytold/texturecraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 10 | **MaterialCraft** | [storytold/materialcraft](https://github.com/storytold/materialcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 11 | **WordCraft** | [storytold/wordcraft](https://github.com/storytold/wordcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 12 | **SoundCraft** | [storytold/soundcraft](https://github.com/storytold/soundcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 13 | **DeckCraft** | [storytold/deckcraft](https://github.com/storytold/deckcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 14 | **CADCraft** | [storytold/cadcraft](https://github.com/storytold/cadcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 15 | **GridCraft** | [storytold/gridcraft](https://github.com/storytold/gridcraft) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 16 | **Craft Anything** | [storytold/craft-anything](https://github.com/storytold/craft-anything) | Apache-2.0 OR MIT | 원본 그대로 (Unmodified) |
| 17 | **SolidCraft** | [tangency-labs/solidcraft](https://github.com/tangency-labs/solidcraft) | MIT OR Apache-2.0 + Brand (`LICENSE-BRAND`) | 원본 그대로 (Unmodified) |
| 18 | **HOP (HopCraft)** | [golbin/hop](https://github.com/golbin/hop) — Copyright (c) 2025-2026 Edward Kim | MIT | 원본 그대로 (Unmodified) |
| 19 | **CutCraft (OpenCut)** | [OpenCut-app/opencut-classic](https://github.com/OpenCut-app/opencut-classic) | MIT | 런처 연동용 래퍼/원본 기반 |

### 번들 폰트 라이선스
- 각 `storytold/*` 및 `SolidCraft` 앱 폴더에는 SIL Open Font License 1.1 (`OFL-*.txt`) 폰트가 포함되어 있으며, 배포 시 해당 `OFL-*.txt` 라이선스 전문을 그대로 유지합니다.

---

## 3. 원본 소프트웨어 변경 내역 고지 (Modifications Notice)

`Apache License 2.0` 제4조 (b)항에 따라, 원본 소프트웨어를 수정하여 재배포할 경우 변경 사실을 명확히 고지해야 합니다.

- **기본 번들(`apps/<id>/`)**: ArtCraft Studio 배포판에 포함된 `storytold/*`, `SolidCraft`, `HOP` 실행 파일은 각 공식 GitHub Releases에서 내려받은 **미수정 원본 바이너리(Unmodified Official Binaries)** 를 그대로 포함합니다.
- **런처 연동 동작 (외부 래핑)**: ArtCraft Studio 런처는 각 앱의 바이너리를 수정하지 않고, 실행 시 작업 디렉터리(`SavedFiles/<AppName>`) 지정 및 OS 파일 확장자 연결(Windows `HKCU\Software\Classes` / macOS `LaunchServices`)만 수행합니다.
- **향후 원본 수정 시 기록 표 (`custom_apps/` 또는 포크 빌드 배포 시 작성)**:

| 날짜 | 대상 앱 | 기반 버전 | 변경 내용 요약 | 라이선스 준수 확인 |
|---|---|---|---|---|
| *(해당 없음)* | — | — | 현재 배포판에는 수정된 상위 앱 바이너리가 포함되지 않았습니다. | 원저작자 `LICENSE`/`NOTICE` 유지 |

---

## 4. 라이선스 전문 파일 위치

배포판에서 각 소프트웨어의 `LICENSE` 및 `NOTICE` 전문은 아래 경로에서 확인할 수 있습니다.

- **Windows 포터블/설치판**:
  - 루트: `LICENSE`, `THIRD_PARTY_NOTICES.md`
  - 통합 모음: `LICENSES/` (`<app>-LICENSE-APACHE`, `<app>-LICENSE-MIT`, `<app>-NOTICE`, `hop-LICENSE`)
  - 개별 앱 폴더: `apps/<id>/LICENSE*`, `apps/<id>/NOTICE`, `apps/<id>/OFL-*.txt`
- **macOS (`.dmg` / `.zip` / `.app`)**:
  - 번들 내부: `ArtCraftStudio.app/Contents/Resources/LICENSE`, `THIRD_PARTY_NOTICES.md`, `LICENSES/`
  - DMG / ZIP 최상위: `LICENSE`, `THIRD_PARTY_NOTICES.md`

---

## 5. 설치 안내 (Windows / macOS)

### Windows
1. [GitHub Releases](https://github.com/gochujangs33-dot/Craft-Studio/releases)에서 `ArtCraftStudio-portable-x64.zip`을 다운로드합니다.
2. 압축을 해제하고 `ArtCraftStudio.exe`를 실행합니다. (최초 실행 시 미등록 확장자가 자동 연결됩니다.)

### macOS (Apple Silicon)
1. [GitHub Releases](https://github.com/gochujangs33-dot/Craft-Studio/releases)에서 `ArtCraftStudio-macos.dmg` (또는 `ArtCraftStudio-macos-universal.zip`)를 다운로드합니다.
2. `.dmg`를 열고 `ArtCraftStudio.app`을 **`Applications`** 폴더로 드래그하여 설치합니다.
3. 최초 실행 시 macOS 보안(Gatekeeper) 경고가 표시되면, **시스템 설정 → 개인정보 보호 및 보안 → '확인 없이 열기'** 를 누르거나 터미널에서 아래 명령을 실행합니다.
   ```bash
   xattr -cr /Applications/ArtCraftStudio.app
   ```
4. 이후 런처 내 **[업데이트 센터]** 에서 DMG 재설치 없이 앱과 런처 자체를 바로 업데이트할 수 있습니다.
