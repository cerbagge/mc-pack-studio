//! 색 선택 창: 채도·명도 사각형, 색상 막대, 미리보기, H/S/B·R/G/B·HEX 입력, 최근 색, 취소/확인.

use crate::theme::{self, Kind};
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Sense, pos2, vec2};

/// h: 0..360, s·v: 0..1
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r, g, b].map(|t| ((t + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

pub fn rgb_to_hsv(rgb: [u8; 3]) -> (f32, f32, f32) {
    let [r, g, b] = rgb.map(|c| c as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

pub fn to_hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

pub fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

#[derive(Default)]
pub struct ColorPicker {
    pub open: bool,
    h: f32,
    s: f32,
    v: f32,
    alpha: u8,
    hex: String,
}

impl ColorPicker {
    pub fn open_with(&mut self, c: Color32) {
        let (h, s, v) = rgb_to_hsv([c.r(), c.g(), c.b()]);
        (self.h, self.s, self.v) = (h, s, v);
        self.alpha = if c.a() == 0 { 255 } else { c.a() };
        self.hex = to_hex([c.r(), c.g(), c.b()]);
        self.open = true;
    }

    fn rgb(&self) -> [u8; 3] {
        hsv_to_rgb(self.h, self.s, self.v)
    }

    fn color(&self) -> Color32 {
        let [r, g, b] = self.rgb();
        Color32::from_rgba_unmultiplied(r, g, b, self.alpha)
    }

    /// 창을 그린다. 확인을 누르면 고른 색을 돌려준다.
    pub fn show(&mut self, ctx: &egui::Context, recent: &[Color32]) -> Option<Color32> {
        if !self.open {
            return None;
        }
        let mut result = None;
        let screen = ctx.content_rect();
        // 뒤쪽을 어둡게 덮고, 바깥을 누르면 취소
        let dim = egui::Area::new(egui::Id::unique("picker-dim")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(140));
            resp
        });
        let size = vec2(560.0, 420.0);
        let pos = screen.center() - size / 2.0;
        egui::Area::new(egui::Id::unique("picker")).order(egui::Order::Tooltip).fixed_pos(pos).show(ctx, |ui| {
            let r = Rect::from_min_size(pos, size);
            let painter = ui.painter().clone();
            let p = &painter;
            theme::notched_fill(p, Rect::from_min_max(r.min - vec2(2.0, 2.0), r.max + vec2(2.0, 6.0)), theme::NOTCH_MD + 2.0, theme::EDGE);
            theme::notched_fill(p, r.translate(vec2(0.0, 4.0)), theme::NOTCH_MD, theme::BLOCK_SHADOW);
            theme::notched_fill(p, r, theme::NOTCH_MD, theme::SURFACE_1);
            // 제목 줄
            let title = Rect::from_min_size(r.min, vec2(size.x, 48.0));
            theme::notched_fill(p, title, theme::NOTCH_MD, theme::SURFACE_2);
            theme::shadow_text(p, title.center(), egui::Align2::CENTER_CENTER, "색 선택", theme::font_label(), theme::INK);
            let close = Rect::from_center_size(pos2(title.max.x - 26.0, title.center().y), vec2(28.0, 28.0));
            let cr = ui.interact(close, ui.scope_id().with("close"), Sense::click());
            theme::shadow_text(p, close.center(), egui::Align2::CENTER_CENTER, "×", egui::FontId::proportional(22.0), if cr.hovered() { theme::INK } else { theme::INK_MUTED });
            if cr.clicked() {
                self.open = false;
            }

            // 채도·명도 사각형
            let sv = Rect::from_min_size(r.min + vec2(24.0, 68.0), vec2(250.0, 250.0));
            let sv_resp = ui.interact(sv, ui.scope_id().with("sv"), Sense::click_and_drag());
            if let Some(pt) = sv_resp.interact_pointer_pos() {
                self.s = ((pt.x - sv.min.x) / sv.width()).clamp(0.0, 1.0);
                self.v = 1.0 - ((pt.y - sv.min.y) / sv.height()).clamp(0.0, 1.0);
                self.hex = to_hex(self.rgb());
            }
            p.add(egui::Shape::mesh(sv_mesh(sv, self.h)));
            let knob = pos2(sv.min.x + self.s * sv.width(), sv.min.y + (1.0 - self.v) * sv.height());
            p.circle_stroke(knob, 7.0, (2.0, Color32::WHITE));
            p.circle_stroke(knob, 8.5, (1.0, Color32::BLACK));

            // 색상 막대
            let hue = Rect::from_min_size(pos2(sv.max.x + 18.0, sv.min.y), vec2(22.0, sv.height()));
            let hue_resp = ui.interact(hue, ui.scope_id().with("hue"), Sense::click_and_drag());
            if let Some(pt) = hue_resp.interact_pointer_pos() {
                self.h = ((pt.y - hue.min.y) / hue.height()).clamp(0.0, 0.9999) * 360.0;
                self.hex = to_hex(self.rgb());
            }
            p.add(egui::Shape::mesh(hue_mesh(hue)));
            let hy = hue.min.y + self.h / 360.0 * hue.height();
            let marker = Rect::from_center_size(pos2(hue.center().x, hy), vec2(hue.width() + 6.0, 6.0));
            p.rect_filled(marker, 0.0, Color32::WHITE);
            p.rect_stroke(marker, 0.0, (1.0, Color32::BLACK), egui::StrokeKind::Outside);

            // 오른쪽: 미리보기와 숫자 입력
            let right_x = hue.max.x + 24.0;
            let preview = Rect::from_min_size(pos2(right_x, sv.min.y), vec2(110.0, 64.0));
            theme::checker(p, preview, 8.0);
            p.rect_filled(preview, 0.0, self.color());
            p.rect_stroke(preview, 0.0, (1.0, theme::LINE_STRONG), egui::StrokeKind::Inside);

            let fields = Rect::from_min_size(pos2(right_x, preview.max.y + 16.0), vec2(r.max.x - right_x - 20.0, 160.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(fields));
            // 숫자 칸은 기본 블록 높이(42)보다 낮게 해서 HEX 칸과 버튼이 겹치지 않게 한다
            child.spacing_mut().interact_size = vec2(56.0, 32.0);
            let mut rgb = self.rgb();
            let (mut h, mut s, mut v) = (self.h, self.s * 100.0, self.v * 100.0);
            let mut changed_hsv = false;
            let mut changed_rgb = false;
            egui::Grid::new("picker-fields").num_columns(4).min_col_width(18.0).spacing(vec2(10.0, 8.0)).show(&mut child, |ui| {
                let lab = |ui: &mut egui::Ui, t: &str| {
                    ui.label(egui::RichText::new(t).font(theme::font_label()));
                };
                lab(ui, "H");
                changed_hsv |= ui.add(egui::DragValue::new(&mut h).range(0.0..=359.0).speed(1.0).max_decimals(0)).changed();
                lab(ui, "R");
                changed_rgb |= ui.add(egui::DragValue::new(&mut rgb[0]).range(0..=255)).changed();
                ui.end_row();
                lab(ui, "S");
                changed_hsv |= ui.add(egui::DragValue::new(&mut s).range(0.0..=100.0).speed(1.0).max_decimals(0)).changed();
                lab(ui, "G");
                changed_rgb |= ui.add(egui::DragValue::new(&mut rgb[1]).range(0..=255)).changed();
                ui.end_row();
                lab(ui, "B");
                changed_hsv |= ui.add(egui::DragValue::new(&mut v).range(0.0..=100.0).speed(1.0).max_decimals(0)).changed();
                lab(ui, "B");
                changed_rgb |= ui.add(egui::DragValue::new(&mut rgb[2]).range(0..=255)).changed();
                ui.end_row();
            });
            if changed_hsv {
                (self.h, self.s, self.v) = (h, s / 100.0, v / 100.0);
                self.hex = to_hex(self.rgb());
            } else if changed_rgb {
                (self.h, self.s, self.v) = rgb_to_hsv(rgb);
                self.hex = to_hex(rgb);
            }
            child.add_space(theme::SPACE_3);
            child.horizontal(|ui| {
                ui.label(egui::RichText::new("HEX").font(theme::font_label()));
                let hex = egui::TextEdit::singleline(&mut self.hex).font(theme::font_code()).desired_width(130.0).min_size(vec2(130.0, 32.0)).align(egui::Align2::LEFT_CENTER);
                if ui.add(hex).changed() {
                    if let Some(c) = parse_hex(&self.hex) {
                        (self.h, self.s, self.v) = rgb_to_hsv(c);
                    }
                }
            });

            // 아래: 최근 색과 버튼
            let bottom_y = r.max.y - 64.0;
            let mut x = r.min.x + 24.0;
            for c in recent.iter().take(8) {
                let sw = Rect::from_min_size(pos2(x, bottom_y + 8.0), vec2(28.0, 28.0));
                let resp = ui.interact(sw, ui.scope_id().with(("sw", x as i32)), Sense::click());
                theme::notched_fill(p, sw.translate(vec2(0.0, 2.0)), theme::NOTCH_SM, theme::EDGE);
                theme::checker(p, sw.shrink(1.0), 7.0);
                theme::notched_fill(p, sw, theme::NOTCH_SM, *c);
                if resp.hovered() {
                    p.rect_stroke(sw.expand(2.0), 0.0, (2.0, theme::FOCUS), egui::StrokeKind::Outside);
                }
                if resp.clicked() {
                    (self.h, self.s, self.v) = rgb_to_hsv([c.r(), c.g(), c.b()]);
                    self.hex = to_hex([c.r(), c.g(), c.b()]);
                }
                x += 36.0;
            }
            let buttons = Rect::from_min_max(pos2(r.max.x - 300.0, bottom_y), pos2(r.max.x - 16.0, r.max.y - 8.0));
            let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(buttons).layout(egui::Layout::left_to_right(egui::Align::Min)));
            if theme::block_button(&mut bui, "취소", Kind::Normal, Some(120.0)).clicked() {
                self.open = false;
            }
            if theme::block_button(&mut bui, "확인", Kind::On, Some(140.0)).clicked() {
                result = Some(self.color());
                self.open = false;
            }
        });
        if dim.inner.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
        }
        result
    }
}

/// 가로 = 채도, 세로 = 명도 인 격자 메시 (꼭짓점 색 보간으로 부드럽게)
fn sv_mesh(r: Rect, h: f32) -> Mesh {
    let n = 16;
    let mut m = Mesh::default();
    for j in 0..=n {
        for i in 0..=n {
            let s = i as f32 / n as f32;
            let v = 1.0 - j as f32 / n as f32;
            let [cr, cg, cb] = hsv_to_rgb(h, s, v);
            m.colored_vertex(pos2(r.min.x + s * r.width(), r.min.y + (1.0 - v) * r.height()), Color32::from_rgb(cr, cg, cb));
        }
    }
    let w = n + 1;
    for j in 0..n {
        for i in 0..n {
            let a = (j * w + i) as u32;
            m.add_triangle(a, a + 1, a + w as u32 + 1);
            m.add_triangle(a, a + w as u32 + 1, a + w as u32);
        }
    }
    m
}

fn hue_mesh(r: Rect) -> Mesh {
    let n = 36;
    let mut m = Mesh::default();
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let [cr, cg, cb] = hsv_to_rgb(t * 360.0, 1.0, 1.0);
        let c = Color32::from_rgb(cr, cg, cb);
        let y = r.min.y + t * r.height();
        m.colored_vertex(Pos2::new(r.min.x, y), c);
        m.colored_vertex(Pos2::new(r.max.x, y), c);
    }
    for k in 0..n as u32 {
        let a = k * 2;
        m.add_triangle(a, a + 1, a + 3);
        m.add_triangle(a, a + 3, a + 2);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hsv_roundtrip_and_hex() {
        for c in [[255, 255, 255], [0, 0, 0], [60, 133, 39], [255, 0, 0], [12, 200, 180]] {
            let (h, s, v) = rgb_to_hsv(c);
            assert_eq!(hsv_to_rgb(h, s, v), c, "{c:?}");
        }
        assert_eq!(to_hex([60, 133, 39]), "#3C8527");
        assert_eq!(parse_hex("#3c8527"), Some([60, 133, 39]));
        assert_eq!(parse_hex("xyz"), None);
    }
}
