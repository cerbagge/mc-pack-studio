//! 픽셀 편집기 + 텍스처 애니메이션(.png.mcmeta).

use crate::pack::{Pack, Res, err};
use crate::theme;
use eframe::egui::{self, Color32, Rect, Sense, TextureHandle, TextureOptions, Ui, pos2, vec2};
use image::{Rgba, RgbaImage};
use serde_json::{Value, json};

pub const TOOLS: [&str; 4] = ["연필", "지우개", "채우기", "스포이트"];

pub struct PixelEditor {
    pub rel: String,
    img: Option<RgbaImage>,
    undo: Vec<RgbaImage>,
    redo: Vec<RgbaImage>,
    pub tool: usize,
    pub color: Color32,
    recent: Vec<Color32>,
    zoom: f32,
    pub grid: bool,
    tex: Option<TextureHandle>,
    tex_dirty: bool,
    frame: usize,
    pub anim: bool,
    pub frametime: f32,
    pub interpolate: bool,
    playing: bool,
    stroke: bool,
    pub dirty: bool,
    hover: Option<(u32, u32)>,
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
            recent: vec![],
            zoom: 0.0,
            grid: true,
            tex: None,
            tex_dirty: true,
            frame: 0,
            anim: false,
            frametime: 2.0,
            interpolate: false,
            playing: true,
            stroke: false,
            dirty: false,
            hover: None,
        }
    }
}

impl PixelEditor {
    pub fn is_open(&self) -> bool {
        self.img.is_some()
    }

    pub fn load(&mut self, rel: &str, png: &[u8], mcmeta: Option<&[u8]>) -> Res<()> {
        let img = image::load_from_memory(png).map_err(err("PNG 읽기 실패"))?.to_rgba8();
        *self = PixelEditor { color: self.color, recent: std::mem::take(&mut self.recent), tool: self.tool, grid: self.grid, ..Default::default() };
        self.rel = rel.to_string();
        if let Some(meta) = mcmeta.and_then(|m| serde_json::from_slice::<Value>(m).ok()) {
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
        *self = PixelEditor { color: self.color, recent: std::mem::take(&mut self.recent), ..Default::default() };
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

    fn push_undo(&mut self) {
        if let Some(img) = &self.img {
            self.undo.push(img.clone());
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    fn undo(&mut self) {
        if let (Some(prev), Some(cur)) = (self.undo.pop(), self.img.take()) {
            self.redo.push(cur);
            self.img = Some(prev);
            self.tex_dirty = true;
            self.dirty = true;
        }
    }
    fn redo(&mut self) {
        if let (Some(next), Some(cur)) = (self.redo.pop(), self.img.take()) {
            self.undo.push(cur);
            self.img = Some(next);
            self.tex_dirty = true;
            self.dirty = true;
        }
    }

    fn use_color(&mut self, c: Color32) {
        self.color = c;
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

    pub fn mcmeta(&self) -> Option<Value> {
        (self.anim && self.frames() > 1).then(|| {
            let mut a = json!({ "frametime": self.frametime.round().max(1.0) as u32 });
            if self.interpolate {
                a["interpolate"] = json!(true);
            }
            json!({ "animation": a })
        })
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
        Ok(format!("{} 을(를) 팩에 저장했습니다{}.", self.rel, if self.mcmeta().is_some() { " (애니메이션 포함)" } else { "" }))
    }

    fn apply_tool(&mut self, x: u32, y: u32) {
        let (x0, y0, w, h) = self.region();
        let (ax, ay) = (x0 + x, y0 + y);
        let c = self.color;
        let img = self.img.as_mut().unwrap();
        match self.tool {
            0 => img.put_pixel(ax, ay, Rgba([c.r(), c.g(), c.b(), c.a()])),
            1 => img.put_pixel(ax, ay, Rgba([0, 0, 0, 0])),
            2 => flood(img, ax, ay, Rgba([c.r(), c.g(), c.b(), c.a()]), (x0, y0, w, h)),
            _ => {
                let p = img.get_pixel(ax, ay).0;
                self.use_color(Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]));
                self.tool = 0;
                return;
            }
        }
        self.tex_dirty = true;
        self.dirty = true;
    }

    fn add_frame(&mut self) {
        self.push_undo();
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
        self.push_undo();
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

    /// 편집기 본체. 반환: 사용자에게 보여 줄 메시지
    pub fn ui(&mut self, ui: &mut Ui) {
        let Some(img) = &self.img else {
            theme::muted(ui, "아이템 목록에서 고르거나, 위에서 텍스처 경로를 입력해 여십시오.");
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
        // 단축키
        let (z, y) = ui.input(|i| (i.modifiers.command && i.key_pressed(egui::Key::Z), i.modifiers.command && i.key_pressed(egui::Key::Y)));
        if z {
            self.undo();
        }
        if y {
            self.redo();
        }

        ui.horizontal_top(|ui| {
            // 왼쪽: 도구
            ui.vertical(|ui| {
                ui.set_width(150.0);
                for (i, t) in TOOLS.iter().enumerate() {
                    let kind = if self.tool == i { theme::Kind::On } else { theme::Kind::Normal };
                    if theme::block_button(ui, t, kind, Some(140.0)).clicked() {
                        self.tool = i;
                    }
                }
                ui.add_space(theme::SPACE_3);
                ui.horizontal(|ui| {
                    if ui.add_enabled_ui(!self.undo.is_empty(), |ui| theme::mini_button(ui, "되돌리기", false)).inner.clicked() {
                        self.undo();
                    }
                    if ui.add_enabled_ui(!self.redo.is_empty(), |ui| theme::mini_button(ui, "다시", false)).inner.clicked() {
                        self.redo();
                    }
                });
                ui.horizontal(|ui| {
                    theme::checkbox(ui, &mut self.grid);
                    ui.label("격자");
                });
            });

            // 가운데: 캔버스
            let (x0, y0, w, h) = self.region();
            let avail = ui.available_size() - vec2(240.0, 0.0);
            let fit = ((avail.x.min(avail.y - 30.0)) / w.max(h) as f32).floor().max(1.0);
            if self.zoom <= 0.0 {
                self.zoom = fit.min(32.0);
            }
            ui.vertical(|ui| {
                let size = vec2(w as f32 * self.zoom, h as f32 * self.zoom);
                let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
                let p = ui.painter_at(rect);
                p.rect_filled(rect.expand(8.0), 0.0, theme::SURFACE_0);
                theme::checker(&p, rect, (self.zoom * 4.0).max(6.0).min(16.0));
                let uv = Rect::from_min_max(pos2(x0 as f32 / iw as f32, y0 as f32 / ih as f32), pos2((x0 + w) as f32 / iw as f32, (y0 + h) as f32 / ih as f32));
                p.image(self.tex.as_ref().unwrap().id(), rect, uv, Color32::WHITE);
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
                self.hover = resp.hover_pos().map(|pos| {
                    (((pos.x - rect.min.x) / self.zoom) as u32, ((pos.y - rect.min.y) / self.zoom) as u32)
                }).filter(|(x, y)| *x < w && *y < h);
                if let Some((hx, hy)) = self.hover {
                    let cell = Rect::from_min_size(pos2(rect.min.x + hx as f32 * self.zoom, rect.min.y + hy as f32 * self.zoom), vec2(self.zoom, self.zoom));
                    p.rect_stroke(cell, 0.0, (1.0, theme::FOCUS), egui::StrokeKind::Inside);
                }
                let down = resp.is_pointer_button_down_on();
                if down {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let (px, py) = (((pos.x - rect.min.x) / self.zoom) as i64, ((pos.y - rect.min.y) / self.zoom) as i64);
                        if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h {
                            if !self.stroke {
                                if self.tool != 3 {
                                    self.push_undo();
                                    self.use_color(self.color);
                                }
                                self.stroke = true;
                                self.apply_tool(px as u32, py as u32);
                            } else if self.tool <= 1 {
                                self.apply_tool(px as u32, py as u32);
                            }
                        }
                    }
                } else {
                    self.stroke = false;
                }
                // 휠로 확대
                if resp.hovered() {
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll.abs() > 0.5 {
                        self.zoom = (self.zoom + scroll.signum()).clamp(1.0, 64.0);
                    }
                }
                ui.horizontal(|ui| {
                    theme::muted(ui, match self.hover {
                        Some((x, y)) => format!("x {x}, y {y}"),
                        None => format!("{w}×{h} · {:.0}배", self.zoom),
                    });
                });
            });

            // 오른쪽: 색과 프레임
            ui.vertical(|ui| {
                ui.set_width(220.0);
                theme::setting_row(ui, "색", |ui| {
                    ui.color_edit_button_srgba(&mut self.color);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    let recent = self.recent.clone();
                    for c in recent {
                        let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                        theme::checker(ui.painter(), r, 5.0);
                        ui.painter().rect_filled(r, 0.0, c);
                        ui.painter().rect_stroke(r, 0.0, (1.0, theme::LINE_STRONG), egui::StrokeKind::Inside);
                        if resp.clicked() {
                            self.color = c;
                        }
                    }
                });
                ui.add_space(theme::SPACE_5);
                let frames = self.frames();
                theme::setting_row(ui, "프레임", |ui| {
                    ui.label(format!("{} / {}", self.frame + 1, frames));
                });
                ui.horizontal_wrapped(|ui| {
                    for f in 0..frames as usize {
                        if theme::mini_button(ui, &(f + 1).to_string(), self.frame == f).clicked() {
                            self.frame = f;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if theme::mini_button(ui, "+ 프레임 추가", false).clicked() {
                        self.add_frame();
                    }
                    if ui.add_enabled_ui(frames > 1, |ui| theme::mini_button(ui, "× 삭제", false)).inner.clicked() {
                        self.delete_frame();
                    }
                });
                if frames > 1 {
                    ui.add_space(theme::SPACE_3);
                    theme::setting_row(ui, "애니메이션", |ui| {
                        theme::checkbox(ui, &mut self.anim);
                    });
                    theme::setting_row(ui, "프레임 시간", |ui| {
                        ui.label(format!("{:.0}틱", self.frametime));
                    });
                    theme::slider(ui, &mut self.frametime, 1.0..=40.0, 200.0);
                    theme::setting_row(ui, "부드럽게(interpolate)", |ui| {
                        theme::checkbox(ui, &mut self.interpolate);
                    });
                    // 미리보기
                    ui.horizontal(|ui| {
                        if theme::mini_button(ui, if self.playing { "■ 정지" } else { "▶ 재생" }, self.playing).clicked() {
                            self.playing = !self.playing;
                        }
                    });
                    let t = ui.input(|i| i.time);
                    let shown = if self.playing { ((t * 20.0 / self.frametime.max(1.0) as f64) as u32) % frames } else { self.frame as u32 };
                    let (r, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
                    theme::checker(ui.painter(), r, 8.0);
                    let uv = Rect::from_min_max(pos2(0.0, shown as f32 / frames as f32), pos2(1.0, (shown + 1) as f32 / frames as f32));
                    ui.painter().image(self.tex.as_ref().unwrap().id(), r, uv, Color32::WHITE);
                    if self.playing {
                        ui.ctx().request_repaint();
                    }
                    if self.anim {
                        theme::muted(ui, "저장하면 .png.mcmeta 가 함께 만들어집니다.");
                    } else {
                        theme::muted(ui, "애니메이션을 켜야 게임에서 프레임이 재생됩니다.");
                    }
                } else {
                    theme::muted(ui, "프레임을 추가하면 텍스처 애니메이션을 만들 수 있습니다.");
                }
            });
        });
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
    fn frames_and_mcmeta() {
        let mut ed = PixelEditor::default();
        ed.new_blank("assets/minecraft/textures/item/x.png", 16);
        assert!(ed.mcmeta().is_none());
        ed.add_frame();
        ed.add_frame();
        assert_eq!(ed.frames(), 3);
        ed.frametime = 4.0;
        assert_eq!(ed.mcmeta().unwrap(), json!({"animation": {"frametime": 4}}));
        ed.frame = 1;
        ed.delete_frame();
        assert_eq!(ed.frames(), 2);
        ed.undo();
        assert_eq!(ed.frames(), 3);
    }
}
