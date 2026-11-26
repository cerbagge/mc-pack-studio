//! Java 블록/아이템 모델 JSON 을 소프트웨어 방식(정렬 + 텍스처 메시)으로 그린다.
//! 3D 미리보기와 아이템 격자의 블록 입체 아이콘에 같이 쓴다.

use crate::pack::{Pack, Vanilla, read_asset};
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, TextureHandle, TextureOptions, pos2, vec2};
use serde_json::{Map, Value};
use std::collections::HashMap;

type V3 = [f32; 3];

#[derive(Clone)]
pub struct Face {
    pub corners: [V3; 4],
    /// 0..1 로 정규화한 UV (좌상, 우상, 우하, 좌하)
    pub uv: [[f32; 2]; 4],
    pub tex: String,
    pub shade: f32,
    /// 같은 상자에 속한 면끼리 같은 번호 (몹 그리기 순서용)
    pub group: u32,
    /// 덧씌우는 상자(모자·양털)는 감싼 상자보다 나중에 그리도록 깊이에 더하는 값
    pub bias: f32,
}

#[derive(Clone, Default)]
pub struct Model {
    pub faces: Vec<Face>,
    /// elements 가 없고 layer0 만 있는 평면 아이템
    pub flat: Option<String>,
    /// 모델의 대표 텍스처 (특수 렌더러 아이템의 대체 아이콘)
    pub particle: Option<String>,
    /// 몹 모델: 상자 단위로 순서를 정하고, 투명한 앞면 너머 뒷면도 그린다
    pub mob: bool,
}

/// "minecraft:block/stone" / "block/stone" → "assets/minecraft/textures/block/stone.png"
pub fn tex_path(r: &str) -> String {
    let (ns, p) = r.split_once(':').unwrap_or(("minecraft", r));
    format!("assets/{ns}/textures/{p}.png")
}

pub fn model_path(r: &str) -> String {
    let (ns, p) = r.split_once(':').unwrap_or(("minecraft", r));
    format!("assets/{ns}/models/{p}.json")
}

/// 부모 체인을 합쳐 텍스처 맵과 elements 를 얻는다.
pub fn build(model: &Value, load: &dyn Fn(&str) -> Option<Value>) -> Model {
    let mut textures: Map<String, Value> = Map::new();
    let mut elements: Option<Vec<Value>> = None;
    let mut generated = false;
    let mut cur = Some(model.clone());
    let mut depth = 0;
    while let Some(m) = cur {
        if let Some(t) = m["textures"].as_object() {
            for (k, v) in t {
                // 26.x 부터는 {"sprite": "...", "force_translucent": true} 객체로도 적는다
                let v = v.get("sprite").cloned().unwrap_or_else(|| v.clone());
                textures.entry(k.clone()).or_insert(v);
            }
        }
        if elements.is_none() {
            if let Some(e) = m["elements"].as_array() {
                elements = Some(e.clone());
            }
        }
        depth += 1;
        cur = match m["parent"].as_str() {
            Some(p) if p.ends_with("builtin/generated") || p.ends_with("item/generated") || p.ends_with("item/handheld") => {
                generated = true;
                None
            }
            Some(p) if depth < 16 && !p.starts_with("builtin/") => load(&model_path(p)),
            _ => None,
        };
    }
    let resolve = |r: &str| -> Option<String> {
        let mut r = r.to_string();
        for _ in 0..8 {
            if let Some(k) = r.strip_prefix('#') {
                r = textures.get(k)?.as_str()?.to_string();
            } else if !r.contains('/') && !r.contains(':') && textures.contains_key(&r) {
                // "all" 처럼 # 없이 적은 변수 이름도 게임은 참조로 읽는다 (heavy_core)
                r = textures.get(&r)?.as_str()?.to_string();
            } else {
                return Some(tex_path(&r));
            }
        }
        None
    };
    let particle = textures.get("particle").and_then(|v| v.as_str()).and_then(&resolve);
    let Some(elements) = elements else {
        let flat = if generated || textures.contains_key("layer0") {
            textures.get("layer0").and_then(|v| v.as_str()).and_then(&resolve)
        } else {
            None
        };
        return Model { faces: vec![], flat, particle, mob: false };
    };
    let mut faces = Vec::new();
    for e in &elements {
        let a = |k: &str| -> V3 {
            let v = &e[k];
            [v[0].as_f64().unwrap_or(0.0) as f32, v[1].as_f64().unwrap_or(0.0) as f32, v[2].as_f64().unwrap_or(0.0) as f32]
        };
        let (f, t) = (a("from"), a("to"));
        let rot = &e["rotation"];
        let rotate = |p: V3| -> V3 {
            let angle = rot["angle"].as_f64().unwrap_or(0.0) as f32;
            if angle == 0.0 {
                return p;
            }
            let o = [
                rot["origin"][0].as_f64().unwrap_or(8.0) as f32,
                rot["origin"][1].as_f64().unwrap_or(8.0) as f32,
                rot["origin"][2].as_f64().unwrap_or(8.0) as f32,
            ];
            let (s, c) = angle.to_radians().sin_cos();
            let q = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
            let r = match rot["axis"].as_str().unwrap_or("y") {
                "x" => [q[0], q[1] * c - q[2] * s, q[1] * s + q[2] * c],
                "z" => [q[0] * c - q[1] * s, q[0] * s + q[1] * c, q[2]],
                _ => [q[0] * c + q[2] * s, q[1], -q[0] * s + q[2] * c],
            };
            [r[0] + o[0], r[1] + o[1], r[2] + o[2]]
        };
        for (dir, corners, default_uv, shade) in [
            ("north", [[t[0], t[1], f[2]], [f[0], t[1], f[2]], [f[0], f[1], f[2]], [t[0], f[1], f[2]]], [16.0 - t[0], 16.0 - t[1], 16.0 - f[0], 16.0 - f[1]], 0.8),
            ("south", [[f[0], t[1], t[2]], [t[0], t[1], t[2]], [t[0], f[1], t[2]], [f[0], f[1], t[2]]], [f[0], 16.0 - t[1], t[0], 16.0 - f[1]], 0.8),
            ("east", [[t[0], t[1], t[2]], [t[0], t[1], f[2]], [t[0], f[1], f[2]], [t[0], f[1], t[2]]], [16.0 - t[2], 16.0 - t[1], 16.0 - f[2], 16.0 - f[1]], 0.6),
            ("west", [[f[0], t[1], f[2]], [f[0], t[1], t[2]], [f[0], f[1], t[2]], [f[0], f[1], f[2]]], [f[2], 16.0 - t[1], t[2], 16.0 - f[1]], 0.6),
            ("up", [[f[0], t[1], f[2]], [t[0], t[1], f[2]], [t[0], t[1], t[2]], [f[0], t[1], t[2]]], [f[0], f[2], t[0], t[2]], 1.0),
            ("down", [[f[0], f[1], t[2]], [t[0], f[1], t[2]], [t[0], f[1], f[2]], [f[0], f[1], f[2]]], [f[0], 16.0 - t[2], t[0], 16.0 - f[2]], 0.5),
        ] {
            let face = &e["faces"][dir];
            if !face.is_object() {
                continue;
            }
            let Some(tex) = face["texture"].as_str().and_then(&resolve) else { continue };
            let uvv: [f32; 4] = match face["uv"].as_array() {
                Some(u) if u.len() == 4 => [0, 1, 2, 3].map(|i| u[i].as_f64().unwrap_or(0.0) as f32),
                _ => default_uv,
            };
            let mut uv = [[uvv[0], uvv[1]], [uvv[2], uvv[1]], [uvv[2], uvv[3]], [uvv[0], uvv[3]]].map(|p| [p[0] / 16.0, p[1] / 16.0]);
            let turns = (face["rotation"].as_i64().unwrap_or(0) / 90).rem_euclid(4) as usize;
            // 텍스처를 시계 방향으로 돌리면 면의 좌상단에 텍스처의 좌하단이 온다
            uv.rotate_right(turns);
            faces.push(Face { corners: corners.map(rotate), uv, tex, shade, group: 0, bias: 0.0 });
        }
    }
    Model { faces, flat: None, particle, mob: false }
}

/// 팩/바닐라에서 읽은 텍스처 캐시 (경로 → 핸들, 원본 크기)
#[derive(Default)]
pub struct Textures {
    map: HashMap<String, Option<(TextureHandle, [usize; 2])>>,
}

impl Textures {
    pub fn clear(&mut self) {
        self.map.clear();
    }
    pub fn invalidate(&mut self, path: &str) {
        self.map.remove(path);
    }
    /// 팩에 아직 없는 텍스처(가져온 모델의 내장 텍스처)를 직접 등록한다
    pub fn insert(&mut self, ctx: &egui::Context, path: &str, ci: egui::ColorImage, size: [usize; 2]) {
        let h = ctx.load_texture(path, ci, TextureOptions::NEAREST);
        self.map.insert(path.to_string(), Some((h, size)));
    }
    pub fn get(&mut self, ctx: &egui::Context, pack: Option<&Pack>, vanilla: Option<&Vanilla>, path: &str) -> Option<(egui::TextureId, [usize; 2])> {
        let entry = self.map.entry(path.to_string()).or_insert_with(|| {
            let bytes = read_asset(pack, vanilla, path)?;
            let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let ci = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            Some((ctx.load_texture(path, ci, TextureOptions::NEAREST), size))
        });
        entry.as_ref().map(|(h, s)| (h.id(), *s))
    }
}

/// 모델을 rect 안에 그린다. yaw/pitch 는 라디안.
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    model: &Model,
    yaw: f32,
    pitch: f32,
    tex: &mut dyn FnMut(&str) -> Option<(egui::TextureId, [usize; 2])>,
) {
    if let Some(flat) = &model.flat {
        if let Some((id, size)) = tex(flat) {
            let side = rect.width().min(rect.height()) * 0.8;
            let r = Rect::from_center_size(rect.center(), vec2(side, side));
            let vmax = if size[1] > size[0] { size[0] as f32 / size[1] as f32 } else { 1.0 };
            painter.image(id, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, vmax)), Color32::WHITE);
        }
        return;
    }
    let scale = rect.width().min(rect.height()) / 28.0;
    for (i, pts, front) in ordered_faces(model, rect.center(), scale, yaw, pitch) {
        let f = &model.faces[i];
        let Some((id, size)) = tex(&f.tex) else { continue };
        let vscale = if size[1] > size[0] { size[0] as f32 / size[1] as f32 } else { 1.0 };
        let g = (f.shade * if front { 255.0 } else { 160.0 }) as u8;
        let color = Color32::from_rgb(g, g, g);
        let mut mesh = Mesh::with_texture(id);
        for k in 0..4 {
            mesh.vertices.push(egui::epaint::Vertex { pos: pts[k], uv: pos2(f.uv[k][0], f.uv[k][1] * vscale), color });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// 그릴 순서(먼 것부터)로 정렬한 면: (면 번호, 화면 좌표 4개, 앞면 여부). 몹이 아니면 뒷면은 뺀다.
/// 모델 좌표 → (화면 좌표, 깊이). 깊이는 클수록 카메라에 가깝다.
fn projector(center: Pos2, scale: f32, yaw: f32, pitch: f32) -> impl Fn(V3) -> (Pos2, f32) {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    move |p: V3| {
        let x = p[0] - 8.0;
        let y = p[1] - 8.0;
        let z = p[2] - 8.0;
        let x1 = x * cy - z * sy;
        let z1 = x * sy + z * cy;
        let y2 = y * cp - z1 * sp;
        let z2 = y * sp + z1 * cp;
        (pos2(center.x + x1 * scale, center.y - y2 * scale), z2)
    }
}

fn ordered_faces(model: &Model, center: Pos2, scale: f32, yaw: f32, pitch: f32) -> Vec<(usize, [Pos2; 4], bool)> {
    let project = projector(center, scale, yaw, pitch);
    let projected: Vec<([(Pos2, f32); 4], f32)> = model
        .faces
        .iter()
        .map(|f| {
            let pts = f.corners.map(&project);
            let depth = pts.iter().map(|p| p.1).sum::<f32>() / 4.0;
            (pts, depth)
        })
        .collect();
    // 몹은 상자 중심 깊이로 순서를 정한다 (면 중심만 보면 작은 상자가 큰 면 뒤로 숨는다)
    let mut groups: HashMap<u32, (f32, f32)> = HashMap::new();
    if model.mob {
        for (f, (_, d)) in model.faces.iter().zip(&projected) {
            let e = groups.entry(f.group).or_insert((0.0, 0.0));
            e.0 += d;
            e.1 += 1.0;
        }
    }
    let mut out: Vec<((f32, f32, f32), usize, [Pos2; 4], bool)> = Vec::new();
    for (i, (f, (pts, depth))) in model.faces.iter().zip(projected).enumerate() {
        // 화면에서 시계 반대 방향이면 뒷면
        let area = (pts[1].0.x - pts[0].0.x) * (pts[2].0.y - pts[0].0.y) - (pts[2].0.x - pts[0].0.x) * (pts[1].0.y - pts[0].0.y);
        let front = area >= 0.0;
        if !front && !model.mob {
            continue;
        }
        let key = match groups.get(&f.group) {
            // (상자 깊이 + 덧씌움, 뒷면 먼저, 면 깊이)
            Some((sum, n)) if model.mob => (sum / n + f.bias, if front { 1.0 } else { 0.0 }, depth),
            _ => (depth, 0.0, 0.0),
        };
        out.push((key, i, pts.map(|p| p.0), front));
    }
    // 먼 것부터 그린다 (카메라는 +z 쪽에 있음)
    out.sort_by(|a, b| a.0.0.total_cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)).then(a.0.2.total_cmp(&b.0.2)));
    out.into_iter().map(|(_, i, p, f)| (i, p, f)).collect()
}

/// 모델을 size×size 그림 한 장으로 그린다 (아이콘 캐시용). 화면에 매 프레임 면 수백 개를 보내지 않도록
/// CPU 에서 한 번만 그린다. 정사영이라 UV 를 선형 보간해도 정확하다.
pub fn rasterize(model: &Model, size: u32, yaw: f32, pitch: f32, tex: &mut dyn FnMut(&str) -> Option<std::sync::Arc<image::RgbaImage>>) -> image::RgbaImage {
    let mut out = image::RgbaImage::new(size, size);
    let sizef = size as f32;
    if let Some(flat) = &model.flat {
        let Some(img) = tex(flat) else { return out };
        let side = sizef * 0.8;
        let x0 = (sizef - side) / 2.0;
        let (w, h) = (img.width() as f32, img.height() as f32);
        // 세로로 긴 애니메이션 텍스처는 첫 프레임만
        let frame_h = h.min(w);
        for py in 0..size {
            for px in 0..size {
                let u = (px as f32 + 0.5 - x0) / side;
                let v = (py as f32 + 0.5 - x0) / side;
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let c = img.get_pixel(((u * w) as u32).min(img.width() - 1), ((v * frame_h) as u32).min(img.height() - 1)).0;
                blend(&mut out, px, py, c, 255);
            }
        }
        return out;
    }
    let center = pos2(sizef / 2.0, sizef / 2.0);
    for (i, pts, front) in ordered_faces(model, center, sizef / 28.0, yaw, pitch) {
        let f = &model.faces[i];
        let Some(img) = tex(&f.tex) else { continue };
        let (w, h) = (img.width() as f32, img.height() as f32);
        let vscale = if h > w { w / h } else { 1.0 };
        let shade = (f.shade * if front { 255.0 } else { 160.0 }) as u32;
        for tri in [[0usize, 1, 2], [0, 2, 3]] {
            let (a, b, c) = (pts[tri[0]], pts[tri[1]], pts[tri[2]]);
            let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if area.abs() < 1e-6 {
                continue;
            }
            let (ua, ub, uc) = (f.uv[tri[0]], f.uv[tri[1]], f.uv[tri[2]]);
            let minx = a.x.min(b.x).min(c.x).floor().max(0.0) as u32;
            let maxx = (a.x.max(b.x).max(c.x).ceil() as u32).min(size);
            let miny = a.y.min(b.y).min(c.y).floor().max(0.0) as u32;
            let maxy = (a.y.max(b.y).max(c.y).ceil() as u32).min(size);
            for py in miny..maxy {
                for px in minx..maxx {
                    let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
                    let w0 = ((b.x - x) * (c.y - y) - (c.x - x) * (b.y - y)) / area;
                    let w1 = ((c.x - x) * (a.y - y) - (a.x - x) * (c.y - y)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let u = w0 * ua[0] + w1 * ub[0] + w2 * uc[0];
                    let v = (w0 * ua[1] + w1 * ub[1] + w2 * uc[1]) * vscale;
                    let tx = ((u * w).floor().max(0.0) as u32).min(img.width() - 1);
                    let ty = ((v * h).floor().max(0.0) as u32).min(img.height() - 1);
                    blend(&mut out, px, py, img.get_pixel(tx, ty).0, shade);
                }
            }
        }
    }
    out
}

/// 깊이 버퍼로 그린다. 겉옷 층처럼 겹친 상자도 앞뒤가 정확하고, 투명한 픽셀은 뒤를 가리지 않는다.
/// (paint 와 같은 크기 비율: 짧은 변 / 28)
pub fn rasterize_depth<'t>(model: &Model, w: u32, h: u32, yaw: f32, pitch: f32, tex: &dyn Fn(&str) -> Option<&'t image::RgbaImage>) -> image::RgbaImage {
    let mut out = image::RgbaImage::new(w, h);
    let mut zbuf = vec![f32::MIN; (w * h) as usize];
    let project = projector(pos2(w as f32 / 2.0, h as f32 / 2.0), w.min(h) as f32 / 28.0, yaw, pitch);
    for f in &model.faces {
        let Some(img) = tex(&f.tex) else { continue };
        let (tw, th) = (img.width() as f32, img.height() as f32);
        let vscale = if th > tw { tw / th } else { 1.0 };
        let pts = f.corners.map(&project);
        let area = (pts[1].0.x - pts[0].0.x) * (pts[2].0.y - pts[0].0.y) - (pts[2].0.x - pts[0].0.x) * (pts[1].0.y - pts[0].0.y);
        let shade = (f.shade * if area >= 0.0 { 255.0 } else { 160.0 }) as u32;
        for tri in [[0usize, 1, 2], [0, 2, 3]] {
            let ((a, za), (b, zb), (c, zc)) = (pts[tri[0]], pts[tri[1]], pts[tri[2]]);
            let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if area.abs() < 1e-6 {
                continue;
            }
            let (ua, ub, uc) = (f.uv[tri[0]], f.uv[tri[1]], f.uv[tri[2]]);
            let minx = a.x.min(b.x).min(c.x).floor().max(0.0) as u32;
            let maxx = (a.x.max(b.x).max(c.x).ceil().max(0.0) as u32).min(w);
            let miny = a.y.min(b.y).min(c.y).floor().max(0.0) as u32;
            let maxy = (a.y.max(b.y).max(c.y).ceil().max(0.0) as u32).min(h);
            for py in miny..maxy {
                for px in minx..maxx {
                    let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
                    let w0 = ((b.x - x) * (c.y - y) - (c.x - x) * (b.y - y)) / area;
                    let w1 = ((c.x - x) * (a.y - y) - (a.x - x) * (c.y - y)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = w0 * za + w1 * zb + w2 * zc;
                    let i = (py * w + px) as usize;
                    if z <= zbuf[i] {
                        continue;
                    }
                    let u = w0 * ua[0] + w1 * ub[0] + w2 * uc[0];
                    let v = (w0 * ua[1] + w1 * ub[1] + w2 * uc[1]) * vscale;
                    let tx = ((u * tw).floor().max(0.0) as u32).min(img.width() - 1);
                    let ty = ((v * th).floor().max(0.0) as u32).min(img.height() - 1);
                    let texel = img.get_pixel(tx, ty).0;
                    if texel[3] == 0 {
                        continue;
                    }
                    zbuf[i] = z;
                    blend(&mut out, px, py, texel, shade);
                }
            }
        }
    }
    out
}

/// 모델이 tex 텍스처에서 실제로 쓰는 픽셀 (w × 첫 프레임 높이, 줄 단위). 쓰는 면이 없으면 None.
pub fn uv_mask(model: &Model, tex: &str, w: u32, h: u32) -> Option<Vec<bool>> {
    let fh = h.min(w).max(1);
    if model.flat.as_deref() == Some(tex) {
        return Some(vec![true; (w * fh) as usize]);
    }
    let mut mask = vec![false; (w * fh) as usize];
    let mut any = false;
    for f in model.faces.iter().filter(|f| f.tex == tex) {
        let us = f.uv.map(|p| p[0] * w as f32);
        let vs = f.uv.map(|p| p[1] * fh as f32);
        let x0 = us.iter().cloned().fold(f32::MAX, f32::min).round().max(0.0) as u32;
        let x1 = (us.iter().cloned().fold(f32::MIN, f32::max).round() as u32).min(w);
        let y0 = vs.iter().cloned().fold(f32::MAX, f32::min).round().max(0.0) as u32;
        let y1 = (vs.iter().cloned().fold(f32::MIN, f32::max).round() as u32).min(fh);
        for y in y0..y1 {
            for x in x0..x1 {
                mask[(y * w + x) as usize] = true;
                any = true;
            }
        }
    }
    any.then_some(mask)
}

/// 음영(0..255)을 곱한 색을 알파 합성한다
fn blend(out: &mut image::RgbaImage, x: u32, y: u32, c: [u8; 4], shade: u32) {
    let a = c[3] as u32;
    if a == 0 {
        return;
    }
    let src = [c[0] as u32 * shade / 255, c[1] as u32 * shade / 255, c[2] as u32 * shade / 255];
    let d = out.get_pixel_mut(x, y);
    let da = d.0[3] as u32;
    let oa = a + da * (255 - a) / 255;
    for k in 0..3 {
        let dc = d.0[k] as u32;
        d.0[k] = if oa == 0 { 0 } else { ((src[k] * a + dc * da * (255 - a) / 255) / oa) as u8 };
    }
    d.0[3] = oa as u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parent_chain_and_texture_refs() {
        let cube = json!({"elements": [{"from": [0,0,0], "to": [16,16,16], "faces": {
            "up": {"texture": "#top"}, "north": {"texture": "#side", "uv": [0,0,16,16], "rotation": 90}
        }}]});
        let column = json!({"parent": "block/cube", "textures": {"top": "#end"}});
        let log = json!({"parent": "minecraft:block/column", "textures": {"end": "block/oak_log_top", "side": "block/oak_log"}});
        let load = |p: &str| -> Option<Value> {
            match p {
                "assets/minecraft/models/block/cube.json" => Some(cube.clone()),
                "assets/minecraft/models/block/column.json" => Some(column.clone()),
                _ => None,
            }
        };
        let m = build(&log, &load);
        assert_eq!(m.faces.len(), 2);
        assert_eq!(m.faces[0].tex, "assets/minecraft/textures/block/oak_log.png");
        assert_eq!(m.faces[1].tex, "assets/minecraft/textures/block/oak_log_top.png");
        // north 면 UV 가 90도 돌아감
        assert_eq!(m.faces[0].uv[0], [0.0, 1.0]);
    }

    #[test]
    fn sprite_texture_object() {
        let glass = json!({"parent": "minecraft:block/cube_all", "textures": {"all": {"force_translucent": true, "sprite": "minecraft:block/cyan_stained_glass"}}});
        let cube_all = json!({"elements": [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": {"north": {"texture": "#all"}}}]});
        let m = build(&glass, &|p: &str| (p.ends_with("block/cube_all.json")).then(|| cube_all.clone()));
        assert_eq!(m.faces[0].tex, "assets/minecraft/textures/block/cyan_stained_glass.png");
    }

    #[test]
    fn uv_mask_marks_used_pixels() {
        // 다락문처럼 아래 3픽셀 줄만 쓰는 면
        let m = Model {
            faces: vec![Face { corners: [[0.0; 3]; 4], uv: [[0.0, 13.0 / 16.0], [1.0, 13.0 / 16.0], [1.0, 1.0], [0.0, 1.0]], tex: "t".into(), shade: 1.0, group: 0, bias: 0.0 }],
            ..Default::default()
        };
        let mask = uv_mask(&m, "t", 16, 16).unwrap();
        assert!(!mask[12 * 16] && mask[13 * 16] && mask[15 * 16 + 15]);
        assert!(uv_mask(&m, "other", 16, 16).is_none());
    }

    #[test]
    fn flat_item() {
        let item = json!({"parent": "minecraft:item/generated", "textures": {"layer0": "minecraft:item/apple"}});
        let m = build(&item, &|_| None);
        assert_eq!(m.flat.as_deref(), Some("assets/minecraft/textures/item/apple.png"));
    }
}
