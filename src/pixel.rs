//! 픽셀 편집기 + 텍스처 애니메이션(.png.mcmeta).

use crate::pack::{Pack, Res, err};
use crate::colorpick::ColorPicker;
use crate::settings::{BgStyle, CanvasStyle, HighlightStyle};
use crate::theme;
use eframe::egui::{self, Color32, Rect, Sense, TextureHandle, TextureOptions, Ui, pos2, vec2};
use image::{Rgba, RgbaImage};
use serde_json::{Value, json};

pub const TOOLS: [&str; 4] = ["연필", "지우개", "채우기", "스포이트"];

pub struct PixelEditor {
    pub rel: String,
    img: Option<RgbaImage>,
    /// (작업 이름, 작업 전 이미지)
    undo: Vec<(String, RgbaImage)>,
    redo: Vec<(String, RgbaImage)>,
    pub tool: usize,
    pub color: Color32,
    /// 보조 색 (우클릭으로 칠한다)
    pub color2: Color32,
    recent: Vec<Color32>,
    zoom: f32,
    /// 휠(가운데 버튼) 드래그로 옮긴 캔버스 위치
    pan: egui::Vec2,
    panning: bool,
    /// 이번 획을 우클릭(보조 색)으로 그리는지
    stroke_alt: bool,
    /// 색 선택 창이 보조 색을 고르는 중인지
    picking_alt: bool,
    pub grid: bool,
    tex: Option<TextureHandle>,
    tex_dirty: bool,
    frame: usize,
    pub anim: bool,
    pub frametime: f32,
    pub interpolate: bool,
    playing: bool,
    stroke: bool,
    /// 이번 획을 시작하기 전 상태 (작업 이름, 이미지, 수정됨 여부). 획이 끝날 때 바뀌었으면 히스토리에 남긴다.
    before: Option<(String, RgbaImage, bool)>,
    pub dirty: bool,
    /// 프레임(애니메이션) 패널을 숨긴다 (스킨 편집용)
    pub hide_frames: bool,
    /// 모델이 실제로 쓰는 픽셀 (너비 × 한 프레임 높이). 이 부분은 배경을 파랑·빨강 체크무늬로 강조한다.
    pub used: Option<Vec<bool>>,
    /// 캔버스 배경·강조 표시 방식 (설정 화면에서 바꾼다)
    pub style: CanvasStyle,
    hover: Option<(u32, u32)>,
    picker: ColorPicker,
    /// .mcmeta 에서 animation 말고 다른 항목 (GUI 그림의 9분할 설정 등). 저장할 때 그대로 남긴다.
    extra_meta: serde_json::Map<String, Value>,
}

impl Default for PixelEditor {
    fn default() -> Self {
        PixelEditor {
            rel: String::new(),
            img: None,
            undo: vec![],
            redo: vec![],
            tool: 0,
            color: Color32::from_rgb(0x3c, 0x85, 0x27),
            color2: Color32::WHITE,
            recent: vec![],
            zoom: 0.0,
            pan: egui::Vec2::ZERO,
            panning: false,
            stroke_alt: false,
            picking_alt: false,
            grid: true,
            tex: None,
            tex_dirty: true,
            frame: 0,
            anim: false,
            frametime: 2.0,
            interpolate: false,
            playing: true,
            stroke: false,
            before: None,
            dirty: false,
            hide_frames: false,
            used: None,
            style: CanvasStyle::default(),
            hover: None,
            picker: ColorPicker::default(),
            extra_meta: serde_json::Map::new(),
        }
    }
}

impl PixelEditor {
    pub fn is_open(&self) -> bool {
        self.img.is_some()
    }

    pub fn load(&mut self, rel: &str, png: &[u8], mcmeta: Option<&[u8]>) -> Res<()> {
        self.used = None;
        let img = image::load_from_memory(png).map_err(err("PNG 읽기 실패"))?.to_rgba8();
        *self = PixelEditor { color: self.color, color2: self.color2, recent: std::mem::take(&mut self.recent), tool: self.tool, grid: self.grid, hide_frames: self.hide_frames, ..Default::default() };
        self.rel = rel.to_string();
        if let Some(meta) = mcmeta.and_then(|m| serde_json::from_slice::<Value>(m).ok()) {
            if let Some(o) = meta.as_object() {
                self.extra_meta = o.iter().filter(|(k, _)| *k != "animation").map(|(k, v)| (k.clone(), v.clone())).collect();
            }
            let a = &meta["animation"];
            if a.is_object() {
                self.anim = true;
                self.frametime = a["frametime"].as_f64().unwrap_or(1.0) as f32;
                self.interpolate = a["interpolate"].as_bool().unwrap_or(false);
            }
        }
        self.img = Some(img);
        Ok(())
    }

    pub fn new_blank(&mut self, rel: &str, size: u32) {
        *self = PixelEditor { color: self.color, color2: self.color2, recent: std::mem::take(&mut self.recent), hide_frames: self.hide_frames, ..Default::default() };
        self.rel = rel.to_string();
        self.img = Some(RgbaImage::new(size, size));
        self.dirty = true;
    }

    fn frames(&self) -> u32 {
        let Some(img) = &self.img else { return 1 };
        if self.anim && img.height() > img.width() && img.height() % img.width() == 0 { img.height() / img.width() } else { 1 }
    }

    /// 현재 편집 영역 (x0, y0, w, h)
    fn region(&self) -> (u32, u32, u32, u32) {
        let img = self.img.as_ref().unwrap();
        if self.frames() > 1 {
            let w = img.width();
            (0, self.frame as u32 * w, w, w)
        } else {
            (0, 0, img.width(), img.height())
        }
    }

    fn push_undo(&mut self, label: &str) {
        if let Some(img) = &self.img {
            self.undo.push((label.to_string(), img.clone()));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    /// 캔버스를 누른 순간
    fn begin_stroke(&mut self, x: u32, y: u32, alt: bool) {
        self.stroke_alt = alt;
        if self.tool != 3 {
            if let Some(img) = &self.img {
                self.before = Some((TOOLS[self.tool].to_string(), img.clone(), self.dirty));
            }
            if self.tool != 1 {
                let c = self.stroke_color();
                self.remember(c);
            }
        }
        self.stroke = true;
        self.apply_tool(x, y);
    }

    /// 누른 채로 끌 때 (연필·지우개만 이어 그린다)
    fn continue_stroke(&mut self, x: u32, y: u32) {
        if self.before.is_some() && self.tool <= 1 {
            self.apply_tool(x, y);
        }
    }

    /// 손을 뗐을 때: 실제로 바뀐 경우에만 히스토리에 남긴다
    fn end_stroke(&mut self) {
        self.stroke = false;
        if let Some((label, prev, was_dirty)) = self.before.take() {
            if self.img.as_ref() != Some(&prev) {
                self.undo.push((label, prev));
                if self.undo.len() > 100 {
                    self.undo.remove(0);
                }
                self.redo.clear();
            } else {
                self.dirty = was_dirty;
            }
        }
    }

    pub fn open_picker(&mut self) {
        self.picking_alt = false;
        self.picker.open_with(self.color);
    }

    /// 이번 획에 쓰는 색 (좌클릭 = 주 색, 우클릭 = 보조 색)
    fn stroke_color(&self) -> Color32 {
        if self.stroke_alt { self.color2 } else { self.color }
    }

    /// 스킨 편집용: 프레임 패널을 숨긴 편집기
    pub fn for_skin() -> Self {
        PixelEditor { hide_frames: true, ..Default::default() }
    }

    pub fn image(&self) -> Option<&RgbaImage> {
        self.img.as_ref()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let (Some((label, prev)), Some(cur)) = (self.undo.pop(), self.img.take()) {
            self.redo.push((label, cur));
            self.img = Some(prev);
            self.tex_dirty = true;
            self.dirty = true;
        }
    }
    pub fn redo(&mut self) {
        if let (Some((label, next)), Some(cur)) = (self.redo.pop(), self.img.take()) {
            self.undo.push((label, cur));
            self.img = Some(next);
            self.tex_dirty = true;
            self.dirty = true;
        }
    }

    fn use_color(&mut self, c: Color32) {
        self.color = c;
        self.remember(c);
    }

    fn use_color2(&mut self, c: Color32) {
        self.color2 = c;
        self.remember(c);
    }

    /// 최근 색 목록에 넣는다
    fn remember(&mut self, c: Color32) {
        self.recent.retain(|x| *x != c);
        self.recent.insert(0, c);
        self.recent.truncate(16);
    }

    pub fn png_bytes(&self) -> Option<Vec<u8>> {
        let img = self.img.as_ref()?;
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).ok()?;
        Some(out.into_inner())
    }

    fn animated(&self) -> bool {
        self.anim && self.frames() > 1
    }

    pub fn mcmeta(&self) -> Option<Value> {
        let mut m = self.extra_meta.clone();
        if self.animated() {
            let mut a = json!({ "frametime": self.frametime.round().max(1.0) as u32 });
            if self.interpolate {
                a["interpolate"] = json!(true);
            }
            m.insert("animation".into(), a);
        }
        (!m.is_empty()).then_some(Value::Object(m))
    }

    pub fn save(&mut self, pack: &Pack) -> Res<String> {
        if self.rel.trim().is_empty() {
            return Err("저장할 경로를 입력하십시오 (예: assets/minecraft/textures/item/apple.png).".into());
        }
        let bytes = self.png_bytes().ok_or("열린 텍스처가 없습니다.")?;
        pack.write(&self.rel, &bytes)?;
        let meta_rel = format!("{}.mcmeta", self.rel);
        match self.mcmeta() {
            Some(m) => pack.write_json(&meta_rel, &m)?,
            None => pack.remove(&meta_rel),
        }
        self.dirty = false;
        Ok(format!("{} 을(를) 팩에 저장했습니다{}.", self.rel, if self.animated() { " (애니메이션 포함)" } else { "" }))
    }

    fn apply_tool(&mut self, x: u32, y: u32) {
        let (x0, y0, w, h) = self.region();
        let (ax, ay) = (x0 + x, y0 + y);
        let c = self.stroke_color();
        let img = self.img.as_mut().unwrap();
        match self.tool {
            0 => img.put_pixel(ax, ay, Rgba([c.r(), c.g(), c.b(), c.a()])),
            1 => img.put_pixel(ax, ay, Rgba([0, 0, 0, 0])),
            2 => flood(img, ax, ay, Rgba([c.r(), c.g(), c.b(), c.a()]), (x0, y0, w, h)),
            _ => {
                let p = img.get_pixel(ax, ay).0;
                let picked = Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]);
                if self.stroke_alt {
                    self.use_color2(picked);
                } else {
                    self.use_color(picked);
                }
                self.tool = 0;
                return;
            }
        }
        self.tex_dirty = true;
        self.dirty = true;
    }

    fn add_frame(&mut self) {
        self.push_undo("프레임 추가");
        let (_, y0, w, _) = self.region();
        let img = self.img.as_ref().unwrap();
        let mut bigger = RgbaImage::new(img.width(), img.height() + w);
        image::imageops::replace(&mut bigger, img, 0, 0);
        let cur = image::imageops::crop_imm(img, 0, y0, w, w).to_image();
        image::imageops::replace(&mut bigger, &cur, 0, img.height() as i64);
        self.img = Some(bigger);
        self.anim = true;
        self.frame = self.frames() as usize - 1;
        self.tex_dirty = true;
        self.dirty = true;
    }

    fn delete_frame(&mut self) {
        if self.frames() <= 1 {
            return;
        }
        self.push_undo("프레임 삭제");
        let img = self.img.as_ref().unwrap();
        let w = img.width();
        let mut out = RgbaImage::new(w, img.height() - w);
        let mut dst = 0;
        for f in 0..self.frames() {
            if f as usize == self.frame {
                continue;
            }
            let part = image::imageops::crop_imm(img, 0, f * w, w, w).to_image();
            image::imageops::replace(&mut out, &part, 0, (dst * w) as i64);
            dst += 1;
        }
        self.img = Some(out);
        self.frame = self.frame.min(self.frames() as usize - 1);
        self.tex_dirty = true;
        self.dirty = true;
    }

    /// 편집기 본체: 왼쪽 도구 열 | 가운데 캔버스 | 오른쪽 패널(미리보기·프레임·히스토리)
    pub fn ui(&mut self, ui: &mut Ui) {
        let Some(img) = &self.img else {
            return;
        };
        let (iw, ih) = (img.width(), img.height());
        if self.tex_dirty || self.tex.is_none() {
            let ci = egui::ColorImage::from_rgba_unmultiplied([iw as usize, ih as usize], img.as_raw());
            match &mut self.tex {
                Some(t) => t.set(ci, TextureOptions::NEAREST),
                None => self.tex = Some(ui.ctx().load_texture("pixel-editor", ci, TextureOptions::NEAREST)),
            }
            self.tex_dirty = false;
        }
        if !self.picker.open {
            let (z, y) = ui.input(|i| (i.modifiers.command && i.key_pressed(egui::Key::Z), i.modifiers.command && i.key_pressed(egui::Key::Y)));
            if z {
                self.undo();
            }
            if y {
                self.redo();
            }
        }

        let area = ui.available_rect_before_wrap();
        let left_w = 72.0;
        let right_w = 300.0;
        let gap = theme::SPACE_5;
        let left = Rect::from_min_max(area.min, pos2(area.min.x + left_w, area.max.y));
        let right = Rect::from_min_max(pos2(area.max.x - right_w, area.min.y), area.max);
        let center = Rect::from_min_max(pos2(left.max.x + gap, area.min.y), pos2(right.min.x - gap, area.max.y));

        self.tools_column(ui, left);
        self.canvas(ui, center, iw, ih);
        let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(right));
        egui::ScrollArea::vertical().id_salt("pixel-right").auto_shrink([false, false]).show(&mut rui, |ui| {
            self.side_panels(ui, right_w - 12.0, iw, ih);
        });
        ui.allocate_rect(area, Sense::hover());

        if let Some(c) = self.picker.show(ui.ctx(), &self.recent) {
            if self.picking_alt {
                self.use_color2(c);
            } else {
                self.use_color(c);
            }
        }
    }

    fn tools_column(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter();
        let col = Rect::from_min_size(r.min + vec2(2.0, 2.0), vec2(r.width() - 4.0, (TOOLS.len() as f32) * 60.0 + 100.0));
        theme::notched_fill(p, Rect::from_min_max(col.min - vec2(2.0, 2.0), col.max + vec2(2.0, 6.0)), theme::NOTCH_MD + 2.0, theme::EDGE);
        theme::notched_fill(p, col.translate(vec2(0.0, 4.0)), theme::NOTCH_MD, theme::BLOCK_SHADOW);
        theme::notched_fill(p, col, theme::NOTCH_MD, theme::SURFACE_1);
        for (i, name) in TOOLS.iter().enumerate() {
            let b = Rect::from_center_size(pos2(col.center().x, col.min.y + 34.0 + i as f32 * 60.0), vec2(48.0, 48.0));
            let resp = ui.interact(b, ui.scope_id().with(("tool", i)), Sense::click()).on_hover_text(*name);
            let on = self.tool == i;
            let p = ui.painter();
            theme::notched_fill(p, b.translate(vec2(0.0, 2.0)), theme::NOTCH_SM, theme::EDGE);
            let fill = if on { theme::ACCENT } else if resp.hovered() { theme::SURFACE_3 } else { theme::SURFACE_2 };
            theme::notched_fill(p, b, theme::NOTCH_SM, fill);
            paint_icon(p, b.center(), TOOL_ICONS[i], if on { theme::ON_ACCENT } else { theme::INK }, if on { theme::ACCENT_TEXT } else { theme::INK_MUTED });
            if resp.clicked() {
                self.tool = i;
            }
        }
        // 주 색(앞, 좌클릭)과 보조 색(뒤, 우클릭). 누르면 그 색의 선택 창이 열린다.
        let c = pos2(col.center().x, col.min.y + 34.0 + TOOLS.len() as f32 * 60.0 + 12.0);
        let sw2 = Rect::from_center_size(c + vec2(8.0, 8.0), vec2(38.0, 38.0));
        let sw = Rect::from_center_size(c - vec2(7.0, 7.0), vec2(38.0, 38.0));
        // 보조 색을 먼저 등록해야 겹친 부분에서 주 색이 눌린다
        let resp2 = ui.interact(sw2, ui.scope_id().with("swatch2"), Sense::click()).on_hover_text("보조 색 (우클릭으로 칠하기)");
        let resp = ui.interact(sw, ui.scope_id().with("swatch"), Sense::click()).on_hover_text("주 색 (좌클릭으로 칠하기)");
        let p = ui.painter();
        for (r, color, hovered) in [(sw2, self.color2, resp2.hovered() && !resp.hovered()), (sw, self.color, resp.hovered())] {
            theme::notched_fill(p, r.expand(2.0).translate(vec2(0.0, 2.0)), theme::NOTCH_SM, theme::EDGE);
            theme::notched_fill(p, r.expand(2.0), theme::NOTCH_SM, theme::EDGE);
            theme::checker(p, r, 8.0);
            theme::notched_fill(p, r, theme::NOTCH_SM, color);
            if hovered {
                p.rect_stroke(r.expand(2.0), 0.0, (2.0, theme::FOCUS), egui::StrokeKind::Outside);
            }
        }
        // 오른쪽 위 빈칸의 바꾸기 단추: 주 색과 보조 색을 맞바꾼다
        let sw_swap = Rect::from_min_max(pos2(sw.max.x + 1.0, sw.min.y - 2.0), pos2(sw2.max.x + 2.0, sw2.min.y - 1.0));
        let resp_swap = ui.interact(sw_swap, ui.scope_id().with("swap"), Sense::click()).on_hover_text("주 색 ↔ 보조 색 바꾸기");
        let ink = if resp_swap.hovered() { theme::FOCUS } else { theme::INK_MUTED };
        paint_swap_icon(ui.painter(), sw_swap, ink);
        if resp_swap.clicked() {
            std::mem::swap(&mut self.color, &mut self.color2);
        } else if resp.clicked() {
            self.picking_alt = false;
            self.picker.open_with(self.color);
        } else if resp2.clicked() {
            self.picking_alt = true;
            self.picker.open_with(self.color2);
        }
    }

    fn canvas(&mut self, ui: &mut Ui, area: Rect, iw: u32, ih: u32) {
        let (x0, y0, w, h) = self.region();
        let fit = ((area.width().min(area.height() - 40.0)) / w.max(h) as f32).floor().clamp(1.0, 48.0);
        if self.zoom <= 0.0 {
            self.zoom = fit;
        }
        let size = vec2(w as f32 * self.zoom, h as f32 * self.zoom);
        // 휠(가운데 버튼)을 누른 채 끌면 캔버스를 옮긴다
        let (middle, delta) = ui.input(|i| (i.pointer.button_down(egui::PointerButton::Middle), i.pointer.delta()));
        if middle && (self.panning || ui.rect_contains_pointer(area)) {
            self.panning = true;
            self.pan += delta;
        } else {
            self.panning = false;
        }
        let rect = Rect::from_center_size(pos2(area.center().x, area.min.y + (area.height() - 30.0) / 2.0) + self.pan, size);
        // 캔버스가 영역보다 크면 넘친 부분은 그리지 않으므로, 클릭도 보이는 부분에서만 받는다
        let resp = ui.interact(rect.intersect(area), ui.scope_id().with("canvas"), Sense::click_and_drag());
        let p = ui.painter_at(area);
        let mask = self.used.as_ref().filter(|m| self.style.hl_on && m.len() == (w * h) as usize).cloned();
        self.paint_background(&p, rect, w, h, mask.as_deref());
        let uv = Rect::from_min_max(pos2(x0 as f32 / iw as f32, y0 as f32 / ih as f32), pos2((x0 + w) as f32 / iw as f32, (y0 + h) as f32 / ih as f32));
        p.image(self.tex.as_ref().unwrap().id(), rect, uv, Color32::WHITE);
        if let (Some(m), HighlightStyle::Outline) = (&mask, self.style.hl_style) {
            self.paint_outline(&p, rect, w, h, m);
        }
        p.rect_stroke(rect, 0.0, (1.0, theme::LINE_STRONG), egui::StrokeKind::Outside);
        if self.grid && self.zoom >= 6.0 {
            for i in 1..w {
                let x = rect.min.x + i as f32 * self.zoom;
                p.line_segment([pos2(x, rect.min.y), pos2(x, rect.max.y)], (1.0, theme::GRID_LINE));
            }
            for i in 1..h {
                let yy = rect.min.y + i as f32 * self.zoom;
                p.line_segment([pos2(rect.min.x, yy), pos2(rect.max.x, yy)], (1.0, theme::GRID_LINE));
            }
        }
        self.hover = resp
            .hover_pos()
            .map(|pos| (((pos.x - rect.min.x) / self.zoom) as u32, ((pos.y - rect.min.y) / self.zoom) as u32))
            .filter(|(x, y)| *x < w && *y < h);
        if let Some((hx, hy)) = self.hover {
            let cell = Rect::from_min_size(pos2(rect.min.x + hx as f32 * self.zoom, rect.min.y + hy as f32 * self.zoom), vec2(self.zoom, self.zoom));
            p.rect_stroke(cell, 0.0, (1.0, theme::FOCUS), egui::StrokeKind::Inside);
        }
        // 좌클릭 = 주 색, 우클릭 = 보조 색 (가운데 버튼은 옮기기 전용)
        let (left, right) = ui.input(|i| (i.pointer.button_down(egui::PointerButton::Primary), i.pointer.button_down(egui::PointerButton::Secondary)));
        if resp.is_pointer_button_down_on() && (left || right) && !self.panning && !self.picker.open {
            if let Some(pos) = resp.interact_pointer_pos() {
                let (px, py) = (((pos.x - rect.min.x) / self.zoom) as i64, ((pos.y - rect.min.y) / self.zoom) as i64);
                if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h {
                    if !self.stroke {
                        self.begin_stroke(px as u32, py as u32, right && !left);
                    } else {
                        self.continue_stroke(px as u32, py as u32);
                    }
                }
            }
        } else if self.stroke {
            self.end_stroke();
        }
        if ui.rect_contains_pointer(area) && !self.picker.open {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.5 {
                self.zoom = (self.zoom + scroll.signum()).clamp(1.0, 64.0);
            }
        }
        let info = match self.hover {
            Some((x, y)) => format!("x {x}, y {y}   ·   {w}×{h}   ·   {:.0}배", self.zoom),
            None => format!("{w}×{h}   ·   {:.0}배", self.zoom),
        };
        theme::shadow_text(&p, pos2(area.min.x + 4.0, area.max.y - 14.0), egui::Align2::LEFT_CENTER, &info, theme::font_small(), theme::INK_MUTED);
    }

    /// 캔버스 배경: 설정에 따라 체크무늬나 단색, 모델이 쓰는 영역은 강조 색으로
    fn paint_background(&self, p: &egui::Painter, rect: Rect, w: u32, h: u32, mask: Option<&[bool]>) {
        let s = &self.style;
        let rgb = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
        let cell = s.bg_cell.max(1);
        let mut mesh = egui::Mesh::default();
        for y in 0..h {
            for x in 0..w {
                let odd = ((x / cell) + (y / cell)) % 2 == 1;
                let used = mask.is_some_and(|m| m[(y * w + x) as usize]);
                let c = if used && s.hl_style != HighlightStyle::Outline {
                    match s.hl_style {
                        HighlightStyle::Checker if odd => rgb(s.hl_b),
                        _ => rgb(s.hl_a),
                    }
                } else {
                    match s.bg_style {
                        BgStyle::Checker if odd => rgb(s.bg_b),
                        _ => rgb(s.bg_a),
                    }
                };
                mesh.add_colored_rect(Rect::from_min_size(pos2(rect.min.x + x as f32 * self.zoom, rect.min.y + y as f32 * self.zoom), vec2(self.zoom, self.zoom)), c);
            }
        }
        p.add(egui::Shape::mesh(mesh));
    }

    /// 강조 방식이 "테두리"일 때: 쓰는 영역의 바깥 경계선을 그림 위에 그린다
    fn paint_outline(&self, p: &egui::Painter, rect: Rect, w: u32, h: u32, mask: &[bool]) {
        let c = self.style.hl_a;
        let stroke = (2.0, Color32::from_rgb(c[0], c[1], c[2]));
        let at = |x: i64, y: i64| x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h && mask[(y as u32 * w + x as u32) as usize];
        let z = self.zoom;
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                if !at(x, y) {
                    continue;
                }
                let (l, t) = (rect.min.x + x as f32 * z, rect.min.y + y as f32 * z);
                if !at(x, y - 1) {
                    p.line_segment([pos2(l, t), pos2(l + z, t)], stroke);
                }
                if !at(x, y + 1) {
                    p.line_segment([pos2(l, t + z), pos2(l + z, t + z)], stroke);
                }
                if !at(x - 1, y) {
                    p.line_segment([pos2(l, t), pos2(l, t + z)], stroke);
                }
                if !at(x + 1, y) {
                    p.line_segment([pos2(l + z, t), pos2(l + z, t + z)], stroke);
                }
            }
        }
    }

    fn side_panels(&mut self, ui: &mut Ui, width: f32, iw: u32, ih: u32) {
        let frames = self.frames();
        let tex_id = self.tex.as_ref().unwrap().id();
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        let t = ui.input(|i| i.time);
        // 미리보기
        theme::panel(ui, width, |ui| {
            theme::section(ui, "미리보기");
            let w = ui.available_width();
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(112.0, 112.0), Sense::hover());
                theme::checker(ui.painter(), r, 8.0);
                let shown = if self.playing && frames > 1 { ((t * 20.0 / self.frametime.max(1.0) as f64) as u32) % frames } else { self.frame as u32 };
                let uv = Rect::from_min_max(pos2(0.0, shown as f32 / frames as f32), pos2(1.0, (shown + 1) as f32 / frames as f32));
                ui.painter().image(tex_id, r, uv, Color32::WHITE);
                ui.vertical(|ui| {
                    let fw = iw;
                    let fh = if frames > 1 { iw } else { ih };
                    ui.label(egui::RichText::new(format!("W  {fw}")).font(theme::font_code()));
                    ui.label(egui::RichText::new(format!("H  {fh}")).font(theme::font_code()));
                    ui.label(egui::RichText::new(format!("프레임  {frames}")).font(theme::font_code()));
                });
            });
            ui.add_space(theme::SPACE_3);
            ui.horizontal(|ui| {
                if theme::mini_button(ui, "−", false).clicked() {
                    self.zoom = (self.zoom - 1.0).max(1.0);
                }
                theme::slider(ui, &mut self.zoom, 1.0..=64.0, w - 120.0);
                if theme::mini_button(ui, "+", false).clicked() {
                    self.zoom = (self.zoom + 1.0).min(64.0);
                }
                ui.label(egui::RichText::new(format!("{:.0}배", self.zoom.round())).font(theme::font_small()));
            });
            self.zoom = self.zoom.round();
        });
        ui.add_space(theme::SPACE_3);

        if !self.hide_frames {
        // 프레임 (레이어 자리)
        theme::panel(ui, width, |ui| {
            theme::section(ui, "프레임");
            let w = ui.available_width();
            for f in 0..frames as usize {
                let (row, resp) = ui.allocate_exact_size(vec2(w, 44.0), Sense::click());
                let on = self.frame == f;
                let p = ui.painter();
                if on {
                    theme::notched_fill(p, row, theme::NOTCH_SM, theme::ACCENT);
                } else if resp.hovered() {
                    theme::notched_fill(p, row, theme::NOTCH_SM, theme::SURFACE_3);
                }
                let thumb = Rect::from_min_size(pos2(row.min.x + 6.0, row.min.y + 6.0), vec2(32.0, 32.0));
                theme::checker(p, thumb, 4.0);
                let uv = Rect::from_min_max(pos2(0.0, f as f32 / frames as f32), pos2(1.0, (f + 1) as f32 / frames as f32));
                p.image(tex_id, thumb, uv, Color32::WHITE);
                theme::shadow_text(p, pos2(thumb.max.x + 12.0, row.center().y), egui::Align2::LEFT_CENTER, &format!("프레임 {}", f + 1), theme::font_body(), if on { theme::ON_ACCENT } else { theme::INK });
                if resp.clicked() {
                    self.frame = f;
                }
            }
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                if theme::mini_button(ui, "+ 프레임 추가", false).clicked() {
                    self.add_frame();
                }
                ui.add_enabled_ui(frames > 1, |ui| {
                    if theme::mini_button(ui, "× 삭제", false).clicked() {
                        self.delete_frame();
                    }
                });
            });
            if frames > 1 {
                ui.add_space(theme::SPACE_3);
                theme::setting_row(ui, "애니메이션", |ui| {
                    theme::checkbox(ui, &mut self.anim);
                });
                theme::setting_row(ui, "프레임 시간", |ui| {
                    ui.label(format!("{:.0}틱", self.frametime));
                });
                theme::slider(ui, &mut self.frametime, 1.0..=40.0, w - 8.0);
                theme::setting_row(ui, "부드럽게", |ui| {
                    theme::checkbox(ui, &mut self.interpolate);
                });
                if theme::mini_button(ui, if self.playing { "■ 정지" } else { "▶ 재생" }, self.playing).clicked() {
                    self.playing = !self.playing;
                }
            }
        });
        ui.add_space(theme::SPACE_3);

        }
        // 히스토리: 누르면 그 단계로 되돌아간다
        theme::panel(ui, width, |ui| {
            theme::section(ui, "히스토리");
            let w = ui.available_width();
            let mut goto: Option<i64> = None;
            let n_undo = self.undo.len();
            let labels: Vec<(String, bool)> = std::iter::once(("열기".to_string(), true))
                .chain(self.undo.iter().map(|(l, _)| (l.clone(), true)))
                .chain(self.redo.iter().rev().map(|(l, _)| (l.clone(), false)))
                .collect();
            // labels[0] = 처음 상태, labels[k] = k 번째 작업 후 (k <= n_undo 이면 적용됨)
            for (k, (label, applied)) in labels.iter().enumerate() {
                let (row, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
                let current = k == n_undo;
                let p = ui.painter();
                if current {
                    theme::notched_fill(p, row, theme::NOTCH_SM, theme::ACCENT);
                } else if resp.hovered() {
                    theme::notched_fill(p, row, theme::NOTCH_SM, theme::SURFACE_3);
                }
                let color = if current { theme::ON_ACCENT } else if *applied { theme::INK } else { theme::INK_MUTED };
                theme::shadow_text(p, pos2(row.min.x + 10.0, row.center().y), egui::Align2::LEFT_CENTER, label, theme::font_body(), color);
                if resp.clicked() {
                    goto = Some(k as i64);
                }
            }
            if let Some(k) = goto {
                while (self.undo.len() as i64) > k {
                    self.undo();
                }
                while (self.undo.len() as i64) < k && !self.redo.is_empty() {
                    self.redo();
                }
            }
        });
    }
}

/// 8×8 도구 아이콘: X = 진한 색, O = 보조 색
const TOOL_ICONS: [[&str; 8]; 4] = [
    ["......XX", ".....XOX", "....XOX.", "...XOX..", "..XOX...", ".XOX....", "XXX.....", "XX......"],
    ["........", "....XXXX", "...XOOOX", "..XOOOX.", ".XXXXX..", "XOOOX...", "XXXX....", "........"],
    ["..XX....", ".X..X...", "XXXXXX..", "XOOOOX.X", "XOOOOXXX", ".XOOX..X", "..XX....", "........"],
    // 스포이트: 위쪽 큰 고무 꼭지 + 가는 유리관 (연필과 구별되게)
    [".....XX.", "....XXXX", "...XXXXX", "..XXXXX.", "...OXX..", "..O.....", ".O......", "O......."],
];

fn paint_icon(p: &egui::Painter, center: egui::Pos2, icon: [&str; 8], ink: Color32, sub: Color32) {
    let s = 4.0;
    let origin = center - vec2(16.0, 16.0);
    for (y, row) in icon.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            let c = match ch {
                'X' => ink,
                'O' => sub,
                _ => continue,
            };
            p.rect_filled(Rect::from_min_size(origin + vec2(x as f32 * s, y as f32 * s), vec2(s, s)), 0.0, c);
        }
    }
}

/// 영역 안 4방향 채우기
pub fn flood(img: &mut RgbaImage, x: u32, y: u32, new: Rgba<u8>, region: (u32, u32, u32, u32)) {
    let (x0, y0, w, h) = region;
    let target = *img.get_pixel(x, y);
    if target == new {
        return;
    }
    let mut stack = vec![(x, y)];
    while let Some((cx, cy)) = stack.pop() {
        if *img.get_pixel(cx, cy) != target {
            continue;
        }
        img.put_pixel(cx, cy, new);
        if cx > x0 {
            stack.push((cx - 1, cy));
        }
        if cx + 1 < x0 + w {
            stack.push((cx + 1, cy));
        }
        if cy > y0 {
            stack.push((cx, cy - 1));
        }
        if cy + 1 < y0 + h {
            stack.push((cx, cy + 1));
        }
    }
}

/// 색 바꾸기 아이콘: 왼쪽 아래와 오른쪽 위를 잇는 꺾인 양쪽 화살표
fn paint_swap_icon(p: &egui::Painter, r: Rect, c: Color32) {
    let r = r.shrink(2.0);
    let stroke = (2.0, c);
    let (a, corner, b) = (pos2(r.min.x + 1.0, r.max.y), pos2(r.min.x + 1.0, r.min.y + 1.0), pos2(r.max.x, r.min.y + 1.0));
    p.line_segment([a, corner], stroke);
    p.line_segment([corner, b], stroke);
    // 아래쪽 화살촉과 오른쪽 화살촉
    p.line_segment([a, a + vec2(-3.0, -3.0)], stroke);
    p.line_segment([a, a + vec2(3.0, -3.0)], stroke);
    p.line_segment([b, b + vec2(-3.0, -3.0)], stroke);
    p.line_segment([b, b + vec2(-3.0, 3.0)], stroke);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flood_stays_in_region() {
        let mut img = RgbaImage::new(4, 8);
        flood(&mut img, 0, 0, Rgba([255, 0, 0, 255]), (0, 0, 4, 4));
        assert_eq!(img.get_pixel(3, 3).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(0, 4).0, [0, 0, 0, 0]);
    }

    #[test]
    fn history_only_when_changed() {
        let mut ed = PixelEditor::default();
        ed.new_blank("assets/minecraft/textures/item/x.png", 16);
        ed.dirty = false;
        // 빈 픽셀을 지우개로 눌러도 바뀐 것이 없으므로 기록하지 않는다
        ed.tool = 1;
        ed.begin_stroke(0, 0, false);
        ed.end_stroke();
        assert!(!ed.can_undo());
        assert!(!ed.dirty);
        // 연필로 칠하면 한 번 기록한다
        ed.tool = 0;
        ed.begin_stroke(0, 0, false);
        ed.continue_stroke(1, 0);
        ed.end_stroke();
        assert_eq!(ed.undo.len(), 1);
        assert!(ed.dirty);
    }

    #[test]
    fn right_click_paints_secondary_and_skin_keeps_frames_hidden() {
        let mut ed = PixelEditor::for_skin();
        ed.color2 = Color32::from_rgb(10, 20, 30);
        ed.new_blank("skin.png", 64);
        assert!(ed.hide_frames);
        ed.begin_stroke(0, 0, true);
        ed.end_stroke();
        ed.begin_stroke(1, 0, false);
        ed.end_stroke();
        let img = ed.image().unwrap();
        assert_eq!(img.get_pixel(0, 0).0, [10, 20, 30, 255]);
        assert_eq!(img.get_pixel(1, 0).0, [0x3c, 0x85, 0x27, 255]);
    }

    #[test]
    fn frames_and_mcmeta() {
        let mut ed = PixelEditor::default();
        ed.new_blank("assets/minecraft/textures/item/x.png", 16);
        assert!(ed.mcmeta().is_none());
        ed.add_frame();
        ed.add_frame();
        assert_eq!(ed.frames(), 3);
        ed.frametime = 4.0;
        assert_eq!(ed.mcmeta().unwrap(), json!({"animation": {"frametime": 4}}));
        // GUI 그림의 9분할 설정은 애니메이션이 없어도 남는다
        let gui = json!({"gui": {"scaling": {"type": "nine_slice", "width": 200, "height": 20, "border": 3}}});
        let mut g = PixelEditor::default();
        g.load("x.png", &ed.png_bytes().unwrap(), Some(gui.to_string().as_bytes())).unwrap();
        assert_eq!(g.mcmeta().unwrap(), gui);
        ed.frame = 1;
        ed.delete_frame();
        assert_eq!(ed.frames(), 2);
        ed.undo();
        assert_eq!(ed.frames(), 3);
    }
}
