//! 화면 구성: 왼쪽 사이드바(카테고리) + 오른쪽 작업 영역 + 하단 상태 줄.

use crate::cem::{self, Preset};
use crate::download;
use crate::give::{self, GiveSpec};
use crate::gui_tex;
use crate::mobs;
use crate::model::{self, ImportedModel, ItemMode};
use crate::nbt::NbtView;
use crate::pack::{self, CEM_ENTITIES, Pack, Vanilla, read_json};
use crate::pixel::PixelEditor;
use crate::preview3d::{self, Model, Textures};
use crate::settings::{BgStyle, HighlightStyle, Settings};
use crate::shader_ui::ShaderWorkspace;
use crate::skin;
use crate::theme::{self, Kind};
use crate::update;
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
    Gui,
    Mob,
    Give,
    Nbt,
    Skin,
    Shader,
}

const CATS: [(Cat, &str); 10] = [
    (Cat::Items, "아이템 목록"),
    (Cat::Pack, "팩 정보"),
    (Cat::Model, "3D 모델"),
    (Cat::Pixel, "픽셀 편집"),
    (Cat::Gui, "GUI 화면"),
    (Cat::Mob, "몹 애니메이션"),
    (Cat::Give, "아이템 꾸미기"),
    (Cat::Nbt, "NBT 편집"),
    (Cat::Skin, "스킨 만들기"),
    (Cat::Shader, "셰이더"),
];

const GROUPS: [&str; 4] = ["블록", "아이템", "엔티티", "효과"];

pub struct App {
    /// 시작 화면을 보여 주는 중
    home: bool,
    /// 최근에 연 팩 폴더 (최신순)
    recent: Vec<PathBuf>,
    /// 최근 작업 목록에 보여 줄 (마인크래프트 버전, 마지막 수정일)
    recent_info: HashMap<PathBuf, (String, String)>,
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
    /// 도움말 메뉴에서 연 창
    help: Option<Help>,
    /// 새 리소스팩 창 (이름, 설명, 만들 위치)
    new_pack: Option<NewPack>,
    /// 앱 설정과 설정 창
    settings: Settings,
    settings_open: bool,
    /// 진단 로그: 마지막으로 기록한 상태
    diag_last: String,
    tex: Textures,
    // 아이템 목록
    group: usize,
    search: String,
    lists: [Vec<String>; 4],
    selected: Option<(usize, String)>,
    icons: HashMap<String, Model>,
    /// 한 번 그려 둔 아이콘 그림 ("묶음/이름@픽셀" → 텍스처). 매 프레임 면 수백 개를 GPU 로 보내지 않기 위한 캐시
    icon_tex: HashMap<String, Option<egui::TextureHandle>>,
    /// 아이콘을 그릴 때 쓰는 원본 텍스처 이미지
    decoded: HashMap<String, Option<std::sync::Arc<image::RgbaImage>>>,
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
    /// 스킨 만들기 탭의 편집기와 3D 미리보기 상태
    skin: PixelEditor,
    skin_slim: bool,
    skin_yaw: f32,
    skin_pitch: f32,
    /// 스킨 3D 미리보기를 깊이 버퍼로 그린 텍스처
    skin_view: Option<egui::TextureHandle>,
    /// 시작 화면 배경 타일 (어느 jar 에서 읽었는지, 흙 블록 텍스처)
    home_bg: Option<(PathBuf, Option<egui::TextureHandle>)>,
    pixel_path: String,
    // GUI 화면
    /// textures/gui 아래 PNG (gui 폴더 기준 경로)
    gui_list: Vec<String>,
    /// 고른 폴더 (None 이면 전체)
    gui_folder: Option<String>,
    gui_search: String,
    gui_sel: Option<String>,
    /// '원래대로' 를 한 번 누른 파일 (한 번 더 누르면 지운다)
    gui_confirm: Option<String>,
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
    /// 셰이더 작업 공간 (코드 편집 · 후처리 스택 · 셰이더 그래프)
    shaders: ShaderWorkspace,
    /// 새 버전 확인 결과를 기다리는 중 (직접 확인했는지)
    update_rx: Option<(std::sync::mpsc::Receiver<Result<Option<update::Release>, String>>, bool)>,
    /// 새 버전 정보와 알림 창
    update: Option<update::Release>,
    update_open: bool,
    /// 새 버전을 내려받아 바꾸는 중
    update_install_rx: Option<std::sync::mpsc::Receiver<Result<PathBuf, String>>>,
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
            icon_tex: HashMap::new(),
            decoded: HashMap::new(),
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
            skin: PixelEditor::for_skin(),
            skin_slim: false,
            skin_yaw: 0.6,
            skin_pitch: 0.25,
            skin_view: None,
            home_bg: None,
            pixel_path: String::new(),
            gui_list: Vec::new(),
            gui_folder: None,
            gui_search: String::new(),
            gui_sel: None,
            gui_confirm: None,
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
            shaders: ShaderWorkspace::default(),
            update_rx: None,
            update: None,
            update_open: false,
            update_install_rx: None,
            home: true,
            help: None,
            new_pack: None,
            settings: Settings::load(),
            settings_open: std::env::var("MCPS_SETTINGS").is_ok(),
            diag_last: String::new(),
            recent: load_recent(),
            recent_info: HashMap::new(),
            releases: download::local_releases(),
            releases_rx: None,
            dl: Default::default(),
        };
        // 지난 업데이트에서 남은 실행 파일을 지우고, 새 버전을 확인한다 (개발용 빌드는 확인하지 않음)
        update::cleanup();
        if !cfg!(debug_assertions) && !app.settings.skip_update_check {
            app.start_update_check(false);
        }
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
        // 화면 점검용: MCPS_EDIT=그룹/ID 는 그 항목의 텍스처 편집, MCPS_SKIN=steve|alex 는 스킨 탭
        if let Some((g, n)) = std::env::var("MCPS_EDIT").ok().and_then(|v| v.split_once('/').and_then(|(g, n)| Some((g.parse::<usize>().ok()?, n.to_string())))) {
            app.edit_texture_of(g, &n);
        }
        if let Ok(k) = std::env::var("MCPS_SKIN") {
            app.new_skin(k == "alex");
            if let Some(y) = std::env::var("MCPS_SKIN_YAW").ok().and_then(|v| v.parse().ok()) {
                app.skin_yaw = y;
            }
            app.cat = Cat::Skin;
            app.home = false;
        }
        // 화면 점검용: MCPS_SHADER=0|1|2 이면 셰이더 작업 공간의 그 화면(코드 편집·후처리 스택·셰이더 그래프)으로 시작
        if let Some(m) = std::env::var("MCPS_SHADER").ok().and_then(|v| v.parse::<usize>().ok()) {
            app.shaders.mode = m.min(2);
            // MCPS_SHADER_PANEL=1 이면 아래 패널을 펼친 채로 시작
            app.shaders.panel_open = std::env::var("MCPS_SHADER_PANEL").is_ok();
            // MCPS_SHADER_OPEN=경로;경로 이면 그 파일들을 탭으로 열어 둔다
            if let Ok(list) = std::env::var("MCPS_SHADER_OPEN") {
                let rels: Vec<&str> = list.split(';').filter(|s| !s.is_empty()).collect();
                app.shaders.open_for_check(app.vanilla.as_ref(), &rels);
            }
            app.cat = Cat::Shader;
            app.home = false;
        }
        // 화면 점검용: MCPS_GUI=container/furnace.png 이면 GUI 화면 탭에서 그 파일을 고른 채로 시작
        if let Ok(rel) = std::env::var("MCPS_GUI") {
            app.gui_folder = Some(gui_tex::folder(&rel).to_string());
            app.gui_sel = Some(rel);
            app.cat = Cat::Gui;
            app.home = false;
        }
        // 화면 점검용: MCPS_NEWPACK=1 이면 새 리소스팩 창을 연 채로 시작
        if std::env::var("MCPS_NEWPACK").is_ok() {
            app.open_new_pack();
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
        self.icon_tex.clear();
        self.decoded.clear();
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
        self.gui_list.clear();
        let Some(v) = &self.vanilla else { return };
        self.gui_list = v.list(gui_tex::ROOT, ".png").iter().map(|p| p[gui_tex::ROOT.len()..].to_string()).collect();
        if self.gui_folder.as_ref().is_some_and(|f| !self.gui_list.iter().any(|r| gui_tex::folder(r) == f)) {
            self.gui_folder = None;
        }
        let mut blocks = v.stems("assets/minecraft/blockstates/");
        // 팩 버전이 아니라 jar 에 실제로 있는 폴더로 정한다 (1.20 팩을 26.x jar 로 볼 때도 맞게)
        let mut items = if v.has_prefix("assets/minecraft/items/") {
            v.stems("assets/minecraft/items/")
        } else {
            // 옛 버전은 models/item 폴더에 실제 아이템이 아닌 틀 모델(generated, handheld, template_*)도 들어 있다
            v.stems("assets/minecraft/models/item/")
                .into_iter()
                .filter(|n| !n.starts_with("template_") && !matches!(n.as_str(), "generated" | "handheld" | "handheld_rod" | "handheld_mace" | "amethyst_bud"))
                .collect()
        };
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

    /// 지금 읽는 jar 에 아이템 정의(items/*.json, 1.21.4+) 폴더가 있는지
    fn jar_items(&self) -> bool {
        self.vanilla.as_ref().is_some_and(|v| v.has_prefix("assets/minecraft/items/"))
    }

    fn pack_ref(&self) -> Option<&Pack> {
        self.pack.as_ref()
    }

    /// 아이템/블록의 모델 JSON (팩 → jar)
    fn item_model_json(&self, group: usize, name: &str) -> Option<Value> {
        let (p, v) = (self.pack_ref(), self.vanilla.as_ref());
        if group == 1 && self.jar_items() {
            let m = read_json(p, v, &format!("assets/minecraft/items/{name}.json"))
                .and_then(|def| first_model_ref(&def["model"]))
                .and_then(|id| read_json(p, v, &preview3d::model_path(&id)));
            if m.is_some() {
                return m;
            }
        }
        let found = read_json(p, v, &format!("assets/minecraft/models/item/{name}.json")).or_else(|| read_json(p, v, &format!("assets/minecraft/models/block/{name}.json")));
        if found.is_some() {
            return found;
        }
        self.block_fallback_json(name)
    }

    /// 블록 목록: 다락문·문·울타리처럼 모델이 여러 개로 나뉘었거나, 같은 이름의 모델이 텍스처 없는 틀(template)인 블록은
    /// 아이템 정의 → 블록 상태 파일의 첫 모델 순으로 찾는다
    fn block_fallback_json(&self, name: &str) -> Option<Value> {
        let (p, v) = (self.pack_ref(), self.vanilla.as_ref());
        if self.jar_items() {
            if let Some(m) = read_json(p, v, &format!("assets/minecraft/items/{name}.json")).and_then(|d| first_model_ref(&d["model"])).and_then(|id| read_json(p, v, &preview3d::model_path(&id))) {
                return Some(m);
            }
        }
        let state = read_json(p, v, &format!("assets/minecraft/blockstates/{name}.json"))?;
        let id = blockstate_first_model(&state)?;
        // 1.12 이하는 "block/" 없이 모델 이름만 적는다
        let id = if id.contains('/') { id } else { format!("block/{id}") };
        read_json(p, v, &preview3d::model_path(&id))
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
                let m = self.item_model_json(group, name).map(|j| preview3d::build(&j, &load)).unwrap_or_default();
                if group == 0 && m.faces.is_empty() && m.flat.is_none() {
                    self.block_fallback_json(name).map(|j| preview3d::build(&j, &load)).unwrap_or(m)
                } else {
                    m
                }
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
/// 블록 상태 파일의 첫 모델 이름 (variants 의 첫 항목, 없으면 multipart 의 첫 apply)
fn blockstate_first_model(state: &Value) -> Option<String> {
    let pick = |a: &Value| -> Option<String> {
        let a = match a.as_array() {
            Some(list) => list.first()?,
            None => a,
        };
        a["model"].as_str().map(String::from)
    };
    if let Some(vars) = state["variants"].as_object() {
        return vars.values().find_map(pick);
    }
    state["multipart"].as_array()?.iter().find_map(|part| pick(&part["apply"]))
}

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
    /// 프레임을 새로 만들 때 칠하는 바탕색. 기본값(거의 검정)이면 그리기 표면을 다시 만드는 순간 검게 깜빡여 보인다.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::SURFACE_0.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.poll_downloads(ui.ctx());
        self.poll_update(ui.ctx());
        self.diag_log(ui.ctx());
        self.handle_dropped_files(ui.ctx());
        self.menu_bar(ui);
        self.help_window(ui.ctx());
        self.new_pack_window(ui.ctx());
        self.settings_window(ui.ctx());
        self.update_window(ui.ctx());
        // 캔버스 표시 설정은 두 편집기에 같이 쓴다
        self.pixel.style = self.settings.canvas.clone();
        self.skin.style = self.settings.canvas.clone();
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
                Cat::Gui => self.ui_gui(ui),
                Cat::Mob => self.ui_mob(ui),
                Cat::Give => self.ui_give(ui),
                Cat::Nbt => self.ui_nbt(ui),
                Cat::Skin => self.ui_skin(ui),
                Cat::Shader => {
                    let label = self.ver().label;
                    if let Some((m, err)) = self.shaders.ui(ui, self.pack.as_ref(), self.vanilla.as_ref(), label) {
                        self.status = Some((m, err));
                    }
                }
                }
            });
    }
}

/// 새 리소스팩 창의 입력값
struct NewPack {
    name: String,
    desc: String,
    /// 이 폴더 아래에 이름으로 된 폴더를 만든다
    parent: PathBuf,
    /// 대상 마인크래프트 버전 (VERSIONS 의 위치)
    ver_idx: usize,
}

/// parent 아래에서 비어 있는(또는 없는) 폴더 이름을 고른다: name, name (2), name (3) …
fn free_folder(parent: &std::path::Path, name: &str) -> PathBuf {
    let used = |p: &PathBuf| p.read_dir().map(|mut d| d.next().is_some()).unwrap_or(p.exists());
    let first = parent.join(name);
    if !used(&first) {
        return first;
    }
    (2..).map(|n| parent.join(format!("{name} ({n})"))).find(|p| !used(p)).unwrap()
}

/// Windows 폴더 이름에 쓸 수 없는 글자를 뺀다
fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name.chars().filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control()).collect();
    cleaned.trim().trim_end_matches('.').trim().to_string()
}

/// 도움말 메뉴의 창
#[derive(Clone, Copy, PartialEq)]
enum Help {
    Guide,
    Keys,
    About,
}

// ───────────────────────── 업데이트 ─────────────────────────
impl App {
    /// 새 버전 확인을 백그라운드에서 시작한다. manual 이면 결과(최신임·실패)도 상태 줄에 알린다.
    fn start_update_check(&mut self, manual: bool) {
        if self.update_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(update::check());
        });
        self.update_rx = Some((rx, manual));
        if manual {
            self.ok("새 버전을 확인하는 중입니다…");
        }
    }

    fn poll_update(&mut self, ctx: &egui::Context) {
        use std::sync::mpsc::TryRecvError;
        if let Some((rx, manual)) = &self.update_rx {
            let manual = *manual;
            match rx.try_recv() {
                Ok(r) => {
                    self.update_rx = None;
                    match r {
                        Ok(Some(rel)) => {
                            self.update = Some(rel);
                            self.update_open = true;
                        }
                        Ok(None) if manual => self.ok(format!("최신 버전(v{})을 쓰고 있습니다.", env!("CARGO_PKG_VERSION"))),
                        Err(e) if manual => self.fail(format!("오류: 새 버전 확인 실패: {e}")),
                        _ => {}
                    }
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(300)),
                Err(TryRecvError::Disconnected) => self.update_rx = None,
            }
        }
        if let Some(rx) = &self.update_install_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.update_install_rx = None;
                    match r {
                        Ok(exe) => match std::process::Command::new(&exe).spawn() {
                            Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                            Err(e) => self.fail(format!("업데이트는 끝났지만 다시 실행하지 못했습니다. 앱을 직접 다시 켜 주십시오: {e}")),
                        },
                        Err(e) => {
                            self.fail(format!("오류: 업데이트 실패: {e}"));
                            self.update_open = false;
                        }
                    }
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
                Err(TryRecvError::Disconnected) => self.update_install_rx = None,
            }
        }
    }

    fn update_window(&mut self, ctx: &egui::Context) {
        if !self.update_open {
            return;
        }
        let Some(rel) = self.update.clone() else { return };
        let busy = self.update_install_rx.is_some();
        let unsaved = self.pixel.dirty || self.skin.dirty || self.shaders.dirty_count() > 0;
        let mut open = true;
        egui::Window::new("업데이트").open(&mut open).collapsible(false).resizable(false).default_width(480.0).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(format!("새 버전 v{} 이 나왔습니다. (지금 v{})", rel.version, env!("CARGO_PKG_VERSION"))).font(theme::font_label()));
            ui.label("'지금 업데이트'를 누르면 새 버전을 내려받아 실행 파일을 바꾼 뒤 앱을 다시 시작합니다.");
            if unsaved {
                ui.label(RichText::new("저장하지 않은 작업(픽셀 편집·스킨·셰이더)이 있습니다. 업데이트하면 사라지므로 먼저 저장하십시오.").color(theme::GOLD));
            }
            if busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("내려받는 중입니다…");
                });
            }
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    if theme::block_button(ui, "지금 업데이트", Kind::On, Some(160.0)).clicked() {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let r = rel.clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(update::install(&r));
                        });
                        self.update_install_rx = Some(rx);
                    }
                    if theme::block_button(ui, "바뀐 점 보기", Kind::Normal, None).clicked() && !rel.page.is_empty() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&rel.page));
                    }
                    if theme::block_button(ui, "나중에", Kind::Normal, None).clicked() {
                        self.update_open = false;
                    }
                });
            });
        });
        if !open && !busy {
            self.update_open = false;
        }
    }
}

// ───────────────────────── 메뉴 막대 ─────────────────────────
impl App {
    fn menu_bar(&mut self, ui: &mut Ui) {
        egui::Panel::top("menu")
            .exact_size(32.0)
            .frame(egui::Frame::new().fill(theme::SURFACE_1).inner_margin(Margin { left: 12, right: 12, top: 2, bottom: 2 }))
            .show(ui, |ui| {
                // 전역 블록 높이(42)가 아닌 메뉴 막대 높이에 맞춰 글자를 가운데에 둔다
                ui.spacing_mut().interact_size.y = 28.0;
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 28.0;
                    ui.menu_button("파일", |ui| self.menu_file(ui));
                    ui.menu_button("편집", |ui| self.menu_edit(ui));
                    ui.menu_button("보기", |ui| self.menu_view(ui));
                    ui.menu_button("도구", |ui| self.menu_tools(ui));
                    ui.menu_button("도움말", |ui| self.menu_help(ui));
                });
            });
    }

    fn menu_style(ui: &mut Ui) {
        ui.spacing_mut().interact_size.y = 28.0;
        ui.set_min_width(240.0);
    }

    fn menu_file(&mut self, ui: &mut Ui) {
        Self::menu_style(ui);
        if ui.button("새 리소스팩 만들기…").clicked() {
            self.open_new_pack();
        }
        if ui.button("리소스팩 열기…").clicked() {
            if let Some(dir) = rfd::FileDialog::new().set_title("pack.mcmeta 가 있는 폴더 선택").pick_folder() {
                if self.open_pack_at(&dir) {
                    self.cat = Cat::Items;
                    self.home = false;
                }
            }
        }
        if ui.button("파일 열어서 작업하기…").clicked() {
            let f = rfd::FileDialog::new().add_filter("작업 파일", &["png", "bbmodel", "json", "jem", "dat", "nbt", "dat_old", "mcmeta"]).pick_file();
            if let Some(f) = f {
                if self.open_work_file(ui.ctx(), &f) {
                    self.home = false;
                }
            }
        }
        ui.add_enabled_ui(!self.recent.is_empty(), |ui| {
            ui.menu_button("최근 작업", |ui| {
                Self::menu_style(ui);
                for dir in self.recent.clone() {
                    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if ui.button(name).on_hover_text(dir.display().to_string()).clicked() && self.open_pack_at(&dir) {
                        self.cat = Cat::Items;
                        self.home = false;
                    }
                }
            });
        });
        ui.separator();
        let has_pack = self.pack.is_some();
        if ui.add_enabled(has_pack, egui::Button::new("zip 으로 내보내기…")).clicked() {
            self.export_zip_dialog();
        }
        if ui.add_enabled(has_pack, egui::Button::new("팩 폴더 열기")).clicked() {
            if let Some(p) = &self.pack {
                open_in_explorer(&p.root);
            }
        }
        ui.separator();
        if ui.button("처음 화면").clicked() {
            self.home = true;
        }
        if ui.button("끝내기").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn menu_edit(&mut self, ui: &mut Ui) {
        Self::menu_style(ui);
        let pixel = self.cat == Cat::Pixel && !self.home;
        if ui.add_enabled(pixel && self.pixel.can_undo(), egui::Button::new("되돌리기").shortcut_text("Ctrl+Z")).clicked() {
            self.pixel.undo();
        }
        if ui.add_enabled(pixel && self.pixel.can_redo(), egui::Button::new("다시 실행").shortcut_text("Ctrl+Y")).clicked() {
            self.pixel.redo();
        }
    }

    fn menu_view(&mut self, ui: &mut Ui) {
        Self::menu_style(ui);
        if ui.selectable_label(self.home, "처음 화면").clicked() {
            self.home = true;
        }
        ui.separator();
        for (cat, label) in CATS {
            if ui.selectable_label(!self.home && self.cat == cat, label).clicked() {
                self.cat = cat;
                self.home = false;
            }
        }
    }

    fn menu_tools(&mut self, ui: &mut Ui) {
        Self::menu_style(ui);
        if ui.button("설정…").clicked() {
            self.settings_open = true;
        }
        ui.separator();
        let packs = pack::minecraft_dir().map(|m| m.join("resourcepacks"));
        if ui.add_enabled(packs.as_ref().is_some_and(|p| p.is_dir()), egui::Button::new("마인크래프트 리소스팩 폴더 열기")).clicked() {
            if let Some(p) = &packs {
                open_in_explorer(p);
            }
        }
        let cache = download::cache_dir();
        if ui.add_enabled(cache.as_ref().is_some_and(|p| p.is_dir()), egui::Button::new("내려받은 게임 버전 폴더 열기")).clicked() {
            if let Some(p) = &cache {
                open_in_explorer(p);
            }
        }
        if ui.button("게임 버전 목록 새로 고침").clicked() {
            self.jars = pack::installed_jars();
            self.ok(format!("설치된 게임 버전 {}개를 찾았습니다.", self.jars.len()));
        }
    }

    fn menu_help(&mut self, ui: &mut Ui) {
        Self::menu_style(ui);
        if ui.button("사용 안내").clicked() {
            self.help = Some(Help::Guide);
        }
        if ui.button("단축키").clicked() {
            self.help = Some(Help::Keys);
        }
        ui.separator();
        match self.update.as_ref().map(|r| r.version.clone()) {
            Some(v) => {
                if ui.button(format!("새 버전 v{v} 으로 업데이트…")).clicked() {
                    self.update_open = true;
                }
            }
            None => {
                if ui.add_enabled(self.update_rx.is_none(), egui::Button::new("업데이트 확인")).clicked() {
                    self.start_update_check(true);
                }
            }
        }
        if ui.button("마크 팩 스튜디오 정보").clicked() {
            self.help = Some(Help::About);
        }
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        let Some(page) = self.help else { return };
        let title = match page {
            Help::Guide => "사용 안내",
            Help::Keys => "단축키",
            Help::About => "마크 팩 스튜디오 정보",
        };
        let mut open = true;
        egui::Window::new(title).open(&mut open).collapsible(false).resizable(false).default_width(520.0).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            match page {
                Help::Guide => {
                    for (head, body) in [
                        ("1. 시작", "처음 화면에서 게임 버전을 고르고, 새 리소스팩을 만들거나 기존 팩을 엽니다."),
                        ("2. 아이템 목록", "아이템을 고르면 오른쪽에서 이름·설명을 바꾸고 텍스처 편집, 3D 모델 적용으로 넘어갈 수 있습니다."),
                        ("3. 3D 모델", "블록벤치(.bbmodel)나 Java 모델(.json)을 아이템·블록에 씌웁니다."),
                        ("4. 픽셀 편집", "텍스처를 직접 고치고, 프레임을 추가해 텍스처 애니메이션을 만듭니다."),
                        ("4-1. GUI 화면", "인벤토리·상자·화로 같은 보관함 화면과 버튼·핫바·하트 같은 화면 그림을 골라 픽셀 편집기로 고치거나 PNG 로 바꿉니다."),
                        ("5. 몹 애니메이션", "OptiFine CEM(.jem)으로 몹 모델에 움직임을 넣습니다. 게임에 OptiFine 이나 EMF 가 있어야 보입니다."),
                        ("6. 아이템 꾸미기", "이름·설명(색·효과 서식)·인챈트 광택 등을 넣은 /give 명령어를 만듭니다."),
                        ("7. NBT 편집", "월드의 level.dat 같은 저장된 태그를 보고 고칩니다. 저장할 때 원본을 자동으로 백업합니다."),
                        ("8. 게임에 적용", "팩 정보에서 zip 으로 내보낸 뒤 .minecraft/resourcepacks 폴더에 넣고 게임의 리소스팩 설정에서 켭니다."),
                    ] {
                        ui.label(RichText::new(head).font(theme::font_label()));
                        ui.label(body);
                    }
                }
                Help::Keys => {
                    egui::Grid::new("keys").num_columns(2).spacing(vec2(24.0, 10.0)).show(ui, |ui| {
                        for (k, d) in [("Ctrl + Z", "되돌리기 (픽셀 편집)"), ("Ctrl + Y", "다시 실행 (픽셀 편집)"), ("마우스 휠", "확대·축소 (픽셀 편집)"), ("Esc", "색 선택 창 닫기"), ("Ctrl + S", "현재 파일을 팩에 반영 (셰이더)"), ("Ctrl + J", "아래 패널 열기·닫기 (셰이더)")] {
                            ui.label(RichText::new(k).font(theme::font_code()));
                            ui.label(d);
                            ui.end_row();
                        }
                    });
                }
                Help::About => {
                    ui.label(RichText::new(format!("마크 팩 스튜디오 v{}", env!("CARGO_PKG_VERSION"))).font(theme::font_label()));
                    ui.label("마인크래프트 자바 에디션 리소스팩 편집 도구입니다.");
                    ui.label("게임 텍스처와 모델은 PC 에 설치된(또는 Mojang 공식 서버에서 받은) 클라이언트 jar 에서 읽으며, 앱에 포함하지 않습니다.");
                    ui.label(RichText::new("Minecraft 는 Mojang Studios 의 상표이며, 이 앱은 Mojang 의 공식 제품이 아닙니다.").color(theme::INK_MUTED));
                }
            }
        });
        if !open {
            self.help = None;
        }
    }

    /// 설정 창. 바꾸면 바로 적용하고 settings.json 에 저장한다.
    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let before = self.settings.clone();
        let mut open = true;
        let mut reset_all = false;
        egui::Window::new("설정").open(&mut open).collapsible(false).resizable(false).default_width(560.0).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            let c = &mut self.settings.canvas;
            theme::section(ui, "픽셀 편집 캔버스 · 배경");
            theme::setting_row(ui, "표시 방식", |ui| {
                let mut i = usize::from(c.bg_style == BgStyle::Solid);
                if theme::segmented(ui, &mut i, &["체크무늬", "단색"]) {
                    c.bg_style = if i == 0 { BgStyle::Checker } else { BgStyle::Solid };
                }
            });
            theme::setting_row(ui, "색", |ui| {
                if c.bg_style == BgStyle::Checker {
                    ui.color_edit_button_srgb(&mut c.bg_b);
                }
                ui.color_edit_button_srgb(&mut c.bg_a);
            });
            ui.add_enabled_ui(c.bg_style == BgStyle::Checker || c.hl_style == HighlightStyle::Checker, |ui| {
                theme::setting_row(ui, "체크 한 칸 (텍스처 픽셀)", |ui| {
                    let sizes = [1u32, 2, 4, 8];
                    let mut i = sizes.iter().position(|s| *s == c.bg_cell).unwrap_or(0);
                    if theme::segmented(ui, &mut i, &["1", "2", "4", "8"]) {
                        c.bg_cell = sizes[i];
                    }
                });
            });
            theme::setting_row(ui, "배경 설정 초기화", |ui| {
                if theme::mini_button(ui, "초기화", false).clicked() {
                    let d = crate::settings::CanvasStyle::default();
                    (c.bg_style, c.bg_a, c.bg_b, c.bg_cell) = (d.bg_style, d.bg_a, d.bg_b, d.bg_cell);
                }
            });
            ui.add_space(theme::SPACE_5);
            theme::section(ui, "픽셀 편집 캔버스 · 모델이 쓰는 영역 강조");
            theme::setting_row(ui, "강조 표시", |ui| {
                theme::checkbox(ui, &mut c.hl_on);
            });
            ui.add_enabled_ui(c.hl_on, |ui| {
                theme::setting_row(ui, "표시 방식", |ui| {
                    let mut i = match c.hl_style {
                        HighlightStyle::Checker => 0,
                        HighlightStyle::Solid => 1,
                        HighlightStyle::Outline => 2,
                    };
                    if theme::segmented(ui, &mut i, &["체크무늬", "단색", "테두리"]) {
                        c.hl_style = [HighlightStyle::Checker, HighlightStyle::Solid, HighlightStyle::Outline][i];
                    }
                });
                theme::setting_row(ui, "색", |ui| {
                    if c.hl_style == HighlightStyle::Checker {
                        ui.color_edit_button_srgb(&mut c.hl_b);
                    }
                    ui.color_edit_button_srgb(&mut c.hl_a);
                });
            });
            theme::setting_row(ui, "강조 설정 초기화", |ui| {
                if theme::mini_button(ui, "초기화", false).clicked() {
                    let d = crate::settings::CanvasStyle::default();
                    (c.hl_on, c.hl_style, c.hl_a, c.hl_b) = (d.hl_on, d.hl_style, d.hl_a, d.hl_b);
                }
            });
            ui.add_space(theme::SPACE_5);
            theme::section(ui, "업데이트");
            theme::setting_row(ui, "시작할 때 새 버전 확인", |ui| {
                let mut on = !self.settings.skip_update_check;
                if theme::checkbox(ui, &mut on).changed() {
                    self.settings.skip_update_check = !on;
                }
            });
            ui.add_space(theme::SPACE_5);
            ui.separator();
            theme::setting_row(ui, "모든 설정을 처음 상태로", |ui| {
                if theme::mini_button(ui, "전체 초기화", false).clicked() {
                    reset_all = true;
                }
            });
        });
        if reset_all {
            self.settings = Settings::default();
        }
        if self.settings != before {
            self.settings.save();
        }
        if !open {
            self.settings_open = false;
        }
    }

    /// 열린 팩을 zip 으로 내보낸다 (저장 위치를 묻는다)
    fn export_zip_dialog(&mut self) {
        let Some(pack) = &self.pack else { return };
        let name = pack.root.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or("pack".into());
        if let Some(out) = rfd::FileDialog::new().set_file_name(format!("{name}.zip")).add_filter("zip", &["zip"]).save_file() {
            let r = pack.export_zip(&out).map(|n| format!("파일 {n}개를 {} 로 내보냈습니다.", out.display()));
            self.report(r);
        }
    }
}

impl App {
    /// 깜빡임 진단: 창 크기·배율·포커스·jar·팩·상태 메시지가 바뀔 때마다
    /// %LOCALAPPDATA%\mc-pack-studio\debug.log 에 시각과 함께 한 줄씩 남긴다
    fn diag_log(&mut self, ctx: &egui::Context) {
        let r = ctx.content_rect();
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
        let jar = self.vanilla.as_ref().and_then(|v| v.path.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "없음".into());
        let pack = self.pack.as_ref().and_then(|p| p.root.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "없음".into());
        let status = self.status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
        let sig = format!("화면 {:.0}x{:.0} 배율 {:.2} 포커스 {focused} 최소화 {minimized} | jar {jar} | 팩 {pack} | 상태 {status}", r.width(), r.height(), ctx.pixels_per_point());
        if sig == self.diag_last {
            return;
        }
        let Some(dir) = dirs::data_local_dir().map(|d| d.join("mc-pack-studio")) else { return };
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("debug.log");
        let first = self.diag_last.is_empty();
        let line = format!("{} {sig}\n", chrono::Local::now().format("%H:%M:%S%.3f"));
        use std::io::Write;
        // 실행할 때마다 새로 쓴다
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(!first).truncate(first).open(&path) {
            let _ = f.write_all(line.as_bytes());
        }
        self.diag_last = sig;
    }
}

impl App {
    /// 창에 끌어다 놓은 파일을 연다: 스킨 탭이면 스킨으로, 그 밖에는 확장자에 맞는 편집 화면으로
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            let screen = ctx.content_rect();
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop-overlay")));
            p.rect_filled(screen, 0.0, egui::Color32::from_black_alpha(150));
            p.rect_stroke(screen.shrink(24.0), 0.0, (3.0, theme::ACCENT_TEXT), egui::StrokeKind::Inside);
            theme::shadow_text(&p, screen.center(), egui::Align2::CENTER_CENTER, "여기에 놓으면 열립니다", egui::FontId::new(28.0, theme::bold()), theme::INK);
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        let Some(path) = dropped.into_iter().next() else { return };
        let is_png = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
        if !self.home && self.cat == Cat::Skin && is_png {
            match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| self.load_skin_png(&b)) {
                Ok(()) => self.ok(format!("{} 을(를) 스킨으로 열었습니다.", path.display())),
                Err(e) => self.fail(format!("오류: {e}")),
            }
        } else if self.open_work_file(ctx, &path) {
            self.home = false;
        }
    }
}

/// 탐색기로 폴더를 연다
fn open_in_explorer(path: &std::path::Path) {
    let _ = std::process::Command::new("explorer").arg(path).spawn();
}

// ───────────────────────── 스킨 만들기 ─────────────────────────
impl App {
    fn ui_skin(&mut self, ui: &mut Ui) {
        theme::heading(ui, "스킨 만들기");
        ui.add_space(theme::SPACE_3);
        ui.horizontal(|ui| {
            if theme::block_button(ui, "새 스킨 (스티브)", Kind::Normal, None).clicked() {
                self.new_skin(false);
            }
            if theme::block_button(ui, "새 스킨 (알렉스)", Kind::Normal, None).clicked() {
                self.new_skin(true);
            }
            if theme::block_button(ui, "PNG 열기…", Kind::Normal, None).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("스킨 PNG", &["png"]).pick_file() {
                    match std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| self.load_skin_png(&b)) {
                        Ok(()) => self.ok(format!("{} 을(를) 열었습니다.", f.display())),
                        Err(e) => self.fail(format!("오류: {e}")),
                    }
                }
            }
            if self.skin.is_open() {
                if theme::block_button(ui, "PNG로 저장…", Kind::On, None).clicked() {
                    self.save_skin_png();
                }
                ui.add_space(theme::SPACE_5);
                let mut model = usize::from(self.skin_slim);
                if theme::segmented(ui, &mut model, &["클래식·와이드 (팔 4px)", "슬림 (팔 3px)"]) {
                    self.skin_slim = model == 1;
                }
                ui.add_space(theme::SPACE_5);
                ui.add_enabled_ui(self.skin.can_undo(), |ui| {
                    if theme::mini_button(ui, "↶ 되돌리기", false).clicked() {
                        self.skin.undo();
                    }
                });
                ui.add_enabled_ui(self.skin.can_redo(), |ui| {
                    if theme::mini_button(ui, "↷ 다시", false).clicked() {
                        self.skin.redo();
                    }
                });
                if theme::mini_button(ui, "격자", self.skin.grid).clicked() {
                    self.skin.grid = !self.skin.grid;
                }
            }
        });
        ui.add_space(theme::SPACE_5);
        if !self.skin.is_open() {
            return;
        }
        // 왼쪽: 픽셀 편집기, 오른쪽: 3D 미리보기
        let area = ui.available_rect_before_wrap();
        let right_w = 360.0;
        let left = Rect::from_min_max(area.min, pos2(area.max.x - right_w - theme::SPACE_5, area.max.y));
        let right = Rect::from_min_max(pos2(area.max.x - right_w, area.min.y), area.max);
        let model = mobs::build(mobs::Kind::Player { slim: self.skin_slim }, &mobs::Tex { path: "skin".into(), w: 64.0, h: 64.0 }, None);
        self.skin.used = preview3d::uv_mask(&model, "skin", 64, 64);
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(left));
        self.skin.ui(&mut lui);
        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(right));
        self.skin_preview(&mut rui, right_w - 12.0);
        ui.allocate_rect(area, Sense::hover());
    }

    fn skin_preview(&mut self, ui: &mut Ui, width: f32) {
        let Some((w, h)) = self.skin.image().map(|i| (i.width(), i.height())) else { return };
        let slim = self.skin_slim;
        theme::panel(ui, width, |ui| {
            theme::section(ui, "3D 미리보기");
            let pw = ui.available_width();
            let (r, resp) = ui.allocate_exact_size(vec2(pw, pw * 1.25), Sense::drag());
            ui.painter().rect_filled(r, 0.0, theme::SURFACE_0);
            if resp.dragged() {
                let d = resp.drag_delta();
                self.skin_yaw -= d.x * 0.01;
                self.skin_pitch = (self.skin_pitch + d.y * 0.01).clamp(-1.2, 1.2);
            }
            let model = mobs::build(mobs::Kind::Player { slim }, &mobs::Tex { path: "skin".into(), w: w as f32, h: h as f32 }, None);
            // 겉옷 층이 몸통·팔과 겹치므로 깊이 버퍼로 그린다 (화면 픽셀 크기로)
            let inner = r.shrink(12.0);
            let ppp = ui.ctx().pixels_per_point();
            let (iw, ih) = ((inner.width() * ppp) as u32, (inner.height() * ppp) as u32);
            if let Some(img) = self.skin.image().filter(|_| iw > 0 && ih > 0).cloned() {
                let get = |p: &str| (p == "skin").then_some(&img);
                let out = preview3d::rasterize_depth(&model, iw, ih, self.skin_yaw, self.skin_pitch, &get);
                let ci = egui::ColorImage::from_rgba_unmultiplied([iw as usize, ih as usize], out.as_raw());
                match &mut self.skin_view {
                    Some(t) => t.set(ci, egui::TextureOptions::NEAREST),
                    None => self.skin_view = Some(ui.ctx().load_texture("skin-view", ci, egui::TextureOptions::NEAREST)),
                }
                if let Some(t) = &self.skin_view {
                    ui.painter_at(r).image(t.id(), inner, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                }
            }
            ui.add_space(theme::SPACE_3);
            theme::muted(ui, "끌어서 돌려 보기");
            ui.add_space(theme::SPACE_5);
            ui.add_enabled_ui(self.pack.is_some(), |ui| {
                if theme::block_button(ui, "팩 기본 스킨으로 넣기", Kind::Normal, Some(pw - 4.0)).on_disabled_hover_text("팩을 먼저 열거나 만들어야 넣을 수 있습니다").clicked() {
                    let rel = self.default_skin_path(slim);
                    let r = match (self.skin.png_bytes(), &self.pack) {
                        (Some(b), Some(p)) => p.write(&rel, &b).map(|_| format!("{rel} 에 스킨을 넣었습니다. 게임의 기본 {} 스킨이 이 그림으로 바뀝니다.", if slim { "알렉스" } else { "스티브" })),
                        _ => Err("저장할 스킨이 없습니다".into()),
                    };
                    if r.is_ok() {
                        self.tex.invalidate(&rel);
                        self.icons.clear();
                        self.icon_tex.clear();
                        self.decoded.clear();
                    }
                    self.report(r);
                }
            });
        });
    }

    /// 지금 jar 의 기본 스킨 경로 (1.19.3+ 는 entity/player/wide|slim/, 그 이전은 entity/)
    fn default_skin_path(&self, slim: bool) -> String {
        let new_layout = self.vanilla.as_ref().is_some_and(|v| v.has_prefix("assets/minecraft/textures/entity/player/"));
        let name = if slim { "alex" } else { "steve" };
        if new_layout {
            format!("assets/minecraft/textures/entity/player/{}/{name}.png", if slim { "slim" } else { "wide" })
        } else {
            format!("assets/minecraft/textures/entity/{name}.png")
        }
    }

    /// 기본 스킨(스티브·알렉스)에서 새 스킨을 시작한다
    fn new_skin(&mut self, slim: bool) {
        let rel = self.default_skin_path(slim);
        match pack::read_asset(None, self.vanilla.as_ref(), &rel) {
            Some(b) => match self.load_skin_png(&b) {
                Ok(()) => {
                    self.skin_slim = slim;
                    self.skin.dirty = false;
                    self.ok(format!("기본 {} 스킨에서 시작합니다.", if slim { "알렉스" } else { "스티브" }));
                }
                Err(e) => self.fail(format!("오류: {e}")),
            },
            None => self.fail(format!("오류: jar 에서 {rel} 을(를) 찾지 못했습니다.")),
        }
    }

    /// PNG 를 스킨 편집기로 연다. 64×32 옛 스킨은 64×64 로 바꾼다.
    fn load_skin_png(&mut self, bytes: &[u8]) -> Result<(), String> {
        let img = image::load_from_memory(bytes).map_err(|e| format!("PNG 읽기 실패: {e}"))?.to_rgba8();
        if !skin::valid_size(img.width(), img.height()) {
            return Err(format!("스킨은 64×64 또는 64×32 여야 합니다 (이 그림은 {}×{}).", img.width(), img.height()));
        }
        let img = skin::upgrade_legacy(&img);
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
        self.skin.load("skin.png", &png, None)
    }

    fn save_skin_png(&mut self) {
        let Some(bytes) = self.skin.png_bytes() else { return };
        let name = if self.skin_slim { "my_skin_slim.png" } else { "my_skin.png" };
        if let Some(out) = rfd::FileDialog::new().set_file_name(name).add_filter("PNG", &["png"]).save_file() {
            match std::fs::write(&out, bytes) {
                Ok(()) => {
                    self.skin.dirty = false;
                    self.ok(format!("{} 에 저장했습니다. minecraft.net 의 스킨 변경에서 올릴 때 팔 모양을 {} 으로 고르십시오.", out.display(), if self.skin_slim { "슬림" } else { "클래식" }));
                }
                Err(e) => self.fail(format!("오류: 저장 실패 ({e})")),
            }
        }
    }
}

// ───────────────────────── 시작 화면 ─────────────────────────
impl App {
    fn ui_home(&mut self, ui: &mut Ui) {
        self.paint_home_background(ui);
        let width = 760.0_f32.min(ui.available_width());
        let card = vec2((width - theme::SPACE_6) / 2.0, 104.0);
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.12).min(90.0));
            ui.set_max_width(width);
            ui.label(RichText::new("마크 팩 스튜디오").font(egui::FontId::new(32.0, theme::bold())));
            ui.add_space(theme::SPACE_2);
            theme::muted(ui, &format!("v{}", env!("CARGO_PKG_VERSION")));
            ui.add_space(theme::SPACE_6);

            let mut pick: Option<usize> = None;
            let items = [
                ("새 리소스팩 만들기", "빈 폴더에 새 팩을 만듭니다"),
                ("기존 리소스팩 열기", "pack.mcmeta 가 있는 폴더를 엽니다"),
                ("파일 열어서 작업하기", "PNG · bbmodel · json · jem · dat · nbt"),
                ("팩 없이 둘러보기", "게임 아이템과 블록을 먼저 살펴봅니다"),
                ("클래식 스킨 만들기", "와이드 모델 · 팔 4px (스티브)"),
                ("슬림 스킨 만들기", "슬림 모델 · 팔 3px (알렉스)"),
            ];
            for row in 0..3 {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SPACE_6;
                    for i in row * 2..row * 2 + 2 {
                        let (r, resp) = ui.allocate_exact_size(card, Sense::click());
                        let r = r.shrink2(vec2(2.0, 4.0));
                        // 기본은 회색, 마우스를 올리면 초록
                        let kind = if resp.hovered() { Kind::On } else { Kind::Normal };
                        theme::paint_block(ui.painter(), r, kind, resp.hovered(), resp.is_pointer_button_down_on());
                        let p = ui.painter();
                        let sub = if resp.hovered() { theme::ON_ACCENT } else { theme::INK_MUTED };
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
                    self.open_new_pack();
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
                Some(i @ (4 | 5)) => {
                    self.new_skin(i == 5);
                    self.cat = Cat::Skin;
                    self.home = false;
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
                    let (ver, modified) = self.recent_info.entry(dir.clone()).or_insert_with(|| recent_pack_info(&dir)).clone();
                    let p = ui.painter();
                    theme::shadow_text(p, pos2(r.max.x - 16.0, r.center().y - 9.0), egui::Align2::RIGHT_CENTER, &ver, theme::font_label(), theme::CYAN);
                    theme::shadow_text(p, pos2(r.max.x - 16.0, r.center().y + 11.0), egui::Align2::RIGHT_CENTER, &modified, theme::font_small(), theme::INK_MUTED);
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

    /// 시작 화면 배경: 고른 버전 jar 의 흙 블록을 어둡게 바둑판처럼 깐다 (앱에는 게임 그림을 넣지 않는다)
    fn paint_home_background(&mut self, ui: &mut Ui) {
        let Some(jar) = self.vanilla.as_ref().map(|v| v.path.clone()) else { return };
        if self.home_bg.as_ref().is_none_or(|(p, _)| *p != jar) {
            let rel = ["assets/minecraft/textures/block/dirt.png", "assets/minecraft/textures/blocks/dirt.png"];
            let tex = rel
                .iter()
                .find_map(|r| pack::read_asset(None, self.vanilla.as_ref(), r))
                .and_then(|b| image::load_from_memory(&b).ok())
                .map(|img| {
                    let img = img.to_rgba8();
                    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                    ui.ctx().load_texture("home-bg", ci, egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..egui::TextureOptions::NEAREST })
                });
            self.home_bg = Some((jar, tex));
        }
        let Some((_, Some(tex))) = &self.home_bg else { return };
        // 한 블록 = 64pt. 어둡게 칠해 카드와 글자가 묻히지 않게 한다.
        let r = ui.clip_rect();
        let tile = 64.0;
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(r.width() / tile, r.height() / tile));
        ui.painter().image(tex.id(), r, uv, egui::Color32::from_gray(64));
    }

    /// 새 리소스팩 창을 연다
    fn open_new_pack(&mut self) {
        let parent = pack::minecraft_dir()
            .map(|m| m.join("resourcepacks"))
            .filter(|p| p.is_dir())
            .or_else(dirs::document_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let desc = if self.pack_desc.trim().is_empty() { "마크 팩 스튜디오로 만든 리소스팩".to_string() } else { self.pack_desc.clone() };
        self.new_pack = Some(NewPack { name: "내 리소스팩".into(), desc, parent, ver_idx: self.ver_idx });
    }

    fn new_pack_window(&mut self, ctx: &egui::Context) {
        let Some(np) = &mut self.new_pack else { return };
        let mut open = true;
        let mut create = false;
        let mut cancel = false;
        let folder = sanitize_folder_name(&np.name);
        // 같은 이름의 폴더에 이미 파일이 있으면 "이름 (2)", "이름 (3)" … 으로 만든다
        let target = free_folder(&np.parent, &folder);
        egui::Window::new("새 리소스팩").open(&mut open).collapsible(false).resizable(false).default_width(560.0).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            let w = 520.0;
            theme::section(ui, "이름");
            ui.add(egui::TextEdit::singleline(&mut np.name).desired_width(w).min_size(vec2(w, theme::BLOCK_HEIGHT)).align(egui::Align2::LEFT_CENTER));
            ui.add_space(theme::SPACE_3);
            theme::section(ui, "설명");
            ui.add(egui::TextEdit::singleline(&mut np.desc).desired_width(w).min_size(vec2(w, theme::BLOCK_HEIGHT)).align(egui::Align2::LEFT_CENTER));
            ui.add_space(theme::SPACE_3);
            theme::section(ui, "대상 버전");
            {
                // 최신 버전이 위에 오도록 뒤집어서 보여 준다 (팩 정보의 대상 버전과 같은 목록)
                let n = VERSIONS.len();
                let labels: Vec<String> = VERSIONS.iter().rev().map(|v| format!("{}  (format {})", v.label, v.format.0)).collect();
                if let Some(i) = theme::dropdown(ui, "newpack-ver", VERSIONS[np.ver_idx].label, w, &labels, Some(n - 1 - np.ver_idx)) {
                    np.ver_idx = n - 1 - i;
                }
            }
            ui.add_space(theme::SPACE_3);
            theme::section(ui, "저장 위치");
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(np.parent.display().to_string()).font(theme::font_code())).truncate());
                if theme::mini_button(ui, "찾아보기…", false).clicked() {
                    if let Some(d) = rfd::FileDialog::new().set_title("리소스팩 폴더를 만들 위치").set_directory(&np.parent).pick_folder() {
                        np.parent = d;
                    }
                }
            });
            ui.add_space(theme::SPACE_3);
            if folder.is_empty() {
                ui.label(RichText::new("이름을 입력하십시오.").color(theme::DANGER));
            }
            ui.add_space(theme::SPACE_3);
            ui.horizontal(|ui| {
                if theme::block_button(ui, "취소", Kind::Normal, Some(120.0)).clicked() {
                    cancel = true;
                }
                ui.add_enabled_ui(!folder.is_empty(), |ui| {
                    if theme::block_button(ui, "만들기", Kind::On, Some(140.0)).clicked() {
                        create = true;
                    }
                });
            });
        });
        if create {
            let desc = np.desc.clone();
            if np.ver_idx != self.ver_idx {
                self.ver_idx = np.ver_idx;
                self.icons.clear();
                self.icon_tex.clear();
                self.decoded.clear();
                self.rebuild_lists();
            }
            // 새 팩은 고른 버전의 기본 포맷 번호로 만든다
            self.custom_fmt.clear();
            let ver = self.ver();
            match Pack::create(&target, &desc, &ver, self.fmt()) {
                Ok(p) => {
                    self.pack = Some(p);
                    self.pack_desc = desc;
                    self.load_pack_lang();
                    self.remember_pack(&target);
                    self.ok(format!("{} 에 새 리소스팩을 만들었습니다.", target.display()));
                    self.new_pack = None;
                    self.cat = Cat::Pack;
                    self.home = false;
                }
                Err(e) => self.fail(format!("오류: {e}")),
            }
        } else if cancel || !open {
            self.new_pack = None;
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
                self.icon_tex.clear();
                self.decoded.clear();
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
        self.recent_info.remove(dir);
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

/// 최근 작업 한 줄에 보여 줄 (마인크래프트 버전, 마지막 수정일).
/// 버전은 pack.mcmeta 의 포맷 번호로, 수정일은 팩 폴더에서 가장 최근에 바뀐 파일로 정한다.
fn recent_pack_info(dir: &std::path::Path) -> (String, String) {
    let ver = match Pack::open(dir) {
        Ok((_, _, Some(f))) => format!("Java {}", VERSIONS[versions::index_for_format(f)].label),
        _ => "버전 알 수 없음".to_string(),
    };
    // 큰 팩에서 오래 걸리지 않도록 파일 2만 개까지만 본다
    let mut newest: Option<std::time::SystemTime> = None;
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = 0;
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > 20_000 {
                break;
            }
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                stack.push(e.path());
            } else if let Ok(t) = meta.modified() {
                newest = Some(newest.map_or(t, |n| n.max(t)));
            }
        }
    }
    let modified = newest.map(|t| chrono::DateTime::<chrono::Local>::from(t).format("수정 %Y-%m-%d %H:%M").to_string()).unwrap_or_default();
    (ver, modified)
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
        self.paint_icon(ui.ctx(), &painter, icon_rect, &format!("{group}/{name}"), &model);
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

    /// 아이콘을 화면 픽셀 크기의 그림 한 장으로 한 번만 그려 두고, 그 뒤로는 그림만 붙인다
    fn paint_icon(&mut self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect, key: &str, model: &Model) {
        let ppp = ctx.pixels_per_point();
        let px = (rect.width().min(rect.height()) * ppp).round().max(1.0) as u32;
        let cache_key = format!("{key}@{px}");
        if !self.icon_tex.contains_key(&cache_key) {
            let (p, v, decoded) = (self.pack.as_ref(), self.vanilla.as_ref(), &mut self.decoded);
            let mut get = |path: &str| {
                decoded
                    .entry(path.to_string())
                    .or_insert_with(|| pack::read_asset(p, v, path).and_then(|b| image::load_from_memory(&b).ok()).map(|i| std::sync::Arc::new(i.to_rgba8())))
                    .clone()
            };
            let img = preview3d::rasterize(model, px, 0.785, 0.52, &mut get);
            let handle = img.pixels().any(|p| p.0[3] > 0).then(|| {
                let ci = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], img.as_raw());
                ctx.load_texture(&cache_key, ci, egui::TextureOptions::NEAREST)
            });
            self.icon_tex.insert(cache_key.clone(), handle);
        }
        if let Some(Some(h)) = self.icon_tex.get(&cache_key) {
            // 화면 픽셀에 딱 맞춰 붙여야 흐려지지 않는다
            let min = ((rect.center().to_vec2() * ppp) - vec2(px as f32, px as f32) / 2.0).round() / ppp;
            let r = Rect::from_min_size(min.to_pos2(), vec2(px as f32, px as f32) / ppp);
            painter.image(h.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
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
            self.paint_icon(ui.ctx(), &painter, square.shrink(14.0), &format!("{g}/{name}"), &model);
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
                self.edit_texture_of(g, name);
            }
            if g <= 1 && theme::block_button(ui, "아이템 꾸미기", Kind::Normal, Some(w - 4.0)).clicked() {
                self.give.item = name.to_string();
                self.lore_text = self.lore_edit.clone();
                self.give.lore = self.lore_edit.lines().map(String::from).collect();
                self.cat = Cat::Give;
            }
        });
    }

    /// 항목의 텍스처를 픽셀 편집기로 열고, 모델이 쓰는 영역을 표시한다
    fn edit_texture_of(&mut self, g: usize, name: &str) {
        match self.texture_for(g, name) {
            Some(t) => {
                self.open_texture(&t);
                let model = self.icon_model(g, name);
                if let Some(img) = self.pixel.image() {
                    self.pixel.used = preview3d::uv_mask(&model, &t, img.width(), img.height());
                }
                self.cat = Cat::Pixel;
                self.home = false;
            }
            None => self.fail("오류: 이 항목의 텍스처를 찾지 못했습니다."),
        }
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
                            self.open_new_pack();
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
                            self.icon_tex.clear();
                            self.decoded.clear();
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
                                self.export_zip_dialog();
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
                    let mut pick: Option<(String, PathBuf)> = None;
                    // 설치된 버전과 공식 서버에서 내려받을 수 있는 버전을 한 목록에 보여 준다
                    theme::setting_row(ui, "게임 버전", |ui| {
                        let entries = self.version_entries();
                        let labels: Vec<String> = entries.iter().map(|(id, path, _)| if path.is_some() { id.clone() } else { format!("{id}   ·   내려받기") }).collect();
                        let current = self.vanilla.as_ref().map(|v| v.path.clone());
                        let sel = entries.iter().position(|(_, p, _)| p.is_some() && *p == current);
                        let label = sel.map(|i| entries[i].0.clone()).unwrap_or_else(|| "선택 안 함".into());
                        if let Some(i) = theme::dropdown(ui, "jar", &label, 260.0, &labels, sel) {
                            let (id, path, url) = entries[i].clone();
                            match (path, url) {
                                (Some(p), _) => pick = Some((id, p)),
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
                    });
                    let running = self.dl.lock().unwrap().clone();
                    if let Some(download::State::Running { id, done, total }) = running {
                        let mb = |b: u64| b as f64 / 1_048_576.0;
                        theme::muted(ui, &format!("{id} 내려받는 중  {:.1} / {:.1} MB", mb(done), mb(total)));
                    }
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
                self.icon_tex.clear();
                self.decoded.clear();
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
                            self.icon_tex.clear();
                            self.decoded.clear();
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

// ───────────────────────── GUI 화면 ─────────────────────────
impl App {
    fn ui_gui(&mut self, ui: &mut Ui) {
        theme::heading(ui, "GUI 화면");
        ui.add_space(theme::SPACE_3);
        if self.vanilla.is_none() {
            theme::muted(ui, "jar 가 없어 GUI 그림을 읽을 수 없습니다. 팩 정보에서 jar 를 고르십시오.");
            return;
        }
        let folders = gui_tex::folders(&self.gui_list);
        ui.horizontal(|ui| {
            let mut items = vec![format!("전체 ({})", self.gui_list.len())];
            items.extend(folders.iter().map(|(f, n)| format!("{} {n}", gui_tex::folder_label(f))));
            let sel = match &self.gui_folder {
                None => Some(0),
                Some(f) => folders.iter().position(|(d, _)| d == f).map(|i| i + 1),
            };
            let text = sel.and_then(|i| items.get(i)).cloned().unwrap_or_default();
            if let Some(i) = theme::dropdown(ui, "gui-folder", &text, 380.0, &items, sel) {
                self.gui_folder = if i == 0 { None } else { Some(folders[i - 1].0.clone()) };
            }
            ui.add_space(theme::SPACE_5);
            ui.label("검색");
            theme::field(ui, &mut self.gui_search, 220.0, true);
        });
        theme::muted(ui, "보관함 화면(인벤토리·상자·화로)은 container 폴더, 1.20.2 이상의 버튼·핫바·하트 같은 작은 그림은 sprites 폴더에 있습니다.");
        ui.add_space(theme::SPACE_3);

        let q = self.gui_search.trim().to_lowercase();
        let names: Vec<String> = self
            .gui_list
            .iter()
            .filter(|r| self.gui_folder.as_ref().is_none_or(|f| gui_tex::folder(r) == f))
            .filter(|r| q.is_empty() || r.to_lowercase().contains(&q) || gui_tex::label(r).is_some_and(|l| l.to_lowercase().contains(&q)))
            .cloned()
            .collect();
        let panel_w = 380.0;
        let list_w = ui.available_width() - panel_w - theme::SPACE_6;
        let height = ui.available_height();
        let row_h = 48.0;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(list_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                if names.is_empty() {
                    theme::muted(ui, "조건에 맞는 그림이 없습니다.");
                }
                egui::ScrollArea::vertical().id_salt("scroll-gui").auto_shrink([false, false]).show_rows(ui, row_h, names.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for rel in &names[range] {
                        self.gui_row(ui, rel, list_w - 14.0, row_h);
                    }
                });
            });
            ui.add_space(theme::SPACE_6 - ui.spacing().item_spacing.x);
            ui.allocate_ui_with_layout(vec2(panel_w, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("scroll-gui-panel").auto_shrink([false, false]).show(ui, |ui| match self.gui_sel.clone() {
                    Some(rel) => self.gui_panel(ui, &rel, panel_w - 12.0),
                    None => {
                        theme::muted(ui, "왼쪽 목록에서 바꿀 그림을 고르십시오.");
                    }
                });
            });
        });
    }

    fn gui_in_pack(&self, rel: &str) -> bool {
        self.pack.as_ref().is_some_and(|p| p.path(&format!("{}{rel}", gui_tex::ROOT)).is_file())
    }

    fn gui_row(&mut self, ui: &mut Ui, rel: &str, w: f32, h: f32) {
        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let sel = self.gui_sel.as_deref() == Some(rel);
        let p = ui.painter().clone();
        let row = r.shrink2(vec2(0.0, 2.0));
        if sel {
            theme::notched_fill(&p, row, theme::NOTCH_SM, theme::ACCENT);
        } else if resp.hovered() {
            theme::notched_fill(&p, row, theme::NOTCH_SM, theme::SURFACE_3);
        }
        let thumb = Rect::from_min_size(pos2(row.min.x + 6.0, row.center().y - 18.0), vec2(36.0, 36.0));
        theme::checker(&p, thumb, 6.0);
        let full = format!("{}{rel}", gui_tex::ROOT);
        if let Some((id, [tw, th])) = self.tex.get(ui.ctx(), self.pack.as_ref(), self.vanilla.as_ref(), &full) {
            p.image(id, fit(thumb, tw as f32, th as f32), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
        let file = rel.rsplit('/').next().unwrap_or(rel);
        let title = gui_tex::label(rel).unwrap_or_else(|| file.trim_end_matches(".png").to_string());
        let (ink, sub) = if sel { (theme::ON_ACCENT, theme::ON_ACCENT) } else { (theme::INK, theme::INK_MUTED) };
        let x = thumb.max.x + 12.0;
        let clip = p.with_clip_rect(Rect::from_min_max(row.min, pos2(row.max.x - 60.0, row.max.y)).intersect(ui.clip_rect()));
        theme::shadow_text(&clip, pos2(x, row.center().y - 9.0), egui::Align2::LEFT_CENTER, &title, theme::font_label(), ink);
        clip.text(pos2(x, row.center().y + 11.0), egui::Align2::LEFT_CENTER, rel, theme::font_small(), sub);
        if self.gui_in_pack(rel) {
            p.text(pos2(row.max.x - 10.0, row.center().y), egui::Align2::RIGHT_CENTER, "팩", theme::font_label(), if sel { theme::ON_ACCENT } else { theme::GOLD });
        }
        if resp.clicked() {
            self.gui_sel = Some(rel.to_string());
            self.gui_confirm = None;
        }
    }

    fn gui_panel(&mut self, ui: &mut Ui, rel: &str, width: f32) {
        let full = format!("{}{rel}", gui_tex::ROOT);
        let in_pack = self.gui_in_pack(rel);
        let tex = self.tex.get(ui.ctx(), self.pack.as_ref(), self.vanilla.as_ref(), &full);
        let meta = pack::read_asset(self.pack.as_ref(), self.vanilla.as_ref(), &format!("{full}.mcmeta")).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        theme::panel(ui, width, |ui| {
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(w, w * 0.8), Sense::hover());
            theme::checker(ui.painter(), r, 8.0);
            if let Some((id, [tw, th])) = tex {
                // 정수 배율로 그려야 픽셀이 고르게 보인다
                let scale = (r.width() / tw as f32).min(r.height() / th as f32);
                let scale = if scale >= 1.0 { scale.floor() } else { scale };
                let img = Rect::from_center_size(r.center(), vec2(tw as f32 * scale, th as f32 * scale));
                ui.painter().image(id, img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
            }
            ui.add_space(theme::SPACE_3);
            let file = rel.rsplit('/').next().unwrap_or(rel).trim_end_matches(".png").to_string();
            ui.add(egui::Label::new(RichText::new(gui_tex::label(rel).unwrap_or(file)).font(theme::font_display())).wrap());
            ui.add(egui::Label::new(RichText::new(rel).font(theme::font_code()).color(theme::INK_MUTED)).wrap());
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                if let Some((_, [tw, th])) = tex {
                    theme::chip(ui, &format!("{tw}×{th}px"), theme::INK_MUTED);
                }
                if in_pack {
                    theme::chip(ui, "팩에서 바꿈", theme::GOLD);
                } else {
                    theme::chip(ui, "게임 원본", theme::INK_MUTED);
                }
            });
            for line in meta.as_ref().map(gui_tex::describe_meta).unwrap_or_default() {
                ui.add(egui::Label::new(RichText::new(line).font(theme::font_small()).color(theme::CYAN)).wrap());
            }
            ui.add_space(theme::SPACE_5);
            theme::section(ui, "편집");
            if theme::block_button(ui, "픽셀 편집기에서 열기", Kind::On, Some(w - 4.0)).clicked() {
                self.open_texture(&full);
                self.cat = Cat::Pixel;
            }
            ui.add_enabled_ui(self.pack.is_some(), |ui| {
                if theme::block_button(ui, "PNG 로 바꾸기…", Kind::Normal, Some(w - 4.0)).on_disabled_hover_text("팩을 먼저 열거나 만들어야 바꿀 수 있습니다").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("PNG", &["png"]).pick_file() {
                        let r = self.replace_gui_png(&full, &f, tex.map(|t| t.1));
                        self.report(r);
                    }
                }
            });
            if theme::block_button(ui, "PNG 로 내보내기…", Kind::Normal, Some(w - 4.0)).on_hover_text("다른 그림 프로그램에서 고친 뒤 'PNG 로 바꾸기' 로 다시 넣을 수 있습니다").clicked() {
                let name = rel.rsplit('/').next().unwrap_or(rel).to_string();
                if let Some(out) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name(&name).save_file() {
                    match pack::read_asset(self.pack.as_ref(), self.vanilla.as_ref(), &full).map(|b| std::fs::write(&out, b)) {
                        Some(Ok(())) => self.ok(format!("{} 에 저장했습니다.", out.display())),
                        Some(Err(e)) => self.fail(format!("오류: 저장 실패: {e}")),
                        None => self.fail("오류: 그림을 읽지 못했습니다."),
                    }
                }
            }
            if in_pack {
                let confirming = self.gui_confirm.as_deref() == Some(rel);
                let label = if confirming { "한 번 더 누르면 팩에서 지웁니다" } else { "게임 원본으로 되돌리기" };
                if theme::block_button(ui, label, Kind::Normal, Some(w - 4.0)).on_hover_text("팩에 넣은 이 그림 파일을 지워 게임 원본이 보이게 합니다").clicked() {
                    if confirming {
                        self.pack.as_ref().unwrap().remove(&full);
                        self.tex.invalidate(&full);
                        self.gui_confirm = None;
                        self.ok(format!("{full} 을(를) 팩에서 지웠습니다."));
                    } else {
                        self.gui_confirm = Some(rel.to_string());
                    }
                }
            }
        });
    }

    /// 고른 PNG 를 팩의 GUI 경로에 넣는다. 원본과 크기가 다르면 알려 준다 (고해상도 팩은 2배·4배 크기를 쓴다).
    fn replace_gui_png(&mut self, full: &str, f: &std::path::Path, orig: Option<[usize; 2]>) -> pack::Res<String> {
        let bytes = std::fs::read(f).map_err(pack::err("PNG 읽기 실패"))?;
        let img = image::load_from_memory(&bytes).map_err(pack::err("PNG 형식 오류"))?;
        let pack = self.pack.as_ref().ok_or("팩을 먼저 열거나 만드십시오.")?;
        pack.write(full, &bytes)?;
        self.tex.invalidate(full);
        let (w, h) = (img.width() as usize, img.height() as usize);
        let note = match orig {
            Some([ow, oh]) if [ow, oh] != [w, h] && w * oh == h * ow => format!(" ({w}×{h}, 원본의 {:.1}배 고해상도)", w as f32 / ow as f32),
            Some([ow, oh]) if [ow, oh] != [w, h] => format!(" (주의: 크기 {w}×{h} 가 원본 {ow}×{oh} 와 비율이 달라 게임에서 어긋나 보일 수 있습니다)"),
            _ => String::new(),
        };
        Ok(format!("{full} 을(를) 팩에 넣었습니다{note}."))
    }
}

/// tw×th 그림을 r 안에 비율을 지켜 가운데 맞춘 영역
fn fit(r: Rect, tw: f32, th: f32) -> Rect {
    let s = (r.width() / tw).min(r.height() / th);
    Rect::from_center_size(r.center(), vec2(tw * s, th * s))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_name_sanitized() {
        assert_eq!(sanitize_folder_name("  내 팩: 1/2?  "), "내 팩 12");
        assert_eq!(sanitize_folder_name("pack..."), "pack");
        assert_eq!(sanitize_folder_name("***"), "");
    }

    #[test]
    fn numbered_when_folder_taken() {
        let dir = std::env::temp_dir().join(format!("mcps-free-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("팩")).unwrap();
        assert_eq!(free_folder(&dir, "팩"), dir.join("팩"), "빈 폴더는 그대로 쓴다");
        std::fs::write(dir.join("팩/pack.mcmeta"), "{}").unwrap();
        assert_eq!(free_folder(&dir, "팩"), dir.join("팩 (2)"));
        std::fs::create_dir_all(dir.join("팩 (2)/assets")).unwrap();
        assert_eq!(free_folder(&dir, "팩"), dir.join("팩 (3)"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
