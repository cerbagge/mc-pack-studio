//! 앱 설정. %APPDATA%\mc-pack-studio\settings.json 에 저장하고, 없는 항목은 기본값을 쓴다.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 픽셀 편집 캔버스의 배경 방식
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum BgStyle {
    Checker,
    Solid,
}

/// 모델이 쓰는 영역을 강조하는 방식
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum HighlightStyle {
    Checker,
    Solid,
    Outline,
}

/// 픽셀 편집 캔버스 표시 설정 (픽셀 편집·스킨 만들기 공통)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CanvasStyle {
    pub bg_style: BgStyle,
    pub bg_a: [u8; 3],
    pub bg_b: [u8; 3],
    /// 체크무늬 한 칸 = 텍스처 몇 픽셀
    pub bg_cell: u32,
    pub hl_on: bool,
    pub hl_style: HighlightStyle,
    pub hl_a: [u8; 3],
    pub hl_b: [u8; 3],
}

impl Default for CanvasStyle {
    fn default() -> Self {
        CanvasStyle {
            bg_style: BgStyle::Checker,
            bg_a: [0x3a, 0x3a, 0x3e],
            bg_b: [0x2e, 0x2e, 0x31],
            bg_cell: 1,
            hl_on: true,
            hl_style: HighlightStyle::Checker,
            hl_a: [0x3a, 0x5c, 0xc8],
            hl_b: [0xc8, 0x46, 0x46],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub canvas: CanvasStyle,
    /// 시작할 때 새 버전을 확인하지 않는다
    pub skip_update_check: bool,
}

fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("mc-pack-studio").join("settings.json"))
}

impl Settings {
    pub fn load() -> Settings {
        path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(p) = path() {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            let _ = std::fs::write(p, serde_json::to_string_pretty(self).unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = serde_json::from_str(r#"{"canvas": {"hl_on": false}}"#).unwrap();
        assert!(!s.canvas.hl_on);
        assert_eq!(s.canvas.bg_style, BgStyle::Checker);
        assert_eq!(s.canvas.hl_a, CanvasStyle::default().hl_a);
    }
}
