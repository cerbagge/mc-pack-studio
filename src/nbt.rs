//! 월드/플레이어 NBT(.dat) 읽기·쓰기와 트리 편집 UI.

use crate::pack::{Res, err};
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use fastnbt::Value;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub fn load(path: &Path) -> Res<(Value, bool)> {
    let raw = std::fs::read(path).map_err(err("파일 읽기 실패"))?;
    let gz = raw.starts_with(&[0x1f, 0x8b]);
    let bytes = if gz {
        let mut out = Vec::new();
        GzDecoder::new(&raw[..]).read_to_end(&mut out).map_err(err("gzip 해제 실패"))?;
        out
    } else {
        raw
    };
    let v: Value = fastnbt::from_bytes(&bytes).map_err(err("NBT 파싱 실패"))?;
    Ok((v, gz))
}

/// 저장 전에 `<파일>.bak-<유닉스초>` 백업을 만든다. 백업 경로를 돌려준다.
pub fn save(path: &Path, v: &Value, gz: bool) -> Res<PathBuf> {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let backup = PathBuf::from(format!("{}.bak-{secs}", path.display()));
    std::fs::copy(path, &backup).map_err(err("백업 실패"))?;
    let bytes = fastnbt::to_bytes(v).map_err(err("NBT 직렬화 실패"))?;
    let out = if gz {
        let mut e = GzEncoder::new(Vec::new(), Compression::default());
        e.write_all(&bytes).map_err(err("gzip 압축 실패"))?;
        e.finish().map_err(err("gzip 압축 실패"))?
    } else {
        bytes
    };
    std::fs::write(path, out).map_err(err("저장 실패"))?;
    Ok(backup)
}

pub fn data_version(root: &Value) -> Option<i32> {
    let get = |v: &Value, k: &str| match v {
        Value::Compound(m) => m.get(k).cloned(),
        _ => None,
    };
    let dv = get(root, "DataVersion").or_else(|| get(&get(root, "Data")?, "DataVersion"))?;
    match dv {
        Value::Int(i) => Some(i),
        _ => None,
    }
}

pub fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Byte(_) => "Byte",
        Value::Short(_) => "Short",
        Value::Int(_) => "Int",
        Value::Long(_) => "Long",
        Value::Float(_) => "Float",
        Value::Double(_) => "Double",
        Value::String(_) => "String",
        Value::ByteArray(_) => "ByteArray",
        Value::IntArray(_) => "IntArray",
        Value::LongArray(_) => "LongArray",
        Value::List(_) => "List",
        Value::Compound(_) => "Compound",
    }
}

/// 아이템 compound 에서 커스텀 이름을 지운다 (1.20.5+ components / 이전 tag.display.Name 모두 처리).
pub fn remove_custom_name(item: &mut Value) -> bool {
    let Value::Compound(m) = item else { return false };
    let mut done = false;
    if let Some(Value::Compound(c)) = m.get_mut("components") {
        done |= c.remove("minecraft:custom_name").is_some();
    }
    if let Some(Value::Compound(tag)) = m.get_mut("tag") {
        if let Some(Value::Compound(d)) = tag.get_mut("display") {
            done |= d.remove("Name").is_some();
        }
    }
    done
}

fn is_item(v: &Value) -> bool {
    matches!(v, Value::Compound(m) if m.contains_key("id") && (m.contains_key("count") || m.contains_key("Count")))
}

/// SNBT 비슷한 한 줄 요약
pub fn preview(v: &Value) -> String {
    match v {
        Value::Byte(x) => format!("{x}b"),
        Value::Short(x) => format!("{x}s"),
        Value::Int(x) => x.to_string(),
        Value::Long(x) => format!("{x}L"),
        Value::Float(x) => format!("{x}f"),
        Value::Double(x) => format!("{x}d"),
        Value::String(s) => format!("{s:?}"),
        Value::ByteArray(a) => format!("[B; {}개]", a.len()),
        Value::IntArray(a) => format!("[I; {}개]", a.len()),
        Value::LongArray(a) => format!("[L; {}개]", a.len()),
        Value::List(l) => format!("{}개", l.len()),
        Value::Compound(m) => format!("{}개", m.len()),
    }
}

#[derive(Default)]
pub struct NbtView {
    pub path: Option<PathBuf>,
    pub root: Option<Value>,
    pub gz: bool,
    pub dirty: bool,
    pub filter: String,
    /// 편집 중인 값 문자열 (경로 → 텍스트)
    edits: HashMap<String, String>,
}

enum Action {
    Delete(String),
    RemoveName(String),
}

impl NbtView {
    pub fn open(&mut self, path: PathBuf) -> Res<String> {
        let (v, gz) = load(&path)?;
        let dv = data_version(&v).map(|d| format!(", DataVersion {d}")).unwrap_or_default();
        self.root = Some(v);
        self.gz = gz;
        self.dirty = false;
        self.edits.clear();
        let msg = format!("{} 을(를) 열었습니다{dv}.", path.display());
        self.path = Some(path);
        Ok(msg)
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Option<Res<String>> {
        let mut result = None;
        let Some(root) = self.root.as_mut() else {
            theme::muted(ui, "level.dat 이나 playerdata/<UUID>.dat 파일을 여십시오.");
            return None;
        };
        let mut actions = Vec::new();
        let filter = self.filter.to_lowercase();
        egui::ScrollArea::both().auto_shrink([false, false]).max_height(ui.available_height() - 60.0).show(ui, |ui| {
            node(ui, "(root)", root, "", &filter, &mut self.edits, &mut self.dirty, &mut actions);
        });
        for a in actions {
            match a {
                Action::Delete(p) => {
                    if delete_path(root, &p) {
                        self.dirty = true;
                    }
                }
                Action::RemoveName(p) => {
                    if let Some(v) = get_path(root, &p) {
                        if remove_custom_name(v) {
                            self.dirty = true;
                            result = Some(Ok(format!("{p} 의 커스텀 이름을 지웠습니다. 저장해야 월드에 반영됩니다.")));
                        } else {
                            result = Some(Err("이 아이템에는 커스텀 이름이 없습니다.".into()));
                        }
                    }
                }
            }
        }
        ui.add_space(theme::SPACE_3);
        ui.horizontal(|ui| {
            let can_save = self.dirty && self.path.is_some();
            ui.add_enabled_ui(can_save, |ui| {
                if theme::block_button(ui, "월드에 저장", theme::Kind::Danger, None).clicked() {
                    let path = self.path.clone().unwrap();
                    result = Some(save(&path, self.root.as_ref().unwrap(), self.gz).map(|b| {
                        self.dirty = false;
                        format!("저장했습니다. 원본은 {} 에 백업했습니다.", b.display())
                    }));
                }
            });
            theme::muted(ui, if self.dirty { "수정됨 · 저장 전에 게임에서 월드를 닫으십시오. 저장 시 .bak 백업을 만듭니다." } else { "수정 사항 없음" });
        });
        result
    }
}

fn get_path<'a>(root: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    let mut cur = root;
    for seg in path.split('\u{1f}').filter(|s| !s.is_empty()) {
        cur = match cur {
            Value::Compound(m) => m.get_mut(seg)?,
            Value::List(l) => l.get_mut(seg.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(cur)
}

fn delete_path(root: &mut Value, path: &str) -> bool {
    let Some((parent, last)) = path.rsplit_once('\u{1f}') else { return false };
    match get_path(root, parent) {
        Some(Value::Compound(m)) => m.remove(last).is_some(),
        Some(Value::List(l)) => match last.parse::<usize>() {
            Ok(i) if i < l.len() => {
                l.remove(i);
                true
            }
            _ => false,
        },
        _ => false,
    }
}

fn matches_filter(key: &str, v: &Value, filter: &str) -> bool {
    if filter.is_empty() || key.to_lowercase().contains(filter) {
        return true;
    }
    match v {
        Value::String(s) => s.to_lowercase().contains(filter),
        Value::Compound(m) => m.iter().any(|(k, c)| matches_filter(k, c, filter)),
        Value::List(l) => l.iter().any(|c| matches_filter("", c, filter)),
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn node(
    ui: &mut Ui,
    key: &str,
    v: &mut Value,
    path: &str,
    filter: &str,
    edits: &mut HashMap<String, String>,
    dirty: &mut bool,
    actions: &mut Vec<Action>,
) {
    if !matches_filter(key, v, filter) {
        return;
    }
    let ty = type_name(v);
    let item = is_item(v);
    match v {
        Value::Compound(_) | Value::List(_) => {
            let header = RichText::new(format!("{key}  ")).font(theme::font_code());
            let id = ui.make_persistent_id(path);
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, path.is_empty())
                .show_header(ui, |ui| {
                    ui.label(header);
                    ui.label(RichText::new(format!("{ty} · {}", preview(v))).color(theme::INK_MUTED).font(theme::font_small()));
                    if item && theme::mini_button(ui, "이름 지우기", false).clicked() {
                        actions.push(Action::RemoveName(path.to_string()));
                    }
                    if !path.is_empty() && theme::mini_button(ui, "×", false).on_hover_text("이 항목 삭제").clicked() {
                        actions.push(Action::Delete(path.to_string()));
                    }
                })
                .body(|ui| match v {
                    Value::Compound(m) => {
                        let mut keys: Vec<String> = m.keys().cloned().collect();
                        keys.sort();
                        for k in keys {
                            let child = m.get_mut(&k).unwrap();
                            node(ui, &k, child, &format!("{path}\u{1f}{k}"), filter, edits, dirty, actions);
                        }
                    }
                    Value::List(l) => {
                        for (i, child) in l.iter_mut().enumerate() {
                            node(ui, &i.to_string(), child, &format!("{path}\u{1f}{i}"), filter, edits, dirty, actions);
                        }
                    }
                    _ => {}
                });
        }
        _ => {
            ui.horizontal(|ui| {
                ui.label(RichText::new(key).font(theme::font_code()));
                ui.label(RichText::new(ty).color(theme::INK_MUTED).font(theme::font_small()));
                let editable = !matches!(v, Value::ByteArray(_) | Value::IntArray(_) | Value::LongArray(_));
                if editable {
                    let init = edit_text(v);
                    let text = edits.entry(path.to_string()).or_insert(init);
                    let resp = ui.add(egui::TextEdit::singleline(text).font(theme::font_code()).desired_width(320.0).text_color(theme::CYAN));
                    if resp.lost_focus() {
                        if apply_edit(v, text) {
                            *dirty = true;
                        } else {
                            *text = edit_text(v);
                        }
                    }
                } else {
                    ui.label(RichText::new(preview(v)).color(theme::CYAN).font(theme::font_code()));
                }
                if theme::mini_button(ui, "×", false).on_hover_text("이 항목 삭제").clicked() {
                    actions.push(Action::Delete(path.to_string()));
                }
            });
        }
    }
}

fn edit_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => preview(other).trim_end_matches(['b', 's', 'L', 'f', 'd']).to_string(),
    }
}

/// 문자열을 원래 태그 종류로 바꿔 넣는다. 형식이 맞지 않으면 false.
pub fn apply_edit(v: &mut Value, text: &str) -> bool {
    let t = text.trim();
    let new = match v {
        Value::Byte(_) => t.parse().ok().map(Value::Byte),
        Value::Short(_) => t.parse().ok().map(Value::Short),
        Value::Int(_) => t.parse().ok().map(Value::Int),
        Value::Long(_) => t.parse().ok().map(Value::Long),
        Value::Float(_) => t.parse().ok().map(Value::Float),
        Value::Double(_) => t.parse().ok().map(Value::Double),
        Value::String(s) if s == text => None,
        Value::String(_) => Some(Value::String(text.to_string())),
        _ => None,
    };
    match new {
        Some(n) if &n != v => {
            *v = n;
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item_new() -> Value {
        let mut comps = HashMap::new();
        comps.insert("minecraft:custom_name".to_string(), Value::String("{\"text\":\"검\"}".into()));
        let mut m = HashMap::new();
        m.insert("id".to_string(), Value::String("minecraft:diamond_sword".into()));
        m.insert("count".to_string(), Value::Int(1));
        m.insert("components".to_string(), Value::Compound(comps));
        Value::Compound(m)
    }

    #[test]
    fn roundtrip_gzip_with_backup() {
        let dir = std::env::temp_dir().join(format!("mcps-nbt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("level.dat");
        let mut root = HashMap::new();
        root.insert("DataVersion".to_string(), Value::Int(4189));
        root.insert("Item".to_string(), item_new());
        let root = Value::Compound(root);
        let mut e = GzEncoder::new(Vec::new(), Compression::default());
        e.write_all(&fastnbt::to_bytes(&root).unwrap()).unwrap();
        std::fs::write(&path, e.finish().unwrap()).unwrap();

        let (mut v, gz) = load(&path).unwrap();
        assert!(gz);
        assert_eq!(data_version(&v), Some(4189));
        assert!(remove_custom_name(get_path(&mut v, "\u{1f}Item").unwrap()));
        let backup = save(&path, &v, gz).unwrap();
        assert!(backup.exists());
        let (v2, _) = load(&path).unwrap();
        let Value::Compound(m) = &v2 else { panic!() };
        let Value::Compound(item) = &m["Item"] else { panic!() };
        let Value::Compound(c) = &item["components"] else { panic!() };
        assert!(c.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn edit_and_delete() {
        let mut v = item_new();
        let mut count = get_path(&mut v, "\u{1f}count").unwrap().clone();
        assert!(apply_edit(&mut count, "5"));
        assert_eq!(count, Value::Int(5));
        assert!(!apply_edit(&mut count, "abc"));
        assert!(delete_path(&mut v, "\u{1f}components\u{1f}minecraft:custom_name"));
        assert!(!delete_path(&mut v, "\u{1f}nope\u{1f}x"));
    }
}
