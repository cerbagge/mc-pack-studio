//! 게임 엔진식 후처리 도구: 노드 그래프(셰이더 그래프)와 후처리 스택(프리셋 + 슬라이더).
//! 그래프 하나를 (1) 버전에 맞는 GLSL·후처리 JSON 으로 바꾸고 (2) 미리보기용으로 CPU 에서 똑같이 계산한다.
//! 스택은 그래프를 자동으로 만들어 주는 단순한 앞단이다.
//!
//! 모든 값은 vec4 로 다룬다 (숫자는 vec4(x), UV 는 vec4(u, v, 0, 0)). 그래서 노드끼리 형을 맞출 필요가 없다.
//! 화면 크기에 따른 값(픽셀 단위 반경 등)은 텍셀 크기(1 / 화면 크기)로 바꿔 쓴다.

use crate::shader::Gen;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// 노드 종류
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Op {
    Output,
    Scene,
    Uv,
    Number,
    Color,
    Add,
    Sub,
    Mul,
    Mix,
    Pow,
    Clamp,
    Smoothstep,
    Sin,
    CenterDist,
    Gray,
    Saturation,
    Contrast,
    Brightness,
    Temperature,
    Invert,
    Vignette,
    Pixelate,
    Offset,
    Blur,
    Sharpen,
    Chroma,
    Bloom,
    Grain,
}

/// 입력 칸 종류: 연결이 없을 때 쓰는 값이 다르다
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slot {
    /// 연결이 없으면 지금 픽셀의 화면 색
    Color,
    /// 연결이 없으면 지금 픽셀의 UV
    Uv,
    /// 연결이 없으면 그 번호의 매개변수 값
    Value(usize),
}

pub struct OpInfo {
    pub name: &'static str,
    pub group: &'static str,
    pub help: &'static str,
    pub inputs: &'static [(&'static str, Slot)],
    /// (이름, 기본값, 최솟값, 최댓값)
    pub params: &'static [(&'static str, f32, f32, f32)],
}

pub const ALL_OPS: [Op; 28] = [
    Op::Scene,
    Op::Uv,
    Op::Number,
    Op::Color,
    Op::Add,
    Op::Sub,
    Op::Mul,
    Op::Mix,
    Op::Pow,
    Op::Clamp,
    Op::Smoothstep,
    Op::Sin,
    Op::CenterDist,
    Op::Gray,
    Op::Saturation,
    Op::Contrast,
    Op::Brightness,
    Op::Temperature,
    Op::Invert,
    Op::Vignette,
    Op::Pixelate,
    Op::Offset,
    Op::Blur,
    Op::Sharpen,
    Op::Chroma,
    Op::Bloom,
    Op::Grain,
    Op::Output,
];

impl Op {
    pub fn info(self) -> OpInfo {
        use Slot::*;
        let i = |name, group, help, inputs, params| OpInfo { name, group, help, inputs, params };
        match self {
            Op::Output => i("출력", "출력", "화면에 그릴 최종 색", &[("색", Color)], &[]),
            Op::Scene => i("화면 색", "입력", "게임 화면에서 UV 위치의 색을 읽습니다", &[("UV", Uv)], &[]),
            Op::Uv => i("UV 좌표", "입력", "지금 픽셀의 화면 위치 (0~1)", &[], &[]),
            Op::Number => i("숫자", "입력", "고정된 숫자", &[], &[("값", 1.0, -4.0, 4.0)]),
            Op::Color => i("색 값", "입력", "고정된 색 (R, G, B, A)", &[], &[("R", 1.0, 0.0, 1.0), ("G", 1.0, 0.0, 1.0), ("B", 1.0, 0.0, 1.0), ("A", 1.0, 0.0, 1.0)]),
            Op::Add => i("더하기", "수학", "A + B", &[("A", Color), ("B", Value(0))], &[("B", 0.0, -2.0, 2.0)]),
            Op::Sub => i("빼기", "수학", "A - B", &[("A", Color), ("B", Value(0))], &[("B", 0.0, -2.0, 2.0)]),
            Op::Mul => i("곱하기", "수학", "A × B", &[("A", Color), ("B", Value(0))], &[("B", 1.0, -4.0, 4.0)]),
            Op::Mix => i("섞기", "수학", "A 와 B 를 T 비율로 섞습니다", &[("A", Color), ("B", Value(0)), ("T", Value(1))], &[("B", 0.0, 0.0, 1.0), ("T", 0.5, 0.0, 1.0)]),
            Op::Pow => i("거듭제곱", "수학", "A 의 지수 제곱 (감마)", &[("A", Color)], &[("지수", 2.2, 0.1, 4.0)]),
            Op::Clamp => i("0~1 자르기", "수학", "값을 0 과 1 사이로 자릅니다", &[("A", Color)], &[]),
            Op::Smoothstep => i("부드러운 계단", "수학", "가장자리 0 과 1 사이를 부드럽게 0→1 로", &[("A", Color)], &[("가장자리 0", 0.2, 0.0, 1.0), ("가장자리 1", 0.8, 0.0, 1.0)]),
            Op::Sin => i("사인", "수학", "sin(A × 주파수)", &[("A", Color)], &[("주파수", 6.28, 0.0, 100.0)]),
            Op::CenterDist => i("중심 거리", "수학", "화면 중심에서 UV 까지의 거리", &[("UV", Uv)], &[]),
            Op::Gray => i("흑백", "색", "밝기만 남깁니다", &[("색", Color)], &[]),
            Op::Saturation => i("채도", "색", "0 = 흑백, 1 = 그대로, 2 = 진하게", &[("색", Color)], &[("채도", 1.2, 0.0, 2.0)]),
            Op::Contrast => i("대비", "색", "1 = 그대로", &[("색", Color)], &[("대비", 1.1, 0.5, 2.0)]),
            Op::Brightness => i("밝기", "색", "0 = 그대로", &[("색", Color)], &[("밝기", 0.05, -0.5, 0.5)]),
            Op::Temperature => i("색온도", "색", "양수 = 따뜻하게, 음수 = 차갑게 / 색조: 양수 = 초록, 음수 = 자홍", &[("색", Color)], &[("온도", 0.1, -1.0, 1.0), ("색조", 0.0, -1.0, 1.0)]),
            Op::Invert => i("반전", "색", "1 - 색", &[("색", Color)], &[]),
            Op::Vignette => i("비네트", "효과", "화면 가장자리를 어둡게", &[("색", Color), ("UV", Uv)], &[("세기", 0.6, 0.0, 1.0), ("반경", 0.75, 0.1, 1.5), ("부드러움", 0.45, 0.01, 1.0)]),
            Op::Pixelate => i("픽셀화", "UV", "UV 를 큰 칸으로 묶습니다 (출력: UV)", &[("UV", Uv)], &[("칸 크기(px)", 4.0, 1.0, 32.0)]),
            Op::Offset => i("UV 이동", "UV", "UV 를 픽셀 단위로 옮깁니다 (출력: UV)", &[("UV", Uv)], &[("X(px)", 0.0, -50.0, 50.0), ("Y(px)", 0.0, -50.0, 50.0)]),
            Op::Blur => i("흐림", "효과", "주변 9칸 평균", &[("UV", Uv)], &[("반경(px)", 2.0, 0.0, 12.0)]),
            Op::Sharpen => i("선명하게", "효과", "가장자리를 또렷하게", &[("UV", Uv)], &[("양", 0.5, 0.0, 2.0)]),
            Op::Chroma => i("색수차", "효과", "R·B 를 중심에서 바깥쪽으로 어긋나게", &[("UV", Uv)], &[("양(px)", 2.0, 0.0, 12.0)]),
            Op::Bloom => i("블룸", "효과", "밝은 부분이 번져 빛나게", &[("색", Color), ("UV", Uv)], &[("문턱값", 0.7, 0.0, 1.0), ("세기", 0.6, 0.0, 2.0), ("반경(px)", 6.0, 1.0, 24.0)]),
            Op::Grain => i("필름 그레인", "효과", "고운 잡티", &[("색", Color), ("UV", Uv)], &[("양", 0.06, 0.0, 0.3)]),
        }
    }

    /// 출력이 UV 인 노드 (그래프 편집기에서 색을 다르게 보여 준다)
    pub fn outputs_uv(self) -> bool {
        matches!(self, Op::Uv | Op::Pixelate | Op::Offset)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Node {
    pub id: u32,
    pub op: Op,
    pub pos: [f32; 2],
    pub params: Vec<f32>,
    /// 입력 칸마다 연결된 노드 id
    pub inputs: Vec<Option<u32>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub next_id: u32,
}

impl Default for Graph {
    fn default() -> Self {
        let mut g = Graph { nodes: Vec::new(), next_id: 1 };
        g.add(Op::Output, [520.0, 120.0]);
        g
    }
}

impl Graph {
    pub fn add(&mut self, op: Op, pos: [f32; 2]) -> u32 {
        let info = op.info();
        let id = self.next_id;
        self.next_id += 1;
        self.nodes.push(Node { id, op, pos, params: info.params.iter().map(|p| p.1).collect(), inputs: vec![None; info.inputs.len()] });
        id
    }

    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: u32) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn output(&self) -> Option<&Node> {
        self.nodes.iter().find(|n| n.op == Op::Output)
    }

    /// 노드를 지우고, 그 노드로 이어진 연결도 끊는다. 출력 노드는 지우지 않는다.
    pub fn remove(&mut self, id: u32) {
        if self.node(id).is_some_and(|n| n.op == Op::Output) {
            return;
        }
        self.nodes.retain(|n| n.id != id);
        for n in &mut self.nodes {
            for i in &mut n.inputs {
                if *i == Some(id) {
                    *i = None;
                }
            }
        }
    }

    /// from 의 출력을 to 의 slot 번째 입력에 잇는다. 순환이 생기면 잇지 않고 false.
    pub fn connect(&mut self, from: u32, to: u32, slot: usize) -> bool {
        if from == to || self.depends_on(from, to) {
            return false;
        }
        match self.node_mut(to).and_then(|n| n.inputs.get_mut(slot)) {
            Some(s) => {
                *s = Some(from);
                true
            }
            None => false,
        }
    }

    /// a 가 (간접적으로라도) b 의 결과를 쓰는지
    fn depends_on(&self, a: u32, b: u32) -> bool {
        let mut stack = vec![a];
        let mut seen = std::collections::HashSet::new();
        while let Some(x) = stack.pop() {
            if x == b {
                return true;
            }
            if seen.insert(x) {
                if let Some(n) = self.node(x) {
                    stack.extend(n.inputs.iter().flatten());
                }
            }
        }
        false
    }

    /// 출력에 필요한 노드를 계산 순서대로 (먼저 계산할 것부터)
    pub fn order(&self) -> Vec<u32> {
        fn visit(g: &Graph, id: u32, out: &mut Vec<u32>, seen: &mut std::collections::HashSet<u32>) {
            if !seen.insert(id) {
                return;
            }
            if let Some(n) = g.node(id) {
                for i in n.inputs.iter().flatten() {
                    visit(g, *i, out, seen);
                }
            }
            out.push(id);
        }
        let mut out = Vec::new();
        if let Some(o) = self.output() {
            visit(self, o.id, &mut out, &mut Default::default());
        }
        out
    }
}

// ───────────────────────── GLSL 생성 ─────────────────────────

/// 대상 GLSL 의 차이 (sampler 이름, #version)
#[derive(Clone, Copy, Debug)]
pub struct Dialect {
    pub glsl: u32,
    pub generation: Gen,
}

impl Dialect {
    fn sampler(&self) -> &'static str {
        if matches!(self.generation, Gen::Legacy | Gen::PostOnly) { "DiffuseSampler" } else { "InSampler" }
    }
}

fn f(x: f32) -> String {
    let s = format!("{x:.4}");
    let s = s.trim_end_matches('0');
    if s.ends_with('.') { format!("{s}0") } else { s.to_string() }
}

/// 노드 한 개를 GLSL 식으로 (입력은 이미 계산된 변수 이름)
fn glsl_expr(n: &Node, arg: &dyn Fn(usize) -> String) -> String {
    let p = |i: usize| f(n.params.get(i).copied().unwrap_or(0.0));
    match n.op {
        Op::Output => arg(0),
        Op::Scene => format!("mcps_tex({}.xy)", arg(0)),
        Op::Uv => "vec4(texCoord, 0.0, 0.0)".into(),
        Op::Number => format!("vec4({})", p(0)),
        Op::Color => format!("vec4({}, {}, {}, {})", p(0), p(1), p(2), p(3)),
        Op::Add => format!("({} + {})", arg(0), arg(1)),
        Op::Sub => format!("({} - {})", arg(0), arg(1)),
        Op::Mul => format!("({} * {})", arg(0), arg(1)),
        Op::Mix => format!("mix({}, {}, {})", arg(0), arg(1), arg(2)),
        Op::Pow => format!("pow(max({}, vec4(0.0)), vec4({}))", arg(0), p(0)),
        Op::Clamp => format!("clamp({}, 0.0, 1.0)", arg(0)),
        Op::Smoothstep => format!("smoothstep(vec4({}), vec4({}), {})", p(0), p(1), arg(0)),
        Op::Sin => format!("sin({} * {})", arg(0), p(0)),
        Op::CenterDist => format!("vec4(length({}.xy - vec2(0.5)))", arg(0)),
        Op::Gray => format!("mcps_gray({})", arg(0)),
        Op::Saturation => format!("mcps_saturation({}, {})", arg(0), p(0)),
        Op::Contrast => format!("mcps_contrast({}, {})", arg(0), p(0)),
        Op::Brightness => format!("vec4({a}.rgb + vec3({}), {a}.a)", p(0), a = arg(0)),
        Op::Temperature => format!("mcps_temperature({}, {}, {})", arg(0), p(0), p(1)),
        Op::Invert => format!("vec4(1.0 - {a}.rgb, {a}.a)", a = arg(0)),
        Op::Vignette => format!("mcps_vignette({}, {}.xy, {}, {}, {})", arg(0), arg(1), p(0), p(1), p(2)),
        Op::Pixelate => format!("mcps_pixelate({}.xy, {})", arg(0), p(0)),
        Op::Offset => format!("vec4({}.xy + mcps_texel() * vec2({}, {}), 0.0, 0.0)", arg(0), p(0), p(1)),
        Op::Blur => format!("mcps_blur({}.xy, {})", arg(0), p(0)),
        Op::Sharpen => format!("mcps_sharpen({}.xy, {})", arg(0), p(0)),
        Op::Chroma => format!("mcps_chroma({}.xy, {})", arg(0), p(0)),
        Op::Bloom => format!("mcps_bloom({}, {}.xy, {}, {}, {})", arg(0), arg(1), p(0), p(1), p(2)),
        Op::Grain => format!("mcps_grain({}, {}.xy, {})", arg(0), arg(1), p(0)),
    }
}

/// 도우미 함수 (쓰는 것만 넣는다). 아래 CPU 계산과 같은 식이어야 한다.
fn helpers(used: &[Op], d: Dialect) -> String {
    let s = d.sampler();
    let tex_fn = if d.glsl >= 130 { "texture" } else { "texture2D" };
    let mut out = format!("vec4 mcps_tex(vec2 uv) {{\n    return {tex_fn}({s}, uv);\n}}\n\n");
    if d.glsl >= 130 {
        out += &format!("vec2 mcps_texel() {{\n    return 1.0 / vec2(textureSize({s}, 0));\n}}\n\n");
    } else {
        out += "vec2 mcps_texel() {\n    return 1.0 / InSize;\n}\n\n";
    }
    let has = |o: Op| used.contains(&o);
    if has(Op::Gray) || has(Op::Saturation) || has(Op::Bloom) {
        out += "float mcps_luma(vec3 c) {\n    return dot(c, vec3(0.2126, 0.7152, 0.0722));\n}\n\n";
    }
    if has(Op::Gray) {
        out += "vec4 mcps_gray(vec4 c) {\n    return vec4(vec3(mcps_luma(c.rgb)), c.a);\n}\n\n";
    }
    if has(Op::Saturation) {
        out += "vec4 mcps_saturation(vec4 c, float s) {\n    return vec4(mix(vec3(mcps_luma(c.rgb)), c.rgb, s), c.a);\n}\n\n";
    }
    if has(Op::Contrast) {
        out += "vec4 mcps_contrast(vec4 c, float k) {\n    return vec4((c.rgb - 0.5) * k + 0.5, c.a);\n}\n\n";
    }
    if has(Op::Temperature) {
        out += "vec4 mcps_temperature(vec4 c, float t, float g) {\n    return vec4(c.r * (1.0 + 0.2 * t), c.g * (1.0 + 0.2 * g), c.b * (1.0 - 0.2 * t), c.a);\n}\n\n";
    }
    if has(Op::Vignette) {
        out += "vec4 mcps_vignette(vec4 c, vec2 uv, float strength, float radius, float softness) {\n    float d = length(uv - vec2(0.5)) * 1.41421;\n    float v = 1.0 - smoothstep(radius - softness, radius, d) * strength;\n    return vec4(c.rgb * v, c.a);\n}\n\n";
    }
    if has(Op::Pixelate) {
        out += "vec4 mcps_pixelate(vec2 uv, float size) {\n    vec2 cell = mcps_texel() * max(size, 1.0);\n    return vec4((floor(uv / cell) + 0.5) * cell, 0.0, 0.0);\n}\n\n";
    }
    if has(Op::Blur) {
        out += "vec4 mcps_blur(vec2 uv, float r) {\n    vec2 t = mcps_texel() * r;\n    vec4 sum = vec4(0.0);\n    for (int y = -1; y <= 1; y++) {\n        for (int x = -1; x <= 1; x++) {\n            sum += mcps_tex(uv + vec2(float(x), float(y)) * t);\n        }\n    }\n    return sum / 9.0;\n}\n\n";
    }
    if has(Op::Sharpen) {
        out += "vec4 mcps_sharpen(vec2 uv, float k) {\n    vec2 t = mcps_texel();\n    vec4 c = mcps_tex(uv);\n    vec4 n = mcps_tex(uv + vec2(t.x, 0.0)) + mcps_tex(uv - vec2(t.x, 0.0)) + mcps_tex(uv + vec2(0.0, t.y)) + mcps_tex(uv - vec2(0.0, t.y));\n    return vec4(c.rgb + (c.rgb * 4.0 - n.rgb) * k, c.a);\n}\n\n";
    }
    if has(Op::Chroma) {
        out += "vec4 mcps_chroma(vec2 uv, float amount) {\n    vec2 dir = (uv - vec2(0.5)) * 2.0 * mcps_texel() * amount;\n    vec4 c = mcps_tex(uv);\n    return vec4(mcps_tex(uv + dir).r, c.g, mcps_tex(uv - dir).b, c.a);\n}\n\n";
    }
    if has(Op::Bloom) {
        out += "vec4 mcps_bloom(vec4 c, vec2 uv, float threshold, float intensity, float radius) {\n    vec2 t = mcps_texel() * radius;\n    vec3 glow = vec3(0.0);\n    for (int i = 0; i < 12; i++) {\n        float a = float(i) * 0.5236;\n        vec3 s = mcps_tex(uv + vec2(cos(a), sin(a)) * t).rgb;\n        glow += s * max(mcps_luma(s) - threshold, 0.0);\n    }\n    return vec4(c.rgb + glow / 12.0 * intensity * 4.0, c.a);\n}\n\n";
    }
    if has(Op::Grain) {
        out += "vec4 mcps_grain(vec4 c, vec2 uv, float amount) {\n    float n = fract(sin(dot(uv, vec2(12.9898, 78.233))) * 43758.5453);\n    return vec4(c.rgb + (n - 0.5) * amount, c.a);\n}\n\n";
    }
    out
}

/// 그래프 → 프래그먼트 셰이더 전체
pub fn to_glsl(g: &Graph, d: Dialect) -> String {
    let order = g.order();
    let used: Vec<Op> = order.iter().filter_map(|id| g.node(*id).map(|n| n.op)).collect();
    let s = d.sampler();
    let mut head = String::new();
    if d.glsl >= 330 {
        head += "#version 330\n#extension GL_ARB_separate_shader_objects : require\n\n";
    } else {
        head += &format!("#version {}\n\n", d.glsl);
    }
    head += "// 마크 팩 스튜디오의 셰이더 그래프로 만든 파일입니다. 그래프를 고치면 다시 만들어집니다.\n\n";
    head += &format!("uniform sampler2D {s};\n");
    if d.glsl < 130 {
        head += "uniform vec2 InSize;\n\nvarying vec2 texCoord;\n\n";
    } else if d.glsl >= 330 {
        head += "\nlayout(location = 0) in vec2 texCoord;\n\nlayout(location = 0) out vec4 fragColor;\n\n";
    } else {
        head += "\nin vec2 texCoord;\n\nout vec4 fragColor;\n\n";
    }
    let mut body = String::new();
    for id in &order {
        let Some(n) = g.node(*id) else { continue };
        let info = n.op.info();
        let arg = |i: usize| -> String {
            match n.inputs.get(i).copied().flatten() {
                Some(src) => format!("n{src}"),
                None => match info.inputs.get(i).map(|x| x.1) {
                    Some(Slot::Color) => "mcps_tex(texCoord)".into(),
                    Some(Slot::Uv) => "vec4(texCoord, 0.0, 0.0)".into(),
                    Some(Slot::Value(p)) => format!("vec4({})", f(n.params.get(p).copied().unwrap_or(0.0))),
                    None => "vec4(0.0)".into(),
                },
            }
        };
        body += &format!("    vec4 n{} = {};\n", n.id, glsl_expr(n, &arg));
    }
    let out_id = g.output().map(|o| o.id).unwrap_or(0);
    let target = if d.glsl < 130 { "gl_FragColor" } else { "fragColor" };
    format!("{head}{}void main() {{\n{body}    {target} = vec4(clamp(n{out_id}.rgb, 0.0, 1.0), 1.0);\n}}\n", helpers(&used, d))
}

// ───────────────────────── CPU 계산 (미리보기) ─────────────────────────

type V4 = [f32; 4];

/// 미리보기용 화면: RGBA (0~1), 위쪽 줄부터
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<V4>,
}

impl Image {
    pub fn from_rgba(img: &image::RgbaImage) -> Image {
        let px = img.pixels().map(|p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0]).collect();
        Image { w: img.width() as usize, h: img.height() as usize, px }
    }

    /// GL 처럼 가장 가까운 픽셀을 읽는다 (UV (0,0) 은 왼쪽 아래, 가장자리는 늘려 읽음)
    fn tex(&self, uv: [f32; 2]) -> V4 {
        let x = ((uv[0] * self.w as f32).floor() as i64).clamp(0, self.w as i64 - 1) as usize;
        let y = (((1.0 - uv[1]) * self.h as f32).floor() as i64).clamp(0, self.h as i64 - 1) as usize;
        self.px[y * self.w + x]
    }
}

fn add(a: V4, b: V4) -> V4 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
}
fn luma(c: V4) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}
fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 그래프를 이미지 전체에 적용한다
pub fn apply(g: &Graph, img: &Image) -> Image {
    let order = g.order();
    let index: std::collections::HashMap<u32, usize> = order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let nodes: Vec<&Node> = order.iter().filter_map(|id| g.node(*id)).collect();
    let texel = [1.0 / img.w as f32, 1.0 / img.h as f32];
    let mut out = Vec::with_capacity(img.px.len());
    let mut vals: Vec<V4> = vec![[0.0; 4]; nodes.len()];
    for y in 0..img.h {
        for x in 0..img.w {
            let uv = [(x as f32 + 0.5) / img.w as f32, 1.0 - (y as f32 + 0.5) / img.h as f32];
            for (k, n) in nodes.iter().enumerate() {
                let info = n.op.info();
                let arg = |i: usize| -> V4 {
                    match n.inputs.get(i).copied().flatten().and_then(|src| index.get(&src)) {
                        Some(&j) => vals[j],
                        None => match info.inputs.get(i).map(|s| s.1) {
                            Some(Slot::Color) => img.tex(uv),
                            Some(Slot::Uv) => [uv[0], uv[1], 0.0, 0.0],
                            Some(Slot::Value(p)) => [n.params.get(p).copied().unwrap_or(0.0); 4],
                            None => [0.0; 4],
                        },
                    }
                };
                vals[k] = eval_node(n, &arg, img, texel, uv);
            }
            let c = vals.last().copied().unwrap_or([0.0; 4]);
            out.push([c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), 1.0]);
        }
    }
    Image { w: img.w, h: img.h, px: out }
}

fn eval_node(n: &Node, arg: &dyn Fn(usize) -> V4, img: &Image, texel: [f32; 2], uv: [f32; 2]) -> V4 {
    let p = |i: usize| n.params.get(i).copied().unwrap_or(0.0);
    let map = |a: V4, f: &dyn Fn(f32) -> f32| [f(a[0]), f(a[1]), f(a[2]), f(a[3])];
    let zip = |a: V4, b: V4, f: &dyn Fn(f32, f32) -> f32| [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), f(a[3], b[3])];
    let tex = |u: [f32; 2]| img.tex(u);
    let _ = uv;
    match n.op {
        Op::Output => arg(0),
        Op::Scene => {
            let a = arg(0);
            tex([a[0], a[1]])
        }
        Op::Uv => [uv[0], uv[1], 0.0, 0.0],
        Op::Number => [p(0); 4],
        Op::Color => [p(0), p(1), p(2), p(3)],
        Op::Add => zip(arg(0), arg(1), &|a, b| a + b),
        Op::Sub => zip(arg(0), arg(1), &|a, b| a - b),
        Op::Mul => zip(arg(0), arg(1), &|a, b| a * b),
        Op::Mix => {
            let (a, b, t) = (arg(0), arg(1), arg(2));
            [a[0] + (b[0] - a[0]) * t[0], a[1] + (b[1] - a[1]) * t[1], a[2] + (b[2] - a[2]) * t[2], a[3] + (b[3] - a[3]) * t[3]]
        }
        Op::Pow => {
            let e = p(0);
            map(arg(0), &|a| a.max(0.0).powf(e))
        }
        Op::Clamp => map(arg(0), &|a| a.clamp(0.0, 1.0)),
        Op::Smoothstep => {
            let (e0, e1) = (p(0), p(1));
            map(arg(0), &|a| smooth(e0, e1, a))
        }
        Op::Sin => {
            let k = p(0);
            map(arg(0), &|a| (a * k).sin())
        }
        Op::CenterDist => {
            let a = arg(0);
            [((a[0] - 0.5).powi(2) + (a[1] - 0.5).powi(2)).sqrt(); 4]
        }
        Op::Gray => {
            let c = arg(0);
            let l = luma(c);
            [l, l, l, c[3]]
        }
        Op::Saturation => {
            let (c, s) = (arg(0), p(0));
            let l = luma(c);
            [l + (c[0] - l) * s, l + (c[1] - l) * s, l + (c[2] - l) * s, c[3]]
        }
        Op::Contrast => {
            let (c, k) = (arg(0), p(0));
            [(c[0] - 0.5) * k + 0.5, (c[1] - 0.5) * k + 0.5, (c[2] - 0.5) * k + 0.5, c[3]]
        }
        Op::Brightness => {
            let (c, b) = (arg(0), p(0));
            [c[0] + b, c[1] + b, c[2] + b, c[3]]
        }
        Op::Temperature => {
            let (c, t, g) = (arg(0), p(0), p(1));
            [c[0] * (1.0 + 0.2 * t), c[1] * (1.0 + 0.2 * g), c[2] * (1.0 - 0.2 * t), c[3]]
        }
        Op::Invert => {
            let c = arg(0);
            [1.0 - c[0], 1.0 - c[1], 1.0 - c[2], c[3]]
        }
        Op::Vignette => {
            let (c, u) = (arg(0), arg(1));
            let d = ((u[0] - 0.5).powi(2) + (u[1] - 0.5).powi(2)).sqrt() * 1.41421;
            let v = 1.0 - smooth(p(1) - p(2), p(1), d) * p(0);
            [c[0] * v, c[1] * v, c[2] * v, c[3]]
        }
        Op::Pixelate => {
            let u = arg(0);
            let size = p(0).max(1.0);
            let cell = [texel[0] * size, texel[1] * size];
            [((u[0] / cell[0]).floor() + 0.5) * cell[0], ((u[1] / cell[1]).floor() + 0.5) * cell[1], 0.0, 0.0]
        }
        Op::Offset => {
            let u = arg(0);
            [u[0] + texel[0] * p(0), u[1] + texel[1] * p(1), 0.0, 0.0]
        }
        Op::Blur => {
            let u = arg(0);
            let r = p(0);
            let mut sum = [0.0; 4];
            for dy in -1..=1 {
                for dx in -1..=1 {
                    sum = add(sum, tex([u[0] + dx as f32 * texel[0] * r, u[1] + dy as f32 * texel[1] * r]));
                }
            }
            map(sum, &|v| v / 9.0)
        }
        Op::Sharpen => {
            let u = arg(0);
            let k = p(0);
            let c = tex([u[0], u[1]]);
            let mut nsum = [0.0; 4];
            for o in [[texel[0], 0.0], [-texel[0], 0.0], [0.0, texel[1]], [0.0, -texel[1]]] {
                nsum = add(nsum, tex([u[0] + o[0], u[1] + o[1]]));
            }
            [c[0] + (c[0] * 4.0 - nsum[0]) * k, c[1] + (c[1] * 4.0 - nsum[1]) * k, c[2] + (c[2] * 4.0 - nsum[2]) * k, c[3]]
        }
        Op::Chroma => {
            let u = arg(0);
            let a = p(0);
            let dir = [(u[0] - 0.5) * 2.0 * texel[0] * a, (u[1] - 0.5) * 2.0 * texel[1] * a];
            let c = tex([u[0], u[1]]);
            [tex([u[0] + dir[0], u[1] + dir[1]])[0], c[1], tex([u[0] - dir[0], u[1] - dir[1]])[2], c[3]]
        }
        Op::Bloom => {
            let (c, u) = (arg(0), arg(1));
            let (threshold, intensity, radius) = (p(0), p(1), p(2));
            let mut glow = [0.0f32; 3];
            for i in 0..12 {
                let a = i as f32 * 0.5236;
                let s = tex([u[0] + a.cos() * texel[0] * radius, u[1] + a.sin() * texel[1] * radius]);
                let w = (luma(s) - threshold).max(0.0);
                for k in 0..3 {
                    glow[k] += s[k] * w;
                }
            }
            let m = intensity * 4.0 / 12.0;
            [c[0] + glow[0] * m, c[1] + glow[1] * m, c[2] + glow[2] * m, c[3]]
        }
        Op::Grain => {
            let (c, u) = (arg(0), arg(1));
            let v = ((u[0] * 12.9898 + u[1] * 78.233).sin() * 43758.5453).fract();
            let v = if v < 0.0 { v + 1.0 } else { v };
            let a = p(0);
            [c[0] + (v - 0.5) * a, c[1] + (v - 0.5) * a, c[2] + (v - 0.5) * a, c[3]]
        }
    }
}

// ───────────────────────── 후처리 스택 ─────────────────────────

/// 스택의 효과 (게임 엔진의 포스트 프로세싱 볼륨과 비슷한 구성)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Fx {
    Pixelate,
    Chroma,
    Blur,
    Sharpen,
    Bloom,
    Exposure,
    Temperature,
    Gray,
    Invert,
    Vignette,
    Grain,
}

pub const ALL_FX: [Fx; 11] = [Fx::Pixelate, Fx::Chroma, Fx::Blur, Fx::Sharpen, Fx::Bloom, Fx::Exposure, Fx::Temperature, Fx::Gray, Fx::Invert, Fx::Vignette, Fx::Grain];

impl Fx {
    pub fn name(self) -> &'static str {
        match self {
            Fx::Pixelate => "픽셀화",
            Fx::Chroma => "색수차",
            Fx::Blur => "흐림",
            Fx::Sharpen => "선명하게",
            Fx::Bloom => "블룸",
            Fx::Exposure => "색 보정 (밝기·대비·채도)",
            Fx::Temperature => "색온도",
            Fx::Gray => "흑백",
            Fx::Invert => "반전",
            Fx::Vignette => "비네트",
            Fx::Grain => "필름 그레인",
        }
    }

    /// 슬라이더: (이름, 기본값, 최솟값, 최댓값)
    pub fn params(self) -> &'static [(&'static str, f32, f32, f32)] {
        match self {
            Fx::Exposure => &[("밝기", 0.0, -0.5, 0.5), ("대비", 1.0, 0.5, 2.0), ("채도", 1.0, 0.0, 2.0)],
            Fx::Gray | Fx::Invert => &[],
            fx => fx.op().info().params,
        }
    }

    fn op(self) -> Op {
        match self {
            Fx::Pixelate => Op::Pixelate,
            Fx::Chroma => Op::Chroma,
            Fx::Blur => Op::Blur,
            Fx::Sharpen => Op::Sharpen,
            Fx::Bloom => Op::Bloom,
            Fx::Exposure => Op::Contrast,
            Fx::Temperature => Op::Temperature,
            Fx::Gray => Op::Gray,
            Fx::Invert => Op::Invert,
            Fx::Vignette => Op::Vignette,
            Fx::Grain => Op::Grain,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Layer {
    pub fx: Fx,
    pub on: bool,
    pub params: Vec<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stack {
    pub layers: Vec<Layer>,
}

impl Default for Stack {
    fn default() -> Self {
        Stack { layers: ALL_FX.iter().map(|fx| Layer { fx: *fx, on: false, params: fx.params().iter().map(|p| p.1).collect() }).collect() }
    }
}

/// 프리셋 이름
pub const PRESETS: [&str; 6] = ["기본 (모두 끔)", "시네마틱", "레트로 게임", "몽환", "흑백 필름", "선명한 색"];

impl Stack {
    pub fn layer_mut(&mut self, fx: Fx) -> &mut Layer {
        let i = self.layers.iter().position(|l| l.fx == fx).expect("모든 효과가 들어 있음");
        &mut self.layers[i]
    }

    pub fn preset(i: usize) -> Stack {
        let mut s = Stack::default();
        let mut set = |fx: Fx, vals: &[f32]| {
            let l = s.layer_mut(fx);
            l.on = true;
            for (k, v) in vals.iter().enumerate() {
                l.params[k] = *v;
            }
        };
        match i {
            1 => {
                set(Fx::Bloom, &[0.75, 0.5, 6.0]);
                set(Fx::Exposure, &[0.0, 1.15, 0.9]);
                set(Fx::Temperature, &[0.25, 0.0]);
                set(Fx::Vignette, &[0.55, 0.8, 0.5]);
            }
            2 => {
                set(Fx::Pixelate, &[3.0]);
                set(Fx::Exposure, &[0.0, 1.1, 1.3]);
                set(Fx::Grain, &[0.05]);
            }
            3 => {
                set(Fx::Blur, &[1.5]);
                set(Fx::Bloom, &[0.55, 1.2, 10.0]);
                set(Fx::Exposure, &[0.05, 0.95, 1.2]);
                set(Fx::Temperature, &[0.1, -0.2]);
            }
            4 => {
                set(Fx::Gray, &[]);
                set(Fx::Exposure, &[0.0, 1.25, 1.0]);
                set(Fx::Grain, &[0.1]);
                set(Fx::Vignette, &[0.7, 0.7, 0.5]);
            }
            5 => {
                set(Fx::Sharpen, &[0.4]);
                set(Fx::Exposure, &[0.02, 1.1, 1.35]);
            }
            _ => {}
        }
        s
    }

    /// 스택 → 그래프. 순서: UV(픽셀화) → 화면 읽기(색수차/흐림/선명하게 중 하나) → 블룸 → 색 보정 → 색온도 → 흑백 → 반전 → 비네트 → 그레인
    pub fn to_graph(&self) -> Graph {
        let mut g = Graph::default();
        let out = g.output().map(|o| o.id).unwrap_or(1);
        let on = |fx: Fx| self.layers.iter().find(|l| l.fx == fx && l.on);
        // 한 줄에 4개씩 놓고 넘치면 아랫줄로 (확대·축소가 없으므로 캔버스 폭 안에 들어오게)
        let slot = |k: usize| [30.0 + (k % 4) as f32 * 190.0, 60.0 + (k % 2) as f32 * 90.0 + (k / 4) as f32 * 260.0];
        let mut k = 0;
        let mut next_pos = || {
            k += 1;
            slot(k - 1)
        };
        let set_params = |g: &mut Graph, id: u32, l: &Layer| {
            if let Some(n) = g.node_mut(id) {
                for (k, v) in l.params.iter().enumerate() {
                    if k < n.params.len() {
                        n.params[k] = *v;
                    }
                }
            }
        };
        let uv = on(Fx::Pixelate).map(|l| {
            let id = g.add(Op::Pixelate, next_pos());
            set_params(&mut g, id, l);
            id
        });
        let sampler = [Fx::Chroma, Fx::Blur, Fx::Sharpen].into_iter().find_map(|fx| on(fx).map(|l| (fx, l)));
        let base = match sampler {
            Some((fx, l)) => {
                let id = g.add(fx.op(), next_pos());
                set_params(&mut g, id, l);
                id
            }
            None => g.add(Op::Scene, next_pos()),
        };
        if let Some(u) = uv {
            g.connect(u, base, 0);
        }
        let mut color = base;
        let mut chain = |g: &mut Graph, op: Op, params: &[f32], uv_slot: Option<usize>| {
            let id = g.add(op, next_pos());
            if let Some(n) = g.node_mut(id) {
                for (k, v) in params.iter().enumerate() {
                    if k < n.params.len() {
                        n.params[k] = *v;
                    }
                }
            }
            g.connect(color, id, 0);
            if let (Some(s), Some(u)) = (uv_slot, uv) {
                g.connect(u, id, s);
            }
            color = id;
        };
        if let Some(l) = on(Fx::Bloom) {
            chain(&mut g, Op::Bloom, &l.params, Some(1));
        }
        if let Some(l) = on(Fx::Exposure) {
            chain(&mut g, Op::Brightness, &[l.params[0]], None);
            chain(&mut g, Op::Contrast, &[l.params[1]], None);
            chain(&mut g, Op::Saturation, &[l.params[2]], None);
        }
        for fx in [Fx::Temperature, Fx::Gray, Fx::Invert] {
            if let Some(l) = on(fx) {
                chain(&mut g, fx.op(), &l.params, None);
            }
        }
        for fx in [Fx::Vignette, Fx::Grain] {
            if let Some(l) = on(fx) {
                chain(&mut g, fx.op(), &l.params, None);
            }
        }
        g.connect(color, out, 0);
        let n_used = g.nodes.len() - 1;
        if let Some(n) = g.node_mut(out) {
            n.pos = slot(n_used);
        }
        g
    }
}

// ───────────────────────── 팩에 내보내기 ─────────────────────────

/// 후처리를 덧붙일 수 있는 바닐라 효과 (엔티티 윤곽선은 화면이 아니라 윤곽선 버퍼에 그리므로 뺀다)
pub fn slots(list_effects: &[String]) -> Vec<String> {
    list_effects.iter().filter(|r| !r.ends_with("/entity_outline.json")).cloned().collect()
}

/// 내보낼 파일들 (경로, 내용). `effect_rel` 은 덧붙일 바닐라 효과 파일, `vanilla_json` 은 그 원본 내용.
/// `invert_json` 은 같은 jar 의 invert 효과 (마지막 "되돌려 그리기" 패스를 본뜬다).
pub fn export(g: &Graph, d: Dialect, name: &str, effect_rel: &str, vanilla_json: Option<&str>, invert_json: Option<&str>) -> Result<Vec<(String, String)>, String> {
    let name = sanitize(name);
    if name.is_empty() {
        return Err("이름을 영문 소문자·숫자·밑줄로 입력해 주세요.".into());
    }
    let fsh = to_glsl(g, d);
    let mut files = Vec::new();
    let swap = "mcps_swap";
    match d.generation {
        Gen::Effect => {
            let frag_id = format!("minecraft:post/mcps_{name}");
            files.push((format!("assets/minecraft/shaders/post/mcps_{name}.fsh"), fsh));
            let inv: Option<Value> = invert_json.and_then(|s| serde_json::from_str(s).ok());
            let copy_back = inv.as_ref().and_then(|v| v["passes"].as_array()).and_then(|a| a.last()).cloned();
            let vsh = inv
                .as_ref()
                .and_then(|v| v["passes"][0]["vertex_shader"].as_str().map(String::from))
                .unwrap_or_else(|| if d.glsl >= 330 { "minecraft:core/screenquad".into() } else { "minecraft:post/blit".into() });
            let mut v: Value = vanilla_json.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_else(|| json!({ "targets": {}, "passes": [] }));
            if !v["targets"].is_object() {
                v["targets"] = json!({});
            }
            v["targets"][swap] = json!({});
            let mut back = copy_back.unwrap_or_else(|| json!({ "vertex_shader": vsh, "fragment_shader": "minecraft:post/blit", "output": "minecraft:main" }));
            back["inputs"] = json!([{ "sampler_name": "In", "target": swap }]);
            back["output"] = json!("minecraft:main");
            let passes = v["passes"].as_array_mut().ok_or("효과 파일에 passes 가 없습니다.")?;
            passes.push(json!({
                "vertex_shader": vsh,
                "fragment_shader": frag_id,
                "inputs": [ { "sampler_name": "In", "target": "minecraft:main" } ],
                "output": swap
            }));
            passes.push(back);
            files.push((effect_rel.to_string(), serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"));
        }
        Gen::Legacy | Gen::PostOnly => {
            let prog = format!("mcps_{name}");
            files.push((format!("assets/minecraft/shaders/program/{prog}.fsh"), fsh));
            files.push((format!("assets/minecraft/shaders/program/{prog}.json"), crate::shader::template(crate::shader::Kind::Program, d.glsl, d.generation, &prog)));
            let mut v: Value = vanilla_json.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_else(|| json!({ "targets": [], "passes": [] }));
            if !v["targets"].is_array() {
                v["targets"] = json!([]);
            }
            v["targets"].as_array_mut().unwrap().push(json!(swap));
            let passes = v["passes"].as_array_mut().ok_or("체인 파일에 passes 가 없습니다.")?;
            passes.push(json!({ "name": prog, "intarget": "minecraft:main", "outtarget": swap }));
            passes.push(json!({ "name": "blit", "intarget": swap, "outtarget": "minecraft:main" }));
            files.push((effect_rel.to_string(), serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"));
        }
        Gen::None => return Err("이 게임 버전에는 셰이더가 없습니다 (1.8 이상 필요).".into()),
    }
    Ok(files)
}

/// 파일 이름에 쓸 수 있는 글자만 (영문 소문자·숫자·밑줄)
pub fn sanitize(name: &str) -> String {
    name.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect::<String>().trim_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader;

    fn every_op_graph() -> Graph {
        let mut g = Graph::default();
        let out = g.output().unwrap().id;
        let mut prev: Option<u32> = None;
        for op in ALL_OPS {
            if op == Op::Output {
                continue;
            }
            let id = g.add(op, [0.0, 0.0]);
            if let Some(p) = prev {
                g.connect(p, id, 0);
            }
            prev = Some(id);
        }
        g.connect(prev.unwrap(), out, 0);
        g
    }

    #[test]
    fn generated_glsl_compiles_for_every_dialect() {
        let r = |_: &str| None;
        let g = every_op_graph();
        for d in [Dialect { glsl: 330, generation: Gen::Effect }, Dialect { glsl: 150, generation: Gen::Effect }, Dialect { glsl: 150, generation: Gen::Legacy }, Dialect { glsl: 120, generation: Gen::PostOnly }] {
            let src = to_glsl(&g, d);
            let issues = shader::check_glsl("assets/minecraft/shaders/post/x.fsh", &src, &r, &[], None, Some(d.glsl));
            assert!(issues.is_empty(), "{d:?}\n{src}\n{issues:?}");
        }
    }

    #[test]
    fn stack_presets_compile() {
        let r = |_: &str| None;
        for i in 0..PRESETS.len() {
            let src = to_glsl(&Stack::preset(i).to_graph(), Dialect { glsl: 330, generation: Gen::Effect });
            let issues = shader::check_glsl("assets/minecraft/shaders/post/x.fsh", &src, &r, &[], None, None);
            assert!(issues.is_empty(), "{}: {issues:?}", PRESETS[i]);
        }
    }

    #[test]
    fn cpu_eval_matches_simple_ops() {
        let img = Image { w: 2, h: 1, px: vec![[1.0, 0.5, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]] };
        let mut g = Graph::default();
        let out = g.output().unwrap().id;
        let inv = g.add(Op::Invert, [0.0, 0.0]);
        g.connect(inv, out, 0);
        let r = apply(&g, &img);
        assert_eq!(r.px[0], [0.0, 0.5, 1.0, 1.0]);
        assert_eq!(r.px[1], [1.0, 1.0, 1.0, 1.0]);
        // 연결 없는 출력은 화면 그대로
        let plain = apply(&Graph::default(), &img);
        assert_eq!(plain.px, img.px);
        // 기본 스택(모두 끔)도 화면 그대로
        assert_eq!(apply(&Stack::default().to_graph(), &img).px, img.px);
    }

    #[test]
    fn graph_rejects_cycles_and_cleans_links() {
        let mut g = Graph::default();
        let a = g.add(Op::Gray, [0.0, 0.0]);
        let b = g.add(Op::Invert, [0.0, 0.0]);
        assert!(g.connect(a, b, 0));
        assert!(!g.connect(b, a, 0));
        g.remove(a);
        assert_eq!(g.node(b).unwrap().inputs[0], None);
        let out = g.output().unwrap().id;
        g.remove(out);
        assert!(g.output().is_some());
    }

    #[test]
    fn export_effect_appends_passes_and_passes_checks() {
        let invert = r#"{ "targets": { "swap": {} }, "passes": [
            { "vertex_shader": "minecraft:core/screenquad", "fragment_shader": "minecraft:post/invert", "inputs": [ { "sampler_name": "In", "target": "minecraft:main" } ], "output": "swap" },
            { "vertex_shader": "minecraft:core/screenquad", "fragment_shader": "minecraft:post/blit", "inputs": [ { "sampler_name": "In", "target": "swap" } ], "uniforms": { "BlitConfig": [ { "name": "ColorModulate", "type": "vec4", "value": [1,1,1,1] } ] }, "output": "minecraft:main" } ] }"#;
        let files = export(&Stack::preset(1).to_graph(), Dialect { glsl: 330, generation: Gen::Effect }, "Cine Ma!", "assets/minecraft/post_effect/creeper.json", Some(invert), Some(invert)).unwrap();
        assert_eq!(files[0].0, "assets/minecraft/shaders/post/mcps_cine_ma.fsh");
        let v: Value = serde_json::from_str(&files[1].1).unwrap();
        assert_eq!(v["passes"].as_array().unwrap().len(), 4);
        assert_eq!(v["passes"][2]["fragment_shader"], "minecraft:post/mcps_cine_ma");
        assert_eq!(v["passes"][3]["inputs"][0]["target"], "mcps_swap");
        assert!(v["passes"][3]["uniforms"]["BlitConfig"].is_array());
        let blit = "#version 330\nuniform sampler2D InSampler;\nlayout(std140) uniform BlitConfig {\n    vec4 ColorModulate;\n};\nvoid main() {}\n";
        let read = |p: &str| match p {
            "assets/minecraft/shaders/post/mcps_cine_ma.fsh" => Some(files[0].1.clone()),
            "assets/minecraft/shaders/post/blit.fsh" => Some(blit.to_string()),
            "assets/minecraft/shaders/post/invert.fsh" => Some("#version 330\nuniform sampler2D InSampler;\nvoid main() {}\n".to_string()),
            _ => None,
        };
        let exists = |p: &str| read(p).is_some() || p.ends_with("screenquad.vsh");
        let issues = shader::check_json(&files[1].0, &files[1].1, &exists, &read);
        assert!(issues.is_empty(), "{issues:?}");
    }

    /// 실제 jar 의 모든 효과 칸에 프리셋을 덧붙여 내보내고, 그 결과를 검사기로 확인한다.
    /// MCPS_TEST_JARS=경로1;경로2 를 주었을 때만 돈다.
    #[test]
    fn export_against_real_jars() {
        let Ok(list) = std::env::var("MCPS_TEST_JARS") else { return };
        for jar in list.split(';').filter(|s| !s.is_empty()) {
            let v = crate::pack::Vanilla::open(std::path::Path::new(jar)).expect("jar");
            let generation = shader::detect_gen(|p| v.has_prefix(p));
            let vread = |p: &str| v.read(p).and_then(|b| String::from_utf8(b).ok());
            let glsl = ["assets/minecraft/shaders/post/blit.fsh", "assets/minecraft/shaders/program/blit.fsh"].iter().find_map(|p| vread(p).and_then(|s| shader::glsl_version(&s))).unwrap_or(150);
            let effects: Vec<String> = match generation {
                Gen::Effect => v.list("assets/minecraft/post_effect/", ".json"),
                _ => v.list("assets/minecraft/shaders/post/", ".json"),
            };
            let invert_rel = if generation == Gen::Effect { "assets/minecraft/post_effect/invert.json" } else { "assets/minecraft/shaders/post/invert.json" };
            let mut checked = 0;
            for slot in slots(&effects) {
                let files = export(&Stack::preset(3).to_graph(), Dialect { glsl, generation }, "test", &slot, vread(&slot).as_deref(), vread(invert_rel).as_deref()).unwrap();
                let read = |p: &str| files.iter().find(|f| f.0 == p).map(|f| f.1.clone()).or_else(|| vread(p));
                let exists = |p: &str| read(p).is_some();
                for (rel, text) in &files {
                    let issues: Vec<_> = if rel.ends_with(".json") { shader::check_json(rel, text, &exists, &read) } else { shader::check_glsl(rel, text, &read, &[], None, Some(glsl)) }.into_iter().filter(|i| i.error).collect();
                    assert!(issues.is_empty(), "{jar} {slot} {rel}: {issues:?}");
                }
                checked += 1;
            }
            println!("{jar}: {generation:?} GLSL {glsl}, 효과 칸 {checked}개 내보내기 검사 통과");
        }
    }

    #[test]
    fn export_legacy_chain() {
        let chain = r#"{ "targets": [ "swap" ], "passes": [ { "name": "invert", "intarget": "minecraft:main", "outtarget": "swap" }, { "name": "blit", "intarget": "swap", "outtarget": "minecraft:main" } ] }"#;
        let files = export(&Stack::preset(2).to_graph(), Dialect { glsl: 120, generation: Gen::PostOnly }, "retro", "assets/minecraft/shaders/post/invert.json", Some(chain), None).unwrap();
        let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(names, vec!["assets/minecraft/shaders/program/mcps_retro.fsh", "assets/minecraft/shaders/program/mcps_retro.json", "assets/minecraft/shaders/post/invert.json"]);
        let exists = |p: &str| names.contains(&p) || p.ends_with("program/invert.json") || p.ends_with("program/blit.json") || p.ends_with("program/blit.vsh");
        let read = |p: &str| files.iter().find(|f| f.0 == p).map(|f| f.1.clone());
        for (rel, text) in &files[1..] {
            let issues = shader::check_json(rel, text, &exists, &read);
            assert!(issues.is_empty(), "{rel}: {issues:?}");
        }
        let r = |_: &str| None;
        assert!(shader::check_glsl(&files[0].0, &files[0].1, &r, &[], None, Some(120)).is_empty());
    }
}
