// 실행할 때 콘솔(cmd) 창이 함께 뜨지 않게 한다
#![windows_subsystem = "windows"]

mod app;
mod cem;
mod give;
mod model;
mod nbt;
mod pack;
mod pixel;
mod preview3d;
mod theme;
mod versions;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MC Pack Studio")
            .with_inner_size([1320.0, 860.0])
            .with_min_inner_size([1024.0, 640.0])
            .with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "MC Pack Studio",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(app::App::new()))
        }),
    )
}
