//! 화면 구성: 왼쪽 사이드바(카테고리) + 오른쪽 작업 영역 + 하단 상태 줄.

use crate::cem::{self, Preset};
use crate::give::{self, GiveSpec};
use crate::model::{self, ImportedModel, ItemMode};
use crate::nbt::NbtView;
use crate::pack::{self, CEM_ENTITIES, Pack, Vanilla, read_json};
use crate::pixel::PixelEditor;
use crate::preview3d::{self, Model, Textures};
use crate::theme::{self, Kind};
use crate::versions::{self, McVersion, VERSIONS};
use eframe::egui::{self, Margin, Rect, RichText, Sense, Ui, pos2, vec2};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
enum Cat {
    Items,
    Pack,
    Model,
    Pixel,
    Mob,
    Give,
    Nbt,
}

const CATS: [(Cat, &str); 7] = [
    (Cat::Items, "아이템 목록"),
    (Cat::Pack, "팩 정보"),
    (Cat::Model, "3D 모델"),
    (Cat::Pixel, "픽셀 편집"),
    (Cat::Mob, "몹 애니메이션"),
    (Cat::Give, "아이템 꾸미기"),
    (Cat::Nbt, "NBT 편집"),
];

const GROUPS: [&str; 4] = ["블록", "아이템", "엔티티", "효과"];

pub struct App {
    cat: Cat,
    ver_idx: usize,
    use_custom_fmt: bool,
    custom_fmt: String,
    pack: Option<Pack>,
    pack_desc: String,
    jars: Vec<(String, PathBuf)>,
    vanilla: Option<Vanilla>,
    status: Option<(String, bool)>,
    tex: Textures,
    // 아이템 목록
    group: usize,
    search: String,
    lists: [Vec<String>; 4],
    selected: Option<(usize, String)>,
    icons: HashMap<String, Model>,
    /// 한국어 이름표 (ko_kr.json) 와 읽어 온 에셋 색인 id
    ko: HashMap<String, String>,
    ko_src: Option<String>,
    // 3D 모델
    target_kind: usize,
    target: String,
    imported: Option<ImportedModel>,
    jem_path: Option<PathBuf>,
    preview: Option<Model>,
    yaw: f32,
    pitch: f32,
    mode: usize,
    cmd: String,
    last_hint: String,
    open_cards: HashMap<&'static str, bool>,
    // 픽셀 편집
    pixel: PixelEditor,
    pixel_path: String,
    // 몹 애니메이션
    mob: String,
    jem: Option<Value>,
    part: usize,
    preset: usize,
    axis: usize,
    speed: f32,
    amount: f32,
    custom_key: String,
    custom_expr: String,
    // 아이템 꾸미기
    give: GiveSpec,
    give_name_on: bool,
    lore_text: String,
    enchant_text: String,
    cmd_text: String,
    // NBT
    nbt: NbtView,
}

impl App {
    pub fn new() -> Self {
        let jars = pack::installed_jars();
        let mut app = App {
            cat: Cat::Items,
            ver_idx: versions::latest_index(),
            use_custom_fmt: false,
            custom_fmt: String::new(),
            pack: None,
            pack_desc: "마크 팩 스튜디오로 만든 리소스팩".into(),
            jars,
            vanilla: None,
            status: None,
            tex: Textures::default(),
            group: 1,
            search: String::new(),
            lists: Default::default(),
            selected: None,
            icons: HashMap::new(),
            ko: HashMap::new(),
            ko_src: None,
            target_kind: 0,
            target: String::new(),
            imported: None,
            jem_path: None,
            preview: None,
            yaw: 0.6,
            pitch: 0.45,
            mode: 0,
            cmd: "1".into(),
            last_hint: String::new(),
            open_cards: HashMap::new(),
            pixel: PixelEditor::default(),
            pixel_path: String::new(),
            mob: "pig".into(),
            jem: None,
            part: 0,
            preset: 0,
            axis: 1,
            speed: 1.0,
            amount: 20.0,
            custom_key: String::new(),
            custom_expr: String::new(),
            give: GiveSpec::default(),
            give_name_on: false,
            lore_text: String::new(),
            enchant_text: String::new(),
            cmd_text: String::new(),
            nbt: NbtView::default(),
        };
        if let Some((id, path)) = app.jars.first().cloned() {
            app.select_jar(&id, &path);
        }
        // 화면 점검용: MCPS_START_TAB=0..6 이면 그 카테고리로 시작
        if let Some(i) = std::env::var("MCPS_START_TAB").ok().and_then(|v| v.parse::<usize>().ok()) {
            app.cat = CATS.get(i).map(|c| c.0).unwrap_or(Cat::Items);
        }
        app
    }

    fn ver(&self) -> McVersion {
        VERSIONS[self.ver_idx]
    }

    fn fmt(&self) -> (u32, u32) {
        if self.use_custom_fmt {
            let mut it = self.custom_fmt.trim().split('.').map(|s| s.parse::<u32>().unwrap_or(0));
            let major = it.next().unwrap_or(0);
            if major > 0 {
                return (major, it.next().unwrap_or(0));
            }
        }
        self.ver().format
    }

    fn ok(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), false));
    }
    fn fail(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), true));
    }
    fn report(&mut self, r: pack::Res<String>) {
        match r {
            Ok(m) => self.ok(m),
            Err(e) => self.fail(format!("오류: {e}")),
        }
    }

    fn select_jar(&mut self, id: &str, path: &PathBuf) {
        match Vanilla::open(path) {
            Ok(v) => {
                self.vanilla = Some(v);
                if let Some(i) = versions::index_for_version_id(id) {
                    self.ver_idx = i;
                }
                self.ok(format!("{id} 클라이언트에서 에셋을 읽습니다."));
            }
            Err(e) => self.fail(format!("오류: {e}")),
        }
        match pack::korean_names(path) {
            Some((map, idx)) => {
                self.ko = map;
                self.ko_src = Some(idx);
            }
            None => {
                self.ko.clear();
                self.ko_src = None;
            }
        }
        self.tex.clear();
        self.icons.clear();
        self.rebuild_lists();
    }

    /// 묶음별 번역 키로 한국어 이름을 찾는다
    fn ko_name(&self, group: usize, name: &str) -> Option<&str> {
        let last = name.rsplit('/').next().unwrap_or(name);
        let keys: Vec<String> = match group {
            0 => vec![format!("block.minecraft.{name}")],
            1 => vec![format!("item.minecraft.{name}"), format!("block.minecraft.{name}")],
            2 => vec![format!("entity.minecraft.{last}")],
            _ => vec![format!("effect.minecraft.{name}")],
        };
        keys.iter().find_map(|k| self.ko.get(k)).map(|s| s.as_str())
    }

    fn rebuild_lists(&mut self) {
        self.lists = Default::default();
        let Some(v) = &self.vanilla else { return };
        let ver = self.ver();
        let mut blocks = v.stems("assets/minecraft/blockstates/");
        let mut items = if ver.item_definitions() { v.stems("assets/minecraft/items/") } else { v.stems("assets/minecraft/models/item/") };
        let strip = |prefix: &str| -> Vec<String> {
            v.list(prefix, ".png").iter().map(|p| p[prefix.len()..p.len() - 4].to_string()).collect()
        };
        let mut entities = strip("assets/minecraft/textures/entity/");
        let mut effects = strip("assets/minecraft/textures/mob_effect/");
        for l in [&mut blocks, &mut items, &mut entities, &mut effects] {
            l.sort();
            l.dedup();
        }
        self.lists = [blocks, items, entities, effects];
    }

    fn pack_ref(&self) -> Option<&Pack> {
        self.pack.as_ref()
    }

    /// 아이템/블록의 모델 JSON (팩 → jar)
    fn item_model_json(&self, group: usize, name: &str) -> Option<Value> {
        let (p, v) = (self.pack_ref(), self.vanilla.as_ref());
        let ver = self.ver();
        if group == 1 && ver.item_definitions() {
            let def = read_json(p, v, &format!("assets/minecraft/items/{name}.json"))?;
            let id = first_model_ref(&def["model"])?;
            return read_json(p, v, &preview3d::model_path(&id));
        }
        read_json(p, v, &format!("assets/minecraft/models/item/{name}.json"))
            .or_else(|| read_json(p, v, &format!("assets/minecraft/models/block/{name}.json")))
    }

    fn icon_model(&mut self, group: usize, name: &str) -> Model {
        let key = format!("{group}/{name}");
        if let Some(m) = self.icons.get(&key) {
            return m.clone();
        }
        let m = match group {
            0 | 1 => {
                let (p, v) = (self.pack.as_ref(), self.vanilla.as_ref());
                let load = |path: &str| read_json(p, v, path);
                self.item_model_json(group, name).map(|j| preview3d::build(&j, &load)).unwrap_or_default()
            }
            2 => Model { faces: vec![], flat: Some(format!("assets/minecraft/textures/entity/{name}.png")) },
            _ => Model { faces: vec![], flat: Some(format!("assets/minecraft/textures/mob_effect/{name}.png")) },
        };
        self.icons.insert(key, m.clone());
        m
    }

    fn texture_for(&mut self, group: usize, name: &str) -> Option<String> {
        let m = self.icon_model(group, name);
        m.flat.clone().or_else(|| m.faces.iter().find(|f| f.shade == 1.0).or(m.faces.first()).map(|f| f.tex.clone()))
    }

    fn open_texture(&mut self, rel: &str) {
        let (p, v) = (self.pack.as_ref(), self.vanilla.as_ref());
        let Some(png) = pack::read_asset(p, v, rel) else {
            self.fail(format!("오류: {rel} 을(를) 팩과 jar 에서 찾지 못했습니다."));
            return;
        };
        let meta = pack::read_asset(p, v, &format!("{rel}.mcmeta"));
        let r = self.pixel.load(rel, &png, meta.as_deref());
        self.pixel_path = rel.to_string();
        match r {
            Ok(()) => self.ok(format!("{rel} 을(를) 열었습니다. 저장하면 팩에 복사본이 만들어집니다.")),
            Err(e) => self.fail(format!("오류: {e}")),
        }
    }

    fn card_open(&mut self, key: &'static str, default: bool) -> bool {
        *self.open_cards.entry(key).or_insert(default)
    }
}

/// 칸 너비에 맞춰 최대 두 줄로 줄바꿈하고, 넘치면 … 을 붙인 가운데 정렬 글자
fn two_line_label(p: &egui::Painter, text: &str, max_w: f32, color: egui::Color32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), egui::FontId::proportional(10.0), color, max_w);
    job.wrap.max_rows = 2;
    // 띄어쓰기에서만 줄을 바꾼다 (단어 가운데에서 끊지 않음)
    job.wrap.break_anywhere = false;
    job.halign = egui::Align::Center;
    p.layout_job(job)
}

/// items/*.json 정의 안에서 첫 번째 모델 참조를 찾는다
fn first_model_ref(v: &Value) -> Option<String> {
    match v {
        Value::Object(m) => {
            if m.get("type").and_then(|t| t.as_str()).is_some_and(|t| t.trim_start_matches("minecraft:") == "model") {
                if let Some(s) = m.get("model").and_then(|s| s.as_str()) {
                    return Some(s.to_string());
                }
            }
            for key in ["model", "fallback", "on_false", "on_true", "cases", "entries", "models"] {
                if let Some(c) = m.get(key) {
                    if let Some(r) = first_model_ref(c) {
                        return Some(r);
                    }
                }
            }
            None
        }
        Value::Array(a) => a.iter().find_map(first_model_ref),
        _ => None,
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // 상태 줄
        egui::Panel::bottom("status")
            .exact_size(26.0)
            .frame(egui::Frame::new().fill(theme::SURFACE_1).inner_margin(Margin { left: 16, right: 16, top: 4, bottom: 4 }))
            .show(ui, |ui| {
                ui.horizontal(|ui| match &self.status {
                    Some((m, true)) => {
                        ui.label(RichText::new(m).color(theme::DANGER).font(theme::font_small()));
                    }
                    Some((m, false)) => {
                        ui.label(RichText::new(m).color(theme::INK_MUTED).font(theme::font_small()));
                    }
                    None => {
                        theme::muted(ui, "준비됨");
                    }
                });
            });

        // 사이드바
        egui::Panel::left("sidebar")
            .exact_size(theme::SIDEBAR_WIDTH)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::SURFACE_1).inner_margin(Margin { left: 24, right: 24, top: 36, bottom: 24 }))
            .show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
                theme::shadow_text(ui.painter(), r.center(), egui::Align2::CENTER_CENTER, "마크 팩 스튜디오", theme::font_display(), theme::INK);
                ui.add_space(theme::SPACE_7 - 8.0);
                ui.spacing_mut().item_spacing.y = theme::SPACE_6 - 8.0;
                for (cat, label) in CATS {
                    if theme::category_button(ui, label, self.cat == cat).clicked() {
                        self.cat = cat;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let ver = self.ver();
                    let jar = self.vanilla.as_ref().and_then(|v| v.path.file_stem()).map(|s| s.to_string_lossy().to_string());
                    match &jar {
                        Some(j) => theme::chip(ui, &format!("jar · {j}"), theme::INK_MUTED),
                        None => theme::chip(ui, "주의 · jar 없음", theme::GOLD),
                    };
                    let (f0, f1) = self.fmt();
                    let fmt = if f1 == 0 { f0.to_string() } else { format!("{f0}.{f1}") };
                    theme::chip(ui, &format!("Java {} · format {fmt}", ver.label), theme::CYAN);
                    let pack_name = self.pack.as_ref().and_then(|p| p.root.file_name()).map(|s| s.to_string_lossy().to_string());
                    match pack_name {
                        Some(n) => theme::chip(ui, &format!("팩: {n}"), theme::ACCENT_TEXT),
                        None => theme::chip(ui, "주의 · 열린 팩 없음", theme::GOLD),
                    };
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::SURFACE_0).inner_margin(Margin::same(24)))
            .show(ui, |ui| match self.cat {
                Cat::Items => self.ui_items(ui),
                Cat::Pack => self.ui_pack(ui),
                Cat::Model => self.ui_model(ui),
                Cat::Pixel => self.ui_pixel(ui),
                Cat::Mob => self.ui_mob(ui),
                Cat::Give => self.ui_give(ui),
                Cat::Nbt => self.ui_nbt(ui),
            });
    }
}

// ───────────────────────── 아이템 목록 ─────────────────────────
impl App {
    fn ui_items(&mut self, ui: &mut Ui) {
        theme::heading(ui, "아이템 목록");
        if self.vanilla.is_none() {
            ui.add_space(theme::SPACE_3);
            ui.label(RichText::new("주의: 마인크래프트 클라이언트 jar 를 찾지 못했습니다.").color(theme::GOLD));
            theme::muted(ui, "팩 정보 > 마인크래프트 클라이언트에서 jar 를 고르면 블록·아이템 아이콘을 보여 줍니다. 아이콘은 사용자의 jar 에서만 읽습니다.");
            return;
        }
        ui.add_space(theme::SPACE_3);
        ui.horizontal(|ui| {
            let labels: Vec<String> = GROUPS.iter().zip(&self.lists).map(|(g, l)| format!("{g} {}", l.len())).collect();
            let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
            ui.allocate_ui(vec2(480.0, 30.0), |ui| {
                if theme::segmented(ui, &mut self.group, &refs) {
                    self.selected = None;
                }
            });
            ui.add_space(theme::SPACE_5);
            ui.label("검색");
            theme::field(ui, &mut self.search, 200.0, true);
        });
        ui.add_space(theme::SPACE_3);

        let q = self.search.trim().to_lowercase();
        let group = self.group;
        let names: Vec<String> = self.lists[group]
            .iter()
            .filter(|n| q.is_empty() || n.contains(&q) || self.ko_name(group, n).is_some_and(|k| k.to_lowercase().contains(&q)))
            .cloned()
            .collect();
        match &self.ko_src {
            Some(idx) => theme::muted(ui, format!("한국어 이름은 마인크래프트 에셋 색인 {idx} 의 ko_kr.json 에서 읽었습니다. 번역이 없는 항목은 ID 로 보입니다.")),
            None => theme::muted(ui, "한국어 언어 파일을 찾지 못해 ID 로 보여 줍니다. 런처에서 그 버전을 한 번 실행하면 생깁니다."),
        };
        let detail_h = if self.selected.is_some() { 70.0 } else { 0.0 };
        let tile = 76.0;
        let tile_h = 84.0; // 아이콘 + 이름 두 줄
        let gap = theme::SPACE_5;
        let cols = (((ui.available_width() + gap) / (tile + gap)).floor() as usize).max(1);
        let rows = names.len().div_ceil(cols);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(ui.available_height() - detail_h)
            .show_rows(ui, tile_h + gap, rows, |ui, range| {
                for row in range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for name in names.iter().skip(row * cols).take(cols) {
                            let (rect, resp) = ui.allocate_exact_size(vec2(tile, tile_h + gap - 2.0), Sense::click());
                            let r = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(tile - 4.0, tile_h - 4.0));
                            let sel = self.selected.as_ref().is_some_and(|(g, n)| *g == group && n == name);
                            theme::paint_block(ui.painter(), r, if sel { Kind::On } else { Kind::Normal }, resp.hovered(), false);
                            let model = self.icon_model(group, name);
                            let icon_rect = Rect::from_center_size(pos2(r.center().x, r.min.y + 25.0), vec2(34.0, 34.0));
                            let (p, v) = (self.pack.as_ref(), self.vanilla.as_ref());
                            let ctx = ui.ctx().clone();
                            let tex = &mut self.tex;
                            let mut get = |path: &str| tex.get(&ctx, p, v, path);
                            let painter = ui.painter().clone();
                            preview3d::paint(&painter, icon_rect, &model, 0.785, 0.52, &mut get);
                            let short = name.rsplit('/').next().unwrap_or(name);
                            let ko = self.ko_name(group, name).map(String::from);
                            let color = if sel { theme::ON_ACCENT } else { theme::INK_MUTED };
                            let galley = two_line_label(&painter, ko.as_deref().unwrap_or(short), r.width() - 6.0, color);
                            let top = r.min.y + 46.0;
                            // 가운데 정렬 galley 는 기준점이 글자 가운데에 있을 수 있으므로 rect 중심으로 맞춘다
                            painter.galley(pos2(r.center().x - galley.rect.center().x, top), galley, color);
                            let tip = match &ko {
                                Some(k) => format!("{k} ({name})"),
                                None => name.clone(),
                            };
                            let resp = resp.on_hover_text(tip);
                            if resp.clicked() {
                                self.selected = Some((group, name.clone()));
                            }
                        }
                    });
                }
            });

        if let Some((g, name)) = self.selected.clone() {
            ui.add_space(theme::SPACE_3);
            let ko = self.ko_name(g, &name).map(String::from);
            ui.horizontal(|ui| {
                if let Some(k) = &ko {
                    ui.label(RichText::new(k).font(theme::font_label()));
                }
                ui.label(RichText::new(&name).font(theme::font_code()).color(theme::INK_MUTED));
                if g <= 1 && theme::block_button(ui, "3D 모델 적용", Kind::Normal, None).clicked() {
                    self.target_kind = g;
                    self.target = name.clone();
                    self.cat = Cat::Model;
                }
                if g == 2 && theme::block_button(ui, "몹 애니메이션", Kind::Normal, None).clicked() {
                    self.mob = name.rsplit('/').next().unwrap_or(&name).to_string();
                    self.target_kind = 2;
                    self.cat = Cat::Mob;
                }
                if theme::block_button(ui, "텍스처 편집", Kind::Normal, None).clicked() {
                    match self.texture_for(g, &name) {
                        Some(t) => {
                            self.open_texture(&t);
                            self.cat = Cat::Pixel;
                        }
                        None => self.fail("오류: 이 항목의 텍스처를 찾지 못했습니다."),
                    }
                }
                if g <= 1 && theme::block_button(ui, "명령어 만들기", Kind::Normal, None).clicked() {
                    self.give.item = name.clone();
                    self.cat = Cat::Give;
                }
            });
        }
    }
}

// ───────────────────────── 팩 정보 ─────────────────────────
impl App {
    fn ui_pack(&mut self, ui: &mut Ui) {
        theme::heading(ui, "팩 정보");
        ui.add_space(theme::SPACE_5);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut open = self.card_open("pack", true);
            theme::module_header(ui, "리소스팩", None, &mut open);
            self.open_cards.insert("pack", open);
            if open {
                theme::module_panel(ui, true, |ui| {
                    match &self.pack {
                        Some(p) => {
                            theme::setting_row(ui, "폴더", |ui| {
                                ui.label(RichText::new(p.root.display().to_string()).font(theme::font_small()));
                            });
                        }
                        None => {
                            theme::muted(ui, "새 팩을 만들거나 기존 팩 폴더를 여십시오.");
                        }
                    }
                    ui.horizontal(|ui| {
                        if theme::block_button(ui, "새 팩 만들기", Kind::Normal, None).clicked() {
                            if let Some(dir) = rfd::FileDialog::new().set_title("새 리소스팩을 만들 빈 폴더 선택").pick_folder() {
                                let ver = self.ver();
                                let r = Pack::create(&dir, &self.pack_desc, &ver, self.fmt());
                                match r {
                                    Ok(p) => {
                                        self.pack = Some(p);
                                        self.ok(format!("{} 에 새 리소스팩을 만들었습니다.", dir.display()));
                                    }
                                    Err(e) => self.fail(format!("오류: {e}")),
                                }
                            }
                        }
                        if theme::block_button(ui, "기존 팩 열기", Kind::Normal, None).clicked() {
                            if let Some(dir) = rfd::FileDialog::new().set_title("pack.mcmeta 가 있는 폴더 선택").pick_folder() {
                                match Pack::open(&dir) {
                                    Ok((p, desc, fmt)) => {
                                        self.pack = Some(p);
                                        self.pack_desc = desc;
                                        if let Some(f) = fmt {
                                            self.ver_idx = versions::index_for_format(f);
                                        }
                                        self.tex.clear();
                                        self.icons.clear();
                                        self.ok(format!("{} 팩을 열었습니다.", dir.display()));
                                    }
                                    Err(e) => self.fail(format!("오류: {e}")),
                                }
                            }
                        }
                    });
                    theme::setting_row(ui, "설명", |ui| {
                        theme::field(ui, &mut self.pack_desc, 320.0, false);
                    });
                    theme::setting_row(ui, "대상 버전", |ui| {
                        let before = self.ver_idx;
                        // 최신 버전이 위에 오도록 뒤집어서 보여 준다
                        let n = VERSIONS.len();
                        let labels: Vec<String> = VERSIONS.iter().rev().map(|v| format!("{}  (format {})", v.label, v.format.0)).collect();
                        if let Some(i) = theme::dropdown(ui, "ver", self.ver().label, 260.0, &labels, Some(n - 1 - self.ver_idx)) {
                            self.ver_idx = n - 1 - i;
                        }
                        if before != self.ver_idx {
                            self.icons.clear();
                            self.rebuild_lists();
                        }
                    });
                    theme::setting_row(ui, "포맷 번호 직접 입력", |ui| {
                        if self.use_custom_fmt {
                            theme::field(ui, &mut self.custom_fmt, 80.0, true);
                        }
                        theme::checkbox(ui, &mut self.use_custom_fmt);
                    });
                    theme::muted(ui, "새 버전이 나와 목록에 없으면 포맷 번호(예: 97.1)를 직접 입력하십시오.");
                    ui.add_enabled_ui(self.pack.is_some(), |ui| {
                        ui.horizontal(|ui| {
                            if theme::block_button(ui, "pack.mcmeta 저장", Kind::On, None).clicked() {
                                let ver = self.ver();
                                let fmt = self.fmt();
                                let r = self.pack.as_ref().unwrap().write_mcmeta(&self.pack_desc, &ver, fmt).map(|_| "pack.mcmeta 를 저장했습니다.".to_string());
                                self.report(r);
                            }
                            if theme::block_button(ui, "zip 으로 내보내기", Kind::Normal, None).clicked() {
                                let name = self.pack.as_ref().unwrap().root.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or("pack".into());
                                if let Some(out) = rfd::FileDialog::new().set_file_name(format!("{name}.zip")).add_filter("zip", &["zip"]).save_file() {
                                    let r = self.pack.as_ref().unwrap().export_zip(&out).map(|n| format!("파일 {n}개를 {} 로 내보냈습니다.", out.display()));
                                    self.report(r);
                                }
                            }
                        });
                    });
                });
            }

            let mut open = self.card_open("jar", true);
            theme::module_header(ui, "마인크래프트 클라이언트", None, &mut open);
            self.open_cards.insert("jar", open);
            if open {
                theme::module_panel(ui, true, |ui| {
                    theme::muted(ui, "바닐라 모델·텍스처는 여기서 고른 jar 에서 읽습니다. 게임 그림을 이 앱에 넣어 배포하지 않습니다.");
                    let current = self.vanilla.as_ref().map(|v| v.path.clone());
                    let mut pick: Option<(String, PathBuf)> = None;
                    theme::setting_row(ui, "설치된 버전", |ui| {
                        let label = current.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or("선택 안 함".into());
                        let ids: Vec<String> = self.jars.iter().map(|(id, _)| id.clone()).collect();
                        let sel = self.jars.iter().position(|(_, p)| current.as_ref() == Some(p));
                        if let Some(i) = theme::dropdown(ui, "jar", &label, 260.0, &ids, sel) {
                            pick = Some(self.jars[i].clone());
                        }
                    });
                    ui.horizontal(|ui| {
                        if theme::block_button(ui, "jar 직접 선택", Kind::Normal, None).clicked() {
                            if let Some(p) = rfd::FileDialog::new().add_filter("Minecraft client", &["jar"]).pick_file() {
                                let id = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                                pick = Some((id, p));
                            }
                        }
                        if theme::block_button(ui, "목록 새로 고침", Kind::Normal, None).clicked() {
                            self.jars = pack::installed_jars();
                        }
                    });
                    if self.jars.is_empty() {
                        ui.label(RichText::new("주의: %APPDATA%\\.minecraft\\versions 에서 jar 를 찾지 못했습니다.").color(theme::GOLD));
                    }
                    if let Some((id, p)) = pick {
                        self.select_jar(&id, &p);
                    }
                });
            }
        });
    }
}

// ───────────────────────── 3D 모델 ─────────────────────────
impl App {
    fn ui_model(&mut self, ui: &mut Ui) {
        theme::heading(ui, "3D 모델 적용");
        ui.add_space(theme::SPACE_5);
        let ver = self.ver();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut open = self.card_open("target", true);
            theme::module_header(ui, "대상", None, &mut open);
            self.open_cards.insert("target", open);
            if open {
                theme::module_panel(ui, true, |ui| {
                    theme::setting_row(ui, "종류", |ui| {
                        ui.allocate_ui(vec2(360.0, 30.0), |ui| {
                            if theme::segmented(ui, &mut self.target_kind, &["아이템", "블록", "몹 (OptiFine)"]) {
                                self.imported = None;
                                self.preview = None;
                                self.jem_path = None;
                            }
                        });
                    });
                    theme::setting_row(ui, if self.target_kind == 2 { "엔티티 이름" } else { "ID" }, |ui| {
                        theme::field(ui, &mut self.target, 260.0, true);
                    });
                    if self.target_kind == 2 {
                        ui.label(RichText::new("주의: Java 바닐라는 몹 모델 교체를 지원하지 않습니다. OptiFine 또는 Entity Model Features(EMF) 모드가 필요합니다.").color(theme::GOLD).font(theme::font_small()));
                        ui.horizontal_wrapped(|ui| {
                            for e in ["pig", "cow", "creeper", "zombie", "sheep", "wolf", "chicken", "villager"] {
                                if theme::mini_button(ui, e, self.target == e).clicked() {
                                    self.target = e.into();
                                }
                            }
                        });
                    } else if !ver.json_models() {
                        ui.label(RichText::new("주의: 1.7.10 이하는 JSON 모델이 없어 모델을 적용할 수 없습니다.").color(theme::GOLD));
                    }
                });
            }

            let mut open = self.card_open("file", true);
            theme::module_header(ui, "모델 파일", None, &mut open);
            self.open_cards.insert("file", open);
            if open {
                theme::module_panel(ui, true, |ui| {
                    ui.horizontal(|ui| {
                        if theme::block_button(ui, "파일 선택…", Kind::Normal, None).clicked() {
                            if self.target_kind == 2 {
                                if let Some(p) = rfd::FileDialog::new().add_filter("OptiFine JEM", &["jem"]).pick_file() {
                                    self.ok(format!("{} 을(를) 골랐습니다.", p.display()));
                                    self.jem_path = Some(p);
                                }
                            } else if let Some(p) = rfd::FileDialog::new().add_filter("Blockbench / Java 모델", &["bbmodel", "json"]).pick_file() {
                                match model::import_model(&p) {
                                    Ok(m) => {
                                        self.ok(format!("{} 을(를) 불러왔습니다 (텍스처 {}개).", p.display(), m.textures.len()));
                                        self.build_preview(ui.ctx(), &m);
                                        self.imported = Some(m);
                                    }
                                    Err(e) => self.fail(format!("오류: {e}")),
                                }
                            }
                        }
                        let info = if self.target_kind == 2 {
                            self.jem_path.as_ref().map(|p| p.display().to_string()).unwrap_or("블록벤치 OptiFine Entity 형식에서 내보낸 .jem".into())
                        } else {
                            self.imported.as_ref().map(|m| format!("{} · 큐브 {}개", m.name, m.json["elements"].as_array().map(|a| a.len()).unwrap_or(0))).unwrap_or(".bbmodel(Java Block/Item 형식) 또는 내보낸 .json".into())
                        };
                        theme::muted(ui, info);
                    });
                    if let Some(model) = &self.preview {
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 260.0), Sense::drag());
                        ui.painter().rect_filled(rect, 0.0, theme::SURFACE_0);
                        if resp.dragged() {
                            let d = resp.drag_delta();
                            self.yaw += d.x * 0.01;
                            self.pitch = (self.pitch + d.y * 0.01).clamp(-1.5, 1.5);
                        }
                        let (p, v) = (self.pack.as_ref(), self.vanilla.as_ref());
                        let ctx = ui.ctx().clone();
                        let tex = &mut self.tex;
                        let mut get = |path: &str| tex.get(&ctx, p, v, path);
                        preview3d::paint(&ui.painter_at(rect), rect, model, self.yaw, self.pitch, &mut get);
                        theme::muted(ui, "드래그해서 돌려 볼 수 있습니다.");
                    }
                });
            }

            if self.target_kind == 0 {
                let mut open = self.card_open("mode", true);
                theme::module_header(ui, "적용 방식", None, &mut open);
                self.open_cards.insert("mode", open);
                if open {
                    theme::module_panel(ui, true, |ui| {
                        theme::setting_row(ui, "방식", |ui| {
                            ui.label(RichText::new(format!("{} / 3", self.mode + 1)).font(theme::font_small()));
                        });
                        theme::segmented(ui, &mut self.mode, &["전체 교체", "custom_model_data", "item_model"]);
                        let note = match self.mode {
                            0 => "그 아이템 전부의 모양을 바꿉니다.".to_string(),
                            1 if !ver.cmd_overrides() && !ver.item_definitions() => "주의: custom_model_data 는 1.14 이상에서만 동작합니다.".into(),
                            1 => "custom_model_data 값이 맞는 아이템만 바뀝니다. 적용 후 나오는 /give 명령어로 받으십시오.".into(),
                            _ if !ver.item_model_component() => "주의: item_model 컴포넌트는 1.21.2 이상에서만 동작합니다.".into(),
                            _ => "item_model 컴포넌트로 지정한 아이템만 바뀝니다. 다른 아이템에도 같은 모델을 쓸 수 있습니다.".into(),
                        };
                        let color = if note.starts_with("주의") { theme::GOLD } else { theme::INK_MUTED };
                        ui.label(RichText::new(note).color(color).font(theme::font_small()));
                        if self.mode == 1 {
                            theme::setting_row(ui, "custom_model_data 값", |ui| {
                                theme::field(ui, &mut self.cmd, 80.0, true);
                            });
                        }
                    });
                }
            }

            ui.add_space(theme::SPACE_3);
            ui.horizontal(|ui| {
                let ready = !self.target.trim().is_empty() && self.pack.is_some() && (self.imported.is_some() || (self.target_kind == 2 && self.jem_path.is_some()));
                ui.add_enabled_ui(ready, |ui| {
                    if theme::block_button(ui, "적용", Kind::On, None).clicked() {
                        self.apply_model();
                    }
                });
                if !ready {
                    theme::muted(ui, if self.pack.is_none() { "팩을 먼저 여십시오 (팩 정보)." } else { "대상 ID 와 모델 파일을 정하십시오." });
                }
            });
            if !self.last_hint.is_empty() {
                ui.add_space(theme::SPACE_3);
                command_box(ui, &self.last_hint.clone());
            }
        });
    }

    fn build_preview(&mut self, ctx: &egui::Context, m: &ImportedModel) {
        let mut json = m.json.clone();
        for (key, stem, bytes) in &m.textures {
            let path = format!("mem:{stem}");
            json["textures"][key] = Value::String(path.clone());
            self.tex.invalidate(&preview3d::tex_path(&path));
            if let Ok(img) = image::load_from_memory(bytes) {
                let img = img.to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                let ci = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                self.tex.insert(ctx, &preview3d::tex_path(&path), ci, size);
            }
        }
        let (p, v) = (self.pack.as_ref(), self.vanilla.as_ref());
        let load = |path: &str| read_json(p, v, path);
        self.preview = Some(preview3d::build(&json, &load));
    }

    fn apply_model(&mut self) {
        let ver = self.ver();
        let Some(pack) = self.pack.as_ref() else { return };
        let target = self.target.trim().to_string();
        let r: pack::Res<String> = (|| {
            if self.target_kind == 2 {
                return model::apply_entity(pack, &target, self.jem_path.as_ref().unwrap());
            }
            let m = self.imported.as_ref().unwrap();
            let block = self.target_kind == 1;
            let (model_ref, json) = model::install_model(pack, &ver, m, block)?;
            if block {
                return model::apply_block(pack, &target, &json);
            }
            let mode = match self.mode {
                0 => ItemMode::Replace,
                1 => ItemMode::CustomModelData(self.cmd.trim().parse().map_err(|_| "custom_model_data 는 0 이상의 정수여야 합니다.".to_string())?),
                _ => ItemMode::ItemModel,
            };
            model::apply_item(pack, self.vanilla.as_ref(), &ver, &target, mode, &m.name, &model_ref, &json)
        })();
        match r {
            Ok(msg) => {
                if msg.starts_with("/give") {
                    self.last_hint = msg.clone();
                    self.ok(format!("{target} 에 모델을 적용했습니다. 아래 명령어로 아이템을 받으십시오."));
                } else {
                    self.last_hint.clear();
                    self.ok(msg);
                }
                self.tex.clear();
                self.icons.clear();
            }
            Err(e) => self.fail(format!("오류: {e}")),
        }
    }
}

fn command_box(ui: &mut Ui, cmd: &str) {
    egui::Frame::new().fill(theme::SURFACE_1).stroke((1.0, theme::LINE_STRONG)).inner_margin(Margin::same(8)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let w = ui.available_width() - 130.0;
            ui.add_sized([w, 20.0], egui::Label::new(RichText::new(cmd).font(theme::font_code())).wrap());
            if theme::block_button(ui, "명령어 복사", Kind::Normal, None).clicked() {
                ui.ctx().copy_text(cmd.to_string());
            }
        });
    });
}

// ───────────────────────── 픽셀 편집 ─────────────────────────
impl App {
    fn ui_pixel(&mut self, ui: &mut Ui) {
        theme::heading(ui, "픽셀 편집");
        ui.add_space(theme::SPACE_3);
        ui.horizontal(|ui| {
            ui.label("경로");
            theme::field(ui, &mut self.pixel_path, 380.0, true);
            if theme::block_button(ui, "열기", Kind::Normal, None).clicked() {
                let p = self.pixel_path.trim().to_string();
                self.open_texture(&p);
            }
            if theme::block_button(ui, "새로 만들기", Kind::Normal, None).clicked() {
                let p = self.pixel_path.trim().to_string();
                if p.ends_with(".png") {
                    self.pixel.new_blank(&p, 16);
                    self.ok("16×16 빈 텍스처를 만들었습니다.");
                } else {
                    self.fail("오류: 경로는 .png 로 끝나야 합니다 (예: assets/minecraft/textures/item/my_item.png).");
                }
            }
            if theme::block_button(ui, "PNG 가져오기", Kind::Normal, None).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("PNG", &["png"]).pick_file() {
                    let rel = if self.pixel_path.trim().is_empty() { format!("assets/minecraft/textures/item/{}.png", model::sanitize(&f.file_stem().unwrap_or_default().to_string_lossy())) } else { self.pixel_path.trim().to_string() };
                    match std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| self.pixel.load(&rel, &b, None)) {
                        Ok(()) => {
                            self.pixel_path = rel;
                            self.pixel.dirty = true;
                            self.ok(format!("{} 을(를) 가져왔습니다.", f.display()));
                        }
                        Err(e) => self.fail(format!("오류: {e}")),
                    }
                }
            }
        });
        let ver = self.ver();
        theme::muted(ui, format!("이 버전의 텍스처 폴더: textures/{} , textures/{}", ver.tex_dir(false), ver.tex_dir(true)));
        ui.add_space(theme::SPACE_3);
        if self.pixel.is_open() {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(self.pack.is_some(), |ui| {
                    if theme::block_button(ui, "팩에 저장", Kind::On, None).clicked() {
                        self.pixel.rel = self.pixel_path.trim().to_string();
                        let r = self.pixel.save(self.pack.as_ref().unwrap());
                        if r.is_ok() {
                            self.tex.invalidate(&self.pixel.rel.clone());
                            self.icons.clear();
                        }
                        self.report(r);
                    }
                });
                if self.pack.is_none() {
                    theme::muted(ui, "팩을 먼저 여십시오 (팩 정보).");
                } else if self.pixel.dirty {
                    theme::chip(ui, "수정됨", theme::GOLD);
                }
            });
            ui.add_space(theme::SPACE_3);
        }
        self.pixel.ui(ui);
    }
}

// ───────────────────────── 몹 애니메이션 ─────────────────────────
impl App {
    fn ui_mob(&mut self, ui: &mut Ui) {
        theme::heading(ui, "몹 애니메이션");
        ui.add_space(theme::SPACE_3);
        ui.label(RichText::new("주의: Java 바닐라 리소스팩은 모델 애니메이션을 지원하지 않습니다. 여기서 만든 애니메이션은 OptiFine 또는 EMF 모드가 .jem 에서 읽어 재생합니다.").color(theme::GOLD).font(theme::font_small()));
        ui.add_space(theme::SPACE_3);
        ui.horizontal(|ui| {
            ui.label("엔티티");
            let names: Vec<String> = CEM_ENTITIES.iter().map(|e| e.to_string()).collect();
            let sel = CEM_ENTITIES.iter().position(|e| *e == self.mob);
            if let Some(i) = theme::dropdown(ui, "mob", &self.mob.clone(), 200.0, &names, sel) {
                self.mob = names[i].clone();
            }
            if theme::block_button(ui, "팩에서 불러오기", Kind::Normal, None).clicked() {
                let rel = format!("assets/minecraft/optifine/cem/{}.jem", self.mob);
                match self.pack.as_ref().and_then(|p| p.read(&rel)).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                    Some(j) => {
                        self.jem = Some(j);
                        self.part = 0;
                        self.ok(format!("{rel} 을(를) 불러왔습니다."));
                    }
                    None => self.fail(format!("오류: 팩에 {rel} 이(가) 없습니다. 먼저 3D 모델 > 몹 에서 .jem 을 설치하십시오.")),
                }
            }
            if theme::block_button(ui, ".jem 파일 열기", Kind::Normal, None).clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("OptiFine JEM", &["jem"]).pick_file() {
                    match std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                        Some(j) => {
                            self.jem = Some(j);
                            self.part = 0;
                            self.ok(format!("{} 을(를) 열었습니다. 저장하면 팩의 {} 모델로 들어갑니다.", p.display(), self.mob));
                        }
                        None => self.fail("오류: .jem 을 읽지 못했습니다."),
                    }
                }
            }
        });
        ui.add_space(theme::SPACE_5);
        let Some(jem) = self.jem.as_mut() else {
            theme::muted(ui, "엔티티를 고르고 .jem 을 불러오십시오.");
            return;
        };
        let parts = cem::parts(jem);
        if parts.is_empty() {
            ui.label(RichText::new("오류: 이 .jem 에는 파트가 없습니다.").color(theme::DANGER));
            return;
        }
        self.part = self.part.min(parts.len() - 1);
        let mut msg: Option<pack::Res<String>> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut open = *self.open_cards.entry("preset").or_insert(true);
            theme::module_header(ui, "프리셋으로 추가", None, &mut open);
            self.open_cards.insert("preset", open);
            if open {
                theme::module_panel(ui, true, |ui| {
                    theme::setting_row(ui, "파트", |ui| {
                        if let Some(i) = theme::dropdown(ui, "part", &parts[self.part], 200.0, &parts, Some(self.part)) {
                            self.part = i;
                        }
                    });
                    theme::setting_row(ui, "움직임", |ui| {
                        ui.label(RichText::new(format!("{} / 4", self.preset + 1)).font(theme::font_small()));
                    });
                    let labels: Vec<&str> = Preset::ALL.iter().map(|p| p.label()).collect();
                    theme::segmented(ui, &mut self.preset, &labels);
                    theme::setting_row(ui, "축", |ui| {
                        ui.allocate_ui(vec2(180.0, 30.0), |ui| theme::segmented(ui, &mut self.axis, &["x", "y", "z"]));
                    });
                    theme::setting_row(ui, "속도 (초당 주기)", |ui| {
                        ui.label(format!("{:.1}", self.speed));
                    });
                    theme::slider(ui, &mut self.speed, 0.1..=4.0, 300.0);
                    let unit = if Preset::ALL[self.preset] == Preset::Bob { "픽셀" } else { "도" };
                    theme::setting_row(ui, &format!("크기 ({unit})"), |ui| {
                        ui.label(format!("{:.0}", self.amount));
                    });
                    theme::slider(ui, &mut self.amount, 0.0..=90.0, 300.0);
                    let (key, expr) = cem::preset_expr(Preset::ALL[self.preset], &parts[self.part], ['x', 'y', 'z'][self.axis], self.speed, self.amount);
                    ui.label(RichText::new(format!("{key} = {expr}")).font(theme::font_code()).color(theme::CYAN));
                    if theme::block_button(ui, "추가", Kind::Normal, None).clicked() {
                        msg = Some(cem::set_animation(jem, &parts[self.part], &key, &expr).map(|_| format!("{key} 애니메이션을 추가했습니다.")));
                    }
                });
            }
            let mut open = *self.open_cards.entry("custom").or_insert(false);
            theme::module_header(ui, "표현식 직접 입력", None, &mut open);
            self.open_cards.insert("custom", open);
            if open {
                theme::module_panel(ui, true, |ui| {
                    theme::muted(ui, "변수 예: head.rx, body.ty · 함수: sin, cos, torad · 값: time, limb_swing, limb_speed, head_yaw");
                    theme::setting_row(ui, "변수", |ui| {
                        theme::field(ui, &mut self.custom_key, 200.0, true);
                    });
                    theme::setting_row(ui, "표현식", |ui| {
                        theme::field(ui, &mut self.custom_expr, 320.0, true);
                    });
                    if theme::block_button(ui, "추가", Kind::Normal, None).clicked() {
                        let part = self.custom_key.split('.').next().unwrap_or("").to_string();
                        msg = Some(cem::set_animation(jem, &part, &self.custom_key, &self.custom_expr).map(|_| "표현식을 추가했습니다.".to_string()));
                    }
                });
            }
            let list = cem::list(jem);
            let mut open = *self.open_cards.entry("list").or_insert(true);
            theme::module_header(ui, &format!("들어 있는 애니메이션 {}개", list.len()), None, &mut open);
            self.open_cards.insert("list", open);
            if open {
                theme::module_panel(ui, true, |ui| {
                    if list.is_empty() {
                        theme::muted(ui, "아직 없습니다.");
                    }
                    for (part, key, expr) in &list {
                        ui.horizontal(|ui| {
                            if theme::mini_button(ui, "×", false).on_hover_text("삭제").clicked() {
                                cem::remove(jem, part, key);
                            }
                            ui.label(RichText::new(format!("{key} = {expr}")).font(theme::font_code()));
                        });
                    }
                });
            }
            ui.add_space(theme::SPACE_3);
            ui.add_enabled_ui(self.pack.is_some(), |ui| {
                if theme::block_button(ui, "팩에 저장", Kind::On, None).clicked() {
                    let rel = format!("assets/minecraft/optifine/cem/{}.jem", self.mob);
                    msg = Some(self.pack.as_ref().unwrap().write_json(&rel, jem).map(|_| format!("{rel} 에 저장했습니다.")));
                }
            });
        });
        if let Some(r) = msg {
            self.report(r);
        }
    }
}

// ───────────────────────── 아이템 꾸미기 ─────────────────────────
impl App {
    fn ui_give(&mut self, ui: &mut Ui) {
        theme::heading(ui, "아이템 꾸미기");
        theme::muted(ui, "아이템 이름·로어·광택 같은 데이터는 리소스팩이 아니라 아이템 NBT/컴포넌트입니다. 여기서 대상 버전에 맞는 /give 명령어를 만듭니다.");
        ui.add_space(theme::SPACE_5);
        let ver = self.ver();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut open = self.card_open("give-basic", true);
            theme::module_header(ui, "기본", None, &mut open);
            self.open_cards.insert("give-basic", open);
            if open {
                theme::module_panel(ui, true, |ui| {
                    let id = self.give.item.trim().trim_start_matches("minecraft:").to_string();
                    let ko = self.ko_name(1, &id).map(String::from);
                    theme::setting_row(ui, "아이템 ID", |ui| {
                        theme::field(ui, &mut self.give.item, 240.0, true);
                        if let Some(k) = ko {
                            theme::muted(ui, k);
                        }
                    });
                    theme::setting_row(ui, "개수", |ui| {
                        ui.add(egui::DragValue::new(&mut self.give.count).range(1..=99));
                    });
                });
            }
            let mut name_on = self.give_name_on;
            let mut open = self.card_open("give-name", true);
            theme::module_header(ui, "이름", Some(&mut name_on), &mut open);
            self.open_cards.insert("give-name", open);
            self.give_name_on = name_on;
            if !name_on {
                self.give.name.clear();
                self.give.blank_name = false;
            }
            if open {
                theme::module_panel(ui, name_on, |ui| {
                    theme::setting_row(ui, "이름 지우기 (빈칸)", |ui| {
                        theme::checkbox(ui, &mut self.give.blank_name);
                    });
                    ui.add_enabled_ui(!self.give.blank_name, |ui| {
                        theme::setting_row(ui, "이름", |ui| {
                            if theme::field(ui, &mut self.give.name, 240.0, false).changed() && self.give.name.is_empty() {
                                self.give.blank_name = false;
                            }
                        });
                        theme::setting_row(ui, "색", |ui| {
                            let mut names = vec!["기본".to_string()];
                            names.extend(give::COLORS.iter().map(|(c, _)| c.to_string()));
                            let sel = if self.give.color.is_empty() { Some(0) } else { names.iter().position(|n| *n == self.give.color) };
                            let text = names[sel.unwrap_or(0)].clone();
                            if let Some(i) = theme::dropdown(ui, "color", &text, 200.0, &names, sel) {
                                self.give.color = if i == 0 { String::new() } else { names[i].clone() };
                            }
                        });
                        theme::setting_row(ui, "굵게", |ui| {
                            theme::checkbox(ui, &mut self.give.bold);
                        });
                        theme::setting_row(ui, "기울임", |ui| {
                            theme::checkbox(ui, &mut self.give.italic);
                        });
                    });
                });
            }
            let mut open = self.card_open("give-deco", true);
            theme::module_header(ui, "꾸미기 태그", None, &mut open);
            self.open_cards.insert("give-deco", open);
            if open {
                theme::module_panel(ui, true, |ui| {
                    theme::setting_row(ui, "로어 (줄마다 한 줄)", |ui| {
                        if ui.add(egui::TextEdit::multiline(&mut self.lore_text).desired_rows(2).desired_width(260.0)).changed() {
                            self.give.lore = self.lore_text.lines().map(String::from).collect();
                        }
                    });
                    theme::setting_row(ui, "인챈트 (id 레벨, 줄마다)", |ui| {
                        if ui.add(egui::TextEdit::multiline(&mut self.enchant_text).desired_rows(2).desired_width(260.0).font(theme::font_code())).changed() {
                            self.give.enchants = self
                                .enchant_text
                                .lines()
                                .filter_map(|l| {
                                    let mut it = l.split_whitespace();
                                    Some((it.next()?.to_string(), it.next().and_then(|n| n.parse().ok()).unwrap_or(1)))
                                })
                                .collect();
                        }
                    });
                    theme::setting_row(ui, "인챈트 광택", |ui| {
                        theme::checkbox(ui, &mut self.give.glint);
                    });
                    theme::setting_row(ui, "부서지지 않음", |ui| {
                        theme::checkbox(ui, &mut self.give.unbreakable);
                    });
                    theme::setting_row(ui, "인챈트 목록 숨기기", |ui| {
                        theme::checkbox(ui, &mut self.give.hide_enchants);
                    });
                    theme::setting_row(ui, "툴팁 전체 숨기기", |ui| {
                        theme::checkbox(ui, &mut self.give.hide_tooltip);
                    });
                    theme::setting_row(ui, "custom_model_data", |ui| {
                        let changed = theme::field(ui, &mut self.cmd_text, 80.0, true).changed();
                        if changed {
                            self.give.custom_model_data = self.cmd_text.trim().parse().ok();
                        }
                    });
                    theme::setting_row(ui, "item_model", |ui| {
                        theme::field(ui, &mut self.give.item_model, 240.0, true);
                    });
                });
            }
            let (cmd, warns) = give::build(&self.give, &ver);
            ui.add_space(theme::SPACE_3);
            theme::muted(ui, format!("Java {} 문법", ver.label));
            command_box(ui, &cmd);
            for w in warns {
                ui.label(RichText::new(w).color(theme::GOLD).font(theme::font_small()));
            }
        });
    }
}

// ───────────────────────── NBT 편집 ─────────────────────────
impl App {
    fn ui_nbt(&mut self, ui: &mut Ui) {
        theme::heading(ui, "NBT 보기·편집");
        theme::muted(ui, "월드에 저장된 태그 값을 보고 고칩니다. 저장 전에 게임에서 월드를 닫으십시오. 저장할 때마다 .bak 백업을 만듭니다.");
        ui.add_space(theme::SPACE_3);
        let mut to_open: Option<PathBuf> = None;
        ui.horizontal_wrapped(|ui| {
            if let Some(mc) = pack::minecraft_dir() {
                if let Ok(rd) = std::fs::read_dir(mc.join("saves")) {
                    let mut worlds: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.join("level.dat").exists()).collect();
                    worlds.sort();
                    for w in worlds.iter().take(12) {
                        let name = w.file_name().unwrap_or_default().to_string_lossy().to_string();
                        if theme::block_button(ui, &format!("{name} · level.dat"), Kind::Normal, None).clicked() {
                            to_open = Some(w.join("level.dat"));
                        }
                    }
                }
            }
            if theme::block_button(ui, "파일 직접 열기…", Kind::Normal, None).clicked() {
                to_open = rfd::FileDialog::new().add_filter("NBT", &["dat", "nbt", "dat_old"]).pick_file();
            }
        });
        if let Some(p) = to_open {
            let r = self.nbt.open(p);
            self.report(r);
        }
        if let Some(p) = &self.nbt.path {
            ui.horizontal(|ui| {
                theme::chip(ui, &p.display().to_string(), theme::CYAN);
                ui.label("찾기");
                theme::field(ui, &mut self.nbt.filter, 200.0, true);
            });
        }
        ui.add_space(theme::SPACE_3);
        if let Some(r) = self.nbt.ui(ui) {
            self.report(r);
        }
    }
}
