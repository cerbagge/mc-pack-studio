//! MC Pack Studio 디자인 시스템 v2 (design/tokens.json) 를 egui 로 옮긴 것.
//! 계단형 모서리 블록은 egui 기본 위젯으로 표현할 수 없어 painter 로 직접 그린다.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Response, Sense, Stroke, Ui,
    Vec2, pos2, vec2,
};
use std::sync::Arc;

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
const fn white_a(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}

pub const SURFACE_0: Color32 = hex(0x1f1f22);
pub const SURFACE_1: Color32 = hex(0x323235);
pub const SURFACE_2: Color32 = hex(0x3c3c3f);
pub const SURFACE_3: Color32 = hex(0x48484c);
pub const SURFACE_DEEP: Color32 = hex(0x1f4515);
pub const BLOCK_SHADOW: Color32 = hex(0x1f1f21);
pub const ACCENT: Color32 = hex(0x3c8527);
pub const ACCENT_HOVER: Color32 = hex(0x346f22);
pub const ACCENT_SHADOW: Color32 = hex(0x1f4514);
pub const ACCENT_DEEP_SHADOW: Color32 = hex(0x11250b);
pub const ON_ACCENT: Color32 = Color32::WHITE;
pub const ACCENT_TEXT: Color32 = hex(0x7fcc5c);
pub const INK: Color32 = Color32::WHITE;
pub const INK_MUTED: Color32 = hex(0xb8b8bb);
/// #0000007a
pub const EDGE: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 0x7a);
/// #ffffff3d
pub const BEVEL_LIGHT: Color32 = white_a(0x3d);
/// #ffffff1f
pub const BEVEL_DARK: Color32 = white_a(0x1f);
pub const LINE: Color32 = hex(0x2a2a2d);
pub const LINE_STRONG: Color32 = hex(0x8a8a90);
pub const GOLD: Color32 = hex(0xe8b13a);
pub const CYAN: Color32 = hex(0x5ccbe0);
pub const DANGER: Color32 = hex(0xff8a7a);
pub const ON_DANGER: Color32 = hex(0x2a0905);
pub const FOCUS: Color32 = hex(0xffd75e);
pub const CHECKER_A: Color32 = hex(0x3a3a3e);
pub const CHECKER_B: Color32 = hex(0x2e2e31);
/// #ffffff1a
pub const GRID_LINE: Color32 = white_a(0x1a);

pub const SPACE_0: f32 = 2.0;
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 6.0;
pub const SPACE_3: f32 = 8.0;
pub const SPACE_4: f32 = 14.0;
pub const SPACE_5: f32 = 16.0;
pub const SPACE_6: f32 = 24.0;
pub const SPACE_7: f32 = 36.0;
pub const NOTCH_SM: f32 = 2.0;
pub const NOTCH_MD: f32 = 4.0;
pub const BLOCK_HEIGHT: f32 = 42.0;
pub const SIDEBAR_WIDTH: f32 = 272.0;

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}
pub fn font_display() -> FontId {
    FontId::new(22.0, bold())
}
pub fn font_label() -> FontId {
    FontId::new(15.0, bold())
}
pub fn font_body() -> FontId {
    FontId::proportional(14.0)
}
pub fn font_small() -> FontId {
    FontId::proportional(12.0)
}
pub fn font_code() -> FontId {
    FontId::monospace(13.0)
}

/// 맑은 고딕(본문·굵게)을 시스템에서 읽어 등록한다. 없으면 egui 기본 글꼴을 쓴다.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    let regular = std::fs::read(dir.clone() + "malgun.ttf").ok();
    let bold_data = std::fs::read(dir.clone() + "malgunbd.ttf").ok();
    let mono = std::fs::read(dir + "consola.ttf").ok();
    if let Some(b) = regular {
        fonts.font_data.insert("malgun".into(), Arc::new(FontData::from_owned(b)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "malgun".into());
        // 고정폭 글꼴에 한글이 없으므로 맑은 고딕을 대체 글꼴로 둔다
        fonts.families.entry(FontFamily::Monospace).or_default().push("malgun".into());
    }
    if let Some(b) = mono {
        fonts.font_data.insert("consolas".into(), Arc::new(FontData::from_owned(b)));
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "consolas".into());
    }
    let mut bold_list = Vec::new();
    if let Some(b) = bold_data {
        fonts.font_data.insert("malgun-bold".into(), Arc::new(FontData::from_owned(b)));
        bold_list.push("malgun-bold".to_string());
    }
    bold_list.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(bold(), bold_list);
    ctx.set_fonts(fonts);

    let mut style = (*ctx.global_style()).clone();
    style.text_styles.insert(egui::TextStyle::Body, font_body());
    style.text_styles.insert(egui::TextStyle::Button, font_body());
    style.text_styles.insert(egui::TextStyle::Small, font_small());
    style.text_styles.insert(egui::TextStyle::Monospace, font_code());
    style.text_styles.insert(egui::TextStyle::Heading, font_label());
    style.spacing.item_spacing = vec2(SPACE_3, SPACE_2);
    style.spacing.button_padding = vec2(SPACE_3, SPACE_1);
    // 입력 칸·콤보 상자·숫자 칸도 블록과 같은 높이로 맞춘다
    style.spacing.interact_size.y = BLOCK_HEIGHT;

    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = SURFACE_1;
    v.window_fill = SURFACE_1;
    v.extreme_bg_color = SURFACE_0;
    v.faint_bg_color = SURFACE_0;
    v.override_text_color = Some(INK);
    v.hyperlink_color = CYAN;
    v.warn_fg_color = GOLD;
    v.error_fg_color = DANGER;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, ON_ACCENT);
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_stroke = Stroke::new(2.0, EDGE);
    for (w, fill) in [
        (&mut v.widgets.noninteractive, SURFACE_1),
        (&mut v.widgets.inactive, SURFACE_2),
        (&mut v.widgets.hovered, SURFACE_3),
        (&mut v.widgets.active, ACCENT),
        (&mut v.widgets.open, SURFACE_3),
    ] {
        w.corner_radius = CornerRadius::ZERO;
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE_STRONG);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, LINE_STRONG);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, INK);
    v.widgets.active.bg_stroke = Stroke::new(2.0, FOCUS);
    v.widgets.active.fg_stroke = Stroke::new(1.0, ON_ACCENT);
    // 시스템 밝은/어두운 테마와 상관없이 같은 스타일을 쓴다 (디자인 시스템은 어두운 테마 하나)
    ctx.all_styles_mut(|s| *s = style.clone());
}

// ───────────────────────── 그리기 도우미 ─────────────────────────

/// 계단형 모서리(n) 영역을 겹치지 않는 세 직사각형으로 채운다 (반투명 색도 정확히 칠해짐).
pub fn notched_fill(p: &egui::Painter, r: Rect, n: f32, c: Color32) {
    if c == Color32::TRANSPARENT {
        return;
    }
    p.rect_filled(Rect::from_min_max(pos2(r.min.x + n, r.min.y), pos2(r.max.x - n, r.max.y)), 0.0, c);
    p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.min.y + n), pos2(r.min.x + n, r.max.y - n)), 0.0, c);
    p.rect_filled(Rect::from_min_max(pos2(r.max.x - n, r.min.y + n), pos2(r.max.x, r.max.y - n)), 0.0, c);
}

fn bevel(p: &egui::Painter, r: Rect, n: f32) {
    let s = 2.0;
    // 위·왼쪽 하이라이트
    p.rect_filled(Rect::from_min_max(pos2(r.min.x + n, r.min.y), pos2(r.max.x - n, r.min.y + s)), 0.0, BEVEL_LIGHT);
    p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.min.y + n), pos2(r.min.x + s, r.max.y - n)), 0.0, BEVEL_LIGHT);
    p.rect_filled(Rect::from_min_max(pos2(r.min.x + s, r.min.y + s), pos2(r.min.x + n, r.min.y + n)), 0.0, BEVEL_LIGHT);
    // 아래·오른쪽 하이라이트
    p.rect_filled(Rect::from_min_max(pos2(r.min.x + n, r.max.y - s), pos2(r.max.x - n, r.max.y)), 0.0, BEVEL_DARK);
    p.rect_filled(Rect::from_min_max(pos2(r.max.x - s, r.min.y + n), pos2(r.max.x, r.max.y - n)), 0.0, BEVEL_DARK);
    p.rect_filled(Rect::from_min_max(pos2(r.max.x - n, r.max.y - n), pos2(r.max.x - s, r.max.y - s)), 0.0, BEVEL_DARK);
}

/// 선택된 블록의 점 무늬 (고정 시드)
fn speckle(p: &egui::Painter, r: Rect) {
    let mut seed: u32 = 0x9e37_79b9 ^ (r.width() as u32).wrapping_mul(31);
    let count = ((r.width() * r.height()) / 90.0) as usize;
    for _ in 0..count {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let x = r.min.x + 4.0 + (seed % (r.width().max(9.0) as u32 - 8)) as f32;
        let y = r.min.y + 4.0 + ((seed >> 12) % (r.height().max(9.0) as u32 - 8)) as f32;
        p.rect_filled(Rect::from_min_size(pos2(x.floor(), y.floor()), vec2(2.0, 2.0)), 0.0, white_a(0x1f));
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Normal,
    On,
    Danger,
}

/// 디자인 시스템의 "블록": 바깥 2px edge, 4px 그림자, 채움, 안쪽 하이라이트, (선택 시) 점 무늬.
pub fn paint_block(p: &egui::Painter, r: Rect, kind: Kind, hovered: bool, pressed: bool) {
    let r = if pressed { r.translate(vec2(0.0, 2.0)) } else { r };
    let drop_h = if pressed { 2.0 } else { 4.0 };
    let (fill, drop) = match (kind, hovered) {
        (Kind::Normal, false) => (SURFACE_2, BLOCK_SHADOW),
        (Kind::Normal, true) => (SURFACE_3, BLOCK_SHADOW),
        (Kind::On, false) => (ACCENT, ACCENT_SHADOW),
        (Kind::On, true) => (ACCENT_HOVER, ACCENT_SHADOW),
        (Kind::Danger, _) => (DANGER, BLOCK_SHADOW),
    };
    let outer = Rect::from_min_max(r.min - vec2(2.0, 2.0), r.max + vec2(2.0, 2.0 + drop_h));
    notched_fill(p, outer, NOTCH_MD + 2.0, EDGE);
    notched_fill(p, r.translate(vec2(0.0, drop_h)), NOTCH_MD, drop);
    notched_fill(p, r, NOTCH_MD, fill);
    if kind == Kind::On {
        speckle(p, r);
    }
    bevel(p, r, NOTCH_MD);
}

/// 텍스트 + 아래 2px 그림자
pub fn shadow_text(p: &egui::Painter, pos: Pos2, anchor: egui::Align2, text: &str, font: FontId, color: Color32) -> Rect {
    p.text(pos + vec2(0.0, 2.0), anchor, text, font.clone(), EDGE);
    p.text(pos, anchor, text, font, color)
}

/// 블록 버튼. width 가 None 이면 라벨 길이에 맞춘다.
pub fn block_button(ui: &mut Ui, label: &str, kind: Kind, width: Option<f32>) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_label(), INK);
    let w = width.unwrap_or(galley.size().x + SPACE_4 * 2.0);
    // 보이는 블록(42px)이 차지 영역(50px)의 세로 중앙에 오게 해서, 같은 줄의 입력 칸·글자와 중심을 맞춘다
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 4.0, BLOCK_HEIGHT + 8.0), Sense::click());
    let r = Rect::from_min_size(rect.min + vec2(2.0, 4.0), vec2(w, BLOCK_HEIGHT));
    let enabled = ui.is_enabled();
    let pressed = enabled && resp.is_pointer_button_down_on();
    paint_block(ui.painter(), r, kind, enabled && resp.hovered(), pressed);
    let color = match kind {
        Kind::On => ON_ACCENT,
        Kind::Danger => ON_DANGER,
        Kind::Normal if enabled => INK,
        Kind::Normal => INK_MUTED,
    };
    let r = if pressed { r.translate(vec2(0.0, 2.0)) } else { r };
    let align_left = width.is_some();
    let pos = if align_left { pos2(r.min.x + SPACE_4, r.center().y) } else { r.center() };
    let anchor = if align_left { egui::Align2::LEFT_CENTER } else { egui::Align2::CENTER_CENTER };
    if kind == Kind::Danger {
        ui.painter().text(pos, anchor, label, font_label(), color);
    } else {
        shadow_text(ui.painter(), pos, anchor, label, font_label(), color);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(r.expand(4.0), 0.0, Stroke::new(2.0, FOCUS), egui::StrokeKind::Outside);
    }
    resp
}

/// 사이드바 카테고리 버튼 (비선택 라벨은 ink-muted)
pub fn category_button(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let w = ui.available_width() - 4.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 4.0, BLOCK_HEIGHT + 8.0), Sense::click());
    let r = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(w, BLOCK_HEIGHT));
    let pressed = resp.is_pointer_button_down_on();
    let kind = if selected { Kind::On } else { Kind::Normal };
    paint_block(ui.painter(), r, kind, resp.hovered(), pressed);
    let r = if pressed { r.translate(vec2(0.0, 2.0)) } else { r };
    let color = if selected { ON_ACCENT } else if resp.hovered() { INK } else { INK_MUTED };
    shadow_text(ui.painter(), pos2(r.min.x + SPACE_4, r.center().y), egui::Align2::LEFT_CENTER, label, font_label(), color);
    resp
}

/// 모듈 카드 머리글. toggle 이 있으면 오른쪽에 토글을 그리고 그 값이 "켜짐" 색을 정한다.
/// 머리글을 누르면 펼침 상태가 바뀐다.
pub fn module_header(ui: &mut Ui, title: &str, toggle: Option<&mut bool>, open: &mut bool) {
    let w = ui.available_width() - 4.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 4.0, BLOCK_HEIGHT + 4.0), Sense::click());
    let r = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(w, BLOCK_HEIGHT));
    let active = toggle.as_ref().map(|t| **t).unwrap_or(*open);
    let kind = if active { Kind::On } else { Kind::Normal };
    paint_block(ui.painter(), r, kind, resp.hovered(), false);
    let color = if active { ON_ACCENT } else if resp.hovered() { INK } else { INK_MUTED };
    let arrow = if *open { "▾ " } else { "▸ " };
    shadow_text(ui.painter(), pos2(r.min.x + SPACE_4, r.center().y), egui::Align2::LEFT_CENTER, &format!("{arrow}{title}"), font_label(), color);
    let mut toggled = false;
    if let Some(t) = toggle {
        let toggle_rect = Rect::from_min_size(pos2(r.max.x - SPACE_4 - 24.0, r.center().y - 7.0), vec2(24.0, 14.0));
        let tr = ui.interact(toggle_rect.expand(4.0), resp.id.with("toggle"), Sense::click());
        paint_toggle(ui.painter(), toggle_rect, *t);
        if tr.clicked() {
            *t = !*t;
            if *t {
                *open = true;
            }
            toggled = true;
        }
    }
    if !toggled && resp.clicked() {
        *open = !*open;
    }
}

/// 펼친 설정 패널 (surface-deep). 머리글 아래 2px 겹치고 좌우 space-5 안쪽.
pub fn module_panel<R>(ui: &mut Ui, enabled: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let fill = if enabled { SURFACE_DEEP } else { SURFACE_2 };
    let drop = if enabled { ACCENT_DEEP_SHADOW } else { BLOCK_SHADOW };
    let start = ui.cursor().min;
    let width = ui.available_width();
    let inner_rect = Rect::from_min_size(
        pos2(start.x + SPACE_5 + SPACE_5, start.y + SPACE_4 - 2.0),
        vec2(width - SPACE_5 * 2.0 - SPACE_5 - SPACE_4, 0.0),
    );
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(inner_rect.min, vec2(inner_rect.width(), f32::INFINITY))));
    if !enabled {
        child.disable();
    }
    let out = add(&mut child);
    let content = child.min_rect();
    let panel = Rect::from_min_max(
        pos2(start.x + SPACE_5, start.y - 2.0),
        pos2(start.x + width - SPACE_5, content.max.y + SPACE_3),
    );
    // 내용을 그린 뒤 크기가 정해지므로, 미리 잡아 둔 자리(bg_idx)에 배경 Shape 를 넣는다
    let mut shapes = Vec::new();
    for (rr, c) in [
        (Rect::from_min_max(panel.min - vec2(2.0, 0.0), panel.max + vec2(2.0, 6.0)), EDGE),
        (panel.translate(vec2(0.0, 4.0)), drop),
        (panel, fill),
    ] {
        shapes.extend(notched_shapes(rr, NOTCH_MD, c));
    }
    shapes.push(egui::Shape::rect_filled(Rect::from_min_max(pos2(panel.min.x, panel.min.y), pos2(panel.min.x + 2.0, panel.max.y - NOTCH_MD)), 0.0, BEVEL_LIGHT));
    shapes.push(egui::Shape::rect_filled(Rect::from_min_max(pos2(panel.max.x - 2.0, panel.min.y), pos2(panel.max.x, panel.max.y - NOTCH_MD)), 0.0, BEVEL_DARK));
    shapes.push(egui::Shape::rect_filled(Rect::from_min_max(pos2(panel.min.x + NOTCH_MD, panel.max.y - 2.0), pos2(panel.max.x - NOTCH_MD, panel.max.y)), 0.0, BEVEL_DARK));
    ui.painter().set(bg_idx, egui::Shape::Vec(shapes));
    ui.allocate_rect(Rect::from_min_max(start, pos2(start.x + width, panel.max.y + 8.0 + SPACE_6)), Sense::hover());
    out
}

fn notched_shapes(r: Rect, n: f32, c: Color32) -> [egui::Shape; 3] {
    [
        egui::Shape::rect_filled(Rect::from_min_max(pos2(r.min.x + n, r.min.y), pos2(r.max.x - n, r.max.y)), 0.0, c),
        egui::Shape::rect_filled(Rect::from_min_max(pos2(r.min.x, r.min.y + n), pos2(r.min.x + n, r.max.y - n)), 0.0, c),
        egui::Shape::rect_filled(Rect::from_min_max(pos2(r.max.x - n, r.min.y + n), pos2(r.max.x, r.max.y - n)), 0.0, c),
    ]
}

pub fn paint_toggle(p: &egui::Painter, r: Rect, on: bool) {
    notched_fill(p, r.translate(vec2(0.0, 2.0)), NOTCH_SM, EDGE);
    notched_fill(p, r, NOTCH_SM, if on { INK } else { BEVEL_LIGHT });
    let knob = if on {
        Rect::from_min_size(pos2(r.max.x - 12.0, r.min.y + 2.0), vec2(10.0, 10.0))
    } else {
        Rect::from_min_size(pos2(r.min.x + 2.0, r.min.y + 2.0), vec2(10.0, 10.0))
    };
    notched_fill(p, knob, NOTCH_SM, if on { ACCENT } else { INK_MUTED });
}

/// 설정 행: 왼쪽 이름(label), 오른쪽 내용
pub fn setting_row<R>(ui: &mut Ui, name: &str, right: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        let galley = ui.painter().layout_no_wrap(name.to_string(), font_label(), INK);
        let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x.max(150.0), 24.0), Sense::hover());
        shadow_text(ui.painter(), pos2(rect.min.x, rect.center().y), egui::Align2::LEFT_CENTER, name, font_label(), if ui.is_enabled() { INK } else { INK_MUTED });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right).inner
    })
    .inner
}

/// 체크박스 14×14
pub fn checkbox(ui: &mut Ui, value: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
    let r = Rect::from_center_size(rect.center(), vec2(14.0, 14.0));
    let p = ui.painter();
    notched_fill(p, r.translate(vec2(0.0, 2.0)), NOTCH_SM, EDGE);
    notched_fill(p, r, NOTCH_SM, if *value { ACCENT } else { BEVEL_LIGHT });
    if *value {
        p.text(r.center(), egui::Align2::CENTER_CENTER, "✓", FontId::proportional(11.0), ON_ACCENT);
    }
    if resp.clicked() && ui.is_enabled() {
        *value = !*value;
        resp.mark_changed();
    }
    resp
}

/// 선택지(segmented). 바뀌면 true.
pub fn segmented(ui: &mut Ui, selected: &mut usize, options: &[&str]) -> bool {
    let mut changed = false;
    // 칸 너비: 가장 긴 글자 + 여백, 최소 96px. 공간이 모자라면 남은 너비를 나눈다.
    let widest = options.iter().map(|o| ui.painter().layout_no_wrap(o.to_string(), font_body(), INK).size().x).fold(0.0, f32::max);
    let gaps = SPACE_0 * (options.len() as f32 - 1.0);
    let fit = ((ui.available_width() - gaps) / options.len() as f32).floor();
    let w = (widest + SPACE_5 * 2.0).max(96.0).min(fit.max(40.0));
    // 필요한 크기만 차지하고, 오른쪽 정렬 행 안에서도 순서가 뒤집히지 않도록 방향을 고정한다
    let total = w * options.len() as f32 + gaps;
    ui.allocate_ui_with_layout(vec2(total, 27.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = SPACE_0;
        for (i, label) in options.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 27.0), Sense::click());
            let r = Rect::from_min_size(rect.min, vec2(w, 25.0));
            let on = *selected == i;
            let p = ui.painter();
            notched_fill(p, r.translate(vec2(0.0, 2.0)), NOTCH_SM, EDGE);
            let fill = if on { ACCENT } else if resp.hovered() { white_a(0x52) } else { BEVEL_LIGHT };
            notched_fill(p, r, NOTCH_SM, fill);
            shadow_text(p, r.center() - vec2(0.0, 1.0), egui::Align2::CENTER_CENTER, label, font_body(), if on { ON_ACCENT } else { INK_MUTED });
            if resp.clicked() && ui.is_enabled() && !on {
                *selected = i;
                changed = true;
            }
        }
    });
    changed
}

/// 슬라이더 (4px 트랙 + 8px 손잡이). 값 표시는 호출 쪽에서.
pub fn slider(ui: &mut Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>, width: f32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 16.0), Sense::click_and_drag());
    let (lo, hi) = (*range.start(), *range.end());
    if let Some(pos) = resp.interact_pointer_pos() {
        if ui.is_enabled() {
            let t = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
            let nv = lo + t * (hi - lo);
            if (nv - *value).abs() > f32::EPSILON {
                *value = nv;
                resp.mark_changed();
            }
        }
    }
    let t = ((*value - lo) / (hi - lo)).clamp(0.0, 1.0);
    let track = Rect::from_min_size(pos2(rect.min.x, rect.center().y - 2.0), vec2(width, 4.0));
    let p = ui.painter();
    p.rect_filled(track.translate(vec2(0.0, 2.0)), 0.0, EDGE);
    p.rect_filled(track, 0.0, BEVEL_LIGHT);
    p.rect_filled(Rect::from_min_size(track.min, vec2(width * t, 4.0)), 0.0, ACCENT);
    let hx = track.min.x + width * t;
    notched_fill(p, Rect::from_center_size(pos2(hx, track.center().y), vec2(8.0, 8.0)), NOTCH_SM, INK);
    resp
}

/// 상태 칩: 키트의 키 칩/선택지와 같은 채움형 작은 블록 (notch-sm + shadow-control).
/// 상태 색(gold·cyan·accent-text)이면 그 색으로 채우고, ink-muted 면 회색(bevel-light)으로 채운다.
pub fn chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let (fill, fg, shadowed) = if color == INK_MUTED {
        (BEVEL_LIGHT, INK, true)
    } else if color == ACCENT_TEXT || color == ACCENT {
        (ACCENT, ON_ACCENT, true)
    } else {
        (color, SURFACE_0, false)
    };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font_small(), fg);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + SPACE_3 * 2.0, 24.0), Sense::hover());
    let r = Rect::from_min_size(rect.min, vec2(rect.width(), 22.0));
    let p = ui.painter();
    notched_fill(p, r.translate(vec2(0.0, 2.0)), NOTCH_SM, EDGE);
    notched_fill(p, r, NOTCH_SM, fill);
    if shadowed {
        shadow_text(p, r.center(), egui::Align2::CENTER_CENTER, text, font_small(), fg);
    } else {
        p.text(r.center(), egui::Align2::CENTER_CENTER, text, font_small(), fg);
    }
    resp
}

/// 계단형 패널(surface-1, 2px edge, 4px 그림자, 안쪽 하이라이트) 안에 내용을 그린다. 높이는 내용에 맞춘다.
pub fn panel<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let bg = ui.painter().add(egui::Shape::Noop);
    let start = ui.cursor().min + vec2(2.0, 2.0);
    let inner = Rect::from_min_size(start + vec2(SPACE_4, SPACE_4), vec2(width - SPACE_4 * 2.0, f32::INFINITY));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    let out = add(&mut child);
    let r = Rect::from_min_max(start, pos2(start.x + width, child.min_rect().max.y + SPACE_4));
    let mut shapes = Vec::new();
    for (rr, c) in [
        (Rect::from_min_max(r.min - vec2(2.0, 2.0), r.max + vec2(2.0, 6.0)), EDGE),
        (r.translate(vec2(0.0, 4.0)), BLOCK_SHADOW),
        (r, SURFACE_1),
    ] {
        shapes.extend(notched_shapes(rr, NOTCH_MD, c));
    }
    shapes.push(egui::Shape::rect_filled(Rect::from_min_max(pos2(r.min.x + NOTCH_MD, r.min.y), pos2(r.max.x - NOTCH_MD, r.min.y + 2.0)), 0.0, BEVEL_LIGHT));
    shapes.push(egui::Shape::rect_filled(Rect::from_min_max(pos2(r.min.x, r.min.y + NOTCH_MD), pos2(r.min.x + 2.0, r.max.y - NOTCH_MD)), 0.0, BEVEL_LIGHT));
    shapes.push(egui::Shape::rect_filled(Rect::from_min_max(pos2(r.min.x + NOTCH_MD, r.max.y - 2.0), pos2(r.max.x - NOTCH_MD, r.max.y)), 0.0, BEVEL_DARK));
    shapes.push(egui::Shape::rect_filled(Rect::from_min_max(pos2(r.max.x - 2.0, r.min.y + NOTCH_MD), pos2(r.max.x, r.max.y - NOTCH_MD)), 0.0, BEVEL_DARK));
    ui.painter().set(bg, egui::Shape::Vec(shapes));
    ui.allocate_rect(Rect::from_min_max(r.min - vec2(2.0, 2.0), r.max + vec2(4.0, 8.0)), Sense::hover());
    out
}

/// 패널 안의 작은 제목 (label 글꼴, ink-muted)
pub fn section(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    shadow_text(ui.painter(), pos2(rect.min.x, rect.center().y), egui::Align2::LEFT_CENTER, text, font_label(), INK_MUTED);
}

/// 드롭다운: 블록 모양 버튼 + 바로 아래 같은 폭으로 열리는 계단형 목록.
/// 항목을 고르면 그 번호를 돌려준다.
pub fn dropdown(ui: &mut Ui, id_salt: &str, text: &str, width: f32, items: &[String], selected: Option<usize>) -> Option<usize> {
    let id = ui.make_persistent_id(("dropdown", id_salt));
    let mut open = ui.ctx().data_mut(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let (rect, resp) = ui.allocate_exact_size(vec2(width + 4.0, BLOCK_HEIGHT + 8.0), Sense::click());
    let r = Rect::from_min_size(rect.min + vec2(2.0, 4.0), vec2(width, BLOCK_HEIGHT));
    let enabled = ui.is_enabled();
    paint_block(ui.painter(), r, Kind::Normal, enabled && (resp.hovered() || open), false);
    let color = if enabled { INK } else { INK_MUTED };
    let clip = Rect::from_min_max(r.min, pos2(r.max.x - 28.0, r.max.y));
    let p = ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()));
    shadow_text(&p, pos2(r.min.x + SPACE_4, r.center().y), egui::Align2::LEFT_CENTER, text, font_body(), color);
    shadow_text(ui.painter(), pos2(r.max.x - SPACE_4, r.center().y), egui::Align2::RIGHT_CENTER, if open { "▴" } else { "▾" }, font_body(), color);
    if resp.clicked() && enabled {
        open = !open;
    }
    let mut picked = None;
    if open {
        let row_h = 34.0;
        let list_h = (items.len() as f32 * row_h).min(row_h * 9.0);
        let area = egui::Area::new(id.with("list"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(r.min.x, r.max.y + 8.0))
            .show(ui.ctx(), |ui| {
                let panel = Rect::from_min_size(ui.cursor().min, vec2(width, list_h + 8.0));
                let p = ui.painter();
                notched_fill(p, Rect::from_min_max(panel.min - vec2(2.0, 2.0), panel.max + vec2(2.0, 6.0)), NOTCH_MD + 2.0, EDGE);
                notched_fill(p, panel.translate(vec2(0.0, 4.0)), NOTCH_MD, BLOCK_SHADOW);
                notched_fill(p, panel, NOTCH_MD, SURFACE_1);
                bevel(p, panel, NOTCH_MD);
                let inner = panel.shrink(4.0);
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (i, item) in items.iter().enumerate() {
                            let (row, rr) = ui.allocate_exact_size(vec2(inner.width(), row_h), Sense::click());
                            let on = selected == Some(i);
                            let p = ui.painter();
                            if on {
                                notched_fill(p, row, NOTCH_SM, if rr.hovered() { ACCENT_HOVER } else { ACCENT });
                            } else if rr.hovered() {
                                notched_fill(p, row, NOTCH_SM, SURFACE_3);
                            }
                            let c = if on { ON_ACCENT } else if rr.hovered() { INK } else { INK_MUTED };
                            shadow_text(p, pos2(row.min.x + SPACE_4 - 4.0, row.center().y), egui::Align2::LEFT_CENTER, item, font_body(), c);
                            if rr.clicked() {
                                picked = Some(i);
                            }
                        }
                    });
                });
                ui.allocate_rect(panel, Sense::hover());
            });
        // 고르거나, 목록·버튼 바깥을 누르면 닫는다
        let clicked_outside = ui.input(|i| i.pointer.any_click())
            && !resp.clicked()
            && ui.input(|i| i.pointer.interact_pos()).is_some_and(|pos| !area.response.rect.contains(pos));
        if picked.is_some() || clicked_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, open));
    picked
}

/// 작은 버튼: 키트의 키 칩/선택지와 같은 모양. on 이면 accent.
pub fn mini_button(ui: &mut Ui, label: &str, on: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_body(), INK);
    let (rect, resp) = ui.allocate_exact_size(vec2((galley.size().x + SPACE_3 * 2.0).max(24.0), 27.0), Sense::click());
    let enabled = ui.is_enabled();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let r = Rect::from_min_size(rect.min + vec2(0.0, if pressed { 2.0 } else { 0.0 }), vec2(rect.width(), 25.0));
    let p = ui.painter();
    if !pressed {
        notched_fill(p, r.translate(vec2(0.0, 2.0)), NOTCH_SM, EDGE);
    }
    let fill = if on {
        if resp.hovered() && enabled { ACCENT_HOVER } else { ACCENT }
    } else if resp.hovered() && enabled {
        white_a(0x52)
    } else {
        BEVEL_LIGHT
    };
    notched_fill(p, r, NOTCH_SM, fill);
    let color = if on { ON_ACCENT } else if enabled { INK } else { INK_MUTED };
    shadow_text(p, r.center() - vec2(0.0, 1.0), egui::Align2::CENTER_CENTER, label, font_body(), color);
    if resp.has_focus() {
        p.rect_stroke(r.expand(3.0), 0.0, Stroke::new(2.0, FOCUS), egui::StrokeKind::Outside);
    }
    resp
}

/// 작업 영역 제목
pub fn heading(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    shadow_text(ui.painter(), pos2(rect.min.x, rect.center().y), egui::Align2::LEFT_CENTER, text, font_display(), INK);
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(egui::RichText::new(text.into()).color(INK_MUTED).font(font_small()))
}

/// 입력 칸 (surface-0 + line-strong 1px). TextEdit 기본 스타일이 이미 그렇게 설정됨.
pub fn field(ui: &mut Ui, value: &mut String, width: f32, code: bool) -> Response {
    let mut te = egui::TextEdit::singleline(value)
        .desired_width(width)
        .min_size(vec2(width, BLOCK_HEIGHT))
        .align(egui::Align2::LEFT_CENTER);
    if code {
        te = te.font(font_code());
    }
    ui.add(te)
}

/// 투명 체커보드
pub fn checker(p: &egui::Painter, r: Rect, cell: f32) {
    p.rect_filled(r, 0.0, CHECKER_A);
    let cols = (r.width() / cell).ceil() as i32;
    let rows = (r.height() / cell).ceil() as i32;
    for y in 0..rows {
        for x in 0..cols {
            if (x + y) % 2 == 1 {
                let c = Rect::from_min_size(pos2(r.min.x + x as f32 * cell, r.min.y + y as f32 * cell), Vec2::splat(cell)).intersect(r);
                p.rect_filled(c, 0.0, CHECKER_B);
            }
        }
    }
}
