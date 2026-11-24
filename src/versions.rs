//! Java Edition 버전별 리소스팩 포맷과 기능 경계.
//! 출처: https://minecraft.wiki/w/Pack_format (26.x 값은 미확정일 수 있어 사용자 지정 포맷 입력을 함께 제공)

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct McVersion {
    pub label: &'static str,
    /// 해당 구간의 최저 버전 (비교용)
    pub ver: (u32, u32, u32),
    pub format: (u32, u32),
}

const fn v(label: &'static str, ver: (u32, u32, u32), major: u32, minor: u32) -> McVersion {
    McVersion { label, ver, format: (major, minor) }
}

pub const VERSIONS: &[McVersion] = &[
    v("1.6.1 – 1.7.10", (1, 6, 1), 1, 0),
    v("1.8 – 1.8.9", (1, 8, 0), 1, 0),
    v("1.9 – 1.10.2", (1, 9, 0), 2, 0),
    v("1.11 – 1.12.2", (1, 11, 0), 3, 0),
    v("1.13 – 1.13.2", (1, 13, 0), 4, 0),
    v("1.14 – 1.14.4", (1, 14, 0), 4, 0),
    v("1.15 – 1.16.1", (1, 15, 0), 5, 0),
    v("1.16.2 – 1.16.5", (1, 16, 2), 6, 0),
    v("1.17 – 1.17.1", (1, 17, 0), 7, 0),
    v("1.18 – 1.18.2", (1, 18, 0), 8, 0),
    v("1.19 – 1.19.2", (1, 19, 0), 9, 0),
    v("1.19.3", (1, 19, 3), 12, 0),
    v("1.19.4", (1, 19, 4), 13, 0),
    v("1.20 – 1.20.1", (1, 20, 0), 15, 0),
    v("1.20.2", (1, 20, 2), 18, 0),
    v("1.20.3 – 1.20.4", (1, 20, 3), 22, 0),
    v("1.20.5 – 1.20.6", (1, 20, 5), 32, 0),
    v("1.21 – 1.21.1", (1, 21, 0), 34, 0),
    v("1.21.2 – 1.21.3", (1, 21, 2), 42, 0),
    v("1.21.4", (1, 21, 4), 46, 0),
    v("1.21.5", (1, 21, 5), 55, 0),
    v("1.21.6", (1, 21, 6), 63, 0),
    v("1.21.7 – 1.21.8", (1, 21, 7), 64, 0),
    v("1.21.9 – 1.21.10", (1, 21, 9), 69, 0),
    v("1.21.11", (1, 21, 11), 75, 0),
    v("26.1 – 26.1.2", (26, 1, 0), 84, 0),
    v("26.2", (26, 2, 0), 88, 0),
    v("26.3", (26, 3, 0), 97, 1),
];

impl McVersion {
    fn at_least(&self, a: u32, b: u32, c: u32) -> bool {
        self.ver >= (a, b, c)
    }
    /// JSON 블록/아이템 모델 (1.8+)
    pub fn json_models(&self) -> bool {
        self.at_least(1, 8, 0)
    }
    /// `item/generated` 부모 (1.9+), 그 이전은 `builtin/generated`
    pub fn item_generated_parent(&self) -> &'static str {
        if self.at_least(1, 9, 0) { "item/generated" } else { "builtin/generated" }
    }
    /// 1.13 이전에는 textures/blocks, textures/items 복수형 폴더
    pub fn tex_dir(&self, block: bool) -> &'static str {
        match (self.at_least(1, 13, 0), block) {
            (true, true) => "block",
            (true, false) => "item",
            (false, true) => "blocks",
            (false, false) => "items",
        }
    }
    /// 모델 JSON 안의 리소스 경로에 `minecraft:` 네임스페이스를 붙일지
    pub fn ns(&self, path: &str) -> String {
        if self.at_least(1, 13, 0) { format!("minecraft:{path}") } else { path.to_string() }
    }
    /// overrides + custom_model_data predicate (1.14 – 1.21.3)
    pub fn cmd_overrides(&self) -> bool {
        self.at_least(1, 14, 0) && !self.item_definitions()
    }
    /// assets/<ns>/items/*.json 아이템 모델 정의 (1.21.4+)
    pub fn item_definitions(&self) -> bool {
        self.at_least(1, 21, 4)
    }
    /// item_model 데이터 컴포넌트 (1.21.2+)
    pub fn item_model_component(&self) -> bool {
        self.at_least(1, 21, 2)
    }
    /// 데이터 컴포넌트 문법 `id[...]` (1.20.5+)
    pub fn components(&self) -> bool {
        self.at_least(1, 20, 5)
    }
    /// 텍스트 컴포넌트를 SNBT 로 저장 (1.21.5+), 이전은 JSON 문자열
    pub fn snbt_text(&self) -> bool {
        self.at_least(1, 21, 5)
    }
    /// 1.13 이상: 이름이 JSON 텍스트, 이전은 일반 문자열(§ 코드)
    pub fn json_names(&self) -> bool {
        self.at_least(1, 13, 0)
    }
    /// 로어가 JSON 텍스트 (1.14+)
    pub fn json_lore(&self) -> bool {
        self.at_least(1, 14, 0)
    }
    /// pack.mcmeta 에 min_format/max_format 사용 (1.21.9+)
    pub fn min_max_format(&self) -> bool {
        self.at_least(1, 21, 9)
    }
}

pub fn latest_index() -> usize {
    VERSIONS.len() - 1
}

/// pack_format 숫자로 가장 가까운 버전 인덱스를 찾는다 (같은 포맷이면 마지막 구간).
pub fn index_for_format(major: u32) -> usize {
    VERSIONS.iter().rposition(|v| v.format.0 <= major).unwrap_or(0)
}

/// `.minecraft/versions/<id>` 폴더 이름으로 버전 인덱스를 추정한다.
pub fn index_for_version_id(id: &str) -> Option<usize> {
    // "fabric-loader-0.16.9-1.21.4" 처럼 앞에 다른 숫자가 붙는 경우를 위해 마지막 a.b(.c) 묶음을 사용
    let groups: Vec<Vec<u32>> = id
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|s| s.contains('.'))
        .map(|s| s.split('.').filter_map(|n| n.parse().ok()).collect())
        .collect();
    let nums = groups.into_iter().rev().find(|g| g.len() >= 2 && (g[0] == 1 || g[0] >= 20))?;
    let t = (nums[0], nums[1], *nums.get(2).unwrap_or(&0));
    VERSIONS.iter().rposition(|v| v.ver <= t)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(id: &str) -> McVersion {
        VERSIONS[index_for_version_id(id).unwrap()]
    }
    #[test]
    fn version_id_mapping() {
        assert_eq!(at("1.12.2").label, "1.11 – 1.12.2");
        assert_eq!(at("1.21.4").label, "1.21.4");
        assert_eq!(at("fabric-loader-0.16.9-1.21.4").label, "1.21.4");
        assert_eq!(at("26.1.2").label, "26.1 – 26.1.2");
        assert_eq!(at("1.8.9").label, "1.8 – 1.8.9");
        assert_eq!(index_for_format(46), 19);
    }
    #[test]
    fn eras() {
        let v12 = at("1.12.2");
        assert_eq!(v12.tex_dir(true), "blocks");
        assert!(!v12.cmd_overrides());
        let v20 = at("1.20.1");
        assert!(v20.cmd_overrides() && !v20.components());
        let v214 = at("1.21.4");
        assert!(v214.item_definitions() && !v214.cmd_overrides() && !v214.snbt_text());
        assert!(at("1.21.10").min_max_format());
    }
}
