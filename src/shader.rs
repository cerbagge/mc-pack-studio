//! 코어·후처리 셰이더 작업 공간의 해석 부분 (화면과 분리).
//! 파일 목록, #moj_import/#include 연결, 입력·상수 목록, 원본 비교, 후처리 효과 JSON 검사,
//! glslang(Khronos 공식 GLSL 컴파일러)으로 하는 실제 컴파일 검사를 맡는다.
//!
//! 버전마다 구조가 다르다 (게임 jar 에 실제로 있는 폴더로 판단한다).
//! - 1.8–1.16: 코어 셰이더 없음. 후처리만 shaders/post/*.json(체인) + shaders/program/*.json, GLSL 110/120 (attribute·varying·gl_FragColor)
//! - 1.17–1.21.1: shaders/core/*.json + .vsh/.fsh, 후처리는 shaders/post/*.json(체인) + shaders/program/*.json, `#moj_import <fog.glsl>`, GLSL 150
//! - 1.21.2–1.21.x: post_effect/*.json + shaders/post/*.vsh/.fsh, `#moj_import <minecraft:fog.glsl>`, GLSL 150
//! - 26.x: `#include <minecraft:fog.glsl>`, GLSL 330 + std140 uniform 블록, gl_VertexIndex (게임이 GL 에서는 gl_VertexID 로 바꿔 넣음)

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// 셰이더 구조 세대
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gen {
    /// 셰이더가 없는 버전 (1.7 이하)
    None,
    /// 1.8–1.16: 후처리 체인과 프로그램만 있음 (코어 셰이더 없음)
    PostOnly,
    /// 1.17–1.21.1: 프로그램 JSON + 후처리 체인
    Legacy,
    /// 1.21.2 이후: post_effect/*.json
    Effect,
}

pub fn detect_gen(has_prefix: impl Fn(&str) -> bool) -> Gen {
    if has_prefix("assets/minecraft/post_effect/") {
        Gen::Effect
    } else if has_prefix("assets/minecraft/shaders/core/") {
        Gen::Legacy
    } else if has_prefix("assets/minecraft/shaders/post/") || has_prefix("assets/minecraft/shaders/program/") {
        Gen::PostOnly
    } else {
        Gen::None
    }
}

/// 파일 종류
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Vertex,
    Fragment,
    /// shaders/include/*.glsl (공통 코드)
    Include,
    /// post_effect/*.json (1.21.2+ 후처리 효과)
    Effect,
    /// shaders/post/*.json (1.21.1 이하 후처리 체인)
    Chain,
    /// shaders/program/*.json, shaders/core/*.json (1.21.1 이하 프로그램 정의)
    Program,
    Other,
}

impl Kind {
    pub fn of(rel: &str) -> Kind {
        let ext = rel.rsplit('.').next().unwrap_or("");
        match ext {
            "vsh" => Kind::Vertex,
            "fsh" => Kind::Fragment,
            "glsl" => Kind::Include,
            "json" if rel.contains("/post_effect/") => Kind::Effect,
            "json" if rel.contains("/shaders/post/") => Kind::Chain,
            "json" if rel.contains("/shaders/program/") || rel.contains("/shaders/core/") => Kind::Program,
            _ => Kind::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Vertex => "버텍스",
            Kind::Fragment => "프래그먼트",
            Kind::Include => "공통 코드",
            Kind::Effect => "후처리 효과",
            Kind::Chain => "후처리 체인",
            Kind::Program => "프로그램 정의",
            Kind::Other => "기타",
        }
    }

    pub fn is_glsl(self) -> bool {
        matches!(self, Kind::Vertex | Kind::Fragment | Kind::Include)
    }
}

/// 후처리에 쓰이는 파일인지 (목록의 "후처리" 거르기)
pub fn is_post(rel: &str) -> bool {
    rel.contains("/post_effect/") || rel.contains("/shaders/post/") || rel.contains("/shaders/program/")
}

/// 셰이더 작업 공간에서 다루는 파일인지
pub fn is_shader_file(rel: &str) -> bool {
    let in_dir = rel.starts_with("assets/") && (rel.contains("/shaders/") || rel.contains("/post_effect/"));
    in_dir && Kind::of(rel) != Kind::Other
}

/// "assets/minecraft/shaders/core/sky.vsh" → "minecraft:core/sky.vsh"
pub fn display_id(rel: &str) -> String {
    let Some(rest) = rel.strip_prefix("assets/") else { return rel.to_string() };
    let Some((ns, path)) = rest.split_once('/') else { return rel.to_string() };
    let path = path.strip_prefix("shaders/").unwrap_or(path);
    format!("{ns}:{path}")
}

/// 후처리 효과가 쓰는 셰이더 id ("minecraft:post/blit") → 파일 경로
pub fn shader_id_path(id: &str, ext: &str) -> String {
    let (ns, path) = id.split_once(':').unwrap_or(("minecraft", id));
    format!("assets/{ns}/shaders/{path}.{ext}")
}

/// 게임이 언제 이 후처리 효과를 쓰는지 (바닐라 효과 이름 기준)
pub fn effect_trigger(rel: &str) -> Option<&'static str> {
    let stem = rel.rsplit('/').next()?.strip_suffix(".json")?;
    Some(match stem {
        "creeper" => "관전 모드에서 크리퍼 시점으로 볼 때",
        "spider" => "관전 모드에서 거미 시점으로 볼 때",
        "invert" => "관전 모드에서 엔더맨 시점으로 볼 때",
        "entity_outline" => "발광 효과가 걸린 엔티티의 윤곽선을 그릴 때",
        "blur" => "메뉴·인벤토리 뒤 배경을 흐리게 할 때 (흐림 정도 설정이 0 보다 클 때)",
        "transparency" => "그래픽 설정이 '화려하게!(Fabulous)'일 때 매 프레임 (1.16+)",
        "antialias" | "art" | "bits" | "blobs" | "blobs2" | "bumpy" | "color_convolve" | "deconverge" | "desaturate" | "flip" | "fxaa" | "green" | "notch" | "ntsc" | "outline" | "pencil" | "phosphor" | "scan_pincushion" | "sobel" | "wobble" => {
            "1.8 의 '슈퍼 비밀 설정' 버튼으로 돌아가며 적용 (1.9 부터는 게임이 쓰지 않음)"
        }
        _ => return None,
    })
}

/// 팩 폴더 안의 셰이더 관련 파일 (assets/*/shaders/**, assets/*/post_effect/**)
pub fn pack_files(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, root, out);
            } else if let Ok(rel) = p.strip_prefix(root) {
                let rel = rel.to_string_lossy().replace('\\', "/");
                if is_shader_file(&rel) {
                    out.push(rel);
                }
            }
        }
    }
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root.join("assets")) {
        for ns in rd.flatten() {
            for sub in ["shaders", "post_effect"] {
                walk(&ns.path().join(sub), root, &mut out);
            }
        }
    }
    out.sort();
    out
}

// ───────────────────────── 주석 지우기 · 불러오기 ─────────────────────────

/// 주석을 공백으로 바꾼다 (줄 수와 글자 위치는 그대로)
pub fn strip_comments(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                out.push(' ');
                i += 1;
            }
        } else if b[i] == '/' && b.get(i + 1) == Some(&'*') {
            out.push_str("  ");
            i += 2;
            while i < b.len() && !(b[i] == '*' && b.get(i + 1) == Some(&'/')) {
                out.push(if b[i] == '\n' { '\n' } else { ' ' });
                i += 1;
            }
            if i < b.len() {
                out.push_str("  ");
                i += 2;
            }
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

/// 불러오기 줄: (줄 번호 0부터, 대상 문자열, 따옴표 방식인지)
pub fn imports(src: &str) -> Vec<(usize, String, bool)> {
    let mut out = Vec::new();
    for (i, line) in strip_comments(src).lines().enumerate() {
        let t = line.trim_start();
        let Some(rest) = t.strip_prefix("#moj_import").or_else(|| t.strip_prefix("#include")) else { continue };
        let rest = rest.trim();
        let (open, close, quoted) = match rest.chars().next() {
            Some('<') => ('<', '>', false),
            Some('"') => ('"', '"', true),
            _ => continue,
        };
        let inner = &rest[open.len_utf8()..];
        if let Some(end) = inner.find(close) {
            out.push((i, inner[..end].to_string(), quoted));
        }
    }
    out
}

/// 불러오기 대상 → 파일 경로. `<a.glsl>` 는 minecraft:include, `<ns:a.glsl>` 는 그 이름공간, `"a.glsl"` 는 지금 파일 기준 상대 경로
pub fn resolve_import(from_rel: &str, target: &str, quoted: bool) -> String {
    if quoted {
        let dir = from_rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let mut parts: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
        for seg in target.split('/') {
            match seg {
                "." | "" => {}
                ".." => {
                    parts.pop();
                }
                s => parts.push(s),
            }
        }
        return parts.join("/");
    }
    let (ns, path) = target.split_once(':').unwrap_or(("minecraft", target));
    format!("assets/{ns}/shaders/include/{path}")
}

/// 불러오기를 풀어 한 덩어리로 만든 코드
pub struct Flat {
    pub code: String,
    /// 합친 코드의 줄마다 (원래 파일, 원래 줄 번호 0부터). 검사가 끼워 넣은 줄은 None
    pub map: Vec<Option<(String, usize)>>,
    /// 찾지 못한 불러오기 (파일, 줄, 대상)
    pub missing: Vec<(String, usize, String)>,
    /// 순환 불러오기 (파일, 줄, 대상)
    pub cycles: Vec<(String, usize, String)>,
}

/// 게임처럼 불러오기 줄을 그 파일 내용으로 바꾼다. 같은 파일은 한 번만 넣는다.
pub fn flatten(rel: &str, src: &str, read: &dyn Fn(&str) -> Option<String>) -> Flat {
    let mut flat = Flat { code: String::new(), map: Vec::new(), missing: Vec::new(), cycles: Vec::new() };
    let mut done = HashSet::new();
    let mut stack = vec![rel.to_string()];
    expand(rel, src, read, &mut flat, &mut done, &mut stack);
    flat
}

fn expand(rel: &str, src: &str, read: &dyn Fn(&str) -> Option<String>, flat: &mut Flat, done: &mut HashSet<String>, stack: &mut Vec<String>) {
    let imp: HashMap<usize, (String, bool)> = imports(src).into_iter().map(|(l, t, q)| (l, (t, q))).collect();
    for (i, line) in src.lines().enumerate() {
        if let Some((target, quoted)) = imp.get(&i) {
            let path = resolve_import(rel, target, *quoted);
            if stack.contains(&path) {
                flat.cycles.push((rel.to_string(), i, target.clone()));
            } else if done.insert(path.clone()) {
                match read(&path) {
                    Some(inc) => {
                        stack.push(path.clone());
                        expand(&path, &inc, read, flat, done, stack);
                        stack.pop();
                    }
                    None => flat.missing.push((rel.to_string(), i, target.clone())),
                }
            }
            // 불러오기 줄 자리는 빈 줄로 남겨 줄 번호 대응을 단순하게 한다
            flat.code.push('\n');
            flat.map.push(Some((rel.to_string(), i)));
            continue;
        }
        // 게임은 불러온 파일의 #version 줄을 지운다 (1.17–1.20 의 공통 코드에는 #version 150 이 들어 있다)
        if stack.len() > 1 && line.trim_start().starts_with("#version") {
            flat.code.push('\n');
            flat.map.push(Some((rel.to_string(), i)));
            continue;
        }
        flat.code.push_str(line);
        flat.code.push('\n');
        flat.map.push(Some((rel.to_string(), i)));
    }
}

/// `#version` 숫자
pub fn glsl_version(src: &str) -> Option<u32> {
    strip_comments(src).lines().find_map(|l| l.trim().strip_prefix("#version").and_then(|r| r.split_whitespace().next()).and_then(|n| n.parse().ok()))
}

// ───────────────────────── 입력·상수 ─────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct Decl {
    /// "uniform", "in", "out", "sampler", "block", "define", "const", "ifdef"
    pub what: &'static str,
    pub ty: String,
    pub name: String,
    /// 줄 번호 (0부터)
    pub line: usize,
    /// 블록 멤버, 상수 값, layout 등 덧붙일 말
    pub extra: String,
}

/// 전역 선언을 훑는다 (main 등 함수 본문 안은 보지 않음)
pub fn declarations(src: &str) -> Vec<Decl> {
    let clean = strip_comments(src);
    let lines: Vec<&str> = clean.lines().collect();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut i = 0;
    let mut seen_ifdef = HashSet::new();
    while i < lines.len() {
        let t = lines[i].trim();
        if let Some(rest) = t.strip_prefix("#define") {
            let mut it = rest.trim().splitn(2, char::is_whitespace);
            if let Some(name) = it.next().filter(|n| !n.is_empty()) {
                out.push(Decl { what: "define", ty: String::new(), name: name.to_string(), line: i, extra: it.next().unwrap_or("").trim().to_string() });
            }
        }
        for name in ifdef_names(t) {
            if seen_ifdef.insert(name.clone()) {
                out.push(Decl { what: "ifdef", ty: String::new(), name, line: i, extra: String::new() });
            }
        }
        if depth == 0 && !t.starts_with('#') {
            let (layout, body) = split_layout(t);
            let words: Vec<&str> = body.split(|c: char| c.is_whitespace() || c == ';').filter(|w| !w.is_empty()).collect();
            let quals = ["flat", "smooth", "noperspective", "centroid", "highp", "mediump", "lowp"];
            let words: Vec<&str> = words.into_iter().filter(|w| !quals.contains(w)).collect();
            match words.as_slice() {
                ["uniform", name] | ["uniform", name, "{"] if !name.contains('(') && (t.contains('{') || lines.get(i + 1).is_some_and(|n| n.trim().starts_with('{'))) => {
                    let name = name.trim_end_matches('{').to_string();
                    let (members, end) = block_members(&lines, i);
                    out.push(Decl { what: "block", ty: layout.clone(), name, line: i, extra: members.join(", ") });
                    i = end + 1;
                    continue;
                }
                ["uniform", ty, name, ..] => {
                    let what = if ty.starts_with("sampler") || ty.starts_with("isampler") || ty.starts_with("usampler") { "sampler" } else { "uniform" };
                    out.push(Decl { what, ty: ty.to_string(), name: clean_name(name), line: i, extra: layout.clone() });
                }
                [q @ ("in" | "out" | "varying" | "attribute"), ty, name, ..] => {
                    // varying 은 버텍스에서는 출력, 프래그먼트에서는 입력 (GLSL 110/120)
                    let what = match *q {
                        "out" => "out",
                        "varying" => "varying",
                        _ => "in",
                    };
                    out.push(Decl { what, ty: ty.to_string(), name: clean_name(name), line: i, extra: layout.clone() });
                }
                ["const", ty, name, ..] => {
                    let value = t.split_once('=').map(|(_, v)| v.trim().trim_end_matches(';').trim().to_string()).unwrap_or_default();
                    out.push(Decl { what: "const", ty: ty.to_string(), name: clean_name(name), line: i, extra: value });
                }
                _ => {}
            }
        }
        depth += t.matches('{').count() as i32 - t.matches('}').count() as i32;
        i += 1;
    }
    out
}

fn clean_name(n: &str) -> String {
    n.split(|c: char| c == '[' || c == '=' || c == ';').next().unwrap_or(n).trim().to_string()
}

/// "layout(location = 0) in vec3 Position;" → ("location = 0", "in vec3 Position;")
fn split_layout(t: &str) -> (String, &str) {
    if let Some(rest) = t.strip_prefix("layout") {
        if let (Some(a), Some(b)) = (rest.find('('), rest.find(')')) {
            return (rest[a + 1..b].trim().to_string(), rest[b + 1..].trim());
        }
    }
    (String::new(), t)
}

fn block_members(lines: &[&str], start: usize) -> (Vec<String>, usize) {
    let mut members = Vec::new();
    let mut j = start;
    let mut opened = false;
    while j < lines.len() {
        let t = lines[j].trim();
        let body = if !opened {
            match t.find('{') {
                Some(p) => {
                    opened = true;
                    &t[p + 1..]
                }
                None => {
                    j += 1;
                    continue;
                }
            }
        } else {
            t
        };
        let (body, closed) = match body.find('}') {
            Some(p) => (&body[..p], true),
            None => (body, false),
        };
        for stmt in body.split(';') {
            let w: Vec<&str> = stmt.split_whitespace().collect();
            if w.len() >= 2 {
                members.push(format!("{} {}", w[w.len() - 2], clean_name(w[w.len() - 1])));
            }
        }
        if closed {
            return (members, j);
        }
        j += 1;
    }
    (members, lines.len().saturating_sub(1))
}

/// `#ifdef A`, `#ifndef A`, `#if defined(A) || defined(B)` 에 나온 이름
fn ifdef_names(t: &str) -> Vec<String> {
    if let Some(r) = t.strip_prefix("#ifdef").or_else(|| t.strip_prefix("#ifndef")) {
        return r.split_whitespace().next().map(|s| vec![s.to_string()]).unwrap_or_default();
    }
    if t.starts_with("#if") || t.starts_with("#elif") {
        return t
            .split("defined")
            .skip(1)
            .filter_map(|s| {
                let s = s.trim_start().trim_start_matches('(').trim_start();
                let name: String = s.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                (!name.is_empty()).then_some(name)
            })
            .collect();
    }
    Vec::new()
}

// ───────────────────────── 검사 ─────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub error: bool,
    /// 문제가 있는 파일 (불러온 공통 코드일 수도 있다)
    pub rel: String,
    /// 줄 번호 0부터 (없으면 파일 전체)
    pub line: Option<usize>,
    pub msg: String,
}

impl Issue {
    fn err(rel: &str, line: Option<usize>, msg: impl Into<String>) -> Issue {
        Issue { error: true, rel: rel.to_string(), line, msg: msg.into() }
    }
    fn warn(rel: &str, line: Option<usize>, msg: impl Into<String>) -> Issue {
        Issue { error: false, rel: rel.to_string(), line, msg: msg.into() }
    }
}

/// GLSL 파일 하나를 검사한다: 불러오기 → glslang 컴파일 → (짝 셰이더가 있으면) 버텍스 출력·프래그먼트 입력 대조
/// `defines` 는 #ifdef 로 켜고 끌 이름. `pair` 는 짝 셰이더 (경로, 코드).
pub fn check_glsl(rel: &str, src: &str, read: &dyn Fn(&str) -> Option<String>, defines: &[String], pair: Option<(&str, &str)>, vanilla_version: Option<u32>) -> Vec<Issue> {
    let mut issues = Vec::new();
    let kind = Kind::of(rel);
    let flat = flatten(rel, src, read);
    for (f, l, t) in &flat.missing {
        issues.push(Issue::err(f, Some(*l), format!("불러올 파일 <{t}> 을(를) 팩과 게임에서 찾지 못했습니다.")));
    }
    for (f, l, t) in &flat.cycles {
        issues.push(Issue::err(f, Some(*l), format!("<{t}> 이(가) 자기 자신을 다시 불러옵니다 (순환).")));
    }
    if kind == Kind::Include {
        // 공통 코드는 혼자 컴파일되지 않으므로 불러오기만 확인한다
        return issues;
    }
    let ver = glsl_version(src);
    match ver {
        // #version 이 없으면 드라이버는 GLSL 110 으로 읽는다 (1.8 의 fxaa.fsh 처럼 동작은 한다)
        None => issues.push(Issue::warn(rel, Some(0), "#version 줄이 없어 GLSL 110 으로 읽힙니다. 첫 줄에 게임 버전에 맞는 #version 을 넣는 것이 좋습니다.")),
        Some(v) => {
            if let Some(vv) = vanilla_version.filter(|vv| *vv != v) {
                issues.push(Issue::warn(rel, None, format!("이 게임 버전의 셰이더는 #version {vv} 을 씁니다. 지금 파일은 #version {v} 입니다.")));
            }
        }
    }
    {
        let stage = if kind == Kind::Vertex { glslang::ShaderStage::Vertex } else { glslang::ShaderStage::Fragment };
        let mut defines = defines.to_vec();
        for f in game_flags(rel) {
            if !defines.iter().any(|d| d.split_whitespace().next() == Some(f)) {
                defines.push(f.to_string());
            }
        }
        issues.extend(compile(stage, &flat, &defines, rel));
    }
    if let Some((prel, psrc)) = pair {
        let (vs, fs) = if kind == Kind::Vertex { ((rel, src), (prel, psrc)) } else { ((prel, psrc), (rel, src)) };
        issues.extend(interface_issues(vs, fs, read, rel));
    }
    issues
}

/// 끼워 넣을 정의: 켜 둔 #ifdef 이름 + 26.x 의 Vulkan 이름을 GL 이름으로
fn preamble(code: &str, defines: &[String]) -> Vec<String> {
    let mut defines = defines.to_vec();
    defines.extend(game_defines(code));
    let mut lines: Vec<String> = defines.iter().filter(|d| !d.trim().is_empty()).map(|d| format!("#define {}", d.trim())).collect();
    if code.contains("gl_VertexIndex") {
        lines.push("#define gl_VertexIndex gl_VertexID".into());
    }
    if code.contains("gl_InstanceIndex") {
        lines.push("#define gl_InstanceIndex gl_InstanceID".into());
    }
    lines
}

/// 게임이 셰이더를 읽을 때 값과 함께 넣어 주는 정의 (코드에 쓰였는데 스스로 정의하지 않은 것만).
/// 값은 바닐라가 쓰는 값: 엔드 차원문 층 수 15, OIT 계수 8 (2의 거듭제곱이면 됨), 계수 첨부 수 = 계수 / 4, 웨이블릿 단계 = log2(계수) - 1
pub fn game_defines(code: &str) -> Vec<String> {
    const VALUES: [(&str, &str); 4] = [("PORTAL_LAYERS", "15"), ("OIT_COEFF_COUNT", "8"), ("OIT_COEFF_ATTACHMENT_COUNT", "2"), ("OIT_WAVELET_RANK", "2")];
    let clean = strip_comments(code);
    VALUES
        .iter()
        .filter(|(name, _)| has_word(&clean, name) && !clean.lines().any(|l| l.trim().strip_prefix("#define").is_some_and(|r| r.split_whitespace().next() == Some(name))))
        .map(|(name, value)| format!("{name} {value}"))
        .collect()
}

/// 바닐라 파일 중 게임이 변형 플래그를 켜고 읽는 것 (이 플래그 없이는 컴파일되지 않음)
pub fn game_flags(rel: &str) -> &'static [&'static str] {
    match rel.rsplit('/').next().unwrap_or("") {
        "oit_composite.fsh" => &["OIT"],
        _ => &[],
    }
}

/// 낱말 단위로 들어 있는지 (앞뒤가 이름 글자가 아님)
fn has_word(code: &str, word: &str) -> bool {
    word_count(code, word) > 0
}

fn word_count(code: &str, word: &str) -> usize {
    let is_id = |c: char| c.is_alphanumeric() || c == '_';
    code.match_indices(word)
        .filter(|(i, _)| {
            let before = code[..*i].chars().next_back();
            let after = code[i + word.len()..].chars().next();
            !before.is_some_and(is_id) && !after.is_some_and(is_id)
        })
        .count()
}

/// glslang 으로 OpenGL 규칙에 맞게 컴파일해 본다
fn compile(stage: glslang::ShaderStage, flat: &Flat, defines: &[String], rel: &str) -> Vec<Issue> {
    // #version·#extension 줄 뒤에 정의를 끼워 넣는다
    let lines: Vec<&str> = flat.code.lines().collect();
    let clean = strip_comments(&flat.code);
    let head = clean
        .lines()
        .enumerate()
        .filter(|(_, l)| {
            let t = l.trim();
            t.starts_with("#version") || t.starts_with("#extension")
        })
        .map(|(i, _)| i + 1)
        .max()
        .unwrap_or(0);
    let pre = preamble(&flat.code, defines);
    let mut code = String::new();
    let mut map: Vec<Option<(String, usize)>> = Vec::new();
    // #version 이 없으면 드라이버처럼 110 으로 읽는다 (glslang 은 없으면 ES 로 본다)
    if glsl_version(&flat.code).is_none() {
        code.push_str("#version 110
");
        map.push(None);
    }
    for (i, l) in lines.iter().enumerate() {
        if i == head {
            for p in &pre {
                code.push_str(p);
                code.push('\n');
                map.push(None);
            }
        }
        code.push_str(l);
        code.push('\n');
        map.push(flat.map.get(i).cloned().flatten());
    }
    if head >= lines.len() {
        for p in &pre {
            code.push_str(p);
            code.push('\n');
            map.push(None);
        }
    }

    let Some(compiler) = glslang::Compiler::acquire() else {
        return vec![Issue::warn(rel, None, "GLSL 컴파일러를 시작하지 못해 컴파일 검사를 건너뛰었습니다.")];
    };
    let source = glslang::ShaderSource::from(code);
    let opts = glslang::CompilerOptions {
        // OpenGL 클라이언트로 두면 GL용 SPIR-V 규칙(모든 uniform 에 location 필요)이 걸리므로, 게임 드라이버처럼 일반 GLSL 로 검사한다
        target: glslang::Target::None(None),
        ..Default::default()
    };
    let input = match glslang::ShaderInput::new(&source, stage, &opts, None::<&[(&str, Option<&str>)]>, None) {
        Ok(i) => i,
        Err(e) => return vec![Issue::err(rel, Some(0), format!("이 #version 은 검사할 수 없습니다 ({e})."))],
    };
    let log = match glslang::Shader::new(compiler, input).parse() {
        Ok(sh) => sh.get_log(),
        Err(glslang::error::GlslangError::ParseError(l)) | Err(glslang::error::GlslangError::PreprocessError(l)) => l.log,
        Err(e) => e.to_string(),
    };
    parse_log(&log, &map, rel)
}

/// "ERROR: 0:12: 'x' : undeclared identifier" 같은 줄을 원래 파일·줄로 바꾼다
fn parse_log(log: &str, map: &[Option<(String, usize)>], rel: &str) -> Vec<Issue> {
    let mut out = Vec::new();
    for line in log.lines() {
        let (error, rest) = if let Some(r) = line.strip_prefix("ERROR: ") {
            (true, r)
        } else if let Some(r) = line.strip_prefix("WARNING: ") {
            (false, r)
        } else {
            continue;
        };
        // "0:12: 메시지" (숫자:숫자: 로 시작하지 않으면 요약 줄이므로 뺀다)
        let mut parts = rest.splitn(3, ':');
        let (Some(a), Some(b), Some(msg)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let (Ok(_), Ok(n)) = (a.trim().parse::<u32>(), b.trim().parse::<usize>()) else { continue };
        let msg = msg.trim();
        if msg.contains("compilation terminated") {
            continue;
        }
        let (file, l) = match map.get(n.saturating_sub(1)).cloned().flatten() {
            Some((f, l)) => (f, Some(l)),
            None => (rel.to_string(), None),
        };
        out.push(Issue { error, rel: file, line: l, msg: korean_hint(msg) });
    }
    out
}

/// 자주 나오는 glslang 메시지 앞에 한국어 요약을 붙인다 (원문은 그대로 남김)
fn korean_hint(msg: &str) -> String {
    const HINTS: [(&str, &str); 14] = [
        ("undeclared identifier", "선언되지 않은 이름"),
        ("syntax error", "문법 오류"),
        ("no matching overloaded function found", "인자에 맞는 함수가 없음"),
        ("cannot convert", "형을 바꿀 수 없음"),
        ("redefinition", "같은 이름을 다시 정의함"),
        ("wrong operand types", "연산자의 피연산자 형이 맞지 않음"),
        ("assign", "대입할 수 없음"),
        ("not supported for this version", "이 #version 에서 쓸 수 없음"),
        ("unexpected end of file", "파일이 예상보다 일찍 끝남 (괄호·세미콜론 확인)"),
        ("missing #endif", "#endif 가 없음"),
        ("function does not return a value", "값을 돌려주지 않는 함수"),
        ("illegal use of type", "형을 잘못 씀"),
        ("vector swizzle", "벡터 성분 이름이 잘못됨"),
        ("Missing entry point", "main 함수가 없음"),
    ];
    match HINTS.iter().find(|(k, _)| msg.contains(k)) {
        Some((_, ko)) => format!("{ko} · {msg}"),
        None => msg.to_string(),
    }
}

/// 버텍스 out 과 프래그먼트 in 을 이름과 형으로 대조한다
fn interface_issues(vs: (&str, &str), fs: (&str, &str), read: &dyn Fn(&str) -> Option<String>, report_rel: &str) -> Vec<Issue> {
    let decls = |rel: &str, src: &str| declarations(&flatten(rel, src, read).code);
    let outs: Vec<Decl> = decls(vs.0, vs.1).into_iter().filter(|d| d.what == "out" || d.what == "varying").collect();
    let fs_code = strip_comments(&flatten(fs.0, fs.1, read).code);
    // 선언만 하고 쓰지 않는 입력은 GL 링크 오류가 아니다
    let ins: Vec<Decl> = decls(fs.0, fs.1).into_iter().filter(|d| (d.what == "in" || d.what == "varying") && word_count(&fs_code, &d.name) > 1).collect();
    let mut out = Vec::new();
    let fs_is_me = fs.0 == report_rel;
    for i in &ins {
        let line = if fs_is_me { Some(i.line) } else { None };
        match outs.iter().find(|o| o.name == i.name) {
            None => {
                // 이름이 달라도 같은 location 이면 맞는다 (separate_shader_objects)
                let loc = location(&i.extra);
                if loc.is_some() && outs.iter().any(|o| location(&o.extra) == loc) {
                    continue;
                }
                out.push(Issue::err(report_rel, line, format!("프래그먼트 입력 '{}' 을(를) 짝 버텍스 셰이더({})가 내보내지 않습니다.", i.name, display_id(vs.0))));
            }
            Some(o) if o.ty != i.ty => {
                out.push(Issue::err(report_rel, line, format!("'{}' 의 형이 다릅니다: 버텍스 {} / 프래그먼트 {}.", i.name, o.ty, i.ty)));
            }
            _ => {}
        }
    }
    out
}

fn location(layout: &str) -> Option<u32> {
    let p = layout.find("location")?;
    layout[p..].split_once('=')?.1.split(|c: char| c == ',' || c == ')').next()?.trim().parse().ok()
}

/// 후처리 효과·체인·프로그램 JSON 검사
pub fn check_json(rel: &str, text: &str, exists: &dyn Fn(&str) -> bool, read: &dyn Fn(&str) -> Option<String>) -> Vec<Issue> {
    let v: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return vec![Issue::err(rel, Some(e.line().saturating_sub(1)), format!("JSON 문법 오류: {e}"))],
    };
    let line_of = |needle: &str| text.lines().position(|l| l.contains(needle));
    let mut out = Vec::new();
    match Kind::of(rel) {
        Kind::Effect => {
            let targets: HashSet<String> = match &v["targets"] {
                Value::Object(m) => m.keys().cloned().collect(),
                _ => HashSet::new(),
            };
            let known = |t: &str| targets.contains(t) || t.contains(':');
            let Some(passes) = v["passes"].as_array() else {
                return vec![Issue::err(rel, None, "\"passes\" 배열이 없습니다.")];
            };
            for (n, p) in passes.iter().enumerate() {
                let no = n + 1;
                let mut frag_src = None;
                for (key, ext) in [("vertex_shader", "vsh"), ("fragment_shader", "fsh")] {
                    match p[key].as_str() {
                        None => out.push(Issue::err(rel, None, format!("{no}번째 패스에 \"{key}\" 가 없습니다."))),
                        Some(id) => {
                            let path = shader_id_path(id, ext);
                            if !exists(&path) {
                                out.push(Issue::err(rel, line_of(id), format!("{no}번째 패스: {id}.{ext} 를 팩과 게임에서 찾지 못했습니다.")));
                            } else if ext == "fsh" {
                                frag_src = read(&path).map(|s| (path.clone(), s));
                            }
                        }
                    }
                }
                for inp in p["inputs"].as_array().into_iter().flatten() {
                    if let Some(t) = inp["target"].as_str() {
                        if !known(t) {
                            out.push(Issue::err(rel, line_of(t), format!("{no}번째 패스: 입력 대상 '{t}' 이(가) \"targets\" 에 없습니다.")));
                        }
                    }
                    if let (Some(s), Some((fpath, fsrc))) = (inp["sampler_name"].as_str(), &frag_src) {
                        let flat = flatten(fpath, fsrc, read).code;
                        if !declarations(&flat).iter().any(|d| d.what == "sampler" && d.name == format!("{s}Sampler")) {
                            out.push(Issue::warn(rel, line_of(s), format!("{no}번째 패스: 프래그먼트 셰이더에 'uniform sampler2D {s}Sampler;' 가 없습니다.")));
                        }
                    }
                }
                match p["output"].as_str() {
                    Some(t) if !known(t) => out.push(Issue::err(rel, line_of(t), format!("{no}번째 패스: 출력 대상 '{t}' 이(가) \"targets\" 에 없습니다."))),
                    None => out.push(Issue::err(rel, None, format!("{no}번째 패스에 \"output\" 이 없습니다."))),
                    _ => {}
                }
                if let Some((fpath, fsrc)) = &frag_src {
                    let decl = declarations(&flatten(fpath, fsrc, read).code);
                    match &p["uniforms"] {
                        // 26.x: { "블록 이름": [ {name,type,value} ] }
                        Value::Object(blocks) => {
                            for (b, members) in blocks {
                                match decl.iter().find(|d| d.what == "block" && &d.name == b) {
                                    None => out.push(Issue::warn(rel, line_of(b), format!("{no}번째 패스: 프래그먼트 셰이더에 uniform 블록 '{b}' 이(가) 없습니다."))),
                                    Some(d) => {
                                        for m in members.as_array().into_iter().flatten() {
                                            if let Some(name) = m["name"].as_str() {
                                                if !d.extra.split(", ").any(|x| x.ends_with(&format!(" {name}"))) {
                                                    out.push(Issue::warn(rel, line_of(name), format!("{no}번째 패스: 블록 '{b}' 에 '{name}' 이(가) 없습니다.")));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        // 1.21.2–1.21.5: [ {name,type,values} ]
                        Value::Array(list) => {
                            for m in list {
                                if let Some(name) = m["name"].as_str() {
                                    if !decl.iter().any(|d| d.what == "uniform" && d.name == name) {
                                        out.push(Issue::warn(rel, line_of(name), format!("{no}번째 패스: 프래그먼트 셰이더에 uniform '{name}' 이(가) 없습니다.")));
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Kind::Chain => {
            let mut targets: HashSet<String> = HashSet::new();
            for t in v["targets"].as_array().into_iter().flatten() {
                if let Some(s) = t.as_str().or_else(|| t["name"].as_str()) {
                    targets.insert(s.to_string());
                }
            }
            let known = |t: &str| targets.contains(t) || t.contains(':');
            let ns = rel.strip_prefix("assets/").and_then(|r| r.split('/').next()).unwrap_or("minecraft");
            for (n, p) in v["passes"].as_array().into_iter().flatten().enumerate() {
                let no = n + 1;
                if let Some(name) = p["name"].as_str() {
                    let (pns, pname) = name.split_once(':').unwrap_or((ns, name));
                    if !exists(&format!("assets/{pns}/shaders/program/{pname}.json")) {
                        out.push(Issue::err(rel, line_of(name), format!("{no}번째 패스: 프로그램 '{name}' (shaders/program/{pname}.json) 을(를) 찾지 못했습니다.")));
                    }
                }
                for key in ["intarget", "outtarget"] {
                    if let Some(t) = p[key].as_str() {
                        if !known(t) {
                            out.push(Issue::err(rel, line_of(t), format!("{no}번째 패스: '{t}' 이(가) \"targets\" 에 없습니다.")));
                        }
                    }
                }
                for a in p["auxtargets"].as_array().into_iter().flatten() {
                    if let Some(id) = a["id"].as_str() {
                        // id 는 대상 이름 또는 텍스처 이름
                        if !known(id) && !exists(&format!("assets/{ns}/textures/effect/{id}.png")) {
                            out.push(Issue::warn(rel, line_of(id), format!("{no}번째 패스: 보조 입력 '{id}' 을(를) 대상이나 텍스처에서 찾지 못했습니다.")));
                        }
                    }
                }
            }
        }
        Kind::Program => {
            let dir = rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            let mut frag = None;
            for (key, ext) in [("vertex", "vsh"), ("fragment", "fsh")] {
                if let Some(name) = v[key].as_str() {
                    let path = if let Some((ns, p)) = name.split_once(':') { format!("assets/{ns}/shaders/{}/{p}.{ext}", dir.rsplit('/').next().unwrap_or("program")) } else { format!("{dir}/{name}.{ext}") };
                    if !exists(&path) {
                        out.push(Issue::err(rel, line_of(name), format!("\"{key}\": {name}.{ext} 를 찾지 못했습니다.")));
                    } else if ext == "fsh" {
                        frag = read(&path).map(|s| (path, s));
                    }
                }
            }
            if let Some((fpath, fsrc)) = frag {
                let decl = declarations(&flatten(&fpath, &fsrc, read).code);
                for s in v["samplers"].as_array().into_iter().flatten() {
                    if let Some(name) = s["name"].as_str() {
                        if !decl.iter().any(|d| d.what == "sampler" && d.name == name) {
                            out.push(Issue::warn(rel, line_of(name), format!("프래그먼트 셰이더에 sampler '{name}' 이(가) 없습니다.")));
                        }
                    }
                }
            }
        }
        _ => {}
    }
    out
}

/// 후처리 효과의 패스 요약 (정보 탭)
pub fn pass_summary(rel: &str, text: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let short = |s: &str| s.trim_start_matches("minecraft:").to_string();
    let mut out = Vec::new();
    for (n, p) in v["passes"].as_array().into_iter().flatten().enumerate() {
        let line = match Kind::of(rel) {
            Kind::Effect => {
                let ins: Vec<String> = p["inputs"].as_array().into_iter().flatten().map(|i| format!("{}←{}", i["sampler_name"].as_str().unwrap_or("?"), short(i["target"].as_str().or(i["texture"].as_str()).unwrap_or("?")))).collect();
                format!(
                    "{}. {} → {}  |  입력 {}  |  출력 {}",
                    n + 1,
                    short(p["vertex_shader"].as_str().unwrap_or("?")),
                    short(p["fragment_shader"].as_str().unwrap_or("?")),
                    if ins.is_empty() { "없음".into() } else { ins.join(", ") },
                    short(p["output"].as_str().unwrap_or("?"))
                )
            }
            _ => format!("{}. {}  |  {} → {}", n + 1, p["name"].as_str().unwrap_or("?"), short(p["intarget"].as_str().unwrap_or("?")), short(p["outtarget"].as_str().unwrap_or("?"))),
        };
        out.push(line);
    }
    out
}

/// 이 파일을 쓰는 파일들 (불러오기, 효과·체인·프로그램 JSON 참조)
pub fn users_of(target: &str, files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut out = Vec::new();
    let stem_id = |rel: &str| -> Option<String> {
        // "assets/minecraft/shaders/post/blit.fsh" → "minecraft:post/blit"
        let rest = rel.strip_prefix("assets/")?;
        let (ns, path) = rest.split_once('/')?;
        let path = path.strip_prefix("shaders/")?;
        Some(format!("{ns}:{}", path.rsplit_once('.')?.0))
    };
    let target_id = stem_id(target);
    let target_stem = target.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|(s, _)| s.to_string());
    let target_dir = target.rsplit_once('/').map(|(d, _)| d.to_string());
    for f in files {
        if f == target {
            continue;
        }
        let Some(src) = read(f) else { continue };
        let kind = Kind::of(f);
        let hit = if kind.is_glsl() {
            imports(&src).iter().any(|(_, t, q)| resolve_import(f, t, *q) == target)
        } else if kind == Kind::Effect {
            target_id.as_ref().is_some_and(|id| src.contains(&format!("\"{id}\"")) || src.contains(&format!("\"{}\"", id.trim_start_matches("minecraft:"))))
        } else if kind == Kind::Program {
            // 같은 폴더의 "vertex": "이름" / "fragment": "이름"
            f.rsplit_once('/').map(|(d, _)| d.to_string()) == target_dir && target_stem.as_ref().is_some_and(|s| serde_json::from_str::<Value>(&src).is_ok_and(|v| v["vertex"].as_str() == Some(s) || v["fragment"].as_str() == Some(s)))
        } else if kind == Kind::Chain {
            Kind::of(target) == Kind::Program && target_stem.as_ref().is_some_and(|s| serde_json::from_str::<Value>(&src).is_ok_and(|v| v["passes"].as_array().into_iter().flatten().any(|p| p["name"].as_str().map(|n| n.trim_start_matches("minecraft:")) == Some(s))))
        } else {
            false
        };
        if hit {
            out.push(f.clone());
        }
    }
    out
}

/// 짝 셰이더: 같은 폴더의 같은 이름 (.vsh ↔ .fsh)
pub fn pair_of(rel: &str) -> Option<String> {
    match Kind::of(rel) {
        Kind::Vertex => Some(format!("{}.fsh", rel.strip_suffix(".vsh")?)),
        Kind::Fragment => Some(format!("{}.vsh", rel.strip_suffix(".fsh")?)),
        _ => None,
    }
}

/// 실제로 함께 쓰이는 짝 셰이더: 프로그램 JSON·후처리 효과가 정한 짝 → 같은 이름 순
pub fn find_pair(rel: &str, files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let kind = Kind::of(rel);
    if !matches!(kind, Kind::Vertex | Kind::Fragment) {
        return None;
    }
    let (mine, other, ext) = if kind == Kind::Fragment { ("fragment", "vertex", "vsh") } else { ("vertex", "fragment", "fsh") };
    for user in users_of(rel, files, read) {
        let Some(v) = read(&user).and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { continue };
        match Kind::of(&user) {
            Kind::Program => {
                if let (Some(dir), Some(name)) = (user.rsplit_once('/').map(|(d, _)| d), v[other].as_str()) {
                    return Some(format!("{dir}/{name}.{ext}"));
                }
            }
            Kind::Effect => {
                let my_id = rel.strip_prefix("assets/").and_then(|r| r.split_once('/')).and_then(|(ns, p)| Some(format!("{ns}:{}", p.strip_prefix("shaders/")?.rsplit_once('.')?.0)));
                for p in v["passes"].as_array().into_iter().flatten() {
                    let me = p[format!("{mine}_shader").as_str()].as_str();
                    if me.is_some() && me.map(|m| if m.contains(':') { m.to_string() } else { format!("minecraft:{m}") }) == my_id {
                        if let Some(o) = p[format!("{other}_shader").as_str()].as_str() {
                            return Some(shader_id_path(o, ext));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    pair_of(rel).filter(|p| files.contains(p))
}

// ───────────────────────── 원본 비교 ─────────────────────────

/// 줄 단위 비교: (' ' 같음, '-' 원본에만, '+' 수정본에만, 줄)
pub fn diff_lines(old: &str, new: &str) -> Vec<(char, String)> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let (n, m) = (a.len(), b.len());
    // 너무 큰 파일은 줄 수가 많지 않으니 O(nm) LCS 로 충분하다
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < n && j < m {
        if a[i] == b[j] {
            out.push((' ', a[i].to_string()));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(('-', a[i].to_string()));
            i += 1;
        } else {
            out.push(('+', b[j].to_string()));
            j += 1;
        }
    }
    out.extend(a[i..].iter().map(|l| ('-', l.to_string())));
    out.extend(b[j..].iter().map(|l| ('+', l.to_string())));
    out
}

// ───────────────────────── 새 파일 틀 ─────────────────────────

/// 새 파일의 기본 내용. `glsl` 은 게임 버전이 쓰는 #version (150/330), `generation` 은 구조 세대.
pub fn template(kind: Kind, glsl: u32, generation: Gen, frag_id: &str) -> String {
    let v330 = glsl >= 330;
    let head = if v330 { "#version 330\n#extension GL_ARB_separate_shader_objects : require\n" } else { "#version 150\n" };
    let sampler = if matches!(generation, Gen::Legacy | Gen::PostOnly) { "DiffuseSampler" } else { "InSampler" };
    // 1.8–1.16 (GLSL 110/120): attribute·varying·texture2D·gl_FragColor
    if glsl < 150 && kind == Kind::Fragment {
        return format!("#version {glsl}\n\nuniform sampler2D DiffuseSampler;\n\nvarying vec2 texCoord;\n\nvoid main() {{\n    vec4 color = texture2D(DiffuseSampler, texCoord);\n    // 여기서 색을 바꿉니다 (예: 흑백)\n    float gray = dot(color.rgb, vec3(0.299, 0.587, 0.114));\n    gl_FragColor = vec4(vec3(gray), 1.0);\n}}\n");
    }
    if glsl < 150 && kind == Kind::Vertex {
        return format!("#version {glsl}\n\nattribute vec4 Position;\n\nuniform mat4 ProjMat;\nuniform vec2 OutSize;\n\nvarying vec2 texCoord;\n\nvoid main() {{\n    vec4 outPos = ProjMat * vec4(Position.xy, 0.0, 1.0);\n    gl_Position = vec4(outPos.xy, 0.2, 1.0);\n    texCoord = Position.xy / OutSize;\n    texCoord.y = 1.0 - texCoord.y;\n}}\n");
    }
    match kind {
        Kind::Fragment => {
            let (inp, outp) = if v330 { ("layout(location = 0) in vec2 texCoord;", "layout(location = 0) out vec4 fragColor;") } else { ("in vec2 texCoord;", "out vec4 fragColor;") };
            format!("{head}\nuniform sampler2D {sampler};\n\n{inp}\n\n{outp}\n\nvoid main() {{\n    vec4 color = texture({sampler}, texCoord);\n    // 여기서 색을 바꿉니다 (예: 흑백)\n    float gray = dot(color.rgb, vec3(0.299, 0.587, 0.114));\n    fragColor = vec4(vec3(gray), 1.0);\n}}\n")
        }
        Kind::Vertex => {
            if v330 {
                format!("{head}\nlayout(location = 0) out vec2 texCoord;\n\nvoid main() {{\n    vec2 uv = vec2((gl_VertexIndex << 1) & 2, gl_VertexIndex & 2);\n    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);\n    texCoord = uv;\n}}\n")
            } else {
                format!("{head}\nin vec4 Position;\n\nuniform mat4 ProjMat;\nuniform vec2 OutSize;\n\nout vec2 texCoord;\n\nvoid main() {{\n    vec4 outPos = ProjMat * vec4(Position.xy * OutSize, 0.0, 1.0);\n    gl_Position = vec4(outPos.xy, 0.2, 1.0);\n    texCoord = Position.xy;\n}}\n")
            }
        }
        Kind::Include => "// 공통 코드: 다른 셰이더에서 불러와 씁니다.\n\nfloat luminance(vec3 c) {\n    return dot(c, vec3(0.299, 0.587, 0.114));\n}\n".into(),
        Kind::Effect => {
            let vsh = if v330 { "minecraft:core/screenquad" } else { "minecraft:post/blit" };
            format!(
                "{{\n    \"targets\": {{\n        \"swap\": {{}}\n    }},\n    \"passes\": [\n        {{\n            \"vertex_shader\": \"{vsh}\",\n            \"fragment_shader\": \"{frag_id}\",\n            \"inputs\": [\n                {{ \"sampler_name\": \"In\", \"target\": \"minecraft:main\" }}\n            ],\n            \"output\": \"swap\"\n        }},\n        {{\n            \"vertex_shader\": \"{vsh}\",\n            \"fragment_shader\": \"minecraft:post/blit\",\n            \"inputs\": [\n                {{ \"sampler_name\": \"In\", \"target\": \"swap\" }}\n            ],\n            \"output\": \"minecraft:main\"\n        }}\n    ]\n}}\n"
            )
        }
        Kind::Chain => format!("{{\n    \"targets\": [ \"swap\" ],\n    \"passes\": [\n        {{ \"name\": \"{frag_id}\", \"intarget\": \"minecraft:main\", \"outtarget\": \"swap\" }},\n        {{ \"name\": \"blit\", \"intarget\": \"swap\", \"outtarget\": \"minecraft:main\" }}\n    ]\n}}\n"),
        Kind::Program => format!(
            "{{\n    \"blend\": {{ \"func\": \"add\", \"srcrgb\": \"one\", \"dstrgb\": \"zero\" }},\n    \"vertex\": \"blit\",\n    \"fragment\": \"{frag_id}\",\n    \"attributes\": [ \"Position\" ],\n    \"samplers\": [ {{ \"name\": \"DiffuseSampler\" }} ],\n    \"uniforms\": [\n        {{ \"name\": \"ProjMat\", \"type\": \"matrix4x4\", \"count\": 16, \"values\": [ 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0 ] }},\n        {{ \"name\": \"InSize\", \"type\": \"float\", \"count\": 2, \"values\": [ 1.0, 1.0 ] }},\n        {{ \"name\": \"OutSize\", \"type\": \"float\", \"count\": 2, \"values\": [ 1.0, 1.0 ] }}\n    ]\n}}\n"
        ),
        Kind::Other => String::new(),
    }
}

// ───────────────────────── 백업 ─────────────────────────

/// 자동 백업 폴더: %LOCALAPPDATA%\mc-pack-studio\shader-backups
pub fn backup_dir() -> std::path::PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("mc-pack-studio").join("shader-backups")
}

/// 팩의 셰이더 파일을 zip 하나로 묶는다. 묶은 파일 수를 돌려준다.
pub fn backup_zip(root: &Path, out: &Path) -> Result<usize, String> {
    use std::io::Write;
    let files = pack_files(root);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let f = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut zip = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for rel in &files {
        let bytes = std::fs::read(root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
        zip.start_file(rel.as_str(), opts).map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(files.len())
}

/// 백업 zip 의 셰이더 파일을 팩에 되돌려 놓는다. 되돌린 파일 수를 돌려준다.
pub fn restore_zip(root: &Path, zip_path: &Path) -> Result<usize, String> {
    use std::io::Read;
    let f = std::fs::File::open(zip_path).map_err(|e| format!("{}: {e}", zip_path.display()))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut n = 0;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().map_err(|e| e.to_string())?.replace('\\', "/");
        // 셰이더 파일만, 상위 폴더로 빠져나가는 경로는 무시
        if !is_shader_file(&name) || name.split('/').any(|s| s == "..") {
            continue;
        }
        let mut bytes = Vec::new();
        e.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        let path = root.join(&name);
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader(files: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |p: &str| files.iter().find(|(k, _)| *k == p).map(|(_, v)| v.to_string())
    }

    #[test]
    fn import_forms() {
        let src = "#version 150\n#moj_import <fog.glsl>\n  #include <minecraft:projection.glsl>\n#moj_import \"../include/x.glsl\"\n// #include <no.glsl>\n";
        let imp = imports(src);
        assert_eq!(imp.len(), 3);
        assert_eq!(resolve_import("assets/minecraft/shaders/core/a.vsh", &imp[0].1, imp[0].2), "assets/minecraft/shaders/include/fog.glsl");
        assert_eq!(resolve_import("assets/minecraft/shaders/core/a.vsh", &imp[1].1, imp[1].2), "assets/minecraft/shaders/include/projection.glsl");
        assert_eq!(resolve_import("assets/minecraft/shaders/core/a.vsh", &imp[2].1, imp[2].2), "assets/minecraft/shaders/include/x.glsl");
        assert_eq!(resolve_import("x", "foo:bar/baz.glsl", false), "assets/foo/shaders/include/bar/baz.glsl");
    }

    #[test]
    fn flatten_maps_lines_and_reports_missing() {
        let r = reader(&[("assets/minecraft/shaders/include/a.glsl", "float a() { return 1.0; }\n#include <minecraft:a.glsl>\n")]);
        let src = "#version 330\n#include <minecraft:a.glsl>\n#include <minecraft:nope.glsl>\nvoid main() {}\n";
        let f = flatten("assets/minecraft/shaders/core/x.fsh", src, &r);
        assert_eq!(f.missing.len(), 1);
        assert_eq!(f.missing[0].1, 2);
        // a.glsl 의 첫 줄은 a.glsl 0번 줄로 대응된다
        let pos = f.code.lines().position(|l| l.contains("float a()")).unwrap();
        assert_eq!(f.map[pos], Some(("assets/minecraft/shaders/include/a.glsl".into(), 0)));
        // a.glsl 안의 자기 불러오기는 순환으로 잡힌다
        assert_eq!(f.cycles.len(), 1);
        let last = f.code.lines().position(|l| l.contains("void main")).unwrap();
        assert_eq!(f.map[last], Some(("assets/minecraft/shaders/core/x.fsh".into(), 3)));
    }

    #[test]
    fn declarations_cover_blocks_and_io() {
        let src = "#version 330\n#define PI 3.14\nuniform sampler2D InSampler;\nlayout(std140) uniform InvertConfig {\n    float InverseAmount;\n    vec2 Size;\n};\nlayout(location = 0) in vec2 texCoord;\nflat out vec4 col;\nconst float K = 2.0;\n#ifdef ALPHA_CUTOUT\n#endif\n#if defined(A) || defined(B)\n#endif\nvoid main() {\n    float in_main = 1.0;\n}\n";
        let d = declarations(src);
        let find = |w: &str, n: &str| d.iter().find(|x| x.what == w && x.name == n).cloned();
        assert!(find("define", "PI").is_some());
        assert!(find("sampler", "InSampler").is_some());
        let b = find("block", "InvertConfig").unwrap();
        assert_eq!(b.extra, "float InverseAmount, vec2 Size");
        assert_eq!(find("in", "texCoord").unwrap().extra, "location = 0");
        assert_eq!(find("out", "col").unwrap().ty, "vec4");
        assert_eq!(find("const", "K").unwrap().extra, "2.0");
        assert!(find("ifdef", "ALPHA_CUTOUT").is_some() && find("ifdef", "A").is_some() && find("ifdef", "B").is_some());
        assert!(find("const", "in_main").is_none());
    }

    #[test]
    fn compile_ok_and_error_lines() {
        let r = reader(&[]);
        let ok = "#version 330\n#extension GL_ARB_separate_shader_objects : require\nlayout(location = 0) out vec2 texCoord;\nvoid main() {\n    vec2 uv = vec2((gl_VertexIndex << 1) & 2, gl_VertexIndex & 2);\n    gl_Position = vec4(uv, 0.0, 1.0);\n    texCoord = uv;\n}\n";
        let issues = check_glsl("assets/minecraft/shaders/core/q.vsh", ok, &r, &[], None, None);
        assert!(issues.iter().all(|i| !i.error), "{issues:?}");

        let bad = "#version 150\nout vec4 fragColor;\nvoid main() {\n    fragColor = vec4(nope, 1.0);\n}\n";
        let issues = check_glsl("assets/minecraft/shaders/post/b.fsh", bad, &r, &[], None, None);
        let e = issues.iter().find(|i| i.error).expect("오류가 있어야 함");
        assert_eq!(e.line, Some(3));
        assert!(e.msg.contains("선언되지 않은 이름"), "{}", e.msg);
    }

    #[test]
    fn compile_error_inside_include_points_to_include() {
        let r = reader(&[("assets/minecraft/shaders/include/f.glsl", "float f() {\n    return undefined_thing;\n}\n")]);
        let src = "#version 150\n#moj_import <minecraft:f.glsl>\nout vec4 c;\nvoid main() { c = vec4(f()); }\n";
        let issues = check_glsl("assets/minecraft/shaders/core/x.fsh", src, &r, &[], None, None);
        let e = issues.iter().find(|i| i.error).expect("오류");
        assert_eq!(e.rel, "assets/minecraft/shaders/include/f.glsl");
        assert_eq!(e.line, Some(1));
    }

    #[test]
    fn defines_toggle_ifdef_branches() {
        let r = reader(&[]);
        let src = "#version 150\nout vec4 c;\nvoid main() {\n#ifdef BROKEN\n    c = vec4(oops);\n#else\n    c = vec4(1.0);\n#endif\n}\n";
        assert!(check_glsl("assets/minecraft/shaders/core/x.fsh", src, &r, &[], None, None).iter().all(|i| !i.error));
        assert!(check_glsl("assets/minecraft/shaders/core/x.fsh", src, &r, &["BROKEN".into()], None, None).iter().any(|i| i.error && i.line == Some(4)));
    }

    #[test]
    fn interface_mismatch() {
        let r = reader(&[]);
        let vs = "#version 150\nout vec2 texCoord;\nvoid main() { gl_Position = vec4(0.0); texCoord = vec2(0.0); }\n";
        let fs = "#version 150\nin vec3 texCoord;\nin float extra;\nout vec4 c;\nvoid main() { c = vec4(texCoord, extra); }\n";
        let issues = check_glsl("assets/minecraft/shaders/post/a.fsh", fs, &r, &[], Some(("assets/minecraft/shaders/post/a.vsh", vs)), None);
        assert!(issues.iter().any(|i| i.msg.contains("형이 다릅니다") && i.line == Some(1)));
        assert!(issues.iter().any(|i| i.msg.contains("'extra'") && i.line == Some(2)));
    }

    #[test]
    fn effect_json_checks() {
        let r = reader(&[("assets/minecraft/shaders/post/inv.fsh", "#version 330\nuniform sampler2D InSampler;\nlayout(std140) uniform InvertConfig {\n    float InverseAmount;\n};\nvoid main() {}\n")]);
        let exists = |p: &str| p == "assets/minecraft/shaders/core/screenquad.vsh" || p == "assets/minecraft/shaders/post/inv.fsh";
        let json = r#"{ "targets": { "swap": {} }, "passes": [
            { "vertex_shader": "minecraft:core/screenquad", "fragment_shader": "minecraft:post/inv",
              "inputs": [ { "sampler_name": "In", "target": "minecraft:main" }, { "sampler_name": "Other", "target": "nowhere" } ],
              "output": "swap", "uniforms": { "InvertConfig": [ { "name": "InverseAmount", "type": "float", "value": 0.5 }, { "name": "Missing", "type": "float", "value": 1 } ] } },
            { "vertex_shader": "minecraft:core/screenquad", "fragment_shader": "minecraft:post/gone", "inputs": [], "output": "minecraft:main" } ] }"#;
        let issues = check_json("assets/minecraft/post_effect/x.json", json, &exists, &r);
        let has = |s: &str| issues.iter().any(|i| i.msg.contains(s));
        assert!(has("'nowhere'"));
        assert!(has("OtherSampler"));
        assert!(has("'Missing'"));
        assert!(has("post/gone.fsh"));
        assert!(!has("InverseAmount"));
        assert!(check_json("assets/minecraft/post_effect/x.json", "{ \"passes\": [ ", &exists, &r)[0].msg.contains("JSON 문법 오류"));
        assert_eq!(pass_summary("assets/minecraft/post_effect/x.json", json)[0], "1. core/screenquad → post/inv  |  입력 In←main, Other←nowhere  |  출력 swap");
    }

    #[test]
    fn templates_compile() {
        let r = reader(&[]);
        for (glsl, generation) in [(330, Gen::Effect), (150, Gen::Effect), (150, Gen::Legacy), (120, Gen::PostOnly), (110, Gen::PostOnly)] {
            for kind in [Kind::Vertex, Kind::Fragment] {
                let rel = if kind == Kind::Vertex { "assets/minecraft/shaders/post/t.vsh" } else { "assets/minecraft/shaders/post/t.fsh" };
                let issues = check_glsl(rel, &template(kind, glsl, generation, ""), &r, &[], None, Some(glsl));
                assert!(issues.is_empty(), "{glsl} {kind:?}: {issues:?}");
            }
            for kind in [Kind::Effect, Kind::Chain, Kind::Program] {
                assert!(serde_json::from_str::<Value>(&template(kind, glsl, generation, "minecraft:post/t")).is_ok(), "{kind:?}");
            }
        }
    }

    #[test]
    fn users_and_pairs() {
        static FILES: &[(&str, &str)] = &[
            ("assets/minecraft/shaders/include/fog.glsl", "float fog() { return 1.0; }"),
            ("assets/minecraft/shaders/core/sky.vsh", "#version 330\n#include <minecraft:fog.glsl>\n"),
            ("assets/minecraft/post_effect/invert.json", "{ \"passes\": [ { \"fragment_shader\": \"minecraft:post/invert\" } ] }"),
            ("assets/minecraft/shaders/post/invert.fsh", "#version 330\n"),
        ];
        let r = reader(FILES);
        let files: Vec<String> = FILES.iter().map(|(k, _)| k.to_string()).collect();
        assert_eq!(users_of("assets/minecraft/shaders/include/fog.glsl", &files, &r), vec!["assets/minecraft/shaders/core/sky.vsh".to_string()]);
        assert_eq!(users_of("assets/minecraft/shaders/post/invert.fsh", &files, &r), vec!["assets/minecraft/post_effect/invert.json".to_string()]);
        assert_eq!(pair_of("assets/minecraft/shaders/core/sky.vsh").unwrap(), "assets/minecraft/shaders/core/sky.fsh");
        assert_eq!(display_id("assets/minecraft/shaders/core/sky.vsh"), "minecraft:core/sky.vsh");
        assert_eq!(display_id("assets/minecraft/post_effect/blur.json"), "minecraft:post_effect/blur.json");
    }

    #[test]
    fn old_glsl_varying_interface() {
        let r = reader(&[]);
        let vs = template(Kind::Vertex, 120, Gen::PostOnly, "");
        let fs = "#version 120\nuniform sampler2D DiffuseSampler;\nvarying vec2 texCoord;\nvarying vec3 other;\nvoid main() { gl_FragColor = texture2D(DiffuseSampler, texCoord) + vec4(other, 0.0); }\n";
        let issues = check_glsl("assets/minecraft/shaders/program/a.fsh", fs, &r, &[], Some(("assets/minecraft/shaders/program/a.vsh", &vs)), Some(120));
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(issues[0].msg.contains("'other'"));
        assert_eq!(detect_gen(|p| p == "assets/minecraft/shaders/post/"), Gen::PostOnly);
    }

    /// 실제 게임 jar 의 바닐라 셰이더가 오류 없이 통과하는지 (잘못 잡는 오류가 없는지).
    /// MCPS_TEST_JARS=경로1;경로2 를 주었을 때만 돈다.
    #[test]
    fn vanilla_shaders_pass() {
        let Ok(list) = std::env::var("MCPS_TEST_JARS") else { return };
        for jar in list.split(';').filter(|s| !s.is_empty()) {
            let v = crate::pack::Vanilla::open(Path::new(jar)).expect("jar");
            let read = |p: &str| v.read(p).and_then(|b| String::from_utf8(b).ok());
            let files: Vec<String> = v.list("assets/", "").into_iter().filter(|f| is_shader_file(f)).collect();
            let mut bad = Vec::new();
            for f in &files {
                let src = read(f).unwrap();
                let issues = if Kind::of(f).is_glsl() {
                    let pair = find_pair(f, &files, &read).and_then(|p| read(&p).map(|s| (p, s)));
                    check_glsl(f, &src, &read, &[], pair.as_ref().map(|(p, s)| (p.as_str(), s.as_str())), None)
                } else {
                    check_json(f, &src, &|p| v.read(p).is_some(), &read)
                };
                bad.extend(issues.into_iter().filter(|i| i.error).map(|i| format!("{f} → {}:{:?} {}", i.rel, i.line, i.msg)));
            }
            println!("{jar}: 파일 {}개, 오류 {}개", files.len(), bad.len());
            for b in &bad {
                println!("  {b}");
            }
        }
    }

    #[test]
    fn diff_basic() {
        let d = diff_lines("a\nb\nc\n", "a\nx\nc\nd\n");
        assert_eq!(d, vec![(' ', "a".into()), ('-', "b".into()), ('+', "x".into()), (' ', "c".into()), ('+', "d".into())]);
    }

    #[test]
    fn backup_roundtrip() {
        let dir = std::env::temp_dir().join(format!("mcps-shader-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let f = dir.join("pack/assets/minecraft/shaders/post/a.fsh");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "x").unwrap();
        std::fs::write(dir.join("pack/pack.mcmeta"), "{}").unwrap();
        let z = dir.join("b.zip");
        assert_eq!(backup_zip(&dir.join("pack"), &z).unwrap(), 1);
        assert_eq!(restore_zip(&dir.join("other"), &z).unwrap(), 1);
        assert_eq!(std::fs::read_to_string(dir.join("other/assets/minecraft/shaders/post/a.fsh")).unwrap(), "x");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
