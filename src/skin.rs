//! 플레이어 스킨 도우미.
//! 자바 에디션 스킨은 64×64(1.8+) 와 64×32(1.7 이전) 두 크기다. 64×32 는 왼팔·왼다리가 없어서
//! 게임은 오른쪽 팔다리를 면마다 좌우로 뒤집어 복사해 64×64 로 바꾼다. 여기서도 같은 방법을 쓴다.

use image::RgbaImage;

/// (원본 x, 원본 y, x 이동, y 이동, 너비, 높이) — 게임의 옛 스킨 변환과 같은 복사 목록 (모두 좌우 뒤집기)
const LEGACY_COPIES: [(u32, u32, i32, i32, u32, u32); 12] = [
    // 다리: (0,16) → 왼다리 (16,48)
    (4, 16, 16, 32, 4, 4),
    (8, 16, 16, 32, 4, 4),
    (0, 20, 24, 32, 4, 12),
    (4, 20, 16, 32, 4, 12),
    (8, 20, 8, 32, 4, 12),
    (12, 20, 16, 32, 4, 12),
    // 팔: (40,16) → 왼팔 (32,48)
    (44, 16, -8, 32, 4, 4),
    (48, 16, -8, 32, 4, 4),
    (40, 20, 0, 32, 4, 12),
    (44, 20, -8, 32, 4, 12),
    (48, 20, -16, 32, 4, 12),
    (52, 20, -8, 32, 4, 12),
];

/// 64×32 옛 스킨을 64×64 로 바꾼다. 이미 64×64 면 그대로 돌려준다.
pub fn upgrade_legacy(img: &RgbaImage) -> RgbaImage {
    if img.width() != 64 || img.height() != 32 {
        return img.clone();
    }
    let mut out = RgbaImage::new(64, 64);
    image::imageops::replace(&mut out, img, 0, 0);
    for (sx, sy, dx, dy, w, h) in LEGACY_COPIES {
        for y in 0..h {
            for x in 0..w {
                let src = img.get_pixel(sx + (w - 1 - x), sy + y);
                let tx = (sx as i32 + dx) as u32 + x;
                let ty = (sy as i32 + dy) as u32 + y;
                out.put_pixel(tx, ty, *src);
            }
        }
    }
    out
}

/// 스킨으로 쓸 수 있는 크기인지
pub fn valid_size(w: u32, h: u32) -> bool {
    w == 64 && (h == 64 || h == 32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn legacy_left_leg_is_mirrored_copy() {
        let mut img = RgbaImage::new(64, 32);
        // 오른다리 앞면(4,20)~(8,32) 왼쪽 위 칸만 빨강
        img.put_pixel(4, 20, Rgba([255, 0, 0, 255]));
        let out = upgrade_legacy(&img);
        assert_eq!((out.width(), out.height()), (64, 64));
        // 왼다리 앞면은 (20,52)~(24,64), 좌우가 뒤집혀 오른쪽 위 칸에 온다
        assert_eq!(out.get_pixel(23, 52).0, [255, 0, 0, 255]);
        assert_eq!(out.get_pixel(20, 52).0, [0, 0, 0, 0]);
        // 원래 그림은 그대로
        assert_eq!(out.get_pixel(4, 20).0, [255, 0, 0, 255]);
        assert!(valid_size(64, 32) && valid_size(64, 64) && !valid_size(128, 128));
    }
}
