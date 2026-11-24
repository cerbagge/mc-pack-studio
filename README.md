# 마크 팩 스튜디오 (MC Pack Studio)

마인크래프트 **Java Edition** 리소스팩을 만드는 Windows 데스크톱 도구입니다. (v1.1.0, Rust + egui)

## 기능

| 화면 | 하는 일 |
| --- | --- |
| 아이템 목록 | 설치된 클라이언트 jar 에서 블록·아이템·엔티티·효과 아이콘을 읽어 격자로 보여 줍니다. 이름은 런처가 내려받아 둔 한국어 언어 파일(`ko_kr.json`)에서 읽고, 한국어로도 검색할 수 있습니다. 고른 항목을 3D 모델 적용, 텍스처 편집, 명령어 만들기로 넘깁니다. |
| 팩 정보 | 새 팩 만들기/기존 팩 열기, 대상 버전(1.6.1 ~ 26.3) 선택, `pack.mcmeta` 저장, zip 내보내기, jar 선택 |
| 3D 모델 | 블록벤치 `.bbmodel`(Java Block/Item 형식) 또는 내보낸 `.json` 을 아이템·블록에 씌웁니다. 아이템은 전체 교체 / `custom_model_data` / `item_model` 중에서 고릅니다. 몹은 OptiFine `.jem` 을 설치합니다. 3D 미리보기를 드래그해 돌려 볼 수 있습니다. |
| 픽셀 편집 | 연필·지우개·채우기·스포이트, 되돌리기(Ctrl+Z/Y), 격자, 휠 확대. 프레임을 추가하면 텍스처 애니메이션(`.png.mcmeta`)을 만듭니다. |
| 몹 애니메이션 | `.jem` 파트에 회전·흔들기·떠다니기·걸을 때 흔들기 프리셋이나 직접 쓴 표현식을 넣습니다. |
| 아이템 꾸미기 | 이름(지우기 포함)·색·로어·인챈트·광택·툴팁 숨기기·`custom_model_data`·`item_model` 을 고르면 대상 버전 문법의 `/give` 명령어를 만듭니다. |
| NBT 편집 | `level.dat`, `playerdata/*.dat` 의 태그를 트리로 보고 고칩니다. 아이템의 커스텀 이름 지우기를 지원하고, 저장할 때마다 `.bak-<시각>` 백업을 만듭니다. |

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
