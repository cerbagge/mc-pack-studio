//! OptiFine CEM(.jem) 애니메이션 표현식 편집.
//! 문법: https://github.com/sp614x/optifine/blob/master/OptiFineDoc/doc/cem_animation.txt
//! 바닐라 Java 리소스팩은 모델 애니메이션을 지원하지 않으므로, OptiFine/EMF 가 읽는 .jem 의
//! models[].animations 에 `<파트>.<변수>: 표현식` 을 넣는 방식으로 구현한다.

use crate::pack::Res;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Preset {
    Spin,
    Swing,
    Bob,
    WalkSwing,
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::Spin, Preset::Swing, Preset::Bob, Preset::WalkSwing];
    pub fn label(&self) -> &'static str {
        match self {
            Preset::Spin => "계속 회전",
            Preset::Swing => "좌우로 흔들기",
            Preset::Bob => "위아래로 떠다니기",
            Preset::WalkSwing => "걸을 때만 흔들기",
        }
    }
}

/// (변수 키, 표현식). speed 는 1초당 주기 수, amount 는 각도(도) 또는 이동량(픽셀).
pub fn preset_expr(p: Preset, part: &str, axis: char, speed: f32, amount: f32) -> (String, String) {
    // time 은 틱 단위(20틱 = 1초) → 1초당 speed 주기 = time * speed * 2π / 20
    let w = format!("{:.4}", speed * std::f32::consts::TAU / 20.0);
    match p {
        Preset::Spin => (format!("{part}.r{axis}"), format!("torad(time * {:.3})", speed * 360.0 / 20.0)),
        Preset::Swing => (format!("{part}.r{axis}"), format!("{part}.r{axis} + sin(time * {w}) * torad({amount})")),
        Preset::Bob => (format!("{part}.t{axis}"), format!("{part}.t{axis} + sin(time * {w}) * {amount}")),
        Preset::WalkSwing => (
            format!("{part}.r{axis}"),
            format!("{part}.r{axis} + sin(limb_swing * 0.6662) * limb_speed * torad({amount})"),
        ),
    }
}

/// .jem 의 최상위 파트 이름 목록 (애니메이션에서 참조하는 이름)
pub fn parts(jem: &Value) -> Vec<String> {
    jem["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str().or(m["part"].as_str()).map(String::from))
        .collect()
}

fn model_index(jem: &Value, part: &str) -> Option<usize> {
    jem["models"].as_array()?.iter().position(|m| m["id"].as_str() == Some(part) || m["part"].as_str() == Some(part))
}

/// 파트가 속한 모델 항목의 animations[0] 에 키를 넣는다 (같은 키는 교체).
pub fn set_animation(jem: &mut Value, part: &str, key: &str, expr: &str) -> Res<()> {
    let key = key.trim();
    if key.is_empty() || expr.trim().is_empty() {
        return Err("변수와 표현식을 모두 입력하십시오.".into());
    }
    let i = model_index(jem, part).ok_or_else(|| format!("'{part}' 파트를 찾을 수 없습니다."))?;
    let model = &mut jem["models"][i];
    if !model["animations"].is_array() {
        model["animations"] = json!([{}]);
    }
    let anims = model["animations"].as_array_mut().unwrap();
    if anims.is_empty() {
        anims.push(json!({}));
    }
    anims[0].as_object_mut().ok_or("animations 형식 오류")?.insert(key.to_string(), json!(expr.trim()));
    Ok(())
}

/// (파트, 키, 표현식) 전체 목록
pub fn list(jem: &Value) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for m in jem["models"].as_array().into_iter().flatten() {
        let part = m["id"].as_str().or(m["part"].as_str()).unwrap_or("?").to_string();
        for a in m["animations"].as_array().into_iter().flatten() {
            for (k, v) in a.as_object().unwrap_or(&Map::new()) {
                out.push((part.clone(), k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_string())));
            }
        }
    }
    out
}

pub fn remove(jem: &mut Value, part: &str, key: &str) {
    let Some(i) = model_index(jem, part) else { return };
    if let Some(anims) = jem["models"][i]["animations"].as_array_mut() {
        for a in anims.iter_mut() {
            if let Some(o) = a.as_object_mut() {
                o.remove(key);
            }
        }
        anims.retain(|a| a.as_object().is_some_and(|o| !o.is_empty()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn add_and_remove() {
        let mut jem = json!({"models": [{"part": "head", "id": "head"}, {"part": "body"}]});
        assert_eq!(parts(&jem), vec!["head", "body"]);
        let (k, e) = preset_expr(Preset::Spin, "head", 'y', 1.0, 0.0);
        assert_eq!(k, "head.ry");
        assert_eq!(e, "torad(time * 18.000)");
        set_animation(&mut jem, "head", &k, &e).unwrap();
        let (k2, e2) = preset_expr(Preset::Bob, "body", 'y', 0.5, 2.0);
        set_animation(&mut jem, "body", &k2, &e2).unwrap();
        assert_eq!(list(&jem).len(), 2);
        remove(&mut jem, "head", "head.ry");
        assert_eq!(list(&jem).len(), 1);
        assert!(jem["models"][0]["animations"].as_array().unwrap().is_empty());
        assert!(set_animation(&mut jem, "tail", "tail.rx", "1").is_err());
    }
}
