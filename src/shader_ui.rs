//! 셰이더 작업 공간 화면: 코드 편집(파일 목록 · 편집기 · 연결/입력·상수/정보/원본 비교/검사),
//! 후처리 스택(프리셋 + 슬라이더), 셰이더 그래프(노드 편집기), 실시간 미리보기.

use crate::pack::{Pack, Vanilla};
use crate::postfx::{self, Dialect, Graph, Image, Op, Stack};
use crate::shader::{self, Gen, Issue, Kind};
use crate::theme;
use eframe::egui::{self, Color32, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// 열린 파일 하나
struct Buffer {
    rel: String,
    text: String,
    /// 열었을 때(또는 마지막으로 팩에 반영했을 때)의 내용
    saved: String,
    /// 고정 탭인지. VS Code 처럼 목록에서 한 번 누르면 미리 보기 탭(기울임)으로 열리고,
    /// 다른 파일을 누르면 그 자리를 바꾼다. 두 번 누르거나 고치면 고정된다.
    pinned: bool,
}

impl Buffer {
    fn dirty(&self) -> bool {
        self.text != self.saved
    }
}

const MODES: [&str; 3] = ["코드 편집", "후처리 스택", "셰이더 그래프"];

pub struct ShaderWorkspace {
    /// 목록을 만든 jar·팩 (바뀌면 다시 읽는다)
    key: Option<(Option<PathBuf>, Option<PathBuf>)>,
    pub generation: Gen,
    glsl: u32,
    files: Vec<String>,
    pack_set: HashSet<String>,
    vanilla_set: HashSet<String>,
    search: String,
    only_pack: bool,
    tabs: Vec<Buffer>,
    active: Option<usize>,
    right_tab: usize,
    /// 아래 패널(문제·연결 등)을 펼쳤는지
    pub panel_open: bool,
    /// 정보 줄을 눌러 옮길 세로 스크롤 위치 (다음 프레임에 적용)
    ruler_jump: Option<f32>,
    /// 탐색기에서 펼친 폴더
    open_dirs: HashSet<String>,
    /// 편집기 커서 (줄, 열) - 상태 표시줄에 보여 준다
    cursor: (usize, usize),
    ver_label: String,
    pub mode: usize,
    /// 파일별로 켜 둔 #ifdef 이름
    defines: HashMap<String, Vec<String>>,
    /// 지금 파일의 검사 결과와 그때의 내용
    issues: Vec<Issue>,
    issues_for: Option<(String, String, Vec<String>)>,
    last_edit: f64,
    /// 코드·참조 검사 (팩 파일 전체) 결과
    all_issues: Option<Vec<Issue>>,
    users_cache: Option<(String, Vec<String>)>,
    show_find: bool,
    find: String,
    replace: String,
    pending_jump: Option<usize>,
    /// 반영 안 된 탭을 닫으려 한 번 누른 상태 (한 번 더 누르면 닫음)
    close_confirm: Option<String>,
    /// 활성 탭이 바뀌어 탭 줄을 그 탭까지 스크롤해야 함
    scroll_tab: bool,
    log: Vec<String>,
    new_open: bool,
    new_kind: usize,
    new_name: String,
    // 후처리 스택 · 그래프
    pub stack: Stack,
    preset: usize,
    pub graph: Graph,
    fx_name: String,
    slot: usize,
    preview_src: Option<(String, Image)>,
    preview_tex: Option<egui::TextureHandle>,
    preview_of: Option<Graph>,
    show_original: bool,
    view_offset: Vec2,
    drag_from: Option<u32>,
    selected: Option<u32>,
    add_pick: usize,
}

impl Default for ShaderWorkspace {
    fn default() -> Self {
        ShaderWorkspace {
            key: None,
            generation: Gen::None,
            glsl: 150,
            files: Vec::new(),
            pack_set: HashSet::new(),
            vanilla_set: HashSet::new(),
            search: String::new(),
            only_pack: false,
            tabs: Vec::new(),
            active: None,
            right_tab: 0,
            panel_open: false,
            ruler_jump: None,
            open_dirs: HashSet::new(),
            cursor: (1, 1),
            ver_label: String::new(),
            mode: 0,
            defines: HashMap::new(),
            issues: Vec::new(),
            issues_for: None,
            last_edit: 0.0,
            all_issues: None,
            users_cache: None,
            show_find: false,
            find: String::new(),
            replace: String::new(),
            pending_jump: None,
            close_confirm: None,
            scroll_tab: false,
            log: Vec::new(),
            new_open: false,
            new_kind: 0,
            new_name: String::new(),
            stack: Stack::preset(1),
            preset: 1,
            graph: Stack::preset(1).to_graph(),
            fx_name: "my_effect".into(),
            slot: 0,
            preview_src: None,
            preview_tex: None,
            preview_of: None,
            show_original: false,
            view_offset: vec2(20.0, 20.0),
            drag_from: None,
            selected: None,
            add_pick: 0,
        }
    }
}

/// 팩 → jar 순서로 파일 내용을 읽는다
fn read_disk(pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) -> Option<String> {
    pack.and_then(|p| p.read(rel)).or_else(|| vanilla.and_then(|v| v.read(rel))).and_then(|b| String::from_utf8(b).ok())
}

fn now_label() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

type Status = Option<(String, bool)>;

impl ShaderWorkspace {
    fn read_src(&self, pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) -> Option<String> {
        match self.tabs.iter().find(|b| b.rel == rel) {
            Some(b) => Some(b.text.clone()),
            None => read_disk(pack, vanilla, rel),
        }
    }

    fn exists(&self, pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) -> bool {
        self.tabs.iter().any(|b| b.rel == rel) || pack.is_some_and(|p| p.path(rel).exists()) || vanilla.is_some_and(|v| v.read(rel).is_some())
    }

    fn note(&mut self, msg: impl Into<String>) {
        self.log.push(format!("{}  {}", now_label(), msg.into()));
    }

    /// jar·팩이 바뀌었으면 목록을 다시 만든다
    fn ensure(&mut self, pack: Option<&Pack>, vanilla: Option<&Vanilla>) {
        let key = (vanilla.map(|v| v.path.clone()), pack.map(|p| p.root.clone()));
        if self.key.as_ref() != Some(&key) {
            self.key = Some(key);
            self.refresh(pack, vanilla);
        }
    }

    fn refresh(&mut self, pack: Option<&Pack>, vanilla: Option<&Vanilla>) {
        self.generation = vanilla.map(|v| shader::detect_gen(|p| v.has_prefix(p))).unwrap_or(Gen::None);
        // 그 jar 의 셰이더가 쓰는 #version (후처리 blit 기준)
        self.glsl = ["assets/minecraft/shaders/post/blit.fsh", "assets/minecraft/shaders/program/blit.fsh", "assets/minecraft/shaders/core/position.vsh"]
            .iter()
            .find_map(|p| read_disk(None, vanilla, p).and_then(|s| shader::glsl_version(&s)))
            .unwrap_or(150);
        self.vanilla_set = vanilla.map(|v| v.list("assets/", "").into_iter().filter(|f| shader::is_shader_file(f)).collect()).unwrap_or_default();
        self.pack_set = pack.map(|p| shader::pack_files(&p.root).into_iter().collect()).unwrap_or_default();
        let mut all: Vec<String> = self.vanilla_set.union(&self.pack_set).cloned().collect();
        for b in &self.tabs {
            if !all.contains(&b.rel) {
                all.push(b.rel.clone());
            }
        }
        all.sort();
        self.files = all;
        self.users_cache = None;
        self.issues_for = None;
    }

    fn dialect(&self) -> Dialect {
        Dialect { glsl: self.glsl, generation: self.generation }
    }

    fn open(&mut self, pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) {
        self.scroll_tab = true;
        self.open_dirs.insert(folder_of(rel));
        if let Some(i) = self.tabs.iter().position(|b| b.rel == rel) {
            self.active = Some(i);
            return;
        }
        let text = read_disk(pack, vanilla, rel).unwrap_or_default();
        let buf = Buffer { rel: rel.to_string(), saved: text.clone(), text, pinned: false };
        // 고치지 않은 미리 보기 탭이 있으면 그 자리를 바꾼다
        match self.tabs.iter().position(|b| !b.pinned && !b.dirty()) {
            Some(i) => {
                self.tabs[i] = buf;
                self.active = Some(i);
            }
            None => {
                self.tabs.push(buf);
                self.active = Some(self.tabs.len() - 1);
            }
        }
        self.mode = 0;
    }

    /// 화면 점검용: 파일 여러 개를 열어 둔다 (마지막 파일만 미리 보기 탭)
    /// 팩에 반영하지 않은 탭 수
    pub fn dirty_count(&self) -> usize {
        self.tabs.iter().filter(|b| b.dirty()).count()
    }

    pub fn open_for_check(&mut self, vanilla: Option<&Vanilla>, rels: &[&str]) {
        self.ensure(None, vanilla);
        for (i, r) in rels.iter().enumerate() {
            self.open(None, vanilla, r);
            if i + 1 < rels.len() {
                self.pin(r);
            }
        }
    }

    /// 탭을 고정한다 (미리 보기 탭이 아니게)
    fn pin(&mut self, rel: &str) {
        if let Some(b) = self.tabs.iter_mut().find(|b| b.rel == rel) {
            b.pinned = true;
        }
    }

    /// 새 파일(아직 팩에 없음)을 탭으로 연다
    fn open_new(&mut self, rel: &str, text: String) {
        if let Some(i) = self.tabs.iter().position(|b| b.rel == rel) {
            self.tabs[i].text = text;
            self.active = Some(i);
        } else {
            self.tabs.push(Buffer { rel: rel.to_string(), saved: String::new(), text, pinned: true });
            self.active = Some(self.tabs.len() - 1);
        }
        self.scroll_tab = true;
        if !self.files.contains(&rel.to_string()) {
            self.files.push(rel.to_string());
            self.files.sort();
        }
        self.mode = 0;
    }

    fn save_buffer(&mut self, pack: Option<&Pack>, i: usize) -> Result<String, String> {
        let pack = pack.ok_or("열린 팩이 없습니다. 팩을 먼저 열거나 만들어 주세요.")?;
        let b = &self.tabs[i];
        pack.write(&b.rel, b.text.as_bytes())?;
        let rel = b.rel.clone();
        self.tabs[i].saved = self.tabs[i].text.clone();
        self.pack_set.insert(rel.clone());
        self.note(format!("팩에 반영: {}", shader::display_id(&rel)));
        Ok(rel)
    }

    /// 팩을 고치기 전에 셰이더 파일을 자동 백업한다
    fn auto_backup(&mut self, pack: &Pack) -> Option<PathBuf> {
        if shader::pack_files(&pack.root).is_empty() {
            return None;
        }
        let name = format!("auto-{}.zip", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        let out = shader::backup_dir().join(name);
        shader::backup_zip(&pack.root, &out).ok().map(|_| out)
    }

    // ───────────────────────── 전체 화면 ─────────────────────────

    pub fn ui(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>, ver_label: &str) -> Status {
        self.ensure(pack, vanilla);
        self.ver_label = ver_label.to_string();
        let mut status: Status = None;
        // 머리글 한 줄: 화면 고르기 + 버전, 오른쪽에 반영 · 검사·백업 메뉴
        ui.horizontal(|ui| {
            theme::segmented(ui, &mut self.mode, &MODES);
            ui.add_space(theme::SPACE_4);
            theme::chip(ui, &format!("Java {ver_label} · GLSL {}", self.glsl), theme::CYAN).on_hover_text(self.gen_label());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(s) = self.top_buttons(ui, pack, vanilla) {
                    status = Some(s);
                }
            });
        });
        // Ctrl+S: 현재 파일을 팩에 반영 (VS Code 의 저장)
        if self.mode == 0 && pack.is_some() && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            if let Some(s) = self.save_current(pack) {
                status = Some(s);
            }
        }
        ui.add_space(theme::SPACE_2);
        if self.generation == Gen::None {
            theme::muted(ui, "이 게임 버전(jar)에는 셰이더가 없습니다. 후처리는 1.8 부터, 코어 셰이더는 1.17 부터 쓸 수 있습니다. 시작 화면에서 다른 버전을 고르거나 내려받아 주세요.");
            return status;
        }
        let s = match self.mode {
            0 => self.ui_code(ui, pack, vanilla),
            1 => self.ui_stack(ui, pack, vanilla),
            _ => self.ui_graph(ui, pack, vanilla),
        };
        s.or(status)
    }

    fn gen_label(&self) -> &'static str {
        match self.generation {
            Gen::None => "셰이더 없음 (1.7 이하)",
            Gen::PostOnly => "후처리만 (1.8–1.16)",
            Gen::Legacy => "코어 + 후처리 체인 (1.17–1.21.1)",
            Gen::Effect => "코어 + 후처리 효과 (1.21.2+)",
        }
    }

    /// 오른쪽부터 그린다: ⋯(검사·백업) 메뉴, 모두 반영, 현재 파일 반영
    fn top_buttons(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>) -> Status {
        let mut status = None;
        ui.spacing_mut().interact_size.y = 27.0;
        ui.menu_button(RichText::new("  ⋯  ").font(theme::font_label()), |ui| {
            ui.spacing_mut().interact_size.y = 28.0;
            ui.set_min_width(220.0);
            if ui.button("코드·참조 검사").on_hover_text("팩 파일과 열린 파일을 모두 컴파일하고 참조를 확인합니다").clicked() {
                status = Some(self.check_all(pack, vanilla));
                ui.close();
            }
            ui.separator();
            ui.add_enabled_ui(pack.is_some(), |ui| {
                if ui.button("백업 저장…").clicked() {
                    status = self.backup_save(pack);
                    ui.close();
                }
                if ui.button("백업 불러오기…").clicked() {
                    status = self.backup_load(pack, vanilla);
                    ui.close();
                }
            });
        })
        .response
        .on_hover_text("검사 · 백업");
        let dirty = self.tabs.iter().filter(|b| b.dirty()).count();
        ui.add_enabled_ui(pack.is_some() && dirty > 0, |ui| {
            if theme::mini_button(ui, &format!("모두 반영 ({dirty})"), false).on_hover_text("열린 파일의 수정을 모두 팩에 저장합니다").clicked() {
                status = Some(self.save_all(pack));
            }
        });
        let cur_dirty = self.active.and_then(|i| self.tabs.get(i)).is_some_and(|b| b.dirty());
        ui.add_enabled_ui(pack.is_some() && cur_dirty, |ui| {
            let why = if pack.is_none() { "팩을 먼저 열거나 만드십시오" } else { "수정한 내용이 없습니다" };
            if theme::mini_button(ui, "현재 파일 반영", cur_dirty).on_hover_text("Ctrl+S").on_disabled_hover_text(why).clicked() {
                status = self.save_current(pack);
            }
        });
        status
    }

    fn save_current(&mut self, pack: Option<&Pack>) -> Status {
        let (i, p) = (self.active?, pack?);
        if !self.tabs.get(i)?.dirty() {
            return None;
        }
        self.auto_backup(p);
        Some(match self.save_buffer(pack, i) {
            Ok(rel) => (format!("{} 을(를) 팩에 반영했습니다.", shader::display_id(&rel)), false),
            Err(e) => (format!("오류: {e}"), true),
        })
    }

    fn save_all(&mut self, pack: Option<&Pack>) -> (String, bool) {
        let mut n = 0;
        let mut err = None;
        if let Some(p) = pack {
            self.auto_backup(p);
        }
        for i in 0..self.tabs.len() {
            if self.tabs[i].dirty() {
                match self.save_buffer(pack, i) {
                    Ok(_) => n += 1,
                    Err(e) => err = Some(e),
                }
            }
        }
        match err {
            Some(e) => (format!("오류: {e}"), true),
            None => (format!("셰이더 파일 {n}개를 팩에 반영했습니다."), false),
        }
    }

    fn backup_load(&mut self, pack: Option<&Pack>, vanilla: Option<&Vanilla>) -> Status {
        let p = pack?;
        let f = rfd::FileDialog::new().add_filter("백업 zip", &["zip"]).set_directory(shader::backup_dir()).pick_file()?;
        let before = self.auto_backup(p);
        Some(match shader::restore_zip(&p.root, &f) {
            Ok(n) => {
                self.note(format!("백업 불러오기: {} ({n}개)", f.display()));
                // 열린 탭은 되돌린 내용으로 다시 읽는다
                for b in &mut self.tabs {
                    if let Some(t) = read_disk(Some(p), vanilla, &b.rel) {
                        b.text = t.clone();
                        b.saved = t;
                    }
                }
                self.key = None;
                let tail = before.map(|b| format!(" 덮어쓰기 전 상태는 {} 에 보관했습니다.", b.display())).unwrap_or_default();
                (format!("백업에서 셰이더 파일 {n}개를 되돌렸습니다.{tail}"), false)
            }
            Err(e) => (format!("오류: {e}"), true),
        })
    }

    fn backup_save(&mut self, pack: Option<&Pack>) -> Status {
        let p = pack?;
        let name = format!("shaders-{}.zip", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        let dir = shader::backup_dir();
        let _ = std::fs::create_dir_all(&dir);
        let out = rfd::FileDialog::new().add_filter("zip", &["zip"]).set_directory(&dir).set_file_name(&name).save_file()?;
        Some(match shader::backup_zip(&p.root, &out) {
            Ok(n) => {
                self.note(format!("백업 저장: {} ({n}개)", out.display()));
                (format!("팩의 셰이더 파일 {n}개를 {} 에 백업했습니다.", out.display()), false)
            }
            Err(e) => (format!("오류: {e}"), true),
        })
    }

    fn check_all(&mut self, pack: Option<&Pack>, vanilla: Option<&Vanilla>) -> (String, bool) {
        let targets: Vec<String> = self.files.iter().filter(|f| self.pack_set.contains(*f) || self.tabs.iter().any(|b| &b.rel == *f)).cloned().collect();
        let mut all = Vec::new();
        for f in &targets {
            all.extend(self.check_file(pack, vanilla, f));
        }
        let errors = all.iter().filter(|i| i.error).count();
        self.note(format!("코드·참조 검사: 파일 {}개, 오류 {errors}개", targets.len()));
        let msg = (format!("파일 {}개를 검사했습니다: 오류 {errors}개, 경고 {}개.", targets.len(), all.len() - errors), errors > 0);
        self.all_issues = Some(all);
        self.right_tab = 4;
        self.panel_open = true;
        self.mode = 0;
        msg
    }

    /// 파일 하나 검사 (열린 탭의 고친 내용 기준)
    fn check_file(&self, pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) -> Vec<Issue> {
        let Some(src) = self.read_src(pack, vanilla, rel) else { return Vec::new() };
        let read = |r: &str| self.read_src(pack, vanilla, r);
        let kind = Kind::of(rel);
        if kind.is_glsl() {
            let pair = shader::find_pair(rel, &self.files, &read).and_then(|p| read(&p).map(|s| (p, s)));
            let vanilla_ver = read_disk(None, vanilla, rel).and_then(|s| shader::glsl_version(&s)).or(Some(self.glsl));
            let defs = self.defines.get(rel).cloned().unwrap_or_default();
            shader::check_glsl(rel, &src, &read, &defs, pair.as_ref().map(|(p, s)| (p.as_str(), s.as_str())), vanilla_ver)
        } else {
            shader::check_json(rel, &src, &|r| self.exists(pack, vanilla, r), &read)
        }
    }

    // ───────────────────────── 코드 편집 ─────────────────────────

    /// VS Code 배치: 왼쪽 탐색기 · 가운데 편집기 · 아래 패널(문제·연결 등) · 맨 아래 상태 표시줄
    fn ui_code(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>) -> Status {
        let mut status = None;
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::J)) {
            self.panel_open = !self.panel_open;
        }
        let full = ui.available_rect_before_wrap();
        let left_w = 250.0;
        let bar_h = 24.0;
        let panel_h = if self.panel_open { (full.height() * 0.32).clamp(150.0, 260.0) } else { 0.0 };
        let body = Rect::from_min_max(full.min, pos2(full.max.x, full.max.y - bar_h));
        let left = Rect::from_min_size(body.min, vec2(left_w, body.height()));
        let panel = Rect::from_min_max(pos2(left.max.x + 1.0, body.max.y - panel_h), body.max);
        let mid = Rect::from_min_max(pos2(left.max.x + 1.0, body.min.y), pos2(body.max.x, panel.min.y));
        let bar = Rect::from_min_max(pos2(full.min.x, body.max.y), full.max);
        let p = ui.painter();
        p.rect_filled(left, 0.0, theme::SURFACE_1);
        p.line_segment([left.right_top(), left.right_bottom()], egui::Stroke::new(1.0, theme::LINE));
        ui.scope_builder(egui::UiBuilder::new().max_rect(left.shrink2(vec2(8.0, 6.0))), |ui| {
            if let Some(s) = self.explorer(ui, pack, vanilla) {
                status = Some(s);
            }
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(mid.shrink2(vec2(8.0, 0.0))), |ui| {
            if let Some(s) = self.editor(ui, pack, vanilla) {
                status = Some(s);
            }
        });
        if self.panel_open {
            ui.painter().line_segment([panel.left_top(), panel.right_top()], egui::Stroke::new(1.0, theme::LINE_STRONG));
            ui.scope_builder(egui::UiBuilder::new().max_rect(panel.shrink2(vec2(8.0, 4.0))), |ui| self.bottom_panel(ui, pack, vanilla));
        }
        self.status_bar(ui, bar);
        ui.allocate_rect(full, Sense::hover());
        status
    }

    /// VS Code 식 탐색기: 폴더 트리, 파일 오른쪽에 상태 글자 (M 팩에서 수정 · U 팩 새 파일 · ● 반영 안 됨 · N 아직 팩에 없음)
    fn explorer(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>) -> Status {
        let mut status = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new("탐색기").font(theme::font_small()).color(theme::INK_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if theme::mini_button(ui, "+", self.new_open).on_hover_text("새 파일 · 가져오기").clicked() {
                    self.new_open = !self.new_open;
                }
                if theme::mini_button(ui, "팩", self.only_pack).on_hover_text("팩에 있는 파일과 수정 중인 파일만 보기").clicked() {
                    self.only_pack = !self.only_pack;
                }
                if theme::mini_button(ui, "접기", false).on_hover_text("폴더 모두 접기").clicked() {
                    self.open_dirs.clear();
                }
            });
        });
        theme::field(ui, &mut self.search, ui.available_width(), false).on_hover_text("파일 이름·경로 검색 (예: blur, .fsh)");
        if self.new_open {
            ui.add_space(theme::SPACE_1);
            if let Some(s) = self.new_file_ui(ui, pack) {
                status = Some(s);
            }
            ui.separator();
        }
        let q = self.search.trim().to_lowercase();
        let mut tree: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for f in &self.files {
            if (q.is_empty() || f.to_lowercase().contains(&q)) && (!self.only_pack || self.pack_set.contains(f) || self.tabs.iter().any(|b| &b.rel == f && b.dirty())) {
                tree.entry(folder_of(f)).or_default().push(f.clone());
            }
        }
        // 찾는 중이면 폴더를 모두 펼친다
        let expand_all = !q.is_empty() || self.only_pack;
        let mut to_open = None;
        let mut toggle = None;
        ui.add_space(theme::SPACE_1);
        egui::ScrollArea::vertical().id_salt("shader_files").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if tree.is_empty() {
                theme::muted(ui, "맞는 파일이 없습니다.");
            }
            let active_rel = self.active.and_then(|i| self.tabs.get(i)).map(|b| b.rel.clone());
            let w = ui.available_width();
            for (dir, files) in &tree {
                let open = expand_all || self.open_dirs.contains(dir);
                let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
                let p = ui.painter();
                if resp.hovered() {
                    p.rect_filled(r, 0.0, theme::SURFACE_2);
                }
                p.text(pos2(r.min.x + 4.0, r.center().y), egui::Align2::LEFT_CENTER, if open { "▾" } else { "▸" }, theme::font_small(), theme::INK_MUTED);
                p.with_clip_rect(r.shrink2(vec2(0.0, 1.0))).text(pos2(r.min.x + 18.0, r.center().y), egui::Align2::LEFT_CENTER, dir, theme::font_small(), theme::INK);
                p.text(pos2(r.max.x - 6.0, r.center().y), egui::Align2::RIGHT_CENTER, files.len().to_string(), theme::font_small(), theme::INK_MUTED);
                if resp.clicked() {
                    toggle = Some(dir.clone());
                }
                if !open {
                    continue;
                }
                for f in files {
                    let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
                    let on = active_rel.as_deref() == Some(f.as_str());
                    let p = ui.painter();
                    if on {
                        p.rect_filled(r, 0.0, theme::SURFACE_DEEP);
                        p.rect_filled(Rect::from_min_size(r.min, vec2(2.0, r.height())), 0.0, theme::ACCENT_TEXT);
                    } else if resp.hovered() {
                        p.rect_filled(r, 0.0, theme::SURFACE_2);
                    }
                    let (icon, icon_c) = kind_icon(f);
                    p.text(pos2(r.min.x + 22.0, r.center().y), egui::Align2::LEFT_CENTER, icon, egui::FontId::monospace(11.0), icon_c);
                    let name = f.rsplit('/').next().unwrap_or(f);
                    let (mark, mark_c, state) = if self.tabs.iter().any(|b| &b.rel == f && b.dirty()) {
                        ("●", theme::GOLD, "수정 중 (팩에 반영 안 됨)")
                    } else if self.pack_set.contains(f) {
                        if self.vanilla_set.contains(f) { ("M", theme::ACCENT_TEXT, "팩에서 수정함") } else { ("U", theme::ACCENT_TEXT, "팩에 새로 만든 파일") }
                    } else if self.vanilla_set.contains(f) {
                        ("", theme::INK_MUTED, "게임 원본")
                    } else {
                        ("N", theme::GOLD, "새 파일 (아직 팩에 없음)")
                    };
                    let name_c = if mark.is_empty() { theme::INK } else { mark_c };
                    p.with_clip_rect(Rect::from_min_max(r.min, pos2(r.max.x - 20.0, r.max.y))).text(pos2(r.min.x + 40.0, r.center().y), egui::Align2::LEFT_CENTER, name, theme::font_small(), name_c);
                    p.text(pos2(r.max.x - 6.0, r.center().y), egui::Align2::RIGHT_CENTER, mark, theme::font_small(), mark_c);
                    let resp = resp.on_hover_text(format!("{}\n{} · {state}", shader::display_id(f), Kind::of(f).label()));
                    if resp.clicked() || resp.double_clicked() {
                        to_open = Some((f.clone(), resp.double_clicked()));
                    }
                }
            }
        });
        if let Some(d) = toggle {
            if !self.open_dirs.remove(&d) {
                self.open_dirs.insert(d);
            }
        }
        if let Some((f, pin)) = to_open {
            self.open(pack, vanilla, &f);
            if pin {
                self.pin(&f);
            }
        }
        status
    }

    /// 새로 만들 수 있는 파일 종류: (이름, 종류, 폴더)
    fn new_kinds(&self) -> Vec<(&'static str, Kind, &'static str)> {
        let mut v = Vec::new();
        match self.generation {
            Gen::Effect => {
                v.push(("후처리 효과 (.json)", Kind::Effect, "post_effect"));
                v.push(("후처리 프래그먼트", Kind::Fragment, "shaders/post"));
                v.push(("후처리 버텍스", Kind::Vertex, "shaders/post"));
            }
            Gen::Legacy | Gen::PostOnly => {
                v.push(("후처리 체인 (.json)", Kind::Chain, "shaders/post"));
                v.push(("후처리 프로그램 (.json)", Kind::Program, "shaders/program"));
                v.push(("후처리 프래그먼트", Kind::Fragment, "shaders/program"));
                v.push(("후처리 버텍스", Kind::Vertex, "shaders/program"));
            }
            Gen::None => {}
        }
        if matches!(self.generation, Gen::Legacy | Gen::Effect) {
            v.push(("코어 프래그먼트", Kind::Fragment, "shaders/core"));
            v.push(("코어 버텍스", Kind::Vertex, "shaders/core"));
            v.push(("공통 코드 (.glsl)", Kind::Include, "shaders/include"));
        }
        v
    }

    fn new_file_ui(&mut self, ui: &mut Ui, pack: Option<&Pack>) -> Status {
        let kinds = self.new_kinds();
        if kinds.is_empty() {
            return None;
        }
        self.new_kind = self.new_kind.min(kinds.len() - 1);
        let names: Vec<String> = kinds.iter().map(|k| k.0.to_string()).collect();
        if let Some(i) = theme::dropdown(ui, "shader_new_kind", &names[self.new_kind], ui.available_width() - 4.0, &names, Some(self.new_kind)) {
            self.new_kind = i;
        }
        ui.horizontal(|ui| {
            ui.label("이름");
            theme::field(ui, &mut self.new_name, ui.available_width() - 4.0, true);
        });
        let (label, kind, dir) = kinds[self.new_kind];
        let name = postfx::sanitize(&self.new_name);
        let ext = match kind {
            Kind::Vertex => "vsh",
            Kind::Fragment => "fsh",
            Kind::Include => "glsl",
            _ => "json",
        };
        let rel = format!("assets/minecraft/{dir}/{name}.{ext}");
        let mut status = None;
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!name.is_empty(), |ui| {
                if theme::block_button(ui, "만들기", theme::Kind::On, None).clicked() {
                    let frag_id = match kind {
                        Kind::Effect => format!("minecraft:post/{name}"),
                        _ => name.clone(),
                    };
                    self.open_new(&rel, shader::template(kind, self.glsl, self.generation, &frag_id));
                    self.note(format!("새 파일: {}", shader::display_id(&rel)));
                    status = Some((format!("{label} {} 을(를) 만들었습니다. '현재 파일 반영'을 누르면 팩에 저장됩니다.", shader::display_id(&rel)), false));
                }
                if theme::block_button(ui, "가져오기…", theme::Kind::Normal, None).on_hover_text("PC 의 파일 내용을 이 이름으로 가져옵니다").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("셰이더", &[ext]).pick_file() {
                        match std::fs::read_to_string(&f) {
                            Ok(t) => {
                                self.open_new(&rel, t);
                                self.note(format!("가져오기: {} → {}", f.display(), shader::display_id(&rel)));
                                status = Some((format!("{} 을(를) 가져왔습니다.", f.display()), false));
                            }
                            Err(e) => status = Some((format!("오류: {e}"), true)),
                        }
                    }
                }
            });
        });
        let _ = pack;
        theme::muted(ui, shader::display_id(&rel));
        status
    }

    fn editor(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>) -> Status {
        let mut status = None;
        // 탭 줄 (VS Code 처럼 한 줄, 넘치면 가로 스크롤)
        if let Some(i) = self.tab_strip(ui) {
            let b = &self.tabs[i];
            if b.dirty() && self.close_confirm.as_deref() != Some(b.rel.as_str()) {
                self.close_confirm = Some(b.rel.clone());
                status = Some((format!("{} 에 팩에 반영하지 않은 수정이 있습니다. 닫기를 한 번 더 누르면 수정을 버리고 닫습니다.", shader::display_id(&b.rel)), true));
            } else {
                self.close_confirm = None;
                self.tabs.remove(i);
                self.active = match self.active {
                    _ if self.tabs.is_empty() => None,
                    Some(a) if a > i => Some(a - 1),
                    Some(a) => Some(a.min(self.tabs.len() - 1)),
                    None => None,
                };
            }
        }
        let Some(ai) = self.active.filter(|i| *i < self.tabs.len()) else {
            ui.add_space(theme::SPACE_6);
            theme::muted(ui, "왼쪽 목록에서 파일을 고르면 여기서 편집합니다. 수정한 내용은 '현재 파일 반영'을 눌러야 팩에 저장됩니다.");
            return None;
        };
        let rel = self.tabs[ai].rel.clone();
        // 이동 경로 (VS Code 처럼 › 로 나눔) + 오른쪽에 편집 도구
        let id = egui::Id::unique(("shader_code", rel.as_str()));
        ui.horizontal(|ui| {
            ui.label(RichText::new(shader::display_id(&rel).replace([':', '/'], "  ›  ")).font(theme::font_small()).color(theme::INK_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let orig = read_disk(None, vanilla, &rel);
                ui.spacing_mut().interact_size.y = 27.0;
                ui.menu_button(RichText::new(" ⋯ ").font(theme::font_label()), |ui| {
                    ui.spacing_mut().interact_size.y = 28.0;
                    ui.set_min_width(240.0);
                    if ui.add_enabled(orig.is_some(), egui::Button::new("게임 원본으로 되돌리기")).on_hover_text("편집기 내용을 게임 원본으로 바꿉니다 (반영 전까지 팩은 그대로)").clicked() {
                        if let Some(o) = orig.clone() {
                            self.tabs[ai].text = o;
                            self.note(format!("게임 원본으로 되돌림: {}", shader::display_id(&rel)));
                        }
                        ui.close();
                    }
                    if ui.add_enabled(self.pack_set.contains(&rel), egui::Button::new("팩에서 수정 제거")).on_hover_text("팩의 이 파일을 지워 게임 원본을 쓰게 합니다 (지우기 전에 자동 백업)").clicked() {
                        if let Some(p) = pack {
                            let backup = self.auto_backup(p);
                            p.remove(&rel);
                            self.pack_set.remove(&rel);
                            let back = read_disk(None, vanilla, &rel).unwrap_or_default();
                            self.tabs[ai].text = back.clone();
                            self.tabs[ai].saved = back;
                            if !self.vanilla_set.contains(&rel) {
                                self.files.retain(|f| f != &rel);
                            }
                            self.note(format!("팩에서 제거: {}", shader::display_id(&rel)));
                            let tail = backup.map(|b| format!(" (백업: {})", b.display())).unwrap_or_default();
                            status = Some((format!("팩에서 {} 을(를) 지웠습니다.{tail}", shader::display_id(&rel)), false));
                        }
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("다른 위치에 파일로 저장…").clicked() {
                        let name = rel.rsplit('/').next().unwrap_or("shader.txt").to_string();
                        if let Some(out) = rfd::FileDialog::new().set_file_name(&name).save_file() {
                            status = Some(match std::fs::write(&out, &self.tabs[ai].text) {
                                Ok(()) => (format!("{} 에 저장했습니다.", out.display()), false),
                                Err(e) => (format!("오류: {e}"), true),
                            });
                        }
                        ui.close();
                    }
                })
                .response
                .on_hover_text("되돌리기 · 팩에서 제거 · 파일로 저장");
                let mut st = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                let cur = (st.cursor.char_range().unwrap_or_default(), self.tabs[ai].text.clone());
                let mut undoer = st.undoer();
                ui.add_enabled_ui(undoer.has_redo(&cur), |ui| {
                    if theme::mini_button(ui, "↷", false).on_hover_text("다시 (Ctrl+Y)").clicked() {
                        if let Some((r, t)) = undoer.redo(&cur).cloned() {
                            self.tabs[ai].text = t;
                            st.cursor.set_char_range(Some(r));
                            st.set_undoer(undoer.clone());
                            st.clone().store(ui.ctx(), id);
                        }
                    }
                });
                ui.add_enabled_ui(undoer.has_undo(&cur), |ui| {
                    if theme::mini_button(ui, "↶", false).on_hover_text("되돌리기 (Ctrl+Z)").clicked() {
                        if let Some((r, t)) = undoer.undo(&cur).cloned() {
                            self.tabs[ai].text = t;
                            st.cursor.set_char_range(Some(r));
                            st.set_undoer(undoer.clone());
                            st.store(ui.ctx(), id);
                        }
                    }
                });
                if theme::mini_button(ui, "찾기", self.show_find).on_hover_text("찾기·바꾸기 (Ctrl+F)").clicked() {
                    self.show_find = !self.show_find;
                }
            });
        });
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
            self.show_find = true;
        }
        if self.show_find {
            self.find_bar(ui, ai, id);
        }
        // 검사: 입력이 0.4초 멈추면 다시 한다
        let now = ui.input(|i| i.time);
        let defs = self.defines.get(&rel).cloned().unwrap_or_default();
        let stale = self.issues_for.as_ref().is_none_or(|(r, t, d)| r != &rel || t != &self.tabs[ai].text || d != &defs);
        if stale && now - self.last_edit > 0.4 {
            self.issues = self.check_file(pack, vanilla, &rel);
            self.issues_for = Some((rel.clone(), self.tabs[ai].text.clone(), defs));
        } else if stale {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(450));
        }
        let error_lines: HashMap<usize, bool> = self.issues.iter().filter(|i| i.rel == rel).filter_map(|i| i.line.map(|l| (l, i.error))).fold(HashMap::new(), |mut m, (l, e)| {
            let v = m.entry(l).or_insert(false);
            *v |= e;
            m
        });
        let is_json = !Kind::of(&rel).is_glsl();
        let find = if self.show_find { self.find.clone() } else { String::new() };
        // 편집기 + 줄 번호 + 오른쪽 정보 줄 (VS Code 의 스크롤 막대 표시)
        let edit_h = (ui.available_height() - 10.0).max(120.0);
        let mut cursor_line = (1, 1);
        let mut changed = false;
        let guides = indent_guides(&self.tabs[ai].text);
        let modified = changed_lines(&self.tabs[ai].saved, &self.tabs[ai].text);
        let find_lines: Vec<usize> = if find.is_empty() { Vec::new() } else { self.tabs[ai].text.split('\n').enumerate().filter(|(_, l)| l.contains(find.as_str())).map(|(i, _)| i).collect() };
        let line_count = guides.len();
        let jump_offset = self.ruler_jump.take();
        let ruler_w = 14.0;
        let mut view = None;
        let mut ruler_target = None;
        let frame = egui::Frame::new().fill(theme::SURFACE_0).stroke(egui::Stroke::new(1.0, theme::LINE_STRONG)).inner_margin(4);
        frame.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let code_w = (ui.available_width() - ruler_w - ui.spacing().item_spacing.x).max(100.0);
                ui.allocate_ui_with_layout(vec2(code_w, edit_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    let mut sa = egui::ScrollArea::vertical()
                        .id_salt(("shader_scroll", rel.as_str()))
                        .max_height(edit_h)
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
                    if let Some(y) = jump_offset {
                        sa = sa.vertical_scroll_offset(y);
                    }
                    let o = sa.show(ui, |ui| {
                        egui::ScrollArea::horizontal().id_salt(("shader_hscroll", rel.as_str())).auto_shrink([false, true]).show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                let gutter_w = 44.0;
                                let (gutter, _) = ui.allocate_exact_size(vec2(gutter_w, 10.0), Sense::hover());
                                let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                                    let mut job = highlight(buf.as_str(), is_json, &error_lines, &find);
                                    job.wrap.max_width = wrap;
                                    ui.fonts_mut(|f| f.layout_job(job))
                                };
                                let out = egui::TextEdit::multiline(&mut self.tabs[ai].text)
                                    .id(id)
                                    .code_editor()
                                    .lock_focus(true)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(30)
                                    .frame(egui::Frame::NONE)
                                    .layouter(&mut layouter)
                                    .show(ui);
                                changed = out.response.changed();
                                // 줄마다 화면 위치 (자동 줄바꿈이 없어 보통 한 줄 = 한 행)
                                let mut rows: Vec<(f32, f32)> = Vec::new();
                                let mut new_para = true;
                                for row in &out.galley.rows {
                                    if new_para {
                                        rows.push((row.min_y(), row.max_y()));
                                    } else if let Some(last) = rows.last_mut() {
                                        last.1 = row.max_y();
                                    }
                                    new_para = row.ends_with_newline;
                                }
                                let p = ui.painter();
                                let space_w = p.layout_no_wrap(" ".repeat(10), theme::font_code(), theme::INK).size().x / 10.0;
                                for (i, (t, b)) in rows.iter().enumerate() {
                                    let (top, bottom) = (out.galley_pos.y + t, out.galley_pos.y + b);
                                    // 줄 번호
                                    let c = match error_lines.get(&i) {
                                        Some(true) => theme::DANGER,
                                        Some(false) => theme::GOLD,
                                        None => theme::INK_MUTED,
                                    };
                                    p.text(pos2(gutter.min.x + gutter_w - 8.0, top), egui::Align2::RIGHT_TOP, (i + 1).to_string(), theme::font_code(), c);
                                    // 반영 전과 달라진 줄: 줄 번호 옆 초록 막대
                                    if modified.get(i).copied().unwrap_or(false) {
                                        p.rect_filled(Rect::from_min_max(pos2(gutter.max.x - 4.0, top), pos2(gutter.max.x - 1.0, bottom)), 0.0, theme::ACCENT_TEXT);
                                    }
                                    // 들여쓰기 안내선 (4칸마다)
                                    for k in 0..guides.get(i).copied().unwrap_or(0) {
                                        let x = (out.galley_pos.x + k as f32 * 4.0 * space_w).round() + 0.5;
                                        p.line_segment([pos2(x, top), pos2(x, bottom)], egui::Stroke::new(1.0, INDENT_GUIDE));
                                    }
                                }
                                if let Some(r) = out.cursor_range {
                                    let idx = r.primary.index;
                                    let before: String = self.tabs[ai].text.chars().take(idx.0).collect();
                                    let l = before.matches('\n').count() + 1;
                                    let col = before.rsplit('\n').next().map(|s| s.chars().count()).unwrap_or(0) + 1;
                                    cursor_line = (l, col);
                                }
                                // 오류 줄로 이동
                                if let Some(target) = self.pending_jump.take() {
                                    let text = &self.tabs[ai].text;
                                    let idx: usize = text.split('\n').take(target).map(|l| l.chars().count() + 1).sum();
                                    let mut st = out.state.clone();
                                    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(idx))));
                                    st.store(ui.ctx(), id);
                                    ui.memory_mut(|m| m.request_focus(id));
                                    let pos = out.galley.pos_from_cursor(egui::text::CCursor::new(idx));
                                    let rect = pos.translate(out.galley_pos.to_vec2()).expand(40.0);
                                    ui.scroll_to_rect(rect, Some(egui::Align::Center));
                                }
                            });
                        });
                    });
                    view = Some((o.state.clamped_offset().y, o.content_size.y, o.inner_rect.height()));
                });
                let (ruler, resp) = ui.allocate_exact_size(vec2(ruler_w, edit_h), Sense::click_and_drag());
                if let Some(v) = view {
                    let marks = RulerMarks { lines: line_count, errors: &error_lines, finds: &find_lines, modified: &modified, cursor: cursor_line.0.saturating_sub(1) };
                    ruler_target = overview_ruler(ui, ruler, &resp, v, &marks);
                }
            });
        });
        if let Some(y) = ruler_target {
            self.ruler_jump = Some(y);
            ui.ctx().request_repaint();
        }
        if changed {
            self.last_edit = now;
            self.tabs[ai].pinned = true;
        }
        self.cursor = cursor_line;
        status
    }

    /// VS Code 식 탭 줄. 닫기를 누른 탭 번호를 돌려준다.
    /// 활성 탭은 편집기와 같은 바탕 + 위쪽 강조선, 닫기(×)는 활성·마우스 올린 탭에만, 반영 안 된 탭은 ● 표시.
    /// 가운데 단추로 닫고, 두 번 누르면 미리 보기 탭을 고정한다.
    fn tab_strip(&mut self, ui: &mut Ui) -> Option<usize> {
        let h = 34.0;
        let mut close = None;
        let mut activate = None;
        let mut pin = None;
        let strip = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
        ui.painter().rect_filled(strip, 0.0, theme::SURFACE_1);
        ui.painter().line_segment([strip.left_bottom(), strip.right_bottom()], egui::Stroke::new(1.0, theme::LINE));
        let scroll_to = std::mem::take(&mut self.scroll_tab);
        egui::ScrollArea::horizontal()
            .id_salt("shader_tabs")
            .max_height(h)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (i, b) in self.tabs.iter().enumerate() {
                        let name = b.rel.rsplit('/').next().unwrap_or(&b.rel).to_string();
                        let active = self.active == Some(i);
                        let mut job = egui::text::LayoutJob::default();
                        job.append(&name, 0.0, egui::TextFormat { font_id: egui::FontId::proportional(13.0), color: if active { theme::INK } else { theme::INK_MUTED }, italics: !b.pinned, ..Default::default() });
                        let galley = ui.painter().layout_job(job);
                        let (icon, icon_c) = kind_icon(&b.rel);
                        let w = 12.0 + 16.0 + galley.size().x + 8.0 + 20.0 + 6.0;
                        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                        let close_r = Rect::from_center_size(pos2(r.max.x - 16.0, r.center().y), vec2(20.0, 20.0));
                        let close_resp = ui.interact(close_r, egui::Id::unique(("tab_close", i)), Sense::click());
                        let hovered = resp.hovered() || close_resp.hovered();
                        let p = ui.painter();
                        let bg = if active { theme::SURFACE_0 } else if hovered { theme::SURFACE_2 } else { theme::SURFACE_1 };
                        p.rect_filled(r, 0.0, bg);
                        if active {
                            p.rect_filled(Rect::from_min_size(r.min, vec2(w, 2.0)), 0.0, theme::ACCENT_TEXT);
                        }
                        p.line_segment([r.right_top(), r.right_bottom()], egui::Stroke::new(1.0, theme::LINE));
                        p.text(pos2(r.min.x + 12.0, r.center().y), egui::Align2::LEFT_CENTER, icon, egui::FontId::monospace(11.0), icon_c);
                        p.galley(pos2(r.min.x + 28.0, r.center().y - galley.size().y / 2.0), galley, theme::INK);
                        // 닫기 칸: 반영 안 됐으면 ●, 마우스를 올리면 ×
                        if close_resp.hovered() {
                            theme::notched_fill(p, close_r, theme::NOTCH_SM, theme::SURFACE_3);
                        }
                        if b.dirty() && !close_resp.hovered() {
                            p.circle_filled(close_r.center(), 4.0, if active { theme::INK } else { theme::INK_MUTED });
                        } else if active || hovered {
                            p.text(close_r.center(), egui::Align2::CENTER_CENTER, "×", egui::FontId::proportional(15.0), if close_resp.hovered() { theme::INK } else { theme::INK_MUTED });
                        }
                        let resp = resp.on_hover_text(shader::display_id(&b.rel));
                        if close_resp.clicked() || resp.middle_clicked() {
                            close = Some(i);
                        } else if resp.double_clicked() {
                            pin = Some(i);
                        } else if resp.clicked() {
                            activate = Some(i);
                        }
                        if active && scroll_to {
                            ui.scroll_to_rect(r, None);
                        }
                    }
                });
            });
        if let Some(i) = activate {
            self.active = Some(i);
        }
        if let Some(i) = pin {
            self.active = Some(i);
            self.tabs[i].pinned = true;
        }
        close
    }

    fn find_bar(&mut self, ui: &mut Ui, ai: usize, id: egui::Id) {
        ui.horizontal(|ui| {
            ui.label("찾기");
            theme::field(ui, &mut self.find, 160.0, true);
            ui.label("바꾸기");
            theme::field(ui, &mut self.replace, 160.0, true);
            let count = if self.find.is_empty() { 0 } else { self.tabs[ai].text.matches(self.find.as_str()).count() };
            theme::muted(ui, format!("{count}개"));
            let mut st = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let cur = st.cursor.char_range().map(|r| r.primary.index.0.max(r.secondary.index.0)).unwrap_or(0);
            if theme::mini_button(ui, "다음", false).clicked() && !self.find.is_empty() {
                let text = &self.tabs[ai].text;
                let byte_cur = text.char_indices().nth(cur).map(|(b, _)| b).unwrap_or(text.len());
                let hit = text[byte_cur..].find(&self.find).map(|b| b + byte_cur).or_else(|| text.find(&self.find));
                if let Some(b) = hit {
                    let start = text[..b].chars().count();
                    let end = start + self.find.chars().count();
                    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(start), egui::text::CCursor::new(end))));
                    st.clone().store(ui.ctx(), id);
                    ui.memory_mut(|m| m.request_focus(id));
                }
            }
            if theme::mini_button(ui, "바꾸기", false).on_hover_text("선택한 부분이 찾는 글자와 같으면 바꿉니다").clicked() && !self.find.is_empty() {
                if let Some(r) = st.cursor.char_range() {
                    let (a, b) = (r.primary.index.0.min(r.secondary.index.0), r.primary.index.0.max(r.secondary.index.0));
                    let text = &mut self.tabs[ai].text;
                    let ba = text.char_indices().nth(a).map(|(i, _)| i).unwrap_or(text.len());
                    let bb = text.char_indices().nth(b).map(|(i, _)| i).unwrap_or(text.len());
                    if text[ba..bb] == self.find {
                        text.replace_range(ba..bb, &self.replace);
                    }
                }
            }
            if theme::mini_button(ui, "모두 바꾸기", false).clicked() && !self.find.is_empty() {
                let n = self.tabs[ai].text.matches(self.find.as_str()).count();
                self.tabs[ai].text = self.tabs[ai].text.replace(self.find.as_str(), &self.replace);
                self.note(format!("모두 바꾸기 {n}곳: '{}' → '{}'", self.find, self.replace));
            }
        });
    }

    // ───────────────────────── 아래 패널 · 상태 표시줄 ─────────────────────────

    /// VS Code 의 아래 패널: 문제 · 연결 · 입력·상수 · 정보 · 원본 비교 · 작업 내역
    fn bottom_panel(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>) {
        let problems = self.issues.len() + self.all_issues.as_ref().map_or(0, |a| a.len());
        let tabs: [(usize, String); 6] = [
            (4, format!("문제 {problems}")),
            (0, "연결".into()),
            (1, "입력·상수".into()),
            (2, "정보".into()),
            (3, "원본 비교".into()),
            (5, format!("작업 내역 {}", self.log.len())),
        ];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_5;
            for (i, label) in &tabs {
                let on = self.right_tab == *i;
                let galley = ui.painter().layout_no_wrap(label.clone(), theme::font_small(), if on { theme::INK } else { theme::INK_MUTED });
                let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x, 26.0), Sense::click());
                let c = if on || resp.hovered() { theme::INK } else { theme::INK_MUTED };
                ui.painter().galley(pos2(r.min.x, r.center().y - galley.size().y / 2.0), galley, c);
                if on {
                    ui.painter().rect_filled(Rect::from_min_size(pos2(r.min.x, r.max.y - 2.0), vec2(r.width(), 2.0)), 0.0, theme::ACCENT_TEXT);
                }
                if resp.clicked() {
                    self.right_tab = *i;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::mini_button(ui, "×", false).on_hover_text("패널 닫기 (Ctrl+J)").clicked() {
                    self.panel_open = false;
                }
            });
        });
        ui.add_space(theme::SPACE_1);
        if self.right_tab == 5 {
            egui::ScrollArea::vertical().id_salt("shader_log").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                if self.log.is_empty() {
                    theme::muted(ui, "아직 기록이 없습니다.");
                }
                for l in &self.log {
                    ui.label(RichText::new(l).font(theme::font_small()).color(theme::INK_MUTED));
                }
            });
            return;
        }
        let Some(ai) = self.active.filter(|i| *i < self.tabs.len()) else {
            if self.right_tab == 4 {
                egui::ScrollArea::vertical().id_salt("shader_inspector").auto_shrink([false, false]).show(ui, |ui| self.issue_list(ui, pack, vanilla, true));
            } else {
                theme::muted(ui, "파일을 열면 연결·입력·정보를 보여 줍니다.");
            }
            return;
        };
        let rel = self.tabs[ai].rel.clone();
        egui::ScrollArea::vertical().id_salt("shader_inspector").auto_shrink([false, false]).show(ui, |ui| match self.right_tab {
            0 => self.tab_links(ui, pack, vanilla, &rel),
            1 => self.tab_inputs(ui, pack, vanilla, &rel),
            2 => self.tab_info(ui, pack, vanilla, &rel),
            3 => self.tab_diff(ui, vanilla, &rel),
            _ => self.issue_list(ui, pack, vanilla, false),
        });
    }

    /// 맨 아래 상태 표시줄. 오류·경고를 누르면 문제 패널, 오른쪽 끝은 패널 열기/닫기.
    fn status_bar(&mut self, ui: &mut Ui, bar: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(bar, 0.0, theme::ACCENT_SHADOW);
        let font = theme::font_small();
        let y = bar.center().y;
        let item = |ui: &mut Ui, x: f32, text: &str, color: Color32, right: bool, salt: &str| -> (f32, egui::Response) {
            let g = p.layout_no_wrap(text.to_string(), font.clone(), color);
            let w = g.size().x + 16.0;
            let r = if right { Rect::from_min_max(pos2(x - w, bar.min.y), pos2(x, bar.max.y)) } else { Rect::from_min_max(pos2(x, bar.min.y), pos2(x + w, bar.max.y)) };
            let resp = ui.interact(r, egui::Id::unique(("shader_status", salt)), Sense::click());
            if resp.hovered() {
                p.rect_filled(r, 0.0, theme::ACCENT_HOVER);
            }
            p.galley(pos2(r.min.x + 8.0, y - g.size().y / 2.0), g, color);
            (if right { r.min.x } else { r.max.x }, resp)
        };
        let active = self.active.filter(|i| *i < self.tabs.len());
        let mut x = bar.min.x + 4.0;
        if active.is_some() {
            let errors = self.issues.iter().filter(|i| i.error).count();
            let warns = self.issues.len() - errors;
            let text = if errors + warns == 0 { "컴파일 통과".to_string() } else { format!("오류 {errors} · 경고 {warns}") };
            let (nx, resp) = item(ui, x, &text, if errors > 0 { theme::DANGER } else { theme::ON_ACCENT }, false, "problems");
            if resp.on_hover_text("문제 패널 열기").clicked() {
                self.right_tab = 4;
                self.panel_open = true;
            }
            x = nx;
            if active.is_some_and(|i| self.tabs[i].dirty()) {
                item(ui, x, "● 반영 안 됨 (Ctrl+S)", theme::FOCUS, false, "dirty");
            }
        }
        let mut rx = bar.max.x - 4.0;
        let (nx, resp) = item(ui, rx, if self.panel_open { "패널 ▾" } else { "패널 ▴" }, theme::ON_ACCENT, true, "panel");
        if resp.on_hover_text("아래 패널 열기/닫기 (Ctrl+J)").clicked() {
            self.panel_open = !self.panel_open;
        }
        rx = nx;
        let ver = format!("Java {} · {}", self.ver_label, self.gen_label());
        rx = item(ui, rx, &ver, theme::ON_ACCENT, true, "ver").0;
        rx = item(ui, rx, &format!("GLSL {}", self.glsl), theme::ON_ACCENT, true, "glsl").0;
        if let Some(i) = active {
            let rel = self.tabs[i].rel.clone();
            rx = item(ui, rx, Kind::of(&rel).label(), theme::ON_ACCENT, true, "kind").0;
            let (l, c) = self.cursor;
            item(ui, rx, &format!("줄 {l}, 열 {c}"), theme::ON_ACCENT, true, "cursor");
        }
    }

    fn link_button(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str, extra: &str, ok: bool) {
        let label = format!("{}{extra}", shader::display_id(rel));
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
        theme::notched_fill(ui.painter(), r, theme::NOTCH_SM, if resp.hovered() { theme::SURFACE_3 } else { theme::SURFACE_2 });
        ui.painter().with_clip_rect(r.shrink(2.0)).text(r.left_center() + vec2(10.0, 0.0), egui::Align2::LEFT_CENTER, label, theme::font_small(), if ok { theme::INK } else { theme::DANGER });
        if resp.clicked() && ok {
            self.open(pack, vanilla, rel);
        }
    }

    fn tab_links(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) {
        let src = self.read_src(pack, vanilla, rel).unwrap_or_default();
        let kind = Kind::of(rel);
        theme::section(ui, "이 파일이 불러오는 코드");
        let mut refs: Vec<(String, String)> = Vec::new();
        if kind.is_glsl() {
            for (l, t, q) in shader::imports(&src) {
                refs.push((shader::resolve_import(rel, &t, q), format!(" · {}행", l + 1)));
            }
        } else if let Ok(v) = serde_json::from_str::<serde_json::Value>(&src) {
            match kind {
                Kind::Effect => {
                    for p in v["passes"].as_array().into_iter().flatten() {
                        for (k, ext) in [("vertex_shader", "vsh"), ("fragment_shader", "fsh")] {
                            if let Some(id) = p[k].as_str() {
                                let r = shader::shader_id_path(id, ext);
                                if !refs.iter().any(|x| x.0 == r) {
                                    refs.push((r, String::new()));
                                }
                            }
                        }
                    }
                }
                Kind::Chain => {
                    let ns = rel.strip_prefix("assets/").and_then(|r| r.split('/').next()).unwrap_or("minecraft").to_string();
                    for p in v["passes"].as_array().into_iter().flatten() {
                        if let Some(n) = p["name"].as_str() {
                            let (pns, pn) = n.split_once(':').unwrap_or((&ns, n));
                            let r = format!("assets/{pns}/shaders/program/{pn}.json");
                            if !refs.iter().any(|x| x.0 == r) {
                                refs.push((r, String::new()));
                            }
                        }
                    }
                }
                Kind::Program => {
                    let dir = rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                    for (k, ext) in [("vertex", "vsh"), ("fragment", "fsh")] {
                        if let Some(n) = v[k].as_str() {
                            refs.push((format!("{dir}/{n}.{ext}"), String::new()));
                        }
                    }
                }
                _ => {}
            }
        }
        if refs.is_empty() {
            theme::muted(ui, "불러오는 파일이 없습니다.");
        }
        for (r, extra) in refs {
            let ok = self.exists(pack, vanilla, &r);
            self.link_button(ui, pack, vanilla, &r, &if ok { extra } else { format!("{extra} · 없음") }, ok);
        }
        ui.add_space(theme::SPACE_4);
        theme::section(ui, "이 파일을 사용하는 코드");
        if self.users_cache.as_ref().is_none_or(|(r, _)| r != rel) {
            let read = |r: &str| self.read_src(pack, vanilla, r);
            let users = shader::users_of(rel, &self.files, &read);
            self.users_cache = Some((rel.to_string(), users));
        }
        let users = self.users_cache.as_ref().map(|c| c.1.clone()).unwrap_or_default();
        if users.is_empty() {
            theme::muted(ui, "목록에서 이 파일을 쓰는 파일을 찾지 못했습니다. 게임이 원본 경로를 직접 쓰는 코어 셰이더일 수 있습니다.");
        }
        for u in users {
            self.link_button(ui, pack, vanilla, &u, "", true);
        }
        if kind.is_glsl() {
            let read = |r: &str| self.read_src(pack, vanilla, r);
            if let Some(p) = shader::find_pair(rel, &self.files, &read) {
                ui.add_space(theme::SPACE_4);
                theme::section(ui, "짝 셰이더 (입출력 대조에 씀)");
                let ok = self.exists(pack, vanilla, &p);
                self.link_button(ui, pack, vanilla, &p, "", ok);
            }
        }
        ui.add_space(theme::SPACE_3);
        theme::muted(ui, "연결 목록은 현재 jar 와 팩, 열린 탭의 코드를 기준으로 합니다.");
    }

    fn tab_inputs(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) {
        let src = self.read_src(pack, vanilla, rel).unwrap_or_default();
        if !Kind::of(rel).is_glsl() {
            theme::muted(ui, "JSON 파일은 정보 탭에서 패스 구성을 볼 수 있습니다.");
            return;
        }
        let read = |r: &str| self.read_src(pack, vanilla, r);
        let flat = shader::flatten(rel, &src, &read).code;
        let decls = shader::declarations(&flat);
        let ifdefs: Vec<String> = decls.iter().filter(|d| d.what == "ifdef").map(|d| d.name.clone()).collect();
        let groups = [("sampler", "샘플러 (텍스처 입력)"), ("block", "uniform 블록"), ("uniform", "uniform"), ("in", "입력 (in / attribute)"), ("out", "출력 (out)"), ("varying", "varying"), ("const", "상수"), ("define", "#define")];
        for (what, title) in groups {
            let list: Vec<&shader::Decl> = decls.iter().filter(|d| d.what == what).collect();
            if list.is_empty() {
                continue;
            }
            theme::section(ui, title);
            for d in list {
                let text = match what {
                    "block" => format!("{}  {{ {} }}", d.name, d.extra),
                    "define" | "const" => format!("{} {} = {}", d.ty, d.name, d.extra).trim().to_string(),
                    _ if !d.extra.is_empty() => format!("{} {}  ({})", d.ty, d.name, d.extra),
                    _ => format!("{} {}", d.ty, d.name),
                };
                ui.label(RichText::new(text).font(theme::font_code()).color(theme::INK));
            }
            ui.add_space(theme::SPACE_2);
        }
        let auto = shader::game_defines(&flat);
        let flags = shader::game_flags(rel);
        if !auto.is_empty() || !flags.is_empty() {
            theme::section(ui, "게임이 넣어 주는 정의 (검사에 자동 적용)");
            for a in auto.iter().map(|s| s.as_str()).chain(flags.iter().copied()) {
                ui.label(RichText::new(format!("#define {a}")).font(theme::font_code()).color(theme::CYAN));
            }
            ui.add_space(theme::SPACE_2);
        }
        if !ifdefs.is_empty() {
            theme::section(ui, "#ifdef 변형 (켜고 검사)");
            theme::muted(ui, "게임은 상황에 따라 이 이름들을 정의해서 읽습니다. 켜 두면 그 경우로 컴파일해 봅니다.");
            let mut cur = self.defines.get(rel).cloned().unwrap_or_default();
            let mut changed = false;
            for name in ifdefs {
                let mut on = cur.contains(&name);
                ui.horizontal(|ui| {
                    if theme::checkbox(ui, &mut on).changed() {
                        changed = true;
                    }
                    ui.label(RichText::new(&name).font(theme::font_code()));
                });
                if on && !cur.contains(&name) {
                    cur.push(name);
                } else if !on {
                    cur.retain(|n| n != &name);
                }
            }
            if changed {
                self.defines.insert(rel.to_string(), cur);
            }
        }
    }

    fn tab_info(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>, rel: &str) {
        let src = self.read_src(pack, vanilla, rel).unwrap_or_default();
        let kind = Kind::of(rel);
        let row = |ui: &mut Ui, k: &str, v: String| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(k).font(theme::font_small()).color(theme::INK_MUTED));
                ui.label(RichText::new(v).font(theme::font_small()));
            });
        };
        row(ui, "종류", kind.label().to_string());
        row(ui, "id", shader::display_id(rel));
        row(ui, "경로", rel.to_string());
        let source = match (self.pack_set.contains(rel), self.vanilla_set.contains(rel)) {
            (true, true) => "팩이 게임 원본을 덮어씀",
            (true, false) => "팩에만 있는 새 파일",
            (false, true) => "게임 원본 (팩에 없음)",
            _ => "새 파일 (아직 팩에 반영 안 됨)",
        };
        row(ui, "출처", source.to_string());
        row(ui, "크기", format!("{}줄 · {} B", src.lines().count(), src.len()));
        if kind.is_glsl() {
            row(ui, "#version", shader::glsl_version(&src).map(|v| v.to_string()).unwrap_or_else(|| "없음 (110 으로 읽힘)".into()));
        }
        if let Some(t) = shader::effect_trigger(rel) {
            ui.add_space(theme::SPACE_3);
            theme::section(ui, "게임이 이 효과를 쓰는 때");
            ui.label(RichText::new(t).font(theme::font_small()));
        }
        if matches!(kind, Kind::Effect | Kind::Chain) {
            ui.add_space(theme::SPACE_3);
            theme::section(ui, "패스 구성");
            for l in shader::pass_summary(rel, &src) {
                ui.label(RichText::new(l).font(theme::font_small()));
            }
        }
        if rel.contains("/shaders/core/") && self.generation == Gen::Effect {
            ui.add_space(theme::SPACE_3);
            theme::muted(ui, "1.21.5 부터 코어 셰이더의 짝과 uniform 은 게임 코드가 정합니다. 입출력 이름과 블록 구성을 원본과 같게 유지해야 합니다.");
        }
    }

    fn tab_diff(&mut self, ui: &mut Ui, vanilla: Option<&Vanilla>, rel: &str) {
        let Some(orig) = read_disk(None, vanilla, rel) else {
            theme::muted(ui, "게임 원본이 없는 새 파일입니다.");
            return;
        };
        let cur = self.tabs.iter().find(|b| b.rel == rel).map(|b| b.text.clone()).unwrap_or_default();
        let d = shader::diff_lines(&orig, &cur);
        let plus = d.iter().filter(|x| x.0 == '+').count();
        let minus = d.iter().filter(|x| x.0 == '-').count();
        ui.horizontal(|ui| {
            theme::chip(ui, &format!("+{plus}"), theme::ACCENT_TEXT);
            theme::chip(ui, &format!("-{minus}"), theme::DANGER);
        });
        if plus + minus == 0 {
            theme::muted(ui, "게임 원본과 같습니다.");
            return;
        }
        // 바뀐 곳 주변 2줄만 보여 준다
        let show: Vec<bool> = (0..d.len()).map(|i| (i.saturating_sub(2)..(i + 3).min(d.len())).any(|j| d[j].0 != ' ')).collect();
        let mut gap = false;
        for (i, (tag, line)) in d.iter().enumerate() {
            if !show[i] {
                if !gap {
                    ui.label(RichText::new("⋯").color(theme::INK_MUTED));
                    gap = true;
                }
                continue;
            }
            gap = false;
            let (c, bg) = match tag {
                '+' => (theme::ACCENT_TEXT, Color32::from_rgba_unmultiplied(60, 133, 39, 40)),
                '-' => (theme::DANGER, Color32::from_rgba_unmultiplied(255, 138, 122, 30)),
                _ => (theme::INK_MUTED, Color32::TRANSPARENT),
            };
            ui.label(RichText::new(format!("{tag} {line}")).font(theme::font_code()).color(c).background_color(bg));
        }
    }

    fn issue_list(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>, only_all: bool) {
        let mut jump: Option<(String, Option<usize>)> = None;
        let mut show = |ui: &mut Ui, list: &[Issue]| {
            for i in list {
                let w = ui.available_width();
                let galley = ui.painter().layout(i.msg.clone(), theme::font_small(), theme::INK, w - 20.0);
                let h = galley.size().y + 26.0;
                let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                theme::notched_fill(ui.painter(), r, theme::NOTCH_SM, if resp.hovered() { theme::SURFACE_3 } else { theme::SURFACE_2 });
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.0, h)), 0.0, if i.error { theme::DANGER } else { theme::GOLD });
                let where_ = format!("{} {}", if i.error { "오류" } else { "경고" }, shader::display_id(&i.rel)) + &i.line.map(|l| format!(" · {}행", l + 1)).unwrap_or_default();
                ui.painter().text(r.min + vec2(10.0, 4.0), egui::Align2::LEFT_TOP, where_, theme::font_small(), if i.error { theme::DANGER } else { theme::GOLD });
                ui.painter().galley(r.min + vec2(10.0, 22.0), galley, theme::INK);
                if resp.clicked() {
                    jump = Some((i.rel.clone(), i.line));
                }
            }
        };
        if !only_all {
            theme::section(ui, "지금 파일");
            if self.issues.is_empty() {
                theme::muted(ui, "문제가 없습니다. glslang(Khronos 공식 컴파일러)로 컴파일하고 불러오기·짝 셰이더 입출력을 확인했습니다.");
            }
            let list = self.issues.clone();
            show(ui, &list);
            ui.add_space(theme::SPACE_4);
        }
        if let Some(all) = self.all_issues.clone() {
            theme::section(ui, "코드·참조 검사 (팩 전체)");
            if all.is_empty() {
                theme::muted(ui, "팩 파일과 열린 파일에서 문제를 찾지 못했습니다.");
            }
            show(ui, &all);
        } else if only_all {
            theme::muted(ui, "'코드·참조 검사'를 누르면 팩 전체 결과가 여기에 나옵니다.");
        }
        if let Some((rel, line)) = jump {
            self.open(pack, vanilla, &rel);
            self.pending_jump = line;
        }
    }

    // ───────────────────────── 후처리 스택 ─────────────────────────

    fn ui_stack(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>) -> Status {
        let mut status = None;
        let full = ui.available_rect_before_wrap();
        let left = Rect::from_min_size(full.min, vec2(390.0, full.height()));
        let right = Rect::from_min_max(pos2(left.max.x + theme::SPACE_5, full.min.y), full.max);
        let before = self.stack.clone();
        ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            ui.horizontal(|ui| {
                ui.label("프리셋");
                let names: Vec<String> = postfx::PRESETS.iter().map(|s| s.to_string()).collect();
                if let Some(i) = theme::dropdown(ui, "fx_preset", &names[self.preset], 230.0, &names, Some(self.preset)) {
                    self.preset = i;
                    self.stack = Stack::preset(i);
                }
            });
            egui::ScrollArea::vertical().id_salt("fx_stack").auto_shrink([false, false]).show(ui, |ui| {
                for li in 0..self.stack.layers.len() {
                    let fx = self.stack.layers[li].fx;
                    let key = egui::Id::unique(("fx_open", li));
                    let mut open = ui.ctx().data_mut(|d| d.get_temp::<bool>(key).unwrap_or(false));
                    let mut on = self.stack.layers[li].on;
                    theme::module_header(ui, fx.name(), Some(&mut on), &mut open);
                    self.stack.layers[li].on = on;
                    ui.ctx().data_mut(|d| d.insert_temp(key, open));
                    if open && !fx.params().is_empty() {
                        theme::module_panel(ui, on, |ui| {
                            for (k, (name, _, lo, hi)) in fx.params().iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(*name).font(theme::font_small()));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let v = &mut self.stack.layers[li].params[k];
                                        ui.label(RichText::new(format!("{v:.2}")).font(theme::font_code()));
                                        theme::slider(ui, v, *lo..=*hi, 150.0);
                                    });
                                });
                            }
                        });
                    }
                }
            });
        });
        if self.stack != before {
            self.graph = self.stack.to_graph();
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            let g = self.stack.to_graph();
            self.preview(ui, &g, (ui.available_height() - 250.0).max(200.0));
            ui.add_space(theme::SPACE_3);
            if let Some(s) = self.apply_panel(ui, pack, vanilla, &g, true) {
                status = Some(s);
            }
        });
        ui.allocate_rect(full, Sense::hover());
        status
    }

    // ───────────────────────── 셰이더 그래프 ─────────────────────────

    fn ui_graph(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>) -> Status {
        let mut status = None;
        let full = ui.available_rect_before_wrap();
        let right_w = 400.0;
        let canvas_rect = Rect::from_min_max(full.min, pos2(full.max.x - right_w - theme::SPACE_4, full.max.y));
        let right = Rect::from_min_max(pos2(full.max.x - right_w, full.min.y), full.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(canvas_rect), |ui| {
            ui.horizontal(|ui| {
                let names: Vec<String> = postfx::ALL_OPS.iter().filter(|o| **o != Op::Output).map(|o| format!("{} · {}", o.info().group, o.info().name)).collect();
                self.add_pick = self.add_pick.min(names.len() - 1);
                if let Some(i) = theme::dropdown(ui, "graph_add", &names[self.add_pick], 210.0, &names, Some(self.add_pick)) {
                    self.add_pick = i;
                }
                if theme::block_button(ui, "노드 추가", theme::Kind::On, None).clicked() {
                    let op = postfx::ALL_OPS.iter().filter(|o| **o != Op::Output).nth(self.add_pick).copied().unwrap_or(Op::Gray);
                    let pos = [-self.view_offset.x + 40.0, -self.view_offset.y + 40.0];
                    let id = self.graph.add(op, pos);
                    self.selected = Some(id);
                }
                if theme::mini_button(ui, "스택에서 가져오기", false).on_hover_text("후처리 스택 설정으로 그래프를 다시 만듭니다").clicked() {
                    self.graph = self.stack.to_graph();
                }
                if theme::mini_button(ui, "비우기", false).clicked() {
                    self.graph = Graph::default();
                    self.selected = None;
                }
                ui.add_enabled_ui(self.selected.is_some_and(|s| self.graph.node(s).is_some_and(|n| n.op != Op::Output)), |ui| {
                    if theme::mini_button(ui, "선택 노드 삭제", false).on_hover_text("Delete").clicked() {
                        if let Some(s) = self.selected.take() {
                            self.graph.remove(s);
                        }
                    }
                });
            });
            self.canvas(ui);
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            let g = self.graph.clone();
            self.preview(ui, &g, 230.0);
            ui.add_space(theme::SPACE_2);
            egui::ScrollArea::vertical().id_salt("graph_side").auto_shrink([false, false]).show(ui, |ui| {
                self.node_params(ui);
                ui.add_space(theme::SPACE_3);
                if let Some(s) = self.apply_panel(ui, pack, vanilla, &g, false) {
                    status = Some(s);
                }
            });
        });
        ui.allocate_rect(full, Sense::hover());
        status
    }

    fn node_params(&mut self, ui: &mut Ui) {
        let Some(n) = self.selected.and_then(|s| self.graph.node_mut(s)) else {
            theme::muted(ui, "노드를 누르면 여기서 값을 바꿉니다. 출력 칸(오른쪽 점)을 끌어 입력 칸(왼쪽 점)에 놓으면 연결됩니다. 입력 점을 누르면 연결이 끊깁니다. 빈 곳을 끌면 화면이 움직입니다.");
            return;
        };
        let info = n.op.info();
        theme::section(ui, info.name);
        theme::muted(ui, info.help);
        for (k, (name, _, lo, hi)) in info.params.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(*name).font(theme::font_small()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::DragValue::new(&mut n.params[k]).speed((hi - lo) / 300.0).range(*lo * 4.0..=*hi * 4.0).max_decimals(3));
                    theme::slider(ui, &mut n.params[k], *lo..=*hi, 150.0);
                });
            });
        }
    }

    fn canvas(&mut self, ui: &mut Ui) {
        let (rect, bg) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, 0.0, theme::SURFACE_0);
        // 격자
        let step = 24.0;
        let off = self.view_offset;
        let mut x = rect.min.x + off.x.rem_euclid(step);
        while x < rect.max.x {
            p.line_segment([pos2(x, rect.min.y), pos2(x, rect.max.y)], egui::Stroke::new(1.0, theme::LINE));
            x += step;
        }
        let mut y = rect.min.y + off.y.rem_euclid(step);
        while y < rect.max.y {
            p.line_segment([pos2(rect.min.x, y), pos2(rect.max.x, y)], egui::Stroke::new(1.0, theme::LINE));
            y += step;
        }
        if bg.dragged() && self.drag_from.is_none() {
            self.view_offset += bg.drag_delta();
        }
        if bg.clicked() {
            self.selected = None;
        }
        let origin = rect.min + self.view_offset;
        let node_w = 168.0;
        let row_h = 22.0;
        let head_h = 26.0;
        // 노드 크기와 칸 위치
        let geo: Vec<(u32, Rect, Vec<egui::Pos2>, egui::Pos2)> = self
            .graph
            .nodes
            .iter()
            .map(|n| {
                let info = n.op.info();
                let rows = info.inputs.len().max(1) + info.params.len();
                let r = Rect::from_min_size(origin + vec2(n.pos[0], n.pos[1]), vec2(node_w, head_h + rows as f32 * row_h + 6.0));
                let ins = (0..info.inputs.len()).map(|i| pos2(r.min.x, r.min.y + head_h + row_h * (i as f32 + 0.5))).collect();
                let out = pos2(r.max.x, r.min.y + head_h / 2.0);
                (n.id, r, ins, out)
            })
            .collect();
        let find = |id: u32| geo.iter().find(|g| g.0 == id);
        // 연결선
        for n in &self.graph.nodes {
            for (slot, src) in n.inputs.iter().enumerate() {
                if let (Some(src), Some(to)) = (src, find(n.id)) {
                    if let Some(from) = find(*src) {
                        let uv = self.graph.node(*src).is_some_and(|s| s.op.outputs_uv());
                        wire(&p, from.3, to.2[slot], if uv { theme::CYAN } else { theme::ACCENT_TEXT });
                    }
                }
            }
        }
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let mut released_on: Option<(u32, usize)> = None;
        let mut disconnect: Option<(u32, usize)> = None;
        let mut start_drag: Option<u32> = None;
        let mut moved: Vec<(u32, Vec2)> = Vec::new();
        let mut select = None;
        for (id, r, ins, out) in &geo {
            let Some(n) = self.graph.node(*id) else { continue };
            let info = n.op.info();
            let sel = self.selected == Some(*id);
            theme::notched_fill(&p, r.translate(vec2(0.0, 3.0)), theme::NOTCH_SM, theme::BLOCK_SHADOW);
            theme::notched_fill(&p, *r, theme::NOTCH_SM, theme::SURFACE_2);
            let head = Rect::from_min_size(r.min, vec2(r.width(), head_h));
            let head_c = match info.group {
                "입력" => Color32::from_rgb(0x2b, 0x5d, 0x7a),
                "출력" => theme::ACCENT,
                "UV" => Color32::from_rgb(0x2b, 0x6b, 0x6b),
                "효과" => Color32::from_rgb(0x6a, 0x44, 0x7a),
                "색" => Color32::from_rgb(0x7a, 0x5a, 0x2b),
                _ => theme::SURFACE_3,
            };
            theme::notched_fill(&p, head, theme::NOTCH_SM, head_c);
            if sel {
                p.rect_stroke(r.expand(2.0), 0.0, egui::Stroke::new(2.0, theme::FOCUS), egui::StrokeKind::Outside);
            }
            p.text(head.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, info.name, theme::font_small(), theme::INK);
            for (i, (label, _)) in info.inputs.iter().enumerate() {
                let connected = n.inputs.get(i).copied().flatten().is_some();
                p.text(ins[i] + vec2(12.0, 0.0), egui::Align2::LEFT_CENTER, *label, theme::font_small(), if connected { theme::INK } else { theme::INK_MUTED });
                let pr = Rect::from_center_size(ins[i], vec2(12.0, 12.0));
                p.circle_filled(ins[i], 5.0, if connected { theme::ACCENT_TEXT } else { theme::LINE_STRONG });
                let resp = ui.interact(pr.expand(3.0), egui::Id::unique(("in_port", *id, i)), Sense::click());
                if resp.clicked() && connected {
                    disconnect = Some((*id, i));
                }
                if let (Some(pos), Some(_)) = (pointer, self.drag_from) {
                    if pr.expand(6.0).contains(pos) && ui.input(|i| i.pointer.any_released()) {
                        released_on = Some((*id, i));
                    }
                }
            }
            let first_param_row = info.inputs.len().max(1);
            for (k, (name, _, _, _)) in info.params.iter().enumerate() {
                let y = r.min.y + head_h + row_h * ((first_param_row + k) as f32 + 0.5);
                p.text(pos2(r.min.x + 12.0, y), egui::Align2::LEFT_CENTER, format!("{name}: {:.2}", n.params[k]), theme::font_small(), theme::INK_MUTED);
            }
            if n.op != Op::Output {
                p.circle_filled(*out, 6.0, if n.op.outputs_uv() { theme::CYAN } else { theme::ACCENT_TEXT });
                let resp = ui.interact(Rect::from_center_size(*out, vec2(16.0, 16.0)), egui::Id::unique(("out_port", *id)), Sense::drag());
                if resp.drag_started() {
                    start_drag = Some(*id);
                }
            }
            let hr = ui.interact(head.shrink2(vec2(10.0, 0.0)), egui::Id::unique(("node_head", *id)), Sense::click_and_drag());
            if hr.dragged() {
                moved.push((*id, hr.drag_delta()));
            }
            if hr.clicked() || hr.drag_started() {
                select = Some(*id);
            }
            let body = ui.interact(Rect::from_min_max(pos2(r.min.x + 10.0, head.max.y), pos2(r.max.x - 10.0, r.max.y)), egui::Id::unique(("node_body", *id)), Sense::click());
            if body.clicked() {
                select = Some(*id);
            }
        }
        if let Some(s) = start_drag {
            self.drag_from = Some(s);
        }
        if let (Some(from), Some(pos)) = (self.drag_from, pointer) {
            if let Some(g) = find(from) {
                wire(&p, g.3, pos, theme::FOCUS);
            }
        }
        if let (Some(from), Some((to, slot))) = (self.drag_from, released_on) {
            if !self.graph.connect(from, to, slot) {
                // 순환이 생기는 연결은 무시
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.drag_from = None;
        }
        if let Some((id, slot)) = disconnect {
            if let Some(n) = self.graph.node_mut(id) {
                n.inputs[slot] = None;
            }
        }
        for (id, d) in moved {
            if let Some(n) = self.graph.node_mut(id) {
                n.pos[0] += d.x;
                n.pos[1] += d.y;
            }
        }
        if select.is_some() {
            self.selected = select;
        }
        if bg.hovered() && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
            if let Some(s) = self.selected.take() {
                self.graph.remove(s);
            }
        }
        bg.context_menu(|ui| {
            ui.label(RichText::new("노드 추가").font(theme::font_label()));
            for op in postfx::ALL_OPS.iter().filter(|o| **o != Op::Output) {
                let info = op.info();
                if ui.button(format!("{} · {}", info.group, info.name)).clicked() {
                    let at = ui.ctx().input(|i| i.pointer.interact_pos()).unwrap_or(rect.center()) - origin;
                    let id = self.graph.add(*op, [at.x, at.y]);
                    self.selected = Some(id);
                    ui.close();
                }
            }
        });
    }

    // ───────────────────────── 미리보기 · 팩에 적용 ─────────────────────────

    fn load_preview_source(&mut self, path: Option<PathBuf>) {
        let path = path.or_else(|| {
            let dir = crate::pack::minecraft_dir()?.join("screenshots");
            let mut shots: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "png")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
            shots.sort();
            shots.pop().map(|s| s.1)
        });
        let img = path.as_ref().and_then(|p| image::open(p).ok()).map(|i| i.to_rgba8());
        let (label, img) = match img {
            Some(i) => (path.map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string()).unwrap_or_default(), i),
            None => ("기본 예시 (스크린샷 없음)".to_string(), sample_image()),
        };
        // 미리보기 계산은 매번 하므로 너비 480 으로 줄인다
        let img = if img.width() > 480 {
            let h = (img.height() as f32 * 480.0 / img.width() as f32).round() as u32;
            image::imageops::resize(&img, 480, h.max(1), image::imageops::FilterType::Triangle)
        } else {
            img
        };
        self.preview_src = Some((label, Image::from_rgba(&img)));
        self.preview_of = None;
    }

    fn preview(&mut self, ui: &mut Ui, g: &Graph, max_h: f32) {
        if self.preview_src.is_none() {
            self.load_preview_source(None);
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("실시간 미리보기").font(theme::font_label()).color(theme::INK_MUTED));
            if theme::mini_button(ui, "원본 보기", self.show_original).on_hover_text("효과를 끈 화면과 비교합니다").clicked() {
                self.show_original = !self.show_original;
                self.preview_of = None;
            }
            if theme::mini_button(ui, "예시 이미지 바꾸기…", false).clicked() {
                if let Some(f) = rfd::FileDialog::new().add_filter("이미지", &["png", "jpg", "jpeg"]).pick_file() {
                    self.load_preview_source(Some(f));
                }
            }
        });
        let Some((label, src)) = &self.preview_src else { return };
        let target = if self.show_original { Graph::default() } else { g.clone() };
        if self.preview_of.as_ref() != Some(&target) || self.preview_tex.is_none() {
            let out = postfx::apply(&target, src);
            let rgba: Vec<u8> = out.px.iter().flat_map(|c| [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]).collect();
            let ci = egui::ColorImage::from_rgba_unmultiplied([out.w, out.h], &rgba);
            match &mut self.preview_tex {
                Some(t) => t.set(ci, egui::TextureOptions::LINEAR),
                None => self.preview_tex = Some(ui.ctx().load_texture("postfx_preview", ci, egui::TextureOptions::LINEAR)),
            }
            self.preview_of = Some(target);
        }
        let label = label.clone();
        if let Some(t) = &self.preview_tex {
            let size = t.size_vec2();
            let scale = (ui.available_width() / size.x).min(max_h / size.y);
            let (r, _) = ui.allocate_exact_size(size * scale, Sense::hover());
            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        theme::muted(ui, format!("예시 화면: {label} · 게임에서는 화면 해상도에 따라 픽셀 단위 효과의 크기가 달라 보일 수 있습니다."));
    }

    fn apply_panel(&mut self, ui: &mut Ui, pack: Option<&Pack>, vanilla: Option<&Vanilla>, g: &Graph, from_stack: bool) -> Status {
        let mut status = None;
        let effects: Vec<String> = match self.generation {
            Gen::Effect => self.vanilla_set.iter().filter(|f| f.starts_with("assets/minecraft/post_effect/")).cloned().collect(),
            _ => self.vanilla_set.iter().filter(|f| f.starts_with("assets/minecraft/shaders/post/") && f.ends_with(".json")).cloned().collect(),
        };
        let mut slots = postfx::slots(&effects);
        slots.sort_by_key(|s| (!s.ends_with("/transparency.json"), s.clone()));
        theme::section(ui, "팩에 적용");
        if slots.is_empty() {
            theme::muted(ui, "이 jar 에서 덧붙일 후처리 효과를 찾지 못했습니다.");
            return None;
        }
        self.slot = self.slot.min(slots.len() - 1);
        ui.horizontal(|ui| {
            ui.label("이름");
            theme::field(ui, &mut self.fx_name, 150.0, true);
        });
        let names: Vec<String> = slots.iter().map(|s| s.rsplit('/').next().unwrap_or(s).trim_end_matches(".json").to_string()).collect();
        ui.horizontal(|ui| {
            ui.label("덧붙일 효과");
            if let Some(i) = theme::dropdown(ui, "fx_slot", &names[self.slot], 190.0, &names, Some(self.slot)) {
                self.slot = i;
            }
        });
        let slot_rel = slots[self.slot].clone();
        if let Some(t) = shader::effect_trigger(&slot_rel) {
            theme::muted(ui, format!("보이는 때: {t}"));
        }
        if !self.vanilla_set.iter().any(|f| f.ends_with("/transparency.json")) {
            theme::muted(ui, "이 버전에는 늘 켜진 후처리(Fabulous 투명도)가 없어서, 고른 효과가 쓰이는 때에만 보입니다.");
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(pack.is_some(), |ui| {
                if theme::block_button(ui, "팩에 적용", theme::Kind::On, None).on_hover_text("셰이더와 효과 파일을 팩에 씁니다 (쓰기 전에 자동 백업)").clicked() {
                    status = Some(self.export_to_pack(pack, vanilla, g, &slot_rel));
                }
            });
            if from_stack && theme::mini_button(ui, "그래프로 열기", false).clicked() {
                self.graph = g.clone();
                self.mode = 2;
            }
            if theme::mini_button(ui, "생성 코드 보기", false).on_hover_text("만들어질 GLSL 을 편집기 탭으로 엽니다").clicked() {
                let name = postfx::sanitize(&self.fx_name);
                let dir = if self.generation == Gen::Effect { "shaders/post" } else { "shaders/program" };
                let rel = format!("assets/minecraft/{dir}/mcps_{}.fsh", if name.is_empty() { "effect".into() } else { name });
                self.open_new(&rel, postfx::to_glsl(g, self.dialect()));
            }
        });
        if pack.is_none() {
            theme::muted(ui, "팩을 열거나 만들면 적용할 수 있습니다.");
        }
        status
    }

    fn export_to_pack(&mut self, pack: Option<&Pack>, vanilla: Option<&Vanilla>, g: &Graph, slot_rel: &str) -> (String, bool) {
        let Some(p) = pack else { return ("오류: 열린 팩이 없습니다.".into(), true) };
        let vanilla_json = read_disk(None, vanilla, slot_rel);
        let invert_rel = if self.generation == Gen::Effect { "assets/minecraft/post_effect/invert.json" } else { "assets/minecraft/shaders/post/invert.json" };
        let invert = read_disk(None, vanilla, invert_rel);
        let files = match postfx::export(g, self.dialect(), &self.fx_name, slot_rel, vanilla_json.as_deref(), invert.as_deref()) {
            Ok(f) => f,
            Err(e) => return (format!("오류: {e}"), true),
        };
        let backup = self.auto_backup(p);
        for (rel, text) in &files {
            if let Err(e) = p.write(rel, text.as_bytes()) {
                return (format!("오류: {e}"), true);
            }
            // 열린 탭이 있으면 새 내용으로 맞춘다
            if let Some(b) = self.tabs.iter_mut().find(|b| &b.rel == rel) {
                b.text = text.clone();
                b.saved = text.clone();
            }
        }
        self.refresh(pack, vanilla);
        // 쓴 파일을 바로 검사해서 알려 준다
        let problems: Vec<Issue> = files.iter().flat_map(|(rel, _)| self.check_file(pack, vanilla, rel)).filter(|i| i.error).collect();
        let list = files.iter().map(|f| shader::display_id(&f.0)).collect::<Vec<_>>().join(", ");
        self.note(format!("팩에 적용: {list}"));
        let tail = backup.map(|b| format!(" 이전 상태 백업: {}", b.display())).unwrap_or_default();
        if problems.is_empty() {
            (format!("후처리를 팩에 적용했습니다 ({list}). 검사 통과.{tail}"), false)
        } else {
            self.all_issues = Some(problems.clone());
            (format!("팩에 적용했지만 검사에서 오류 {}개가 나왔습니다. 코드 편집 → 검사 탭을 확인해 주세요.", problems.len()), true)
        }
    }
}

/// 출력 → 입력 연결선 (가로 방향 곡선)
/// 들여쓰기 안내선 색 (VS Code 처럼 옅게)
const INDENT_GUIDE: Color32 = Color32::from_rgba_premultiplied(0x2a, 0x2a, 0x2a, 0x2a);

/// 줄마다 그릴 들여쓰기 안내선 수 (4칸 = 한 단계, 탭은 4칸).
/// 빈 줄은 위아래 글자 있는 줄 중 얕은 쪽을 따라 선이 끊기지 않게 한다.
fn indent_guides(text: &str) -> Vec<usize> {
    let lv: Vec<Option<usize>> = text
        .split('\n')
        .map(|l| (!l.trim().is_empty()).then(|| l.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>() / 4))
        .collect();
    let mut prev = vec![0; lv.len()];
    let mut last = 0;
    for (i, v) in lv.iter().enumerate() {
        if let Some(v) = v {
            last = *v;
        }
        prev[i] = last;
    }
    let mut out = vec![0; lv.len()];
    let mut next = 0;
    for i in (0..lv.len()).rev() {
        match lv[i] {
            Some(v) => {
                next = v;
                out[i] = v;
            }
            None => out[i] = prev[i].min(next),
        }
    }
    out
}

/// 반영 전 내용(saved)과 비교해 지금 내용에서 바뀐 줄. 앞뒤 같은 줄을 빼고 가운데를 바뀐 줄로 본다.
/// 줄을 지우기만 했으면 지운 자리의 줄 하나를 표시한다.
fn changed_lines(saved: &str, text: &str) -> Vec<bool> {
    let b: Vec<&str> = text.split('\n').collect();
    let mut out = vec![false; b.len()];
    if saved == text {
        return out;
    }
    let a: Vec<&str> = saved.split('\n').collect();
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let room = a.len().min(b.len()) - pre;
    let suf = a.iter().rev().zip(b.iter().rev()).take(room).take_while(|(x, y)| x == y).count();
    let end = b.len() - suf;
    if pre < end {
        out[pre..end].iter_mut().for_each(|v| *v = true);
    } else {
        out[pre.min(b.len() - 1)] = true;
    }
    out
}

struct RulerMarks<'a> {
    lines: usize,
    errors: &'a HashMap<usize, bool>,
    finds: &'a [usize],
    modified: &'a [bool],
    cursor: usize,
}

/// 편집기 오른쪽 정보 줄: 보이는 범위, 수정한 줄(왼쪽 칸), 찾은 글자·커서(가운데), 오류·경고(오른쪽).
/// 누르거나 끌면 그 위치로 옮길 세로 스크롤 값을 돌려준다.
fn overview_ruler(ui: &Ui, r: Rect, resp: &egui::Response, view: (f32, f32, f32), m: &RulerMarks) -> Option<f32> {
    let (off, content_h, view_h) = view;
    let p = ui.painter();
    p.rect_filled(r, 0.0, theme::SURFACE_1);
    let h = r.height();
    let total = m.lines.max(1) as f32;
    let y_of = |l: usize| r.top() + (l as f32 + 0.5) / total * h;
    let scrollable = content_h > view_h + 1.0;
    if scrollable {
        let t = r.top() + off / content_h * h;
        let vh = (view_h / content_h * h).max(16.0);
        let a = if resp.dragged() { 70 } else if resp.hovered() { 50 } else { 30 };
        p.rect_filled(Rect::from_min_size(pos2(r.left(), t), vec2(r.width(), vh)), 0.0, Color32::from_white_alpha(a));
    }
    let lane = |x0: f32, x1: f32, l: usize, c: Color32| {
        let y = y_of(l);
        p.rect_filled(Rect::from_min_max(pos2(r.left() + x0, y - 1.5), pos2(r.left() + x1, y + 1.5)), 0.0, c);
    };
    for (i, _) in m.modified.iter().enumerate().filter(|(_, v)| **v) {
        lane(0.0, 4.0, i, theme::ACCENT_TEXT);
    }
    for l in m.finds {
        lane(4.0, 9.0, *l, theme::CYAN);
    }
    lane(0.0, r.width(), m.cursor, theme::INK_MUTED);
    // 경고를 먼저 그려 같은 자리의 오류가 위에 보이게 한다
    for err in [false, true] {
        for (l, e) in m.errors.iter().filter(|(_, e)| **e == err) {
            lane(9.0, r.width(), *l, if *e { theme::DANGER } else { theme::GOLD });
        }
    }
    let resp = resp.clone().on_hover_text("초록: 수정한 줄 · 파랑: 찾은 글자 · 빨강/노랑: 오류/경고 · 회색: 커서\n누르거나 끌면 그 위치로 이동합니다");
    if scrollable && (resp.clicked() || resp.dragged()) {
        let pos = resp.interact_pointer_pos()?;
        let frac = ((pos.y - r.top()) / h).clamp(0.0, 1.0);
        return Some((frac * content_h - view_h / 2.0).clamp(0.0, content_h - view_h));
    }
    None
}

/// 탐색기 폴더 이름: assets/ 뒤의 폴더 경로 (예: minecraft/shaders/core)
fn folder_of(rel: &str) -> String {
    let r = rel.strip_prefix("assets/").unwrap_or(rel);
    r.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default()
}

/// 파일 종류 아이콘 글자와 색
fn kind_icon(rel: &str) -> (&'static str, Color32) {
    match Kind::of(rel) {
        Kind::Vertex => ("V", theme::CYAN),
        Kind::Fragment => ("F", Color32::from_rgb(0xe0, 0x7a, 0xc8)),
        Kind::Include => ("G", theme::GOLD),
        _ => ("{}", theme::GOLD),
    }
}

fn wire(p: &egui::Painter, a: egui::Pos2, b: egui::Pos2, c: Color32) {
    let dx = ((b.x - a.x).abs() * 0.5).max(40.0);
    let shape = egui::epaint::CubicBezierShape::from_points_stroke([a, a + vec2(dx, 0.0), b - vec2(dx, 0.0), b], false, Color32::TRANSPARENT, egui::Stroke::new(2.5, c));
    p.add(shape);
}

/// 스크린샷이 없을 때 쓰는 예시 화면: 하늘 그라데이션, 해, 땅 격자
fn sample_image() -> image::RgbaImage {
    let (w, h) = (480u32, 270u32);
    image::RgbaImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        let sun = ((fx - 0.72).powi(2) + (fy - 0.3).powi(2)).sqrt();
        if sun < 0.06 {
            return image::Rgba([255, 244, 200, 255]);
        }
        if fy > 0.62 {
            let grid = (x / 24 + y / 24) % 2 == 0;
            let g = if grid { 0.85 } else { 0.7 };
            return image::Rgba([(90.0 * g) as u8, (150.0 * g) as u8, (60.0 * g) as u8, 255]);
        }
        let t = fy / 0.62;
        image::Rgba([(120.0 + 60.0 * t) as u8, (170.0 + 40.0 * t) as u8, (240.0 - 20.0 * t) as u8, 255])
    })
}

// ───────────────────────── 문법 색칠 ─────────────────────────

const KEYWORDS: [&str; 22] = ["if", "else", "for", "while", "do", "return", "break", "continue", "discard", "in", "out", "inout", "uniform", "const", "layout", "flat", "smooth", "varying", "attribute", "struct", "true", "false"];
const TYPES: [&str; 22] = ["void", "bool", "int", "uint", "float", "vec2", "vec3", "vec4", "ivec2", "ivec3", "ivec4", "uvec2", "uvec3", "uvec4", "mat2", "mat3", "mat4", "sampler2D", "sampler3D", "samplerCube", "bvec2", "isampler2D"];

/// GLSL/JSON 문법 색칠 + 검사 결과 줄 배경 + 찾기 결과 배경
fn highlight(text: &str, json: bool, issue_lines: &HashMap<usize, bool>, find: &str) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let font = theme::font_code();
    let mut job = LayoutJob::default();
    let mut in_block = false;
    for (ln, line) in text.split_inclusive('\n').enumerate() {
        let bg = match issue_lines.get(&ln) {
            Some(true) => Color32::from_rgba_unmultiplied(255, 90, 70, 38),
            Some(false) => Color32::from_rgba_unmultiplied(232, 177, 58, 30),
            None => Color32::TRANSPARENT,
        };
        let mut push = |s: &str, c: Color32| {
            if s.is_empty() {
                return;
            }
            // 찾기 결과는 배경을 칠한다
            if !find.is_empty() && s.contains(find) {
                let mut rest = s;
                while let Some(i) = rest.find(find) {
                    job.append(&rest[..i], 0.0, TextFormat { font_id: font.clone(), color: c, background: bg, ..Default::default() });
                    job.append(&rest[i..i + find.len()], 0.0, TextFormat { font_id: font.clone(), color: Color32::BLACK, background: theme::FOCUS, ..Default::default() });
                    rest = &rest[i + find.len()..];
                }
                job.append(rest, 0.0, TextFormat { font_id: font.clone(), color: c, background: bg, ..Default::default() });
            } else {
                job.append(s, 0.0, TextFormat { font_id: font.clone(), color: c, background: bg, ..Default::default() });
            }
        };
        let comment = theme::INK_MUTED;
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let mut i = 0;
        let at = |k: usize| chars.get(k).map(|c| c.0).unwrap_or(line.len());
        if !json && !in_block && line.trim_start().starts_with('#') {
            // 전처리 줄 (뒤 주석은 따로)
            let cut = line.find("//").unwrap_or(line.len());
            push(&line[..cut], theme::ACCENT_TEXT);
            push(&line[cut..], comment);
            continue;
        }
        while i < chars.len() {
            let (b, c) = chars[i];
            if in_block {
                let end = line[b..].find("*/").map(|e| b + e + 2);
                match end {
                    Some(e) => {
                        push(&line[b..e], comment);
                        in_block = false;
                        i = chars.iter().position(|x| x.0 >= e).unwrap_or(chars.len());
                    }
                    None => {
                        push(&line[b..], comment);
                        i = chars.len();
                    }
                }
                continue;
            }
            if !json && line[b..].starts_with("//") {
                push(&line[b..], comment);
                break;
            }
            if !json && line[b..].starts_with("/*") {
                in_block = true;
                continue;
            }
            if c == '"' {
                let mut j = i + 1;
                while j < chars.len() && chars[j].1 != '"' {
                    if chars[j].1 == '\\' {
                        j += 1;
                    }
                    j += 1;
                }
                let e = at((j + 1).min(chars.len()));
                // JSON 의 키는 하늘색, 값은 연두색
                let is_key = json && line[e..].trim_start().starts_with(':');
                push(&line[b..e], if is_key { theme::CYAN } else { Color32::from_rgb(0xb5, 0xd9, 0x8c) });
                i = (j + 1).min(chars.len());
                continue;
            }
            if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|n| n.1.is_ascii_digit())) {
                let mut j = i;
                while j < chars.len() && (chars[j].1.is_ascii_alphanumeric() || chars[j].1 == '.') {
                    j += 1;
                }
                push(&line[b..at(j)], Color32::from_rgb(0xf0, 0xa8, 0x6b));
                i = j;
                continue;
            }
            if c.is_alphabetic() || c == '_' {
                let mut j = i;
                while j < chars.len() && (chars[j].1.is_alphanumeric() || chars[j].1 == '_') {
                    j += 1;
                }
                let w = &line[b..at(j)];
                let color = if json {
                    theme::GOLD
                } else if TYPES.contains(&w) {
                    theme::GOLD
                } else if KEYWORDS.contains(&w) {
                    Color32::from_rgb(0xd0, 0x8c, 0xf0)
                } else if w.starts_with("gl_") {
                    theme::CYAN
                } else {
                    theme::INK
                };
                push(w, color);
                i = j;
                continue;
            }
            let mut j = i + 1;
            while j < chars.len() && !(chars[j].1.is_alphanumeric() || matches!(chars[j].1, '_' | '"' | '/' | '.')) {
                j += 1;
            }
            push(&line[b..at(j)], theme::INK_MUTED);
            i = j;
        }
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indent_guides_follow_levels_and_bridge_blank_lines() {
        let text = "a {\n    b {\n        c;\n\n        d;\n    }\n\t}\n";
        assert_eq!(indent_guides(text), vec![0, 1, 2, 2, 2, 1, 1, 0]);
    }

    #[test]
    fn changed_lines_marks_middle_and_deletions() {
        assert_eq!(changed_lines("a\nb\nc", "a\nb\nc"), vec![false; 3]);
        assert_eq!(changed_lines("a\nb\nc", "a\nX\nY\nc"), vec![false, true, true, false]);
        assert_eq!(changed_lines("a\nb\nc", "a\nc"), vec![false, true]);
    }
}
