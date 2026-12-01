# 마크 팩 스튜디오 (MC Pack Studio)

마인크래프트 **Java Edition** 리소스팩을 만드는 Windows 데스크톱 도구입니다. (v2.1.0, Rust + egui)

## 기능

| 화면 | 하는 일 |
| --- | --- |
| 아이템 목록 | 설치된 클라이언트 jar 에서 블록·아이템·엔티티·효과 아이콘을 읽어 격자로 보여 줍니다. 이름은 런처가 내려받아 둔 한국어 언어 파일(`ko_kr.json`)에서 읽고, 한국어로도 검색할 수 있습니다. 고른 항목을 3D 모델 적용, 텍스처 편집, 명령어 만들기로 넘깁니다. |
| 팩 정보 | 새 팩 만들기/기존 팩 열기, 대상 버전(1.6.1 ~ 26.3) 선택, `pack.mcmeta` 저장, zip 내보내기, jar 선택 |
| 3D 모델 | 블록벤치 `.bbmodel`(Java Block/Item 형식) 또는 내보낸 `.json` 을 아이템·블록에 씌웁니다. 아이템은 전체 교체 / `custom_model_data` / `item_model` 중에서 고릅니다. 몹은 OptiFine `.jem` 을 설치합니다. 3D 미리보기를 드래그해 돌려 볼 수 있습니다. |
| 픽셀 편집 | 연필·지우개·채우기·스포이트, 되돌리기(Ctrl+Z/Y), 격자, 휠 확대. 프레임을 추가하면 텍스처 애니메이션(`.png.mcmeta`)을 만듭니다. |
| GUI 화면 | jar 의 `textures/gui` 그림(인벤토리·상자·화로 같은 보관함 화면, 버튼·핫바·하트 같은 화면 조각)을 폴더별로 고르고 한국어 이름으로 찾습니다. 미리보기와 9분할 설정을 보여 주고, 픽셀 편집기로 고치거나 PNG 로 바꾸기·내보내기, 게임 원본으로 되돌리기를 합니다. |
| 몹 애니메이션 | `.jem` 파트에 회전·흔들기·떠다니기·걸을 때 흔들기 프리셋이나 직접 쓴 표현식을 넣습니다. |
| 아이템 꾸미기 | 이름(지우기 포함)·색·로어·인챈트·광택·툴팁 숨기기·`custom_model_data`·`item_model` 을 고르면 대상 버전 문법의 `/give` 명령어를 만듭니다. |
| NBT 편집 | `level.dat`, `playerdata/*.dat` 의 태그를 트리로 보고 고칩니다. 아이템의 커스텀 이름 지우기를 지원하고, 저장할 때마다 `.bak-<시각>` 백업을 만듭니다. |
| 셰이더 | 코어·후처리 셰이더 작업 공간입니다. **코드 편집** (VS Code 식 배치): 폴더 트리 탐색기(M 팩에서 수정 · U 팩 새 파일 · ● 반영 안 됨), 탭 편집기(줄 번호·문법 색칠·들여쓰기 안내선·찾기/바꾸기, 줄 번호 옆 수정 표시), 오른쪽 정보 줄(수정한 줄·찾은 글자·오류·경고·커서 위치, 눌러서 이동), 아래 패널(문제·연결·입력·상수·정보·원본 비교·작업 내역, Ctrl+J), 상태 표시줄, Ctrl+S 로 팩에 반영, 검사(glslang 컴파일 + 불러오기·입출력·효과 JSON 참조), 백업 저장/불러오기. **후처리 스택**: 블룸·비네트·색 보정·색온도·색수차·흐림·선명하게·픽셀화·흑백·반전·필름 그레인을 프리셋과 슬라이더로 조절합니다. **셰이더 그래프**: 노드를 이어 효과를 만들고 GLSL 을 자동 생성합니다. 스택과 그래프는 예시 화면(최근 스크린샷)에 실시간으로 미리 보이고, 버전에 맞는 셰이더·효과 JSON 으로 팩에 적용됩니다. |

## 자동 업데이트

시작할 때 GitHub 릴리즈에서 새 버전을 확인하고, 있으면 알림 창을 띄웁니다. '지금 업데이트'를 누르면 새 zip 을 받아 `mc-pack-studio.exe` 를 바꾸고 다시 시작합니다. 설정에서 자동 확인을 끌 수 있고, 도움말 메뉴의 '업데이트 확인'으로 직접 확인할 수 있습니다. v2.0.0 이하에는 이 기능이 없으므로 v2.1.0 은 한 번 직접 받아 설치해야 합니다.

## 버전별 처리

| 구간 | 처리 |
| --- | --- |
| 1.6.1 – 1.7.10 | 텍스처만 지원 (JSON 모델 없음) |
| 1.8 – 1.12.2 | `textures/blocks`, `textures/items` 복수형 폴더, 모델 전체 교체 |
| 1.13 – 1.21.3 | 1.14 부터 `overrides` + `custom_model_data` |
| 1.20.5 + | `/give` 를 데이터 컴포넌트 문법으로 생성, 1.21.5 + 는 SNBT 텍스트 |
| 1.21.2 + | `item_model` 컴포넌트 |
| 1.21.4 + | `assets/<ns>/items/*.json` 모델 정의 (`range_dispatch`) |
| 1.21.9 + | `pack.mcmeta` 에 `min_format`/`max_format` |

`pack_format` 번호 출처는 [Minecraft Wiki – Pack format](https://minecraft.wiki/w/Pack_format) 입니다. 26.2, 26.3 값은 원문에서 확인하지 못했으므로, 맞지 않으면 팩 정보에서 포맷 번호를 직접 입력하십시오.

### 셰이더 구간

| 구간 | 구조 |
| --- | --- |
| 1.8 – 1.16 | 후처리만: `shaders/post/*.json`(체인) + `shaders/program/*`, GLSL 110/120 |
| 1.17 – 1.21.1 | 코어 셰이더 + 후처리 체인, `#moj_import`, GLSL 150 |
| 1.21.2 – 1.21.x | `post_effect/*.json` + `shaders/post/*`, GLSL 150 |
| 26.x | `#include`, GLSL 330, std140 uniform 블록 |

후처리 효과는 게임이 정해진 때에만 씁니다 (크리퍼·거미·엔더맨 관전 시점, 메뉴 배경 흐림, 1.16 – 1.21.x 의 '화려하게!' 투명도 등). 마크 팩 스튜디오는 고른 바닐라 효과 뒤에 패스를 덧붙이는 방식으로 적용합니다.

## 알아 둘 점

- **몹 모델과 모델 애니메이션은 바닐라 Java 에서 동작하지 않습니다.** OptiFine 또는 Entity Model Features(EMF) 모드가 `optifine/cem/*.jem` 을 읽어야 보입니다.
- 이름·로어·태그는 리소스팩이 아니라 아이템 데이터입니다. 그래서 `/give` 명령어로 만들거나 NBT 편집에서 직접 고칩니다.
- 게임 텍스처와 모델은 앱에 들어 있지 않습니다. 사용자의 `%APPDATA%\.minecraft\versions\<버전>\<버전>.jar` 에서 읽습니다.
- NBT 를 저장하기 전에 게임에서 월드를 닫으십시오. 열린 상태로 저장하면 게임이 덮어씁니다.

## 빌드

```powershell
cargo build --release
```

결과물: `target\release\mc-pack-studio.exe`

```powershell
cargo test
```

## 디자인

화면 규칙은 [`design/`](design/) 의 디자인 시스템(토큰, 컴포넌트 지침)을 따르고, 코드는 [`src/theme.rs`](src/theme.rs) 에 있습니다. 시각 규칙은 Figma 커뮤니티 키트 *Minecraft Hack GUI (4)* 를 이 프로그램에 맞게 바꾼 것입니다. 키트의 그림·글꼴(Minecraft Ten)·로고는 쓰지 않았습니다.

## 라이선스

[MIT](LICENSE) 라이선스입니다.

실행 파일에는 셰이더 컴파일 검사를 위해 [glslang](https://github.com/KhronosGroup/glslang) 이 들어 있습니다. 라이선스 고지는 [THIRD_PARTY_LICENSES/glslang-LICENSE.txt](THIRD_PARTY_LICENSES/glslang-LICENSE.txt) 에 있습니다.

Minecraft 는 Mojang Studios 의 상표입니다. 이 프로젝트는 Mojang·Microsoft 와 관계가 없는 비공식 도구입니다.
