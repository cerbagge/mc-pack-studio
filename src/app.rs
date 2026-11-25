//! 화면 구성: 왼쪽 사이드바(카테고리) + 오른쪽 작업 영역 + 하단 상태 줄.

use crate::cem::{self, Preset};
use crate::download;
use crate::give::{self, GiveSpec};
use crate::mobs;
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
    /// 시작 화면을 보여 주는 중
    home: bool,
    /// 최근에 연 팩 폴더 (최신순)
    recent: Vec<PathBuf>,
    /// 공식 정식 버전 목록 (id, 버전 정보 url)
    releases: Vec<(String, String)>,
    releases_rx: Option<std::sync::mpsc::Receiver<Result<Vec<(String, String)>, String>>>,
    /// jar 내려받기 진행 상황
    dl: download::Shared,
    cat: Cat,
    ver_idx: usize,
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
    /// 한국어 이름표 (ko_kr.json)
    ko: HashMap<String, String>,
    /// 열린 팩이 덮어쓴 한국어 이름 (팩의 lang/ko_kr.json)
    pack_lang: HashMap<String, String>,
    sel_key: String,
    name_edit: String,
    lore_edit: String,
    /// 지난 프레임에 그린 탭 (바뀌면 그 프레임을 한 번 더 계산한다)
    shown_cat: Option<Cat>,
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
            pack_lang: HashMap::new(),
            sel_key: String::new(),
            name_edit: String::new(),
            lore_edit: String::new(),
            shown_cat: None,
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
            home: true,
            recent: load_recent(),
            releases: download::local_releases(),
            releases_rx: None,
            dl: Default::default(),
        };
        if app.releases.is_empty() {
            // 런처가 받아 둔 버전 목록이 없으면 서버에서 받아 온다
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(download::fetch_releases());
            });
            app.releases_rx = Some(rx);
        }
        if let Some((id, path)) = app.jars.first().cloned() {
            app.select_jar(&id, &path);
        }
        // 화면 점검용: MCPS_DOWNLOAD=1.21.5 이면 시작하자마자 그 버전을 내려받는다
        if let Ok(id) = std::env::var("MCPS_DOWNLOAD") {
            if let Some((_, path)) = app.jars.iter().find(|(i, _)| *i == id).cloned() {
                app.select_jar(&id, &path);
            } else if let Some((_, url)) = app.releases.iter().find(|(i, _)| *i == id).cloned() {
                download::start(id, url, app.dl.clone());
            }
        }
        // 화면 점검용: MCPS_START_TAB=0..6 이면 그 카테고리로 시작
        if let Some(i) = std::env::var("MCPS_START_TAB").ok().and_then(|v| v.parse::<usize>().ok()) {
            app.cat = CATS.get(i).map(|c| c.0).unwrap_or(Cat::Items);
            app.home = false;
        }
        // 화면 점검용: MCPS_SELECT=1/diamond_sword 처럼 시작할 때 고를 항목
        if let Some((g, n)) = std::env::var("MCPS_SELECT").ok().and_then(|v| v.split_once('/').map(|(g, n)| (g.parse::<usize>().ok(), n.to_string()))) {
            if let Some(g) = g {
                app.group = g;
                app.selected = Some((g, n));
            }
        }
        // 화면 점검용: MCPS_PIXEL=텍스처 경로 (MCPS_PICKER=1 이면 색 선택 창도 연다)
        if let Ok(rel) = std::env::var("MCPS_PIXEL") {
            app.open_texture(&rel);
            if std::env::var("MCPS_PICKER").is_ok() {
                app.pixel.open_picker();
            }
        }
        app
    }

    fn ver(&self) -> McVersion {
        VERSIONS[self.ver_idx]
    }

    fn fmt(&self) -> (u32, u32) {
        // 포맷 번호 칸이 비어 있으면 대상 버전의 기본 포맷을 쓴다
        let mut it = self.custom_fmt.trim().split('.').map(|s| s.parse::<u32>().unwrap_or(0));
        let major = it.next().unwrap_or(0);
        if major > 0 {
            return (major, it.next().unwrap_or(0));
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
        self.ko = pack::korean_names(path).map(|(map, _)| map).unwrap_or_default();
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
        keys.iter().find_map(|k| self.pack_lang.get(k).or_else(|| self.ko.get(k))).map(|s| s.as_str())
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
        // entity 폴더에는 상자·현수막·방패처럼 블록·아이템용 텍스처도 있으므로 뺀다
        let mut entities: Vec<String> = strip("assets/minecraft/textures/entity/").into_iter().filter(|n| !is_block_entity_texture(n)).collect();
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
            2 => self.entity_icon(name).unwrap_or_else(|| Model { flat: Some(entity_texture(name)), ..Default::default() }),
            _ => Model { flat: Some(format!("assets/minecraft/textures/mob_effect/{name}.png")), ..Default::default() },
        };
        let mut m = m;
        if m.faces.is_empty() && m.flat.is_none() {
            m.flat = self.special_icon(name, m.particle.clone());
        }
        self.icons.insert(key, m.clone());
        m
    }

    /// 엔티티 아이콘: 몹 모델은 jar 에 없고(게임 코드에 있음) 텍스처는 전개도라서,
    /// 같은 몹의 스폰알 → 같은 이름의 아이템(보트·광산 수레 등) 순으로 찾는다.
    fn entity_icon(&self, name: &str) -> Option<Model> {
        let (p, v) = (self.pack.as_ref(), self.vanilla.as_ref());
        // 상자 구성을 아는 몹은 실제 모양으로 그린다
        if let Some(kind) = mobs::kind_for(name) {
            let tex = |n: &str| {
                let path = entity_texture(n);
                let (w, h) = mobs::png_size(&pack::read_asset(p, v, &path)?)?;
                Some(mobs::Tex { path, w, h })
            };
            if let Some(t) = tex(name) {
                let dir = name.rsplit_once('/').map(|(d, _)| format!("{d}/")).unwrap_or_default();
                let wool = if kind == mobs::Kind::Sheep { tex(&format!("{dir}sheep_wool")).or_else(|| tex(&format!("{dir}sheep_fur"))) } else { None };
                return Some(mobs::build(kind, &t, wool.as_ref()));
            }
        }
        let load = |path: &str| read_json(p, v, path);
        let mut cands: Vec<String> = name.rsplit('/').map(|c| if c == "armorstand" { "armor_stand".into() } else { c.to_string() }).collect();
        cands.dedup();
        // boat/acacia → acacia_boat, chest_boat/oak → oak_chest_boat
        if let (Some((dir, _)), Some(last)) = (name.split_once('/'), cands.first().cloned()) {
            cands.insert(0, format!("{last}_{dir}"));
        }
        for c in &cands {
            for item in [format!("{c}_spawn_egg"), c.to_string()] {
                if let Some(j) = self.item_model_json(1, &item) {
                    let m = preview3d::build(&j, &load);
                    if !m.faces.is_empty() || m.flat.is_some() {
                        return Some(m);
                    }
                }
            }
        }
        None
    }

    /// 그릴 면이 없는 특수 렌더러 아이템의 대체 아이콘: 현수막·침대는 같은 색 양털, 그 밖은 대표 텍스처
    fn special_icon(&self, name: &str, particle: Option<String>) -> Option<String> {
        let ver = self.ver();
        for suffix in ["_wall_banner", "_banner", "_bed"] {
            if let Some(color) = name.strip_suffix(suffix) {
                let wool = format!("assets/minecraft/textures/{}/{color}_wool.png", ver.tex_dir(true));
                if pack::read_asset(self.pack.as_ref(), self.vanilla.as_ref(), &wool).is_some() {
                    return Some(wool);
                }
            }
        }
        particle
    }

    fn texture_for(&mut self, group: usize, name: &str) -> Option<String> {
        if group == 2 {
            return Some(entity_texture(name));
        }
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

/// 엔티티 목록에서 뺄 블록·아이템용 텍스처 (상자, 현수막, 침대, 표지판, 방패, 장식 항아리, 장비 등)
fn is_block_entity_texture(name: &str) -> bool {
    const DIRS: [&str; 16] = [
        "banner", "beacon", "bed", "bell", "chest", "conduit", "cushion", "decorated_pot", "enchantment", "end_portal", "equipment", "shield", "signs", "experience", "lead_knot", "fishing",
    ];
    const ROOT: [&str; 6] = ["banner_base", "shield_base", "shield_base_nopattern", "beacon_beam", "enchanting_table_book", "experience_orb"];
    match name.split_once('/') {
        Some((dir, _)) => DIRS.contains(&dir),
        None => ROOT.contains(&name),
    }
}

fn entity_texture(name: &str) -> String {
    format!("assets/minecraft/textures/entity/{name}.png")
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
            let ty = m.get("type").and_then(|t| t.as_str()).map(|t| t.trim_start_matches("minecraft:"));
            if ty == Some("model") {
                if let Some(s) = m.get("model").and_then(|s| s.as_str()) {
                    return Some(s.to_string());
                }
            }
            // 특수 렌더러(현수막·상자·방패 등)는 base 모델을 쓴다
            if ty == Some("special") {
                if let Some(s) = m.get("base").and_then(|s| s.as_str()) {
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
        self.poll_downloads(ui.ctx());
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

        if self.home {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::SURFACE_0).inner_margin(Margin::same(36))).show(ui, |ui| self.ui_home(ui));
            return;
        }

        // 사이드바
        egui::Panel::left("sidebar")
            .exact_size(theme::SIDEBAR_WIDTH)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::SURFACE_1).inner_margin(Margin { left: 24, right: 24, top: 36, bottom: 24 }))
            .show(ui, |ui| {
                let (r, title) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                theme::shadow_text(ui.painter(), r.center(), egui::Align2::CENTER_CENTER, "마크 팩 스튜디오", theme::font_display(), if title.hovered() { theme::ACCENT_TEXT } else { theme::INK });
                if title.on_hover_text("처음 화면").clicked() {
                    self.home = true;
                }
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
            .show(ui, |ui| {
                // 새로 나타난 위젯은 첫 계산에서 크기·상태를 몰라 한 프레임 다르게 그려진다 (깜빡임).
                // 탭이 바뀐 프레임은 버리고 다시 계산해서, 완성된 화면만 내보낸다.
                if self.shown_cat != Some(self.cat) {
                    self.shown_cat = Some(self.cat);
                    ui.ctx().request_discard("탭 전환");
                }
                match self.cat {
                Cat::Items => self.ui_items(ui),
                Cat::Pack => self.ui_pack(ui),
                Cat::Model => self.ui_model(ui),
                Cat::Pixel => self.ui_pixel(ui),
                Cat::Mob => self.ui_mob(ui),
                Cat::Give => self.ui_give(ui),
                Cat::Nbt => self.ui_nbt(ui),
                }
            });
    }
}

// ───────────────────────── 시작 화면 ─────────────────────────
impl App {
    fn ui_home(&mut self, ui: &mut Ui) {
        let width = 760.0_f32.min(ui.available_width());
        let card = vec2((width - theme::SPACE_6) / 2.0, 104.0);
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.12).min(90.0));
            ui.set_max_width(width);
            ui.label(RichText::new("마크 팩 스튜디오").font(egui::FontId::new(32.0, theme::bold())));
            ui.add_space(theme::SPACE_2);
            theme::muted(ui, &format!("v{}", env!("CARGO_PKG_VERSION")));
            ui.add_space(theme::SPACE_6);
            // 게임 버전: 고른 버전의 jar 로 목록·아이콘·이름을 보여 준다. 없는 버전은 공식 서버에서 내려받는다.
            let entries = self.version_entries();
            let labels: Vec<String> = entries.iter().map(|(id, path, _)| if path.is_some() { id.clone() } else { format!("{id}   ·   내려받기") }).collect();
            let current = self.vanilla.as_ref().map(|v| v.path.clone());
            let sel = entries.iter().position(|(_, p, _)| p.is_some() && *p == current);
            let text = sel.map(|i| format!("게임 버전  {}", entries[i].0)).unwrap_or_else(|| "게임 버전 선택".into());
            if let Some(i) = theme::dropdown(ui, "home-version", &text, 320.0, &labels, sel) {
                let (id, path, url) = entries[i].clone();
                match (path, url) {
                    (Some(p), _) => self.select_jar(&id, &p),
                    (None, Some(u)) => {
                        if matches!(&*self.dl.lock().unwrap(), Some(download::State::Running { .. })) {
                            self.fail("오류: 이미 다른 버전을 내려받는 중입니다.");
                        } else {
                            download::start(id, u, self.dl.clone());
                        }
                    }
                    _ => {}
                }
            }
            let running = self.dl.lock().unwrap().clone();
            if let Some(download::State::Running { id, done, total }) = running {
                let mb = |b: u64| b as f64 / 1_048_576.0;
                theme::muted(ui, &format!("{id} 내려받는 중  {:.1} / {:.1} MB", mb(done), mb(total)));
            }
            ui.add_space(theme::SPACE_6);

            let mut pick: Option<usize> = None;
            let items = [
                ("새 리소스팩 만들기", "빈 폴더에 새 팩을 만듭니다"),
                ("기존 리소스팩 열기", "pack.mcmeta 가 있는 폴더를 엽니다"),
                ("파일 열어서 작업하기", "PNG · bbmodel · json · jem · dat · nbt"),
                ("팩 없이 둘러보기", "게임 아이템과 블록을 먼저 살펴봅니다"),
            ];
            for row in 0..2 {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SPACE_6;
                    for i in row * 2..row * 2 + 2 {
                        let (r, resp) = ui.allocate_exact_size(card, Sense::click());
                        let r = r.shrink2(vec2(2.0, 4.0));
                        let kind = if i == 0 { Kind::On } else { Kind::Normal };
                        theme::paint_block(ui.painter(), r, kind, resp.hovered(), resp.is_pointer_button_down_on());
                        let p = ui.painter();
                        let sub = if i == 0 { theme::ON_ACCENT } else { theme::INK_MUTED };
                        theme::shadow_text(p, pos2(r.min.x + 22.0, r.center().y - 13.0), egui::Align2::LEFT_CENTER, items[i].0, egui::FontId::new(19.0, theme::bold()), theme::INK);
                        theme::shadow_text(p, pos2(r.min.x + 22.0, r.center().y + 16.0), egui::Align2::LEFT_CENTER, items[i].1, theme::font_body(), sub);
                        if resp.clicked() {
                            pick = Some(i);
                        }
                    }
                });
                ui.add_space(theme::SPACE_5);
            }
            match pick {
                Some(0) => {
                    if self.pick_and_create_pack() {
                        self.cat = Cat::Pack;
                        self.home = false;
                    }
                }
                Some(1) => {
                    if let Some(dir) = rfd::FileDialog::new().set_title("pack.mcmeta 가 있는 폴더 선택").pick_folder() {
                        if self.open_pack_at(&dir) {
                            self.cat = Cat::Items;
                            self.home = false;
                        }
                    }
                }
                Some(2) => {
                    let f = rfd::FileDialog::new()
                        .add_filter("작업 파일", &["png", "bbmodel", "json", "jem", "dat", "nbt", "dat_old", "mcmeta"])
                        .pick_file();
                    if let Some(f) = f {
                        if self.open_work_file(ui.ctx(), &f) {
                            self.home = false;
                        }
                    }
                }
                Some(_) => {
                    self.cat = Cat::Items;
                    self.home = false;
                }
                None => {}
            }

            if !self.recent.is_empty() {
                ui.add_space(theme::SPACE_5);
                theme::section(ui, "최근 작업");
                let mut open: Option<PathBuf> = None;
                for dir in self.recent.clone() {
                    let (r, resp) = ui.allocate_exact_size(vec2(width, 52.0), Sense::click());
                    let p = ui.painter();
                    theme::notched_fill(p, r.shrink2(vec2(0.0, 2.0)), theme::NOTCH_SM, if resp.hovered() { theme::SURFACE_3 } else { theme::SURFACE_1 });
                    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    theme::shadow_text(p, pos2(r.min.x + 16.0, r.center().y - 9.0), egui::Align2::LEFT_CENTER, &name, theme::font_label(), theme::INK);
                    theme::shadow_text(p, pos2(r.min.x + 16.0, r.center().y + 11.0), egui::Align2::LEFT_CENTER, &dir.display().to_string(), theme::font_small(), theme::INK_MUTED);
                    if resp.clicked() {
                        open = Some(dir);
                    }
                }
                if let Some(dir) = open {
                    if self.open_pack_at(&dir) {
                        self.cat = Cat::Items;
                        self.home = false;
                    }
                }
            }
        });
    }

    /// 드롭다운에 보일 버전: (id, 설치된 jar, 내려받을 버전 정보 url). 버전 번호 높은 순.
    fn version_entries(&self) -> Vec<(String, Option<PathBuf>, Option<String>)> {
        let mut v: Vec<(String, Option<PathBuf>, Option<String>)> = self.jars.iter().map(|(id, p)| (id.clone(), Some(p.clone()), None)).collect();
        for (id, url) in &self.releases {
            if !self.jars.iter().any(|(i, _)| i == id) {
                v.push((id.clone(), None, Some(url.clone())));
            }
        }
        v.sort_by(|a, b| download::sort_key(&b.0).cmp(&download::sort_key(&a.0)).then(a.0.cmp(&b.0)));
        v
    }

    /// 버전 목록 받기·jar 내려받기 진행 상황을 반영한다
    fn poll_downloads(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.releases_rx {
            if let Ok(r) = rx.try_recv() {
                self.releases_rx = None;
                match r {
                    Ok(list) => self.releases = list,
                    Err(e) => self.fail(format!("오류: 버전 목록을 받지 못했습니다 ({e})")),
                }
            }
        }
        let state = self.dl.lock().unwrap().clone();
        match state {
            Some(download::State::Running { id, done, total }) => {
                let pct = if total > 0 { done as f64 * 100.0 / total as f64 } else { 0.0 };
                self.ok(format!("{id} 클라이언트를 Mojang 서버에서 내려받는 중입니다 ({pct:.0}%)."));
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Some(download::State::Done { id, path }) => {
                *self.dl.lock().unwrap() = None;
                self.jars = pack::installed_jars();
                self.select_jar(&id, &path);
            }
            Some(download::State::Failed { id, err }) => {
                *self.dl.lock().unwrap() = None;
                self.fail(format!("오류: {id} 내려받기 실패 ({err})"));
            }
            None => {}
        }
    }

    /// 폴더를 골라 새 팩을 만든다
    fn pick_and_create_pack(&mut self) -> bool {
        let Some(dir) = rfd::FileDialog::new().set_title("새 리소스팩을 만들 빈 폴더 선택").pick_folder() else {
            return false;
        };
        let ver = self.ver();
        match Pack::create(&dir, &self.pack_desc, &ver, self.fmt()) {
            Ok(p) => {
                self.pack = Some(p);
                self.load_pack_lang();
                self.remember_pack(&dir);
                self.ok(format!("{} 에 새 리소스팩을 만들었습니다.", dir.display()));
                true
            }
            Err(e) => {
                self.fail(format!("오류: {e}"));
                false
            }
        }
    }

    fn open_pack_at(&mut self, dir: &std::path::Path) -> bool {
        match Pack::open(dir) {
            Ok((p, desc, fmt)) => {
                self.pack = Some(p);
                self.load_pack_lang();
                self.pack_desc = desc;
                if let Some(f) = fmt {
                    self.ver_idx = versions::index_for_format(f);
                }
                self.tex.clear();
                self.icons.clear();
                self.remember_pack(dir);
                self.ok(format!("{} 팩을 열었습니다.", dir.display()));
                true
            }
            Err(e) => {
                self.fail(format!("오류: {e}"));
                false
            }
        }
    }

    /// 확장자에 맞는 편집 화면으로 파일을 연다
    fn open_work_file(&mut self, ctx: &egui::Context, f: &std::path::Path) -> bool {
        let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        match ext.as_str() {
            "png" => {
                if self.import_png(f) {
                    self.cat = Cat::Pixel;
                    return true;
                }
            }
            "bbmodel" | "json" => match model::import_model(f) {
                Ok(m) => {
                    self.ok(format!("{} 을(를) 불러왔습니다 (텍스처 {}개).", f.display(), m.textures.len()));
                    self.build_preview(ctx, &m);
                    self.imported = Some(m);
                    if self.target_kind == 2 {
                        self.target_kind = 1;
                    }
                    self.cat = Cat::Model;
                    return true;
                }
                Err(e) => self.fail(format!("오류: {e}")),
            },
            "jem" => {
                self.ok(format!("{} 을(를) 골랐습니다.", f.display()));
                self.jem_path = Some(f.to_path_buf());
                self.target_kind = 2;
                self.cat = Cat::Model;
                return true;
            }
            "dat" | "nbt" | "dat_old" => {
                let r = self.nbt.open(f.to_path_buf());
                let ok = r.is_ok();
                self.report(r);
                if ok {
                    self.cat = Cat::Nbt;
                    return true;
                }
            }
            "mcmeta" => {
                if let Some(dir) = f.parent() {
                    if self.open_pack_at(dir) {
                        self.cat = Cat::Items;
                        return true;
                    }
                }
            }
            _ => self.fail(format!("오류: {} 은(는) 열 수 없는 형식입니다.", f.display())),
        }
        false
    }

    /// 바깥 PNG 를 픽셀 편집기로 가져온다
    fn import_png(&mut self, f: &std::path::Path) -> bool {
        let rel = if self.pixel_path.trim().is_empty() { format!("assets/minecraft/textures/item/{}.png", model::sanitize(&f.file_stem().unwrap_or_default().to_string_lossy())) } else { self.pixel_path.trim().to_string() };
        match std::fs::read(f).map_err(|e| e.to_string()).and_then(|b| self.pixel.load(&rel, &b, None)) {
            Ok(()) => {
                self.pixel_path = rel;
                self.pixel.dirty = true;
                self.ok(format!("{} 을(를) 가져왔습니다.", f.display()));
                true
            }
            Err(e) => {
                self.fail(format!("오류: {e}"));
                false
            }
        }
    }

    /// 최근 작업 목록 맨 앞에 넣고 저장한다 (최대 8개)
    fn remember_pack(&mut self, dir: &std::path::Path) {
        self.recent.retain(|d| d != dir);
        self.recent.insert(0, dir.to_path_buf());
        self.recent.truncate(8);
        if let Some(path) = recent_file() {
            let list: Vec<String> = self.recent.iter().map(|d| d.display().to_string()).collect();
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            let _ = std::fs::write(path, serde_json::to_string_pretty(&list).unwrap_or_default());
        }
    }
}

fn recent_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("mc-pack-studio").join("recent.json"))
}

/// 저장된 최근 작업 목록 (지금은 없는 폴더는 뺀다)
fn load_recent() -> Vec<PathBuf> {
    recent_file()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .filter(|d| d.join("pack.mcmeta").exists())
        .collect()
}

// ───────────────────────── 아이템 목록 ─────────────────────────
impl App {
    fn ui_items(&mut self, ui: &mut Ui) {
        theme::heading(ui, "아이템 목록");
        if self.vanilla.is_none() {
            ui.add_space(theme::SPACE_3);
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
        // 아이템을 고르면 격자 오른쪽에 정보 패널을 연다
        let panel_w = if self.selected.is_some() { 340.0 } else { 0.0 };
        let tile = 76.0;
        let tile_h = 84.0; // 아이콘 + 이름 두 줄
        let gap = theme::SPACE_5;
        let grid_w = ui.available_width() - if panel_w > 0.0 { panel_w + theme::SPACE_6 } else { 0.0 };
        let cols = (((grid_w + gap) / (tile + gap)).floor() as usize).max(1);
        let rows = names.len().div_ceil(cols);
        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(grid_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("scroll-items")
                    .auto_shrink([false, false])
                    .show_rows(ui, tile_h + gap, rows, |ui, range| {
                        for row in range {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for name in names.iter().skip(row * cols).take(cols) {
                                    self.item_tile(ui, group, name, tile, tile_h, gap);
                                }
                            });
                        }
                    });
            });
            if let Some((g, name)) = self.selected.clone() {
                ui.add_space(theme::SPACE_6 - ui.spacing().item_spacing.x);
                ui.allocate_ui_with_layout(vec2(panel_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt("scroll-item-panel").auto_shrink([false, false]).show(ui, |ui| {
                        self.item_panel(ui, g, &name, panel_w - 12.0);
                    });
                });
            }
        });
    }

    fn item_tile(&mut self, ui: &mut Ui, group: usize, name: &String, tile: f32, tile_h: f32, gap: f32) {
        let (rect, resp) = ui.allocate_exact_size(vec2(tile, tile_h + gap - 2.0), Sense::click());
        let r = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(tile - 4.0, tile_h - 4.0));
        let sel = self.selected.as_ref().is_some_and(|(g, n)| *g == group && n == name);
        theme::paint_block(ui.painter(), r, if sel { Kind::On } else { Kind::Normal }, resp.hovered(), false);
        let model = self.icon_model(group, name);
        let icon_rect = Rect::from_center_size(pos2(r.center().x, r.min.y + 25.0), vec2(34.0, 34.0));
        let painter = ui.painter().clone();
        self.paint_icon(ui.ctx(), &painter, icon_rect, &model);
        let short = name.rsplit('/').next().unwrap_or(name);
        let ko = self.ko_name(group, name).map(String::from);
        let color = if sel { theme::ON_ACCENT } else { theme::INK_MUTED };
        let galley = two_line_label(&painter, ko.as_deref().unwrap_or(short), r.width() - 6.0, color);
        let top = r.min.y + 46.0;
        // 가운데 정렬 galley 는 기준점이 글자 가운데에 있을 수 있으므로 rect 중심으로 맞춘다
        painter.galley(pos2(r.center().x - galley.rect.center().x, top), galley, color);
        // 툴팁은 두지 않는다: 타일 사이를 지날 때마다 커서 오른쪽 아래에 켜졌다 꺼져 깜빡여 보인다.
        // 전체 이름과 ID 는 클릭하면 오른쪽 정보 패널에 나온다.
        if resp.clicked() {
            self.selected = Some((group, name.clone()));
        }
    }

    fn paint_icon(&mut self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect, model: &Model) {
        let (p, v) = (self.pack.as_ref(), self.vanilla.as_ref());
        let tex = &mut self.tex;
        let mut get = |path: &str| tex.get(ctx, p, v, path);
        preview3d::paint(painter, rect, model, 0.785, 0.52, &mut get);
    }

    /// 선택한 아이템의 정보 패널: 이름(팩 언어 파일)·설명(로어 명령어)·편집 버튼
    fn item_panel(&mut self, ui: &mut Ui, g: usize, name: &str, width: f32) {
        let key = format!("{g}/{name}");
        if self.sel_key != key {
            self.sel_key = key;
            self.name_edit = self.ko_name(g, name).unwrap_or("").to_string();
            self.lore_edit.clear();
        }
        let ver = self.ver();
        let ko = self.ko_name(g, name).map(String::from);
        let model = self.icon_model(g, name);
        theme::panel(ui, width, |ui| {
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(w, 132.0), Sense::hover());
            let square = Rect::from_center_size(r.center(), vec2(124.0, 124.0));
            ui.painter().rect_filled(square, 0.0, theme::SURFACE_0);
            let painter = ui.painter().clone();
            self.paint_icon(ui.ctx(), &painter, square.shrink(14.0), &model);
            ui.add_space(theme::SPACE_3);
            ui.add(egui::Label::new(RichText::new(ko.as_deref().unwrap_or(name)).font(theme::font_display())).wrap());
            ui.add(egui::Label::new(RichText::new(name).font(theme::font_code()).color(theme::INK_MUTED)).wrap());
            ui.add_space(theme::SPACE_5);

            if g <= 1 {
                theme::section(ui, "이름 (리소스팩)");
                ui.add(egui::TextEdit::singleline(&mut self.name_edit).desired_width(w).min_size(vec2(w, theme::BLOCK_HEIGHT)).align(egui::Align2::LEFT_CENTER));
                let can_save = self.pack.is_some() && ver.json_names();
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(can_save, |ui| {
                        let why = if self.pack.is_none() { "팩을 먼저 열거나 만들어야 저장할 수 있습니다" } else { "1.13 이상 버전에서만 저장할 수 있습니다" };
                        if theme::block_button(ui, "팩에 이름 저장", Kind::On, None).on_disabled_hover_text(why).clicked() {
                            let v = self.name_edit.trim().to_string();
                            let r = self.save_lang_name(g, name, Some(v));
                            self.report(r);
                        }
                    });
                    let overridden = self.pack_lang.contains_key(&self.lang_key(g, name));
                    ui.add_enabled_ui(can_save && overridden, |ui| {
                        if theme::mini_button(ui, "원래 이름으로", false).clicked() {
                            let r = self.save_lang_name(g, name, None);
                            self.name_edit = self.ko_name(g, name).unwrap_or("").to_string();
                            self.report(r);
                        }
                    });
                });
                ui.add_space(theme::SPACE_5);
                theme::section(ui, "설명 (로어)");
                lore_editor(ui, "item", &mut self.lore_edit, w, 3);
                let spec = GiveSpec { item: name.to_string(), lore: self.lore_edit.lines().map(String::from).collect(), ..Default::default() };
                let (cmd, _) = give::build(&spec, &ver);
                ui.add_space(theme::SPACE_2);
                ui.add(egui::Label::new(RichText::new(&cmd).font(theme::font_code()).color(theme::CYAN)).wrap());
                if theme::block_button(ui, "명령어 복사", Kind::Normal, Some(w - 4.0)).clicked() {
                    ui.ctx().copy_text(cmd.clone());
                    self.ok("명령어를 복사했습니다.");
                }
                ui.add_space(theme::SPACE_5);
            }

            theme::section(ui, "편집");
            if g <= 1 && theme::block_button(ui, "3D 모델 적용", Kind::Normal, Some(w - 4.0)).clicked() {
                self.target_kind = g;
                self.target = name.to_string();
                self.cat = Cat::Model;
            }
            if g == 2 && theme::block_button(ui, "몹 애니메이션", Kind::Normal, Some(w - 4.0)).clicked() {
                self.mob = name.rsplit('/').next().unwrap_or(name).to_string();
                self.target_kind = 2;
                self.cat = Cat::Mob;
            }
            if theme::block_button(ui, "텍스처 편집", Kind::Normal, Some(w - 4.0)).clicked() {
                match self.texture_for(g, name) {
                    Some(t) => {
                        self.open_texture(&t);
                        self.cat = Cat::Pixel;
                    }
                    None => self.fail("오류: 이 항목의 텍스처를 찾지 못했습니다."),
                }
            }
            if g <= 1 && theme::block_button(ui, "아이템 꾸미기", Kind::Normal, Some(w - 4.0)).clicked() {
                self.give.item = name.to_string();
                self.lore_text = self.lore_edit.clone();
                self.give.lore = self.lore_edit.lines().map(String::from).collect();
                self.cat = Cat::Give;
            }
        });
    }

    /// 이 항목의 번역 키 (아이템은 item.* 이 없으면 block.* 을 쓴다)
    fn lang_key(&self, g: usize, name: &str) -> String {
        let item = format!("item.minecraft.{name}");
        let block = format!("block.minecraft.{name}");
        match g {
            0 => block,
            _ if self.pack_lang.contains_key(&item) || self.ko.contains_key(&item) => item,
            _ if self.pack_lang.contains_key(&block) || self.ko.contains_key(&block) => block,
            _ => item,
        }
    }

    /// 팩의 lang/ko_kr.json 에 이름을 저장한다. None 이면 원래 이름으로 되돌린다.
    fn save_lang_name(&mut self, g: usize, name: &str, value: Option<String>) -> pack::Res<String> {
        let key = self.lang_key(g, name);
        match value {
            Some(v) if !v.is_empty() => {
                self.pack_lang.insert(key.clone(), v);
            }
            _ => {
                self.pack_lang.remove(&key);
            }
        }
        let pack = self.pack.as_ref().ok_or("팩을 먼저 여십시오.")?;
        let map: serde_json::Map<String, Value> = self.pack_lang.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
        pack.write_json(LANG_FILE, &Value::Object(map))?;
        Ok(match self.pack_lang.get(&key) {
            Some(v) => format!("{name} 의 이름을 '{v}' 로 저장했습니다 ({LANG_FILE})."),
            None => format!("{name} 의 이름을 원래대로 되돌렸습니다."),
        })
    }

    /// 열린 팩의 lang/ko_kr.json 을 읽는다
    fn load_pack_lang(&mut self) {
        self.pack_lang = self
            .pack
            .as_ref()
            .and_then(|p| p.read(LANG_FILE))
            .and_then(|b| serde_json::from_slice::<HashMap<String, String>>(&b).ok())
            .unwrap_or_default();
    }
}

const LANG_FILE: &str = "assets/minecraft/lang/ko_kr.json";

/// 마인크래프트 글자 색 (give::COLORS 와 같은 순서)
const MC_RGB: [u32; 16] = [
    0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xFFAA00, 0xAAAAAA, 0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF,
];
const MC_COLOR_KO: [&str; 16] = ["검정", "진한 파랑", "진한 초록", "진한 청록", "진한 빨강", "진한 보라", "금색", "회색", "진한 회색", "파랑", "초록", "청록", "빨강", "연보라", "노랑", "흰색"];
const LORE_EFFECTS: [(&str, char); 6] = [("굵게", 'l'), ("기울임", 'o'), ("밑줄", 'n'), ("취소선", 'm'), ("난독화", 'k'), ("초기화", 'r')];

fn mc_rgb(name: &str) -> egui::Color32 {
    let v = MC_RGB[give::COLORS.iter().position(|(n, _)| *n == name).unwrap_or(7)];
    egui::Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// 로어 입력: 색·효과 버튼(& 코드 삽입) + 여러 줄 입력 + 게임 툴팁 미리보기. 내용이 바뀌면 true.
fn lore_editor(ui: &mut Ui, salt: &str, text: &mut String, width: f32, rows: usize) -> bool {
    let id = egui::Id::unique(("lore", salt));
    let mut insert: Option<char> = None;
    let sw = ((width - 7.0 * 4.0) / 8.0).min(32.0);
    for row in 0..2 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for i in row * 8..row * 8 + 8 {
                let (name, code) = give::COLORS[i];
                let (r, resp) = ui.allocate_exact_size(vec2(sw, 24.0), Sense::click());
                let p = ui.painter();
                theme::notched_fill(p, r.translate(vec2(0.0, 2.0)), theme::NOTCH_SM, theme::EDGE);
                theme::notched_fill(p, r, theme::NOTCH_SM, mc_rgb(name));
                if resp.hovered() {
                    p.rect_stroke(r.expand(1.0), 0.0, (2.0, theme::FOCUS), egui::StrokeKind::Outside);
                }
                if resp.on_hover_text(format!("{} (&{code})", MC_COLOR_KO[i])).clicked() {
                    insert = Some(code);
                }
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        for (label, code) in LORE_EFFECTS {
            if theme::mini_button(ui, label, false).on_hover_text(format!("&{code}")).clicked() {
                insert = Some(code);
            }
        }
    });
    ui.add_space(theme::SPACE_1);
    let mut changed = ui.add(egui::TextEdit::multiline(text).id(id).desired_rows(rows).desired_width(width)).changed();
    if let Some(code) = insert {
        insert_code(ui.ctx(), id, text, code);
        changed = true;
    }
    lore_preview(ui, text, width);
    changed
}

/// 커서 자리에 &코드를 넣는다. 글자를 골라 둔 상태면 앞에 코드, 뒤에 &r 을 넣어 그 부분에만 적용한다.
fn insert_code(ctx: &egui::Context, id: egui::Id, text: &mut String, code: char) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let n = text.chars().count();
    let (a, b) = state.cursor.char_range().map(|r| r.sorted_cursors()).map(|[x, y]| (x.index.0.min(n), y.index.0.min(n))).unwrap_or((n, n));
    let byte = |i: usize| text.char_indices().nth(i).map(|(b, _)| b).unwrap_or(text.len());
    let (ba, bb) = (byte(a), byte(b));
    let tail = if a < b && code != 'r' { "&r" } else { "" };
    text.insert_str(bb, tail);
    text.insert_str(ba, &format!("&{code}"));
    let cur = b + 2 + tail.len();
    state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(cur))));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

/// 게임 툴팁처럼 색·효과를 입힌 로어 미리보기
fn lore_preview(ui: &mut Ui, text: &str, width: f32) {
    let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return;
    }
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width - 20.0;
    let t = (ui.input(|i| i.time) * 12.0) as usize;
    let mut scrambled = false;
    for (n, line) in lines.iter().enumerate() {
        if n > 0 {
            job.append("\n", 0.0, egui::text::TextFormat::default());
        }
        for seg in give::segments(line) {
            let font = if seg.bold { theme::font_label() } else { theme::font_body() };
            let color = mc_rgb(seg.color);
            let stroke = |on: bool| if on { egui::Stroke::new(1.0, color) } else { egui::Stroke::NONE };
            let shown: String = if seg.obfuscated {
                scrambled = true;
                const POOL: &[char] = &['#', '%', '&', '@', '$', '?', '▓', '▒', '░', '■'];
                seg.text.chars().enumerate().map(|(i, c)| if c == ' ' { c } else { POOL[(i * 7 + t * 3 + i * t) % POOL.len()] }).collect()
            } else {
                seg.text.clone()
            };
            let format = egui::text::TextFormat { font_id: font, color, italics: seg.italic, underline: stroke(seg.underlined), strikethrough: stroke(seg.strikethrough), ..Default::default() };
            job.append(&shown, 0.0, format);
        }
    }
    if scrambled {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
    }
    let galley = ui.painter().layout_job(job);
    ui.add_space(theme::SPACE_2);
    let (r, _) = ui.allocate_exact_size(vec2(width, galley.size().y + 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(16, 0, 16, 240));
    p.rect_stroke(r.shrink(2.0), 0.0, (2.0, egui::Color32::from_rgb(0x3a, 0x10, 0x8a)), egui::StrokeKind::Inside);
    p.galley(r.min + vec2(10.0, 10.0), galley, egui::Color32::WHITE);
}

// ───────────────────────── 팩 정보 ─────────────────────────
impl App {
    fn ui_pack(&mut self, ui: &mut Ui) {
        theme::heading(ui, "팩 정보");
        ui.add_space(theme::SPACE_5);
        egui::ScrollArea::vertical().id_salt("scroll-pack").auto_shrink([false, false]).show(ui, |ui| {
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
                        None => {}
                    }
                    ui.horizontal(|ui| {
                        if theme::block_button(ui, "새 팩 만들기", Kind::Normal, None).clicked() {
                            self.pick_and_create_pack();
                        }
                        if theme::block_button(ui, "기존 팩 열기", Kind::Normal, None).clicked() {
                            if let Some(dir) = rfd::FileDialog::new().set_title("pack.mcmeta 가 있는 폴더 선택").pick_folder() {
                                self.open_pack_at(&dir);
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
                        theme::field(ui, &mut self.custom_fmt, 120.0, true);
                    });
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
        egui::ScrollArea::vertical().id_salt("scroll-model").auto_shrink([false, false]).show(ui, |ui| {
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
                        ui.horizontal_wrapped(|ui| {
                            for e in ["pig", "cow", "creeper", "zombie", "sheep", "wolf", "chicken", "villager"] {
                                if theme::mini_button(ui, e, self.target == e).clicked() {
                                    self.target = e.into();
                                }
                            }
                        });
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
                        // 고른 파일이 있을 때만 이름을 보여 준다
                        let info = if self.target_kind == 2 {
                            self.jem_path.as_ref().map(|p| p.display().to_string())
                        } else {
                            self.imported.as_ref().map(|m| format!("{} · 큐브 {}개", m.name, m.json["elements"].as_array().map(|a| a.len()).unwrap_or(0)))
                        };
                        if let Some(info) = info {
                            theme::muted(ui, info);
                        }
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

fn command_box(ui: &mut Ui, cmd: &str) -> egui::Response {
    egui::Frame::new().fill(theme::SURFACE_1).stroke((1.0, theme::LINE_STRONG)).inner_margin(Margin::same(8)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let w = ui.available_width() - 130.0;
            ui.add_sized([w, 20.0], egui::Label::new(RichText::new(cmd).font(theme::font_code())).wrap());
            if theme::block_button(ui, "명령어 복사", Kind::Normal, None).clicked() {
                ui.ctx().copy_text(cmd.to_string());
            }
        });
    })
    .response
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
                    self.import_png(&f);
                }
            }
            if self.pixel.is_open() {
                ui.add_space(theme::SPACE_5);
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
                ui.add_space(theme::SPACE_5);
                ui.add_enabled_ui(self.pixel.can_undo(), |ui| {
                    if theme::mini_button(ui, "↶ 되돌리기", false).on_hover_text("Ctrl+Z").clicked() {
                        self.pixel.undo();
                    }
                });
                ui.add_enabled_ui(self.pixel.can_redo(), |ui| {
                    if theme::mini_button(ui, "↷ 다시", false).on_hover_text("Ctrl+Y").clicked() {
                        self.pixel.redo();
                    }
                });
                if theme::mini_button(ui, "격자", self.pixel.grid).clicked() {
                    self.pixel.grid = !self.pixel.grid;
                }
                if self.pack.is_some() && self.pixel.dirty {
                    theme::chip(ui, "수정됨", theme::GOLD);
                }
            }
        });
        ui.add_space(theme::SPACE_5);
        self.pixel.ui(ui);
    }
}

// ───────────────────────── 몹 애니메이션 ─────────────────────────
impl App {
    fn ui_mob(&mut self, ui: &mut Ui) {
        theme::heading(ui, "몹 애니메이션");
        ui.add_space(theme::SPACE_3);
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
            return;
        };
        let parts = cem::parts(jem);
        if parts.is_empty() {
            ui.label(RichText::new("오류: 이 .jem 에는 파트가 없습니다.").color(theme::DANGER));
            return;
        }
        self.part = self.part.min(parts.len() - 1);
        let mut msg: Option<pack::Res<String>> = None;
        egui::ScrollArea::vertical().id_salt("scroll-mob").auto_shrink([false, false]).show(ui, |ui| {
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
        ui.add_space(theme::SPACE_5);
        let ver = self.ver();
        egui::ScrollArea::vertical().id_salt("scroll-give").auto_shrink([false, false]).show(ui, |ui| {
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
                    theme::setting_row(ui, "로어 (줄마다 한 줄)", |_| {});
                    if lore_editor(ui, "give", &mut self.lore_text, ui.available_width().min(420.0), 2) {
                        self.give.lore = self.lore_text.lines().map(String::from).collect();
                    }
                    ui.add_space(theme::SPACE_3);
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
            // 이 버전에서 빠진 옵션은 문구 대신 상자에 마우스를 올렸을 때 알려 준다
            let resp = command_box(ui, &cmd);
            if !warns.is_empty() {
                resp.on_hover_text(warns.join("
"));
            }
        });
    }
}

// ───────────────────────── NBT 편집 ─────────────────────────
impl App {
    fn ui_nbt(&mut self, ui: &mut Ui) {
        theme::heading(ui, "NBT 보기·편집");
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
