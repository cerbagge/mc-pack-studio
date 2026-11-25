// 실행할 때 콘솔(cmd) 창이 함께 뜨지 않게 한다
#![windows_subsystem = "windows"]

mod app;
mod cem;
mod colorpick;
mod download;
mod give;
mod mobs;
mod model;
mod nbt;
mod pack;
mod pixel;
mod preview3d;
mod theme;
mod versions;

use eframe::egui;

/// 창·작업 표시줄 아이콘 (exe 아이콘과 같은 그림)
fn window_icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon-256.png")).expect("아이콘 PNG").to_rgba8();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("마크 팩 스튜디오")
            .with_inner_size([1320.0, 860.0])
            .with_min_inner_size([1024.0, 640.0])
            .with_maximized(true)
            .with_icon(window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "마크 팩 스튜디오",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(app::App::new()))
        }),
    )
}
