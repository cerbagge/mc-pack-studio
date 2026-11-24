//! 버전별 /give 명령어 생성 (이름·로어·인챈트 광택·custom_model_data·툴팁 숨기기 등).
//! 1.12 이하: NBT + § 코드, 1.13–1.20.4: NBT + JSON 텍스트, 1.20.5–1.21.4: 컴포넌트 + JSON 텍스트,
//! 1.21.5+: 컴포넌트 + SNBT 텍스트.

use crate::versions::McVersion;

#[derive(Clone, Debug)]
pub struct GiveSpec {
    pub item: String,
    pub count: u32,
    pub name: String,
    /// 이름을 빈칸으로 만들어 안 보이게 한다
    pub blank_name: bool,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
    pub lore: Vec<String>,
    pub glint: bool,
    pub unbreakable: bool,
    pub custom_model_data: Option<u32>,
    pub item_model: String,
    pub hide_tooltip: bool,
    pub hide_enchants: bool,
    pub enchants: Vec<(String, u32)>,
}

impl Default for GiveSpec {
    fn default() -> Self {
        GiveSpec {
            item: "diamond_sword".into(),
            count: 1,
            name: String::new(),
            blank_name: false,
            color: String::new(),
            bold: false,
            italic: false,
            lore: vec![],
            glint: false,
            unbreakable: false,
            custom_model_data: None,
            item_model: String::new(),
            hide_tooltip: false,
            hide_enchants: false,
            enchants: vec![],
        }
    }
}

pub const COLORS: &[(&str, char)] = &[
    ("black", '0'), ("dark_blue", '1'), ("dark_green", '2'), ("dark_aqua", '3'), ("dark_red", '4'),
    ("dark_purple", '5'), ("gold", '6'), ("gray", '7'), ("dark_gray", '8'), ("blue", '9'), ("green", 'a'),
    ("aqua", 'b'), ("red", 'c'), ("light_purple", 'd'), ("yellow", 'e'), ("white", 'f'),
];

fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
/// JSON 문자열을 SNBT 작은따옴표 문자열로 감싼다
fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn json_text(text: &str, color: &str, bold: bool, italic: bool) -> String {
    let mut o = serde_json::json!({ "text": text, "italic": italic });
    if !color.is_empty() {
        o["color"] = color.into();
    }
    if bold {
        o["bold"] = true.into();
    }
    o.to_string()
}

fn snbt_text(text: &str, color: &str, bold: bool, italic: bool) -> String {
    let mut parts = vec![format!("text:{}", q(text))];
    if !color.is_empty() {
        parts.push(format!("color:{}", q(color)));
    }
    if bold {
        parts.push("bold:true".into());
    }
    parts.push(format!("italic:{italic}"));
    format!("{{{}}}", parts.join(","))
}

fn legacy_text(text: &str, color: &str, bold: bool, italic: bool) -> String {
    let mut s = String::new();
    if let Some((_, c)) = COLORS.iter().find(|(n, _)| *n == color) {
        s.push('§');
        s.push(*c);
    }
    if bold {
        s.push_str("§l");
    }
    if italic {
        s.push_str("§o");
    }
    s + text
}

fn ns(id: &str) -> String {
    let id = id.trim();
    if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") }
}

/// (명령어, 이 버전에서 빠진 옵션에 대한 주의 문구들)
pub fn build(s: &GiveSpec, v: &McVersion) -> (String, Vec<String>) {
    let mut warn = Vec::new();
    let item = ns(if s.item.trim().is_empty() { "stone" } else { &s.item });
    let count = s.count.max(1);
    let name = if s.blank_name { " ".to_string() } else { s.name.clone() };
    let has_name = !name.is_empty();
    let lore: Vec<&String> = s.lore.iter().filter(|l| !l.is_empty()).collect();
    let enchants: Vec<&(String, u32)> = s.enchants.iter().filter(|(id, _)| !id.trim().is_empty()).collect();

    if v.components() {
        let mut c: Vec<String> = Vec::new();
        let text = |t: &str, color: &str, b: bool, i: bool| {
            if v.snbt_text() { snbt_text(t, color, b, i) } else { sq(&json_text(t, color, b, i)) }
        };
        if has_name {
            c.push(format!("custom_name={}", text(&name, &s.color, s.bold, s.italic)));
        }
        if !lore.is_empty() {
            let l: Vec<String> = lore.iter().map(|l| text(l, "gray", false, false)).collect();
            c.push(format!("lore=[{}]", l.join(",")));
        }
        if !enchants.is_empty() {
            let m: Vec<String> = enchants.iter().map(|(id, lv)| format!("{}:{lv}", q(&ns(id)))).collect();
            if v.snbt_text() {
                c.push(format!("enchantments={{{}}}", m.join(",")));
            } else {
                let hide = if s.hide_enchants { ",show_in_tooltip:false" } else { "" };
                c.push(format!("enchantments={{levels:{{{}}}{hide}}}", m.join(",")));
            }
        }
        if s.glint {
            c.push("enchantment_glint_override=true".into());
        }
        if s.unbreakable {
            c.push("unbreakable={}".into());
        }
        if let Some(n) = s.custom_model_data {
            if v.item_definitions() {
                c.push(format!("custom_model_data={{floats:[{n}f]}}"));
            } else {
                c.push(format!("custom_model_data={n}"));
            }
        }
        if !s.item_model.trim().is_empty() {
            if v.item_model_component() {
                c.push(format!("item_model={}", q(&ns(&s.item_model))));
            } else {
                warn.push("주의: item_model 컴포넌트는 1.21.2 이상에서만 동작해서 뺐습니다.".into());
            }
        }
        if v.snbt_text() {
            if s.hide_tooltip {
                c.push("tooltip_display={hide_tooltip:true}".into());
            } else if s.hide_enchants && !enchants.is_empty() {
                c.push("tooltip_display={hidden_components:[\"minecraft:enchantments\"]}".into());
            }
        } else if s.hide_tooltip {
            c.push("hide_tooltip={}".into());
        }
        let comps = if c.is_empty() { String::new() } else { format!("[{}]", c.join(",")) };
        return (format!("/give @p {item}{comps} {count}"), warn);
    }

    // ── NBT 시대 (1.20.4 이하) ──
    let mut tag: Vec<String> = Vec::new();
    let mut display: Vec<String> = Vec::new();
    if has_name {
        display.push(if v.json_names() {
            format!("Name:{}", sq(&json_text(&name, &s.color, s.bold, s.italic)))
        } else {
            format!("Name:{}", q(&legacy_text(&name, &s.color, s.bold, s.italic)))
        });
    }
    if !lore.is_empty() {
        let l: Vec<String> = lore
            .iter()
            .map(|l| if v.json_lore() { sq(&json_text(l, "gray", false, false)) } else { q(&legacy_text(l, "gray", false, false)) })
            .collect();
        display.push(format!("Lore:[{}]", l.join(",")));
    }
    if !display.is_empty() {
        tag.push(format!("display:{{{}}}", display.join(",")));
    }
    if v.json_names() {
        if !enchants.is_empty() {
            let e: Vec<String> = enchants.iter().map(|(id, lv)| format!("{{id:{},lvl:{lv}s}}", q(&ns(id)))).collect();
            tag.push(format!("Enchantments:[{}]", e.join(",")));
        } else if s.glint {
            tag.push("Enchantments:[{}]".into());
        }
    } else {
        if !enchants.is_empty() {
            warn.push("주의: 1.12 이하는 인챈트를 숫자 ID 로만 지정할 수 있어서 뺐습니다.".into());
        }
        if s.glint {
            warn.push("주의: 1.12 이하는 인챈트 없는 광택을 지원하지 않습니다.".into());
        }
    }
    if s.unbreakable {
        tag.push("Unbreakable:1b".into());
    }
    if let Some(n) = s.custom_model_data {
        if v.cmd_overrides() {
            tag.push(format!("CustomModelData:{n}"));
        } else {
            warn.push("주의: CustomModelData 는 1.14 이상에서만 동작해서 뺐습니다.".into());
        }
    }
    let mut flags = 0;
    if s.hide_enchants {
        flags |= 1;
    }
    if s.hide_tooltip {
        flags |= 127;
        warn.push("주의: 1.20.4 이하는 툴팁 전체를 숨길 수 없어서 부가 정보(HideFlags)만 숨깁니다. 이름은 '이름 지우기'를 함께 쓰십시오.".into());
    }
    if flags != 0 {
        tag.push(format!("HideFlags:{flags}"));
    }
    if !s.item_model.trim().is_empty() {
        warn.push("주의: item_model 컴포넌트는 1.21.2 이상에서만 동작해서 뺐습니다.".into());
    }
    let nbt = if tag.is_empty() { String::new() } else { format!("{{{}}}", tag.join(",")) };
    if v.json_names() {
        (format!("/give @p {item}{nbt} {count}"), warn)
    } else {
        let data = if nbt.is_empty() { String::new() } else { format!(" 0 {nbt}") };
        (format!("/give @p {item} {count}{data}"), warn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::versions::{VERSIONS, index_for_version_id};
    fn ver(id: &str) -> McVersion {
        VERSIONS[index_for_version_id(id).unwrap()]
    }
    fn spec() -> GiveSpec {
        GiveSpec { name: "서리검".into(), color: "aqua".into(), glint: true, custom_model_data: Some(1), ..Default::default() }
    }
    #[test]
    fn modern_snbt() {
        let (c, w) = build(&spec(), &ver("1.21.5"));
        assert_eq!(
            c,
            "/give @p minecraft:diamond_sword[custom_name={text:\"서리검\",color:\"aqua\",italic:false},enchantment_glint_override=true,custom_model_data={floats:[1f]}] 1"
        );
        assert!(w.is_empty());
    }
    #[test]
    fn components_json() {
        let (c, _) = build(&spec(), &ver("1.20.6"));
        assert_eq!(
            c,
            "/give @p minecraft:diamond_sword[custom_name='{\"text\":\"서리검\",\"italic\":false,\"color\":\"aqua\"}',enchantment_glint_override=true,custom_model_data=1] 1"
        );
    }
    #[test]
    fn nbt_era() {
        let (c, _) = build(&spec(), &ver("1.20.1"));
        assert_eq!(
            c,
            "/give @p minecraft:diamond_sword{display:{Name:'{\"text\":\"서리검\",\"italic\":false,\"color\":\"aqua\"}'},Enchantments:[{}],CustomModelData:1} 1"
        );
    }
    #[test]
    fn legacy() {
        let (c, w) = build(&spec(), &ver("1.12.2"));
        assert_eq!(c, "/give @p minecraft:diamond_sword 1 0 {display:{Name:\"§b서리검\"}}");
        assert_eq!(w.len(), 2);
    }
    #[test]
    fn quote_escaping() {
        let s = GiveSpec { name: "it's \"x\"".into(), ..Default::default() };
        let (c, _) = build(&s, &ver("1.20.1"));
        assert!(c.contains(r#"Name:'{"text":"it\'s \\"x\\"","italic":false}'"#), "{c}");
    }
}
