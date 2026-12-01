//! GUI 화면 텍스처 (textures/gui): 폴더 묶음과 한국어 설명.

use serde_json::Value;

pub const ROOT: &str = "assets/minecraft/textures/gui/";

/// gui 폴더 아래 경로(예: "container/furnace.png")에서 폴더 부분. 바로 아래 파일은 "".
pub fn folder(rel: &str) -> &str {
    rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

/// 목록에 있는 폴더와 파일 수 (경로순)
pub fn folders(list: &[String]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for rel in list {
        let d = folder(rel);
        match out.iter_mut().find(|(f, _)| f == d) {
            Some((_, n)) => *n += 1,
            None => out.push((d.to_string(), 1)),
        }
    }
    out.sort();
    out
}

/// 폴더 이름표: "한국어 (경로)". 모르는 폴더는 경로만.
pub fn folder_label(dir: &str) -> String {
    if dir.is_empty() {
        return "기본 화면 (gui)".into();
    }
    let ko = FOLDERS.iter().find(|(k, _)| *k == dir).map(|(_, v)| *v).or_else(|| {
        let last = dir.rsplit('/').next().unwrap_or(dir);
        FOLDERS.iter().find(|(k, _)| *k == last).map(|(_, v)| *v)
    });
    match ko {
        Some(k) => format!("{k} ({dir})"),
        None => dir.to_string(),
    }
}

/// 파일 설명 (알려진 것만). rel 은 gui 폴더 아래 경로.
pub fn label(rel: &str) -> Option<String> {
    let stem = rel.strip_suffix(".png").unwrap_or(rel);
    if let Some(n) = stem.strip_prefix("title/background/panorama_") {
        return Some(format!("타이틀 배경 파노라마 {n}"));
    }
    FILES.iter().find(|(k, _)| *k == stem).map(|(_, v)| v.to_string())
}

/// .png.mcmeta 의 gui·animation 항목을 한 줄 설명으로 바꾼다
pub fn describe_meta(meta: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let s = &meta["gui"]["scaling"];
    match s["type"].as_str() {
        Some("nine_slice") => {
            let border = match &s["border"] {
                Value::Number(n) => format!("{n}px"),
                Value::Object(o) => ["left", "top", "right", "bottom"].iter().map(|k| o.get(*k).map(|v| v.to_string()).unwrap_or_else(|| "0".into())).collect::<Vec<_>>().join("·") + "px",
                _ => "?".into(),
            };
            out.push(format!("늘이는 방식: 9분할 (기준 {}×{}, 테두리 {border}) - 테두리는 그대로 두고 가운데만 늘어납니다", s["width"], s["height"]));
        }
        Some("tile") => out.push(format!("늘이는 방식: 바둑판 반복 ({}×{} 단위)", s["width"], s["height"])),
        Some("stretch") => out.push("늘이는 방식: 늘이기".into()),
        _ => {}
    }
    if meta["animation"].is_object() {
        out.push("애니메이션이 있는 그림입니다 (세로로 프레임이 이어져 있습니다)".into());
    }
    out
}

const FOLDERS: &[(&str, &str)] = &[
    ("container", "보관함 화면"),
    ("container/creative_inventory", "크리에이티브 인벤토리"),
    ("creative_inventory", "크리에이티브 인벤토리"),
    ("sprites", "화면 조각"),
    ("hud", "HUD"),
    ("heart", "하트"),
    ("locator_bar_dot", "위치 표시 막대 점"),
    ("widget", "버튼·위젯"),
    ("advancements", "발전 과제"),
    ("backgrounds", "배경"),
    ("slot", "빈 슬롯 아이콘"),
    ("recipe_book", "레시피 책"),
    ("icon", "아이콘"),
    ("boss_bar", "보스 막대"),
    ("server_list", "서버 목록"),
    ("friends", "친구"),
    ("signs", "표지판 편집 화면"),
    ("hanging_signs", "매다는 표지판 편집 화면"),
    ("realms", "Realms"),
    ("statistics", "통계"),
    ("toast", "알림 팝업"),
    ("title", "타이틀 화면"),
    ("background", "배경"),
    ("world_list", "세계 목록"),
    ("transferable_list", "옮기기 목록"),
    ("social_interactions", "플레이어 관리"),
    ("notification", "알림"),
    ("spectator", "관전 모드"),
    ("realm_status", "Realms 상태"),
    ("pending_invite", "받은 초대"),
    ("player_list", "플레이어 목록"),
    ("pause_menu", "일시 정지 메뉴"),
    ("dialog", "대화 상자"),
    ("tooltip", "툴팁"),
    ("gamemode_switcher", "게임 모드 전환"),
    ("popup", "팝업"),
    ("villager", "주민 거래"),
    ("enchanting_table", "마법 부여대"),
    ("loom", "베틀"),
    ("bundle", "꾸러미"),
    ("beacon", "신호기"),
    ("stonecutter", "석재 절단기"),
    ("cartography_table", "지도 제작대"),
    ("crafter", "제작기"),
    ("brewing_stand", "양조기"),
    ("anvil", "모루"),
    ("smoker", "훈연기"),
    ("inventory", "인벤토리"),
    ("furnace", "화로"),
    ("blast_furnace", "용광로"),
    ("horse", "말"),
    ("smithing", "대장장이 작업대"),
    ("grindstone", "숫돌"),
    ("presets", "세계 프리셋"),
];

const FILES: &[(&str, &str)] = &[
    // 보관함 화면
    ("container/anvil", "모루"),
    ("container/beacon", "신호기"),
    ("container/blast_furnace", "용광로"),
    ("container/brewing_stand", "양조기"),
    ("container/cartography_table", "지도 제작대"),
    ("container/crafter", "제작기"),
    ("container/crafting_table", "제작대"),
    ("container/dispenser", "발사기·공급기"),
    ("container/enchanting_table", "마법 부여대"),
    ("container/furnace", "화로"),
    ("container/gamemode_switcher", "게임 모드 전환"),
    ("container/generic_54", "상자·큰 상자·엔더 상자"),
    ("container/grindstone", "숫돌"),
    ("container/hopper", "호퍼"),
    ("container/horse", "말 인벤토리"),
    ("container/inventory", "인벤토리"),
    ("container/loom", "베틀"),
    ("container/nautilus", "앵무조개 인벤토리"),
    ("container/shulker_box", "셜커 상자"),
    ("container/smithing", "대장장이 작업대"),
    ("container/smoker", "훈연기"),
    ("container/stonecutter", "석재 절단기"),
    ("container/villager", "주민 거래"),
    ("container/villager2", "주민 거래"),
    ("container/stats_icons", "통계 아이콘"),
    ("container/bundle", "꾸러미"),
    // 기본 화면
    ("book", "책"),
    ("recipe_book", "레시피 책"),
    ("menu_background", "메뉴 배경"),
    ("menu_list_background", "메뉴 목록 배경"),
    ("inworld_menu_background", "게임 중 메뉴 배경"),
    ("inworld_menu_list_background", "게임 중 메뉴 목록 배경"),
    ("header_separator", "메뉴 위쪽 구분선"),
    ("footer_separator", "메뉴 아래쪽 구분선"),
    ("inworld_header_separator", "게임 중 메뉴 위쪽 구분선"),
    ("inworld_footer_separator", "게임 중 메뉴 아래쪽 구분선"),
    ("tab_header_background", "탭 머리 배경"),
    ("options_background", "옵션 배경 (옛 버전)"),
    ("light_dirt_background", "밝은 흙 배경 (옛 버전)"),
    ("demo_background", "체험판 안내 배경"),
    ("icons", "체력·배고픔·조준점 등 HUD 아이콘 (1.20.1 이하)"),
    ("widgets", "버튼·핫바 (1.20.1 이하)"),
    ("bars", "보스 막대 (1.20.1 이하)"),
    ("resource_packs", "리소스팩 화면 아이콘 (1.20.1 이하)"),
    ("server_selection", "서버 목록 아이콘 (1.20.1 이하)"),
    ("spectator_widgets", "관전 모드 아이콘 (1.20.1 이하)"),
    ("accessibility", "접근성 버튼 아이콘 (1.20.1 이하)"),
    ("checkbox", "체크 상자 (1.20.1 이하)"),
    ("slider", "슬라이더 (1.20.1 이하)"),
    ("toasts", "알림 팝업 (1.20.1 이하)"),
    ("recipe_button", "레시피 책 버튼 (1.20.1 이하)"),
    ("social_interactions", "플레이어 관리 아이콘 (1.20.1 이하)"),
    ("report_button", "신고 버튼 (1.20.1 이하)"),
    ("unseen_notification", "새 알림 표시 (1.20.1 이하)"),
    ("world_selection", "세계 목록 아이콘 (1.20.1 이하)"),
    ("stream_indicator", "방송 표시 (옛 버전)"),
    ("tab_button", "탭 버튼 (1.20.1 이하)"),
    // 타이틀
    ("title/minecraft", "타이틀 로고"),
    ("title/edition", "에디션 글자 (Java Edition)"),
    ("title/mojangstudios", "Mojang Studios 시작 로고"),
    ("title/minceraft", "타이틀 로고 (드물게 나오는 오타판)"),
    ("title/realms", "Realms 로고"),
    ("title/background/panorama_overlay", "타이틀 배경 덮개"),
    // 화면 조각 (1.20.2+)
    ("sprites/widget/button", "버튼"),
    ("sprites/widget/button_highlighted", "버튼 (마우스를 올렸을 때)"),
    ("sprites/widget/button_disabled", "버튼 (누를 수 없을 때)"),
    ("sprites/widget/slider", "슬라이더 바탕"),
    ("sprites/widget/slider_highlighted", "슬라이더 바탕 (마우스를 올렸을 때)"),
    ("sprites/widget/slider_handle", "슬라이더 손잡이"),
    ("sprites/widget/slider_handle_highlighted", "슬라이더 손잡이 (마우스를 올렸을 때)"),
    ("sprites/widget/checkbox", "체크 상자"),
    ("sprites/widget/checkbox_selected", "체크 상자 (선택됨)"),
    ("sprites/widget/text_field", "입력 칸"),
    ("sprites/widget/text_field_highlighted", "입력 칸 (선택됨)"),
    ("sprites/widget/scroller", "스크롤 막대"),
    ("sprites/widget/scroller_background", "스크롤 막대 바탕"),
    ("sprites/hud/hotbar", "핫바"),
    ("sprites/hud/hotbar_selection", "핫바 선택 칸"),
    ("sprites/hud/hotbar_offhand_left", "보조 손 칸 (왼쪽)"),
    ("sprites/hud/hotbar_offhand_right", "보조 손 칸 (오른쪽)"),
    ("sprites/hud/crosshair", "조준점"),
    ("sprites/hud/experience_bar_background", "경험치 막대 바탕"),
    ("sprites/hud/experience_bar_progress", "경험치 막대 채움"),
    ("sprites/hud/food_full", "배고픔 (가득)"),
    ("sprites/hud/food_half", "배고픔 (반)"),
    ("sprites/hud/food_empty", "배고픔 (빈 칸)"),
    ("sprites/hud/armor_full", "방어력 (가득)"),
    ("sprites/hud/armor_half", "방어력 (반)"),
    ("sprites/hud/armor_empty", "방어력 (빈 칸)"),
    ("sprites/hud/air", "산소 거품"),
    ("sprites/hud/air_bursting", "산소 거품 (터짐)"),
    ("sprites/hud/heart/full", "하트 (가득)"),
    ("sprites/hud/heart/half", "하트 (반)"),
    ("sprites/hud/heart/container", "하트 (빈 칸)"),
    ("sprites/hud/jump_bar_background", "말 점프 막대 바탕"),
    ("sprites/hud/jump_bar_progress", "말 점프 막대 채움"),
    ("sprites/container/slot", "슬롯"),
    ("sprites/tooltip/background", "툴팁 바탕"),
    ("sprites/tooltip/frame", "툴팁 테두리"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn folders_and_labels() {
        let list: Vec<String> = ["book.png", "container/furnace.png", "container/hopper.png", "sprites/hud/heart/full.png"].iter().map(|s| s.to_string()).collect();
        assert_eq!(folders(&list), vec![("".into(), 1), ("container".into(), 2), ("sprites/hud/heart".into(), 1)]);
        assert_eq!(folder_label("container"), "보관함 화면 (container)");
        assert_eq!(folder_label("sprites/hud/heart"), "하트 (sprites/hud/heart)");
        assert_eq!(folder_label("unknown_dir"), "unknown_dir");
        assert_eq!(label("container/furnace.png").as_deref(), Some("화로"));
        assert_eq!(label("title/background/panorama_3.png").as_deref(), Some("타이틀 배경 파노라마 3"));
        assert_eq!(label("container/unknown.png"), None);
    }

    #[test]
    fn meta_description() {
        let m = json!({"gui": {"scaling": {"type": "nine_slice", "width": 200, "height": 20, "border": 3}}});
        assert!(describe_meta(&m)[0].contains("9분할 (기준 200×20, 테두리 3px)"));
        let m = json!({"gui": {"scaling": {"type": "nine_slice", "width": 8, "height": 8, "border": {"left": 1, "top": 2, "right": 1, "bottom": 2}}}, "animation": {}});
        let d = describe_meta(&m);
        assert!(d[0].contains("테두리 1·2·1·2px"));
        assert_eq!(d.len(), 2);
    }
}
