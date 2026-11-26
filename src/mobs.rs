//! 바닐라 몹 모델. 자바 에디션은 몹 모델을 게임 코드에 넣어 두어서 jar 에서 읽을 수 없으므로,
//! 자주 쓰는 몹의 상자 구성(크기·피벗·회전·텍스처 위치)을 여기에 적어 두고 아이콘으로 그린다.
//! 좌표와 상자 UV 규칙은 마인크래프트 모델 공간(y 아래, 앞쪽 -z)을 그대로 따르고,
//! 그릴 때 미리보기 공간(y 위, 앞쪽 +z)으로 바꾼다.

use crate::preview3d::{Face, Model};
use std::f32::consts::FRAC_PI_2;

type V3 = [f32; 3];

/// 그릴 텍스처 한 장 (경로와 원본 크기)
pub struct Tex {
    pub path: String,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy)]
struct Cube {
    pivot: V3,
    rot: V3,
    origin: V3,
    size: V3,
    uv: [f32; 2],
    inflate: f32,
    mirror: bool,
    /// 감싼 상자보다 나중에 그린다 (슬라임 겉껍질처럼 크기를 키우지 않은 덧씌움)
    over: bool,
}

fn c(pivot: V3, origin: V3, size: V3, uv: [f32; 2]) -> Cube {
    Cube { pivot, rot: [0.0; 3], origin, size, uv, inflate: 0.0, mirror: false, over: false }
}

impl Cube {
    fn rot_x(mut self, a: f32) -> Self {
        self.rot[0] = a;
        self
    }
    fn rot(mut self, r: V3) -> Self {
        self.rot = r;
        self
    }
    fn grow(mut self, d: f32) -> Self {
        self.inflate = d;
        self
    }
    fn mirror(mut self) -> Self {
        self.mirror = true;
        self
    }
    fn over(mut self) -> Self {
        self.over = true;
        self
    }
}

/// 마인크래프트 ModelPart 와 같은 순서(x → y → z)로 돌린다
fn rotate(p: V3, r: V3) -> V3 {
    let [mut x, mut y, mut z] = p;
    if r[0] != 0.0 {
        let (s, c) = r[0].sin_cos();
        (y, z) = (y * c - z * s, y * s + z * c);
    }
    if r[1] != 0.0 {
        let (s, c) = r[1].sin_cos();
        (x, z) = (x * c + z * s, -x * s + z * c);
    }
    if r[2] != 0.0 {
        let (s, c) = r[2].sin_cos();
        (x, y) = (x * c - y * s, x * s + y * c);
    }
    [x, y, z]
}

/// 모델 공간 ↔ 미리보기 공간 (y, z 를 뒤집는다. 스스로가 역변환)
fn flip(p: V3) -> V3 {
    [p[0], -p[1], -p[2]]
}

/// 상자 하나를 마인크래프트 상자 UV 규칙으로 면 6개로 만든다
fn push_cube(out: &mut Vec<Face>, t: &Tex, k: Cube) {
    let (u, v) = (k.uv[0], k.uv[1]);
    let [w, h, d] = k.size;
    let g = k.inflate;
    let lo = [k.origin[0] - g, k.origin[1] - g, k.origin[2] - g];
    let hi = [k.origin[0] + w + g, k.origin[1] + h + g, k.origin[2] + d + g];
    // 미리보기 공간의 축 범위 (회전 전)
    let (f0, t0) = (lo[0], hi[0]);
    let (f1, t1) = (-hi[1], -lo[1]);
    let (f2, t2) = (-hi[2], -lo[2]);
    // 텍스처 영역 (u0, v0, u1, v1)
    let front = [u + d, v + d, u + d + w, v + d + h];
    let right = [u, v + d, u + d, v + d + h];
    let left = [u + d + w, v + d, u + d + w + d, v + d + h];
    let back = [u + d + w + d, v + d, u + d + w + d + w, v + d + h];
    let top = [u + d, v, u + d + w, v + d];
    let bottom = [u + d + w, v, u + d + w + w, v + d];
    // 앞쪽이 +z(남). 몹의 오른쪽 = 서쪽(-x). 거울 모드는 좌우 영역을 맞바꾼다.
    let (west, east) = if k.mirror { (left, right) } else { (right, left) };
    let faces: [([V3; 4], [f32; 4], f32); 6] = [
        ([[f0, t1, t2], [t0, t1, t2], [t0, f1, t2], [f0, f1, t2]], front, 0.8),
        ([[t0, t1, f2], [f0, t1, f2], [f0, f1, f2], [t0, f1, f2]], back, 0.8),
        ([[t0, t1, t2], [t0, t1, f2], [t0, f1, f2], [t0, f1, t2]], east, 0.6),
        ([[f0, t1, f2], [f0, t1, t2], [f0, f1, t2], [f0, f1, f2]], west, 0.6),
        ([[f0, t1, f2], [t0, t1, f2], [t0, t1, t2], [f0, t1, t2]], top, 1.0),
        ([[f0, f1, t2], [t0, f1, t2], [t0, f1, f2], [f0, f1, f2]], bottom, 0.5),
    ];
    let group = (out.len() / 6) as u32;
    let bias = if k.inflate > 0.0 || k.over { 2.0 } else { 0.0 };
    for (corners, r, shade) in faces {
        let (mut u0, mut u1) = (r[0] / t.w, r[2] / t.w);
        if k.mirror {
            (u0, u1) = (u1, u0);
        }
        let (v0, v1) = (r[1] / t.h, r[3] / t.h);
        let corners = corners.map(|p| {
            let m = rotate(flip(p), k.rot);
            flip([m[0] + k.pivot[0], m[1] + k.pivot[1], m[2] + k.pivot[2]])
        });
        out.push(Face { corners, uv: [[u0, v0], [u1, v0], [u1, v1], [u0, v1]], tex: t.path.clone(), shade, group, bias });
    }
}

/// 몹 이름(텍스처 경로의 마지막 부분)에 맞는 모델 종류
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Zombie,
    Player { slim: bool },
    Skeleton,
    Creeper,
    Pig,
    Cow,
    Sheep,
    Chicken,
    Spider,
    Enderman,
    Slime,
    IronGolem,
    Villager,
    Wolf,
    Cat,
    Bee,
}

/// "zombie/zombie", "pig/pig_temperate", "player/slim/alex" 같은 엔티티 텍스처 이름 → 모델 종류
pub fn kind_for(name: &str) -> Option<Kind> {
    let stem = name.rsplit('/').next().unwrap_or(name);
    if ["baby", "overlay", "outer", "eyes", "armor", "collar", "crackiness", "stinger", "fangs"].iter().any(|w| stem.contains(w)) {
        return None;
    }
    // 몹 폴더에 있는 텍스처만 몹으로 본다 (banner/creeper 같은 현수막 무늬 제외). 옛 버전은 폴더 없이 entity/ 바로 아래에 있다.
    const MOB_DIRS: [&str; 19] = [
        "zombie", "skeleton", "creeper", "pig", "cow", "sheep", "chicken", "spider", "player", "enderman", "slime", "iron_golem", "villager",
        "zombie_villager", "illager", "wolf", "cat", "bee", "wandering_trader",
    ];
    let dir = name.split_once('/').map(|(d, _)| d).unwrap_or("");
    if !dir.is_empty() && !MOB_DIRS.contains(&dir) {
        return None;
    }
    if let Some(rest) = name.strip_prefix("player/") {
        return Some(Kind::Player { slim: rest.starts_with("slim/") });
    }
    // 기후 변형 이름(pig_temperate, temperate_pig)을 기본 이름으로 줄인다
    let base = ["_temperate", "_cold", "_warm", "temperate_", "cold_", "warm_"].iter().fold(stem.to_string(), |s, p| s.replace(p, ""));
    Some(match base.as_str() {
        "zombie" | "husk" | "drowned" => Kind::Zombie,
        "steve" | "alex" => Kind::Player { slim: base == "alex" },
        "skeleton" | "stray" | "wither_skeleton" | "bogged" => Kind::Skeleton,
        "creeper" => Kind::Creeper,
        "pig" => Kind::Pig,
        "cow" | "mooshroom_red" | "mooshroom_brown" | "red_mooshroom" | "brown_mooshroom" => Kind::Cow,
        "sheep" => Kind::Sheep,
        "chicken" => Kind::Chicken,
        "spider" | "cave_spider" => Kind::Spider,
        "enderman" => Kind::Enderman,
        "slime" => Kind::Slime,
        "iron_golem" => Kind::IronGolem,
        "villager" | "zombie_villager" | "wandering_trader" | "evoker" | "pillager" | "vindicator" | "illusioner" => Kind::Villager,
        "bee" | "bee_angry" | "bee_nectar" | "bee_angry_nectar" => Kind::Bee,
        "ocelot" => Kind::Cat,
        b if b.starts_with("cat_") => Kind::Cat,
        b if b.starts_with("wolf") => Kind::Wolf,
        _ => return None,
    })
}

/// 모델 종류와 텍스처로 면 목록을 만들고, 미리보기 칸(0..16)에 맞춰 크기·위치를 맞춘다.
/// `extra` 는 양털처럼 덧씌우는 두 번째 텍스처.
pub fn build(kind: Kind, t: &Tex, extra: Option<&Tex>) -> Model {
    let mut f = Vec::new();
    // 왼팔·왼다리를 따로 그린 64×64 배치는 플레이어 스킨뿐이다 (좀비 등은 아래 절반이 비어 있다)
    let tall = t.h >= 64.0 && matches!(kind, Kind::Player { .. });
    match kind {
        Kind::Zombie | Kind::Player { .. } | Kind::Skeleton => {
            let thin = kind == Kind::Skeleton;
            let slim = kind == (Kind::Player { slim: true });
            let reach = if kind == Kind::Zombie { -FRAC_PI_2 } else { 0.0 };
            push_cube(&mut f, t, c([0.0; 3], [-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0.0, 0.0]));
            push_cube(&mut f, t, c([0.0; 3], [-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [32.0, 0.0]).grow(0.5));
            push_cube(&mut f, t, c([0.0; 3], [-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [16.0, 16.0]));
            let (arm_r, arm_l, arm_s, ay) = if thin {
                ([-1.0, -2.0, -1.0], [-1.0, -2.0, -1.0], [2.0, 12.0, 2.0], 2.0)
            } else if slim {
                ([-2.0, -2.0, -2.0], [-1.0, -2.0, -2.0], [3.0, 12.0, 4.0], 2.5)
            } else {
                ([-3.0, -2.0, -2.0], [-1.0, -2.0, -2.0], [4.0, 12.0, 4.0], 2.0)
            };
            push_cube(&mut f, t, c([-5.0, ay, 0.0], arm_r, arm_s, [40.0, 16.0]).rot_x(reach));
            let left_arm = if tall { c([5.0, ay, 0.0], arm_l, arm_s, [32.0, 48.0]) } else { c([5.0, ay, 0.0], arm_l, arm_s, [40.0, 16.0]).mirror() };
            push_cube(&mut f, t, left_arm.rot_x(reach));
            let (leg_o, leg_s, lx) = if thin { ([-1.0, 0.0, -1.0], [2.0, 12.0, 2.0], 2.0) } else { ([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 1.9) };
            push_cube(&mut f, t, c([-lx, 12.0, 0.0], leg_o, leg_s, [0.0, 16.0]));
            let left_leg = if tall { c([lx, 12.0, 0.0], leg_o, leg_s, [16.0, 48.0]) } else { c([lx, 12.0, 0.0], leg_o, leg_s, [0.0, 16.0]).mirror() };
            push_cube(&mut f, t, left_leg);
            if tall {
                // 64×64 스킨의 겉옷 층: 재킷·소매·바지
                push_cube(&mut f, t, c([0.0; 3], [-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [16.0, 32.0]).grow(0.25));
                push_cube(&mut f, t, c([-5.0, ay, 0.0], arm_r, arm_s, [40.0, 32.0]).grow(0.25));
                push_cube(&mut f, t, c([5.0, ay, 0.0], arm_l, arm_s, [48.0, 48.0]).grow(0.25));
                push_cube(&mut f, t, c([-lx, 12.0, 0.0], leg_o, leg_s, [0.0, 32.0]).grow(0.25));
                push_cube(&mut f, t, c([lx, 12.0, 0.0], leg_o, leg_s, [0.0, 48.0]).grow(0.25));
            }
        }
        Kind::Creeper => {
            push_cube(&mut f, t, c([0.0, 6.0, 0.0], [-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0.0, 0.0]));
            push_cube(&mut f, t, c([0.0, 6.0, 0.0], [-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [16.0, 16.0]));
            for (x, z) in [(-2.0, 4.0), (2.0, 4.0), (-2.0, -4.0), (2.0, -4.0)] {
                push_cube(&mut f, t, c([x, 18.0, z], [-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], [0.0, 16.0]));
            }
        }
        Kind::Pig => {
            push_cube(&mut f, t, c([0.0, 12.0, -6.0], [-4.0, -4.0, -8.0], [8.0, 8.0, 8.0], [0.0, 0.0]));
            push_cube(&mut f, t, c([0.0, 12.0, -6.0], [-2.0, 0.0, -9.0], [4.0, 3.0, 1.0], [16.0, 16.0]));
            push_cube(&mut f, t, c([0.0, 11.0, 2.0], [-5.0, -10.0, -7.0], [10.0, 16.0, 8.0], [28.0, 8.0]).rot_x(FRAC_PI_2));
            quad_legs(&mut f, t, 18.0, 3.0, 7.0, -5.0, [4.0, 6.0, 4.0]);
        }
        Kind::Cow => {
            push_cube(&mut f, t, c([0.0, 4.0, -8.0], [-4.0, -4.0, -6.0], [8.0, 8.0, 6.0], [0.0, 0.0]));
            push_cube(&mut f, t, c([0.0, 4.0, -8.0], [-5.0, -5.0, -4.0], [1.0, 3.0, 1.0], [22.0, 0.0]));
            push_cube(&mut f, t, c([0.0, 4.0, -8.0], [4.0, -5.0, -4.0], [1.0, 3.0, 1.0], [22.0, 0.0]));
            if t.h >= 64.0 {
                // 1.21.5+ 소는 머리 앞에 주둥이 상자가 있다 (텍스처 (1, 33))
                push_cube(&mut f, t, c([0.0, 4.0, -8.0], [-3.0, 1.0, -7.0], [6.0, 3.0, 1.0], [1.0, 33.0]));
            }
            push_cube(&mut f, t, c([0.0, 5.0, 2.0], [-6.0, -10.0, -7.0], [12.0, 18.0, 10.0], [18.0, 4.0]).rot_x(FRAC_PI_2));
            push_cube(&mut f, t, c([0.0, 5.0, 2.0], [-2.0, 2.0, -8.0], [4.0, 6.0, 1.0], [52.0, 0.0]).rot_x(FRAC_PI_2));
            quad_legs(&mut f, t, 12.0, 4.0, 7.0, -6.0, [4.0, 12.0, 4.0]);
        }
        Kind::Sheep => {
            push_cube(&mut f, t, c([0.0, 6.0, -8.0], [-3.0, -4.0, -6.0], [6.0, 6.0, 8.0], [0.0, 0.0]));
            push_cube(&mut f, t, c([0.0, 5.0, 2.0], [-4.0, -10.0, -7.0], [8.0, 16.0, 6.0], [28.0, 8.0]).rot_x(FRAC_PI_2));
            quad_legs(&mut f, t, 12.0, 3.0, 7.0, -5.0, [4.0, 12.0, 4.0]);
            if let Some(w) = extra {
                push_cube(&mut f, w, c([0.0, 6.0, -8.0], [-3.0, -4.0, -4.0], [6.0, 6.0, 6.0], [0.0, 0.0]).grow(0.6));
                push_cube(&mut f, w, c([0.0, 5.0, 2.0], [-4.0, -10.0, -7.0], [8.0, 16.0, 6.0], [28.0, 8.0]).grow(1.75).rot_x(FRAC_PI_2));
                for (x, z) in [(-3.0, 7.0), (3.0, 7.0), (-3.0, -5.0), (3.0, -5.0)] {
                    push_cube(&mut f, w, c([x, 12.0, z], [-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], [0.0, 16.0]).grow(0.5));
                }
                // 얼굴 앞면(첫 상자의 첫 면)은 양털 머리보다 2px 앞에 있으므로 양털 뒤에 그린다
                f[0].bias = 3.0;
            }
        }
        Kind::Chicken => {
            push_cube(&mut f, t, c([0.0, 15.0, -4.0], [-2.0, -6.0, -2.0], [4.0, 6.0, 3.0], [0.0, 0.0]));
            push_cube(&mut f, t, c([0.0, 15.0, -4.0], [-2.0, -4.0, -4.0], [4.0, 2.0, 2.0], [14.0, 0.0]));
            push_cube(&mut f, t, c([0.0, 15.0, -4.0], [-1.0, -2.0, -3.0], [2.0, 2.0, 2.0], [14.0, 4.0]));
            push_cube(&mut f, t, c([0.0, 16.0, 0.0], [-3.0, -4.0, -3.0], [6.0, 8.0, 6.0], [0.0, 9.0]).rot_x(FRAC_PI_2));
            push_cube(&mut f, t, c([-2.0, 19.0, 1.0], [-1.0, 0.0, -3.0], [3.0, 5.0, 3.0], [26.0, 0.0]));
            push_cube(&mut f, t, c([1.0, 19.0, 1.0], [-1.0, 0.0, -3.0], [3.0, 5.0, 3.0], [26.0, 0.0]));
            push_cube(&mut f, t, c([-4.0, 13.0, 0.0], [0.0, 0.0, -3.0], [1.0, 4.0, 6.0], [24.0, 13.0]));
            push_cube(&mut f, t, c([4.0, 13.0, 0.0], [-1.0, 0.0, -3.0], [1.0, 4.0, 6.0], [24.0, 13.0]));
        }
        Kind::Spider => {
            push_cube(&mut f, t, c([0.0, 15.0, -3.0], [-4.0, -4.0, -8.0], [8.0, 8.0, 8.0], [32.0, 4.0]));
            push_cube(&mut f, t, c([0.0, 15.0, 0.0], [-3.0, -3.0, -3.0], [6.0, 6.0, 6.0], [0.0, 0.0]));
            push_cube(&mut f, t, c([0.0, 15.0, 9.0], [-5.0, -4.0, -6.0], [10.0, 8.0, 12.0], [0.0, 12.0]));
            let q = std::f32::consts::FRAC_PI_4;
            // (z 피벗, 다리 벌림 z 회전 크기, y 회전) — 뒤에서 앞으로
            for (z, zr, yr) in [(2.0, q, q), (1.0, q * 0.74, q / 2.0), (0.0, q * 0.74, -q / 2.0), (-1.0, q, -q)] {
                push_cube(&mut f, t, c([-4.0, 15.0, z], [-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], [18.0, 0.0]).rot([0.0, yr, -zr]));
                push_cube(&mut f, t, c([4.0, 15.0, z], [-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], [18.0, 0.0]).rot([0.0, -yr, zr]));
            }
        }
        Kind::Enderman => {
            push_cube(&mut f, t, c([0.0, -14.0, 0.0], [-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0.0, 0.0]).grow(-0.5));
            push_cube(&mut f, t, c([0.0, -14.0, 0.0], [-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], [0.0, 16.0]).grow(-0.5).over());
            push_cube(&mut f, t, c([0.0, -14.0, 0.0], [-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], [32.0, 16.0]));
            push_cube(&mut f, t, c([-5.0, -12.0, 0.0], [-1.0, -2.0, -1.0], [2.0, 30.0, 2.0], [56.0, 0.0]));
            push_cube(&mut f, t, c([5.0, -12.0, 0.0], [-1.0, -2.0, -1.0], [2.0, 30.0, 2.0], [56.0, 0.0]).mirror());
            push_cube(&mut f, t, c([-2.0, -5.0, 0.0], [-1.0, 0.0, -1.0], [2.0, 30.0, 2.0], [56.0, 0.0]));
            push_cube(&mut f, t, c([2.0, -5.0, 0.0], [-1.0, 0.0, -1.0], [2.0, 30.0, 2.0], [56.0, 0.0]).mirror());
        }
        Kind::Slime => {
            push_cube(&mut f, t, c([0.0; 3], [-3.0, 17.0, -3.0], [6.0, 6.0, 6.0], [0.0, 16.0]));
            push_cube(&mut f, t, c([0.0; 3], [-3.25, 18.0, -3.5], [2.0, 2.0, 2.0], [32.0, 0.0]));
            push_cube(&mut f, t, c([0.0; 3], [1.25, 18.0, -3.5], [2.0, 2.0, 2.0], [32.0, 4.0]));
            push_cube(&mut f, t, c([0.0; 3], [0.0, 21.0, -3.5], [1.0, 1.0, 1.0], [32.0, 8.0]));
            push_cube(&mut f, t, c([0.0; 3], [-4.0, 16.0, -4.0], [8.0, 8.0, 8.0], [0.0, 0.0]).over());
        }
        Kind::IronGolem => {
            push_cube(&mut f, t, c([0.0, -7.0, -2.0], [-4.0, -12.0, -5.5], [8.0, 10.0, 8.0], [0.0, 0.0]));
            push_cube(&mut f, t, c([0.0, -7.0, -2.0], [-1.0, -5.0, -7.5], [2.0, 4.0, 2.0], [24.0, 0.0]));
            push_cube(&mut f, t, c([0.0, -7.0, 0.0], [-9.0, -2.0, -6.0], [18.0, 12.0, 11.0], [0.0, 40.0]));
            push_cube(&mut f, t, c([0.0, -7.0, 0.0], [-4.5, 10.0, -3.0], [9.0, 5.0, 6.0], [0.0, 70.0]).grow(0.5));
            push_cube(&mut f, t, c([0.0, -7.0, 0.0], [-13.0, -2.5, -3.0], [4.0, 30.0, 6.0], [60.0, 21.0]));
            push_cube(&mut f, t, c([0.0, -7.0, 0.0], [9.0, -2.5, -3.0], [4.0, 30.0, 6.0], [60.0, 58.0]));
            push_cube(&mut f, t, c([-4.0, 11.0, 0.0], [-3.5, -3.0, -3.0], [6.0, 16.0, 5.0], [37.0, 0.0]));
            push_cube(&mut f, t, c([5.0, 11.0, 0.0], [-3.5, -3.0, -3.0], [6.0, 16.0, 5.0], [60.0, 0.0]).mirror());
        }
        Kind::Villager => {
            push_cube(&mut f, t, c([0.0; 3], [-4.0, -10.0, -4.0], [8.0, 10.0, 8.0], [0.0, 0.0]));
            push_cube(&mut f, t, c([0.0, -2.0, 0.0], [-1.0, -1.0, -6.0], [2.0, 4.0, 2.0], [24.0, 0.0]));
            push_cube(&mut f, t, c([0.0; 3], [-4.0, 0.0, -3.0], [8.0, 12.0, 6.0], [16.0, 20.0]));
            push_cube(&mut f, t, c([0.0; 3], [-4.0, 0.0, -3.0], [8.0, 20.0, 6.0], [0.0, 38.0]).grow(0.5));
            // 팔짱 낀 팔
            let arms = [0.0, 3.0, -1.0];
            push_cube(&mut f, t, c(arms, [-8.0, -2.0, -2.0], [4.0, 8.0, 4.0], [44.0, 22.0]).rot_x(-0.75));
            push_cube(&mut f, t, c(arms, [4.0, -2.0, -2.0], [4.0, 8.0, 4.0], [44.0, 22.0]).mirror().rot_x(-0.75));
            push_cube(&mut f, t, c(arms, [-4.0, 2.0, -2.0], [8.0, 4.0, 4.0], [40.0, 38.0]).rot_x(-0.75));
            push_cube(&mut f, t, c([-2.0, 12.0, 0.0], [-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0.0, 22.0]));
            push_cube(&mut f, t, c([2.0, 12.0, 0.0], [-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], [0.0, 22.0]).mirror());
        }
        Kind::Wolf => {
            let head = [-1.0, 13.5, -7.0];
            push_cube(&mut f, t, c(head, [-2.0, -3.0, -2.0], [6.0, 6.0, 4.0], [0.0, 0.0]));
            push_cube(&mut f, t, c(head, [-2.0, -5.0, 0.0], [2.0, 2.0, 1.0], [16.0, 14.0]));
            push_cube(&mut f, t, c(head, [2.0, -5.0, 0.0], [2.0, 2.0, 1.0], [16.0, 14.0]));
            push_cube(&mut f, t, c(head, [-0.5, 0.0, -5.0], [3.0, 3.0, 4.0], [0.0, 10.0]));
            push_cube(&mut f, t, c([0.0, 14.0, 2.0], [-3.0, -2.0, -3.0], [6.0, 9.0, 6.0], [18.0, 14.0]).rot_x(FRAC_PI_2));
            push_cube(&mut f, t, c([-1.0, 14.0, -3.0], [-3.0, -3.0, -3.0], [8.0, 6.0, 7.0], [21.0, 0.0]).rot_x(FRAC_PI_2));
            for (x, z) in [(-2.5, 7.0), (0.5, 7.0), (-2.5, -4.0), (0.5, -4.0)] {
                push_cube(&mut f, t, c([x, 16.0, z], [0.0, 0.0, -1.0], [2.0, 8.0, 2.0], [0.0, 18.0]));
            }
            push_cube(&mut f, t, c([-1.0, 12.0, 8.0], [0.0, 0.0, -1.0], [2.0, 8.0, 2.0], [9.0, 18.0]).rot_x(0.63));
        }
        Kind::Cat => {
            let head = [0.0, 15.0, -9.0];
            push_cube(&mut f, t, c(head, [-2.5, -2.0, -3.0], [5.0, 4.0, 5.0], [0.0, 0.0]));
            push_cube(&mut f, t, c(head, [-1.5, -0.02, -4.0], [3.0, 2.0, 2.0], [0.0, 24.0]));
            push_cube(&mut f, t, c(head, [-2.0, -3.0, 0.0], [1.0, 1.0, 2.0], [0.0, 10.0]));
            push_cube(&mut f, t, c(head, [1.0, -3.0, 0.0], [1.0, 1.0, 2.0], [6.0, 10.0]));
            push_cube(&mut f, t, c([0.0, 12.0, -10.0], [-2.0, 3.0, -8.0], [4.0, 16.0, 6.0], [20.0, 0.0]).rot_x(FRAC_PI_2));
            push_cube(&mut f, t, c([0.0, 15.0, 8.0], [-0.5, 0.0, 0.0], [1.0, 8.0, 1.0], [0.0, 15.0]).rot_x(0.9));
            push_cube(&mut f, t, c([0.0, 20.0, 14.0], [-0.5, 0.0, 0.0], [1.0, 8.0, 1.0], [4.0, 15.0]).rot_x(1.73));
            for x in [1.1, -1.1] {
                push_cube(&mut f, t, c([x, 18.0, 5.0], [-1.0, 0.0, 1.0], [2.0, 6.0, 2.0], [8.0, 13.0]));
            }
            for x in [1.2, -1.2] {
                push_cube(&mut f, t, c([x, 14.1, -5.0], [-1.0, 0.0, 0.0], [2.0, 10.0, 2.0], [40.0, 0.0]));
            }
        }
        Kind::Bee => {
            let bone = [0.0, 19.0, 0.0];
            push_cube(&mut f, t, c(bone, [-3.5, -4.0, -5.0], [7.0, 7.0, 10.0], [0.0, 0.0]));
            push_cube(&mut f, t, c(bone, [0.0, -1.0, 5.0], [0.0, 1.0, 2.0], [26.0, 7.0]));
            push_cube(&mut f, t, c([0.0, 17.0, -5.0], [1.5, -2.0, -3.0], [1.0, 2.0, 3.0], [2.0, 0.0]));
            push_cube(&mut f, t, c([0.0, 17.0, -5.0], [-2.5, -2.0, -3.0], [1.0, 2.0, 3.0], [2.0, 3.0]));
            push_cube(&mut f, t, c([-1.5, 15.0, -3.0], [-9.0, 0.0, 0.0], [9.0, 0.0, 6.0], [0.0, 18.0]));
            push_cube(&mut f, t, c([1.5, 15.0, -3.0], [0.0, 0.0, 0.0], [9.0, 0.0, 6.0], [0.0, 18.0]).mirror());
            for (z, v) in [(-2.0, 1.0), (0.0, 3.0), (2.0, 5.0)] {
                push_cube(&mut f, t, c([1.5, 22.0, z], [-5.0, 0.0, 0.0], [7.0, 2.0, 0.0], [26.0, v]));
            }
        }
    }
    fit(&mut f);
    Model { faces: f, flat: None, particle: None, mob: true }
}

/// 네발짐승 다리 4개 (왼쪽 다리는 거울)
fn quad_legs(f: &mut Vec<Face>, t: &Tex, y: f32, x: f32, back: f32, front: f32, size: V3) {
    for (px, pz) in [(-x, back), (x, back), (-x, front), (x, front)] {
        let k = c([px, y, pz], [-2.0, 0.0, -2.0], size, [0.0, 16.0]);
        push_cube(f, t, if px > 0.0 { k.mirror() } else { k });
    }
}

/// 가장 긴 변이 16 이 되도록 줄이고 (8, 8, 8) 에 가운데를 맞춘다
fn fit(faces: &mut [Face]) {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for p in faces.iter().flat_map(|f| f.corners.iter()) {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let span = (0..3).map(|i| hi[i] - lo[i]).fold(0.0_f32, f32::max).max(1.0);
    let s = 16.0 / span;
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    for f in faces.iter_mut() {
        for p in f.corners.iter_mut() {
            *p = [8.0 + (p[0] - mid[0]) * s, 8.0 + (p[1] - mid[1]) * s, 8.0 + (p[2] - mid[2]) * s];
        }
    }
}

/// PNG 헤더에서 크기만 읽는다
pub fn png_size(bytes: &[u8]) -> Option<(f32, f32)> {
    if bytes.len() < 24 || &bytes[1..4] != b"PNG" {
        return None;
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    Some((w as f32, h as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_to_kinds() {
        assert_eq!(kind_for("zombie/zombie"), Some(Kind::Zombie));
        assert_eq!(kind_for("pig/pig_temperate"), Some(Kind::Pig));
        assert_eq!(kind_for("pig/temperate_pig"), Some(Kind::Pig));
        assert_eq!(kind_for("cow/mooshroom_red"), Some(Kind::Cow));
        assert_eq!(kind_for("player/slim/alex"), Some(Kind::Player { slim: true }));
        assert_eq!(kind_for("pig/pig_temperate_baby"), None);
        assert_eq!(kind_for("zombie/drowned_outer_layer"), None);
        assert_eq!(kind_for("allay/allay"), None);
        // 현수막 무늬·상자는 몹이 아니다
        assert_eq!(kind_for("banner/creeper"), None);
        assert_eq!(kind_for("chest/normal"), None);
        assert_eq!(kind_for("wolf/wolf_ashen_tame"), Some(Kind::Wolf));
        assert_eq!(kind_for("wolf/wolf_collar"), None);
        assert_eq!(kind_for("cat/ocelot"), Some(Kind::Cat));
        assert_eq!(kind_for("illager/pillager"), Some(Kind::Villager));
        assert_eq!(kind_for("bee/bee_stinger"), None);
    }

    #[test]
    fn head_front_uses_face_region() {
        let t = Tex { path: "x".into(), w: 64.0, h: 32.0 };
        let m = build(Kind::Creeper, &t, None);
        // 첫 면 = 머리 앞면: 텍스처 (8, 8)~(16, 16), 미리보기 공간에서 +z 쪽
        let front = &m.faces[0];
        assert_eq!(front.uv[0], [8.0 / 64.0, 8.0 / 32.0]);
        assert_eq!(front.uv[2], [16.0 / 64.0, 16.0 / 32.0]);
        let back = &m.faces[1];
        assert!(front.corners[0][2] > back.corners[0][2]);
        // 머리가 몸보다 위에 있다
        let body_top = m.faces[6 + 4].corners[0][1];
        assert!(m.faces[4].corners[0][1] > body_top);
    }
}
