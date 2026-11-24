//! 블록벤치 모델(.bbmodel / Java .json / OptiFine .jem)을 팩에 넣고 아이템·블록·엔티티에 연결한다.

use crate::pack::{Pack, Res, Vanilla, err, read_json};
use crate::versions::McVersion;
use serde_json::{Map, Value, json};
use std::path::Path;

pub struct ImportedModel {
    pub name: String,
    pub json: Value,
    /// (모델 안의 텍스처 키, 파일 이름(확장자 제외), PNG 바이트)
    pub textures: Vec<(String, String, Vec<u8>)>,
}

pub fn sanitize(s: &str) -> String {
    let out: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let out = out.trim_matches('_').to_string();
    if out.is_empty() { "model".into() } else { out }
}

pub fn import_model(path: &Path) -> Res<ImportedModel> {
    let text = std::fs::read_to_string(path).map_err(err("모델 파일 읽기 실패"))?;
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(err("JSON 파싱 실패"))?;
    let name = sanitize(&path.file_stem().unwrap_or_default().to_string_lossy());
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
        Some("bbmodel") => bbmodel_to_java(&v, &name),
        Some("json") => {
            let dir = path.parent().unwrap_or(Path::new("."));
            let mut textures = Vec::new();
            if let Some(map) = v["textures"].as_object() {
                for (key, val) in map {
                    let Some(s) = val.as_str() else { continue };
                    if s.starts_with('#') {
                        continue;
                    }
                    let base = s.rsplit(['/', ':']).next().unwrap_or(s);
                    let file = dir.join(format!("{base}.png"));
                    if let Ok(bytes) = std::fs::read(&file) {
                        textures.push((key.clone(), sanitize(base), bytes));
                    }
                }
            }
            if v["elements"].as_array().is_none() && v["parent"].is_null() {
                return Err("Java 블록/아이템 모델이 아닙니다 (elements 또는 parent 가 없음).".into());
            }
            Ok(ImportedModel { name, json: v, textures })
        }
        _ => Err("지원하는 형식은 .bbmodel 과 .json 입니다.".into()),
    }
}

/// Blockbench `java_block`/`free` 형식 .bbmodel → Java 모델 JSON
pub fn bbmodel_to_java(v: &Value, name: &str) -> Res<ImportedModel> {
    let fmt = v["meta"]["model_format"].as_str().unwrap_or("");
    if matches!(fmt, "optifine_entity" | "bedrock" | "bedrock_old" | "modded_entity" | "geckolib") {
        return Err(format!(
            "이 .bbmodel 은 엔티티 형식({fmt})입니다. 몹에 씌우려면 블록벤치에서 OptiFine Entity 형식으로 만든 뒤 \
             File > Export > Export OptiFine JEM 으로 내보낸 .jem 파일을 '몹' 대상에 사용하십시오."
        ));
    }
    let res_w = v["resolution"]["width"].as_f64().unwrap_or(16.0);
    let res_h = v["resolution"]["height"].as_f64().unwrap_or(16.0);
    let tex_list = v["textures"].as_array().cloned().unwrap_or_default();

    let mut textures = Vec::new();
    let mut tex_map = Map::new();
    let mut uv_size = Vec::new();
    for (i, t) in tex_list.iter().enumerate() {
        let tname = t["name"].as_str().unwrap_or("texture").trim_end_matches(".png");
        let stem = format!("{}_{i}", sanitize(tname));
        let src = t["source"].as_str().unwrap_or("");
        if let Some(b64) = src.split_once("base64,").map(|x| x.1) {
            textures.push((i.to_string(), stem.clone(), base64_decode(b64)?));
        }
        tex_map.insert(i.to_string(), json!(stem));
        uv_size.push((
            t["uv_width"].as_f64().unwrap_or(res_w),
            t["uv_height"].as_f64().unwrap_or(res_h),
        ));
    }
    let tex_index = |f: &Value| -> Option<usize> {
        match f {
            Value::Number(n) => n.as_u64().map(|n| n as usize),
            Value::String(s) => tex_list.iter().position(|t| t["uuid"].as_str() == Some(s.as_str())),
            _ => None,
        }
    };

    let mut elements = Vec::new();
    for e in v["elements"].as_array().into_iter().flatten() {
        if e["type"].as_str().is_some_and(|t| t != "cube") || e["visibility"] == json!(false) {
            continue;
        }
        let inflate = e["inflate"].as_f64().unwrap_or(0.0);
        let arr = |k: &str| -> [f64; 3] {
            let a = &e[k];
            [a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0)]
        };
        let (mut from, mut to) = (arr("from"), arr("to"));
        for i in 0..3 {
            from[i] -= inflate;
            to[i] += inflate;
        }
        let mut el = json!({ "from": round3(from), "to": round3(to) });
        if let Some(n) = e["name"].as_str() {
            el["name"] = json!(n);
        }
        let rot = arr("rotation");
        if let Some((axis, &angle)) = rot.iter().enumerate().filter(|(_, a)| a.abs() > 1e-6).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())) {
            // Java 모델은 한 축, ±45 범위의 22.5 배수만 허용한다
            let snapped = ((angle / 22.5).round() * 22.5).clamp(-45.0, 45.0);
            let axis_name = ["x", "y", "z"][axis];
            el["rotation"] = json!({ "angle": snapped, "axis": axis_name, "origin": round3(arr("origin")) });
        }
        let mut faces = Map::new();
        for dir in ["north", "east", "south", "west", "up", "down"] {
            let f = &e["faces"][dir];
            let Some(ti) = tex_index(&f["texture"]) else { continue };
            let (uw, uh) = uv_size.get(ti).copied().unwrap_or((res_w, res_h));
            let uv = &f["uv"];
            let u = |i: usize, s: f64| (uv[i].as_f64().unwrap_or(0.0) * 16.0 / s * 1000.0).round() / 1000.0;
            let mut face = json!({ "uv": [u(0, uw), u(1, uh), u(2, uw), u(3, uh)], "texture": format!("#{ti}") });
            if let Some(r) = f["rotation"].as_i64().filter(|r| *r != 0) {
                face["rotation"] = json!(r);
            }
            if let Some(t) = f["tint"].as_i64().filter(|t| *t >= 0) {
                face["tintindex"] = json!(t);
            }
            if let Some(c) = f["cullface"].as_str().filter(|c| !c.is_empty()) {
                face["cullface"] = json!(c);
            }
            faces.insert(dir.into(), face);
        }
        el["faces"] = Value::Object(faces);
        elements.push(el);
    }
    if elements.is_empty() {
        return Err("변환할 큐브가 없습니다. 메시(mesh) 요소는 Java 모델로 바꿀 수 없습니다.".into());
    }
    if let Some(first) = tex_map.get("0").cloned() {
        tex_map.insert("particle".into(), first);
    }
    let mut out = json!({ "textures": tex_map, "elements": elements });
    if v["display"].is_object() {
        out["display"] = v["display"].clone();
    }
    if v["ambientocclusion"] == json!(false) {
        out["ambientocclusion"] = json!(false);
    }
    Ok(ImportedModel { name: name.to_string(), json: out, textures })
}

fn round3(a: [f64; 3]) -> Value {
    json!(a.map(|x| (x * 1000.0).round() / 1000.0))
}

pub fn base64_decode(s: &str) -> Res<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return Err("텍스처 base64 형식 오류".into()),
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Ok(out)
}

// ───────────────────────── 팩에 설치 ─────────────────────────

/// 텍스처를 복사하고 모델 JSON 을 models/<item|block>/custom/<name>.json 에 쓴다.
/// 반환: (모델 참조 문자열, 텍스처 경로를 고친 모델 JSON)
pub fn install_model(pack: &Pack, ver: &McVersion, m: &ImportedModel, block: bool) -> Res<(String, Value)> {
    if !ver.json_models() {
        return Err("1.7.10 이하는 JSON 모델을 지원하지 않습니다. 텍스처 편집만 사용할 수 있습니다.".into());
    }
    let kind = if block { "block" } else { "item" };
    let tex_dir = ver.tex_dir(block);
    let mut json = m.json.clone();
    for (key, stem, bytes) in &m.textures {
        let rel_tex = format!("{tex_dir}/custom/{}/{stem}", m.name);
        pack.write(&format!("assets/minecraft/textures/{rel_tex}.png"), bytes)?;
        json["textures"][key] = json!(ver.ns(&rel_tex));
    }
    let model_rel = format!("{kind}/custom/{}", m.name);
    pack.write_json(&format!("assets/minecraft/models/{model_rel}.json"), &json)?;
    Ok((ver.ns(&model_rel), json))
}

#[derive(Clone, Copy, PartialEq)]
pub enum ItemMode {
    /// 그 아이템 전부의 모양을 바꾼다
    Replace,
    /// custom_model_data 값이 맞는 아이템만 바꾼다 (1.14+)
    CustomModelData(u32),
    /// item_model 컴포넌트로 지정한 아이템만 바꾼다 (1.21.2+)
    ItemModel,
}

/// 아이템에 모델을 연결하고, 게임에서 쓸 /give 힌트를 돌려준다.
pub fn apply_item(
    pack: &Pack,
    vanilla: Option<&Vanilla>,
    ver: &McVersion,
    item: &str,
    mode: ItemMode,
    model_name: &str,
    model_ref: &str,
    model_json: &Value,
) -> Res<String> {
    let item = item.trim().trim_start_matches("minecraft:");
    if item.is_empty() {
        return Err("대상 아이템 ID 를 입력하십시오.".into());
    }
    let item_def_rel = format!("assets/minecraft/items/{item}.json");
    let item_model_rel = format!("assets/minecraft/models/item/{item}.json");
    match mode {
        ItemMode::Replace => {
            if ver.item_definitions() {
                pack.write_json(&item_def_rel, &json!({ "model": { "type": "minecraft:model", "model": model_ref } }))?;
            } else {
                pack.write_json(&item_model_rel, model_json)?;
            }
            Ok(format!("이제 모든 {item} 이(가) 새 모델로 보입니다."))
        }
        ItemMode::CustomModelData(n) => {
            if ver.item_definitions() {
                let base = read_json(Some(pack), vanilla, &item_def_rel)
                    .unwrap_or_else(|| json!({ "model": { "type": "minecraft:model", "model": format!("minecraft:item/{item}") } }));
                pack.write_json(&item_def_rel, &add_cmd_dispatch(base, n, model_ref))?;
                Ok(format!("/give @p minecraft:{item}[custom_model_data={{floats:[{n}f]}}]"))
            } else if ver.cmd_overrides() {
                let base = read_json(Some(pack), vanilla, &item_model_rel).unwrap_or_else(|| {
                    json!({ "parent": ver.item_generated_parent(), "textures": { "layer0": ver.ns(&format!("item/{item}")) } })
                });
                pack.write_json(&item_model_rel, &add_cmd_override(base, n, model_ref))?;
                if ver.components() {
                    Ok(format!("/give @p minecraft:{item}[custom_model_data={n}]"))
                } else {
                    Ok(format!("/give @p minecraft:{item}{{CustomModelData:{n}}}"))
                }
            } else {
                Err("custom_model_data 는 1.14 이상에서만 동작합니다. 이 버전에서는 '전체 교체'를 사용하십시오.".into())
            }
        }
        ItemMode::ItemModel => {
            if !ver.item_model_component() {
                return Err("item_model 컴포넌트는 1.21.2 이상에서만 동작합니다.".into());
            }
            let id = format!("minecraft:custom/{model_name}");
            if ver.item_definitions() {
                pack.write_json(
                    &format!("assets/minecraft/items/custom/{model_name}.json"),
                    &json!({ "model": { "type": "minecraft:model", "model": model_ref } }),
                )?;
            }
            Ok(format!("/give @p minecraft:{item}[item_model=\"{id}\"]"))
        }
    }
}

/// 1.14–1.21.3: overrides 에 custom_model_data predicate 를 추가 (값 오름차순 유지)
pub fn add_cmd_override(mut base: Value, n: u32, model_ref: &str) -> Value {
    let mut list: Vec<Value> = base["overrides"].as_array().cloned().unwrap_or_default();
    let cmd_of = |o: &Value| o["predicate"]["custom_model_data"].as_f64();
    list.retain(|o| cmd_of(o) != Some(n as f64));
    list.push(json!({ "predicate": { "custom_model_data": n }, "model": model_ref }));
    // cmd 없는 항목(활 당기기 등)은 원래 순서로 앞에, cmd 항목은 값 순서로 뒤에
    let (mut cmd, plain): (Vec<Value>, Vec<Value>) = list.into_iter().partition(|o| cmd_of(o).is_some());
    cmd.sort_by(|a, b| cmd_of(a).unwrap().total_cmp(&cmd_of(b).unwrap()));
    base["overrides"] = Value::Array(plain.into_iter().chain(cmd).collect());
    base
}

/// 1.21.4+: items/<id>.json 의 model 을 custom_model_data range_dispatch 로 감싸거나 항목을 추가
pub fn add_cmd_dispatch(mut def: Value, n: u32, model_ref: &str) -> Value {
    let entry = json!({ "threshold": n, "model": { "type": "minecraft:model", "model": model_ref } });
    let model = def["model"].take();
    let ty = model["type"].as_str().unwrap_or("").trim_start_matches("minecraft:").to_string();
    let prop = model["property"].as_str().unwrap_or("").trim_start_matches("minecraft:").to_string();
    let mut disp = if ty == "range_dispatch" && prop == "custom_model_data" && model["index"].as_i64().unwrap_or(0) == 0 {
        model
    } else {
        json!({ "type": "minecraft:range_dispatch", "property": "minecraft:custom_model_data", "index": 0, "fallback": model, "entries": [] })
    };
    let mut entries: Vec<Value> = disp["entries"].as_array().cloned().unwrap_or_default();
    entries.retain(|e| e["threshold"].as_f64() != Some(n as f64));
    entries.push(entry);
    entries.sort_by(|a, b| a["threshold"].as_f64().unwrap_or(0.0).total_cmp(&b["threshold"].as_f64().unwrap_or(0.0)));
    disp["entries"] = Value::Array(entries);
    def["model"] = disp;
    def
}

/// 블록 모델 교체: models/block/<id>.json 을 새 모델로 덮어쓴다 (블록스테이트는 그대로).
pub fn apply_block(pack: &Pack, block: &str, model_json: &Value) -> Res<String> {
    let block = block.trim().trim_start_matches("minecraft:");
    if block.is_empty() {
        return Err("대상 블록 ID 를 입력하십시오.".into());
    }
    pack.write_json(&format!("assets/minecraft/models/block/{block}.json"), model_json)?;
    Ok(format!(
        "{block} 의 블록 모델을 교체했습니다. 계단·문처럼 상태별로 모델이 여러 개인 블록은 기본 모델만 바뀝니다."
    ))
}

// ───────────────────────── 엔티티 (OptiFine CEM) ─────────────────────────

/// .jem 과 같은 폴더의 텍스처를 optifine/cem 에 복사한다.
pub fn apply_entity(pack: &Pack, entity: &str, jem_path: &Path) -> Res<String> {
    let entity = sanitize(entity.trim().trim_start_matches("minecraft:"));
    let text = std::fs::read_to_string(jem_path).map_err(err(".jem 읽기 실패"))?;
    let mut jem: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(err(".jem 파싱 실패"))?;
    if !jem["models"].is_array() {
        return Err("OptiFine .jem 파일이 아닙니다 (models 배열이 없음).".into());
    }
    let dir = jem_path.parent().unwrap_or(Path::new("."));
    let tex_name = jem["texture"].as_str().map(|t| t.rsplit('/').next().unwrap_or(t).to_string());
    let candidates = [
        tex_name.clone(),
        Some(format!("{}.png", jem_path.file_stem().unwrap_or_default().to_string_lossy())),
    ];
    let mut copied = false;
    for c in candidates.into_iter().flatten() {
        let c = if c.ends_with(".png") { c } else { format!("{c}.png") };
        if let Ok(bytes) = std::fs::read(dir.join(&c)) {
            pack.write(&format!("assets/minecraft/optifine/cem/{entity}.png"), &bytes)?;
            jem["texture"] = json!(format!("{entity}.png"));
            copied = true;
            break;
        }
    }
    pack.write_json(&format!("assets/minecraft/optifine/cem/{entity}.jem"), &jem)?;
    Ok(format!(
        "{entity} 모델을 설치했습니다{}. 게임에서 보려면 OptiFine 또는 Entity Model Features(EMF) 모드가 필요합니다.",
        if copied { " (텍스처 포함)" } else { " (텍스처를 찾지 못해 바닐라 텍스처를 사용)" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bbmodel_conversion() {
        let bb = json!({
            "meta": {"model_format": "java_block"},
            "resolution": {"width": 32, "height": 32},
            "textures": [{"name": "Gem.png", "source": "data:image/png;base64,iVBORw0KGgo=", "uuid": "u1"}],
            "elements": [{
                "type": "cube", "name": "body", "from": [0,0,0], "to": [16,8,16],
                "rotation": [0, 30, 0], "origin": [8,8,8],
                "faces": {"north": {"uv": [0,0,32,16], "texture": 0}, "up": {"uv": [0,0,16,16], "texture": "u1"}, "down": {"uv": [0,0,1,1], "texture": null}}
            }]
        });
        let m = bbmodel_to_java(&bb, "gem").unwrap();
        let el = &m.json["elements"][0];
        assert_eq!(el["faces"]["north"]["uv"], json!([0.0, 0.0, 16.0, 8.0]));
        assert_eq!(el["faces"]["up"]["texture"], json!("#0"));
        assert!(el["faces"]["down"].is_null());
        assert_eq!(el["rotation"]["axis"], json!("y"));
        assert_eq!(el["rotation"]["angle"], json!(22.5));
        assert_eq!(m.textures[0].2, vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(m.json["textures"]["particle"], json!("gem_0"));
    }

    #[test]
    fn entity_bbmodel_rejected() {
        let bb = json!({"meta": {"model_format": "optifine_entity"}});
        assert!(bbmodel_to_java(&bb, "x").is_err());
    }

    #[test]
    fn cmd_override_sorted() {
        let base = json!({"parent": "item/handheld", "overrides": [
            {"predicate": {"custom_model_data": 5}, "model": "item/a"},
            {"predicate": {"pulling": 1}, "model": "item/bow_pulling_0"}
        ]});
        let out = add_cmd_override(base, 2, "minecraft:item/custom/b");
        let o = out["overrides"].as_array().unwrap();
        assert_eq!(o[0]["predicate"]["pulling"], json!(1));
        assert_eq!(o[1]["predicate"]["custom_model_data"], json!(2));
        assert_eq!(o[2]["predicate"]["custom_model_data"], json!(5));
    }

    #[test]
    fn cmd_dispatch_wraps_then_appends() {
        let def = json!({"model": {"type": "minecraft:model", "model": "minecraft:item/diamond_sword"}});
        let once = add_cmd_dispatch(def, 3, "minecraft:item/custom/a");
        assert_eq!(once["model"]["fallback"]["model"], json!("minecraft:item/diamond_sword"));
        let twice = add_cmd_dispatch(once, 1, "minecraft:item/custom/b");
        let e = twice["model"]["entries"].as_array().unwrap();
        assert_eq!(e.len(), 2);
        assert_eq!(e[0]["threshold"], json!(1));
        assert_eq!(twice["model"]["fallback"]["model"], json!("minecraft:item/diamond_sword"));
    }
}
