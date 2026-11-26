//! 리소스팩 폴더 읽기/쓰기와 바닐라 클라이언트 jar 조회.

use crate::versions::McVersion;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub type Res<T> = Result<T, String>;

pub fn err<E: std::fmt::Display>(ctx: &str) -> impl FnOnce(E) -> String + '_ {
    move |e| format!("{ctx}: {e}")
}

pub struct Pack {
    pub root: PathBuf,
}

impl Pack {
    pub fn create(root: &Path, description: &str, ver: &McVersion, fmt: (u32, u32)) -> Res<Pack> {
        fs::create_dir_all(root.join("assets/minecraft")).map_err(err("폴더 생성 실패"))?;
        let pack = Pack { root: root.to_path_buf() };
        pack.write_mcmeta(description, ver, fmt)?;
        Ok(pack)
    }

    /// 기존 팩 폴더를 연다. pack.mcmeta 의 (설명, 포맷 major) 를 함께 돌려준다.
    pub fn open(root: &Path) -> Res<(Pack, String, Option<u32>)> {
        let text = fs::read_to_string(root.join("pack.mcmeta")).map_err(err("pack.mcmeta 를 찾을 수 없습니다"))?;
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(err("pack.mcmeta 파싱 실패"))?;
        let p = &v["pack"];
        let desc = match &p["description"] {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let fmt = p["pack_format"]
            .as_u64()
            .or_else(|| p["max_format"].as_u64())
            .or_else(|| p["max_format"][0].as_u64())
            .map(|n| n as u32);
        Ok((Pack { root: root.to_path_buf() }, desc, fmt))
    }

    pub fn write_mcmeta(&self, description: &str, ver: &McVersion, fmt: (u32, u32)) -> Res<()> {
        let mut pack = json!({ "description": description });
        if ver.min_max_format() {
            let f = if fmt.1 == 0 { json!(fmt.0) } else { json!([fmt.0, fmt.1]) };
            pack["min_format"] = f.clone();
            pack["max_format"] = f;
        } else {
            pack["pack_format"] = json!(fmt.0);
        }
        self.write_json("pack.mcmeta", &json!({ "pack": pack }))
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub fn write(&self, rel: &str, bytes: &[u8]) -> Res<()> {
        let p = self.path(rel);
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir).map_err(err("폴더 생성 실패"))?;
        }
        fs::write(&p, bytes).map_err(err(&format!("{rel} 저장 실패")))
    }

    pub fn write_json(&self, rel: &str, v: &Value) -> Res<()> {
        self.write(rel, serde_json::to_string_pretty(v).unwrap().as_bytes())
    }

    pub fn read(&self, rel: &str) -> Option<Vec<u8>> {
        fs::read(self.path(rel)).ok()
    }

    pub fn remove(&self, rel: &str) {
        let _ = fs::remove_file(self.path(rel));
    }

    pub fn export_zip(&self, out: &Path) -> Res<usize> {
        let mut files = Vec::new();
        walk(&self.root, &self.root, &mut files);
        let f = fs::File::create(out).map_err(err("zip 생성 실패"))?;
        let mut zw = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for rel in &files {
            zw.start_file(rel.as_str(), opts).map_err(err("zip 쓰기 실패"))?;
            zw.write_all(&fs::read(self.root.join(rel)).map_err(err("파일 읽기 실패"))?)
                .map_err(err("zip 쓰기 실패"))?;
        }
        zw.finish().map_err(err("zip 마무리 실패"))?;
        Ok(files.len())
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

// ───────────────────────── 바닐라 jar ─────────────────────────

pub fn minecraft_dir() -> Option<PathBuf> {
    let d = dirs::config_dir()?.join(".minecraft");
    d.exists().then_some(d)
}

/// `.minecraft/versions/<id>/<id>.jar` 가 실제로 있는 버전 목록 (최신 수정순)
/// 쓸 수 있는 클라이언트 jar: 런처가 설치한 것(.minecraft/versions/<id>/<id>.jar)과
/// 앱이 내려받은 것(%LOCALAPPDATA%/mc-pack-studio/versions/<id>.jar). 버전 번호 높은 순.
pub fn installed_jars() -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = Vec::new();
    if let Some(rd) = minecraft_dir().and_then(|mc| fs::read_dir(mc.join("versions")).ok()) {
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().to_string();
            let jar = e.path().join(format!("{id}.jar"));
            if jar.is_file() {
                v.push((id, jar));
            }
        }
    }
    if let Some(rd) = crate::download::cache_dir().and_then(|d| fs::read_dir(d).ok()) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "jar") {
                let id = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                if !v.iter().any(|(i, _)| *i == id) {
                    v.push((id, p));
                }
            }
        }
    }
    v.sort_by(|a, b| crate::download::sort_key(&b.0).cmp(&crate::download::sort_key(&a.0)).then(a.0.cmp(&b.0)));
    v
}

pub struct Vanilla {
    pub path: PathBuf,
    names: Vec<String>,
    zip: RefCell<zip::ZipArchive<fs::File>>,
}

impl Vanilla {
    pub fn open(path: &Path) -> Res<Vanilla> {
        let f = fs::File::open(path).map_err(err("jar 열기 실패"))?;
        let zip = zip::ZipArchive::new(f).map_err(err("jar 형식 오류"))?;
        let mut names: Vec<String> = zip
            .file_names()
            .filter_map(|n| n.ok().map(|n| n.to_string()))
            .filter(|n| n.starts_with("assets/"))
            .collect();
        names.sort();
        Ok(Vanilla { path: path.to_path_buf(), names, zip: RefCell::new(zip) })
    }

    pub fn read(&self, rel: &str) -> Option<Vec<u8>> {
        let mut z = self.zip.borrow_mut();
        let mut f = z.by_name(rel).ok()?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).ok()?;
        Some(buf)
    }

    /// prefix 로 시작하는 파일이 하나라도 있는지 (names 는 정렬되어 있다)
    pub fn has_prefix(&self, prefix: &str) -> bool {
        let i = self.names.partition_point(|n| n.as_str() < prefix);
        self.names.get(i).is_some_and(|n| n.starts_with(prefix))
    }

    pub fn list(&self, prefix: &str, suffix: &str) -> Vec<String> {
        self.names.iter().filter(|n| n.starts_with(prefix) && n.ends_with(suffix)).cloned().collect()
    }

    /// prefix/<이름>.json 에서 이름만 뽑는다 (하위 폴더 제외)
    pub fn stems(&self, prefix: &str) -> Vec<String> {
        self.list(prefix, ".json")
            .iter()
            .map(|n| n[prefix.len()..n.len() - 5].to_string())
            .filter(|n| !n.contains('/'))
            .collect()
    }
}

/// 한국어 이름(ko_kr.json)을 런처가 내려받아 둔 에셋에서 읽는다.
/// jar 버전의 에셋 색인이 없으면 PC 에 있는 가장 최신 색인을 쓴다. (이름표, 쓴 색인 id)
pub fn korean_names(jar: &Path) -> Option<(HashMap<String, String>, String)> {
    let versions_dir = jar.parent()?;
    let id = jar.file_stem()?.to_string_lossy().to_string();
    // 런처 폴더 밖(앱이 내려받은 jar)이면 .minecraft 의 에셋을 쓴다
    let mc = versions_dir
        .parent()
        .and_then(|p| p.parent())
        .filter(|m| m.join("assets/indexes").is_dir())
        .map(Path::to_path_buf)
        .or_else(minecraft_dir)?;
    let wanted = [versions_dir.join(format!("{id}.json")), mc.join("versions").join(&id).join(format!("{id}.json"))]
        .iter()
        .find_map(|p| fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["assetIndex"]["id"].as_str().map(String::from));
    let indexes = mc.join("assets/indexes");
    let mut candidates: Vec<String> = fs::read_dir(&indexes)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(String::from))
        .collect();
    // 숫자 id 는 클수록 최신
    candidates.sort_by_key(|c| std::cmp::Reverse(c.parse::<u32>().unwrap_or(0)));
    if let Some(w) = wanted {
        candidates.retain(|c| *c != w);
        candidates.insert(0, w);
    }
    for idx in candidates {
        let Some(index) = fs::read_to_string(indexes.join(format!("{idx}.json"))).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            continue;
        };
        let Some(hash) = index["objects"]["minecraft/lang/ko_kr.json"]["hash"].as_str() else { continue };
        let Ok(text) = fs::read_to_string(mc.join("assets/objects").join(&hash[..2]).join(hash)) else { continue };
        if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&text) {
            return Some((map, idx));
        }
    }
    None
}

/// 팩 → 바닐라 jar 순서로 에셋을 찾는다.
pub fn read_asset(pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) -> Option<Vec<u8>> {
    pack.and_then(|p| p.read(rel)).or_else(|| vanilla.and_then(|v| v.read(rel)))
}

pub fn read_json(pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) -> Option<Value> {
    let b = read_asset(pack, vanilla, rel)?;
    serde_json::from_slice(&b).ok()
}

/// OptiFine CEM 이 지원하는 주요 엔티티 이름 (https://github.com/sp614x/optifine/blob/master/OptiFineDoc/doc/cem_model.txt)
pub const CEM_ENTITIES: &[&str] = &[
    "allay", "armadillo", "axolotl", "bat", "bee", "blaze", "boat", "camel", "cat", "cave_spider", "chicken", "cod",
    "cow", "creeper", "dolphin", "donkey", "drowned", "elder_guardian", "ender_dragon", "enderman", "endermite",
    "evoker", "fox", "frog", "ghast", "giant", "glow_squid", "goat", "guardian", "hoglin", "horse", "husk",
    "illusioner", "iron_golem", "llama", "magma_cube", "minecart", "mooshroom", "mule", "ocelot", "panda", "parrot",
    "phantom", "pig", "piglin", "piglin_brute", "pillager", "polar_bear", "pufferfish_big", "rabbit", "ravager",
    "salmon", "sheep", "shulker", "silverfish", "skeleton", "skeleton_horse", "slime", "sniffer", "snow_golem",
    "spider", "squid", "stray", "strider", "tadpole", "trader_llama", "tropical_fish_a", "turtle", "vex",
    "villager", "vindicator", "wandering_trader", "warden", "witch", "wither", "wither_skeleton", "wolf", "zoglin",
    "zombie", "zombie_horse", "zombie_villager", "zombified_piglin", "chest", "ender_chest", "bed", "bell",
    "armor_stand", "player", "player_slim", "trident", "shield", "book", "banner", "sign", "head_player",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn korean_names_falls_back_to_newest_index() {
        let mc = std::env::temp_dir().join(format!("mcps-lang-{}", std::process::id()));
        let _ = fs::remove_dir_all(&mc);
        fs::create_dir_all(mc.join("versions/26.3")).unwrap();
        fs::create_dir_all(mc.join("assets/indexes")).unwrap();
        fs::create_dir_all(mc.join("assets/objects/ab")).unwrap();
        // 26.3 은 색인 34 를 원하지만 PC 에는 5 와 17 만 있다
        fs::write(mc.join("versions/26.3/26.3.json"), r#"{"assetIndex":{"id":"34"}}"#).unwrap();
        fs::write(mc.join("assets/indexes/5.json"), r#"{"objects":{}}"#).unwrap();
        fs::write(mc.join("assets/indexes/17.json"), r#"{"objects":{"minecraft/lang/ko_kr.json":{"hash":"abcdef"}}}"#).unwrap();
        fs::write(mc.join("assets/objects/ab/abcdef"), r#"{"item.minecraft.diamond_sword":"다이아몬드 검"}"#).unwrap();
        let (map, idx) = korean_names(&mc.join("versions/26.3/26.3.jar")).unwrap();
        assert_eq!(idx, "17");
        assert_eq!(map["item.minecraft.diamond_sword"], "다이아몬드 검");
        let _ = fs::remove_dir_all(&mc);
    }
}
