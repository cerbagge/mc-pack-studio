// 실행할 때 콘솔(cmd) 창이 함께 뜨지 않게 한다
#![windows_subsystem = "windows"]

mod app;
mod cem;
mod colorpick;
mod download;
mod give;
mod gui_tex;
mod mobs;
mod model;
mod nbt;
mod pack;
mod pixel;
mod settings;
mod postfx;
mod shader;
mod shader_ui;
mod preview3d;
mod skin;
mod theme;
mod update;
mod versions;

use eframe::egui;

/// 창·작업 표시줄 아이콘 (exe 아이콘과 같은 그림)
fn window_icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon-256.png")).expect("아이콘 PNG").to_rgba8();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

fn main() -> eframe::Result {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("마크 팩 스튜디오")
            .with_inner_size([1320.0, 860.0])
            .with_min_inner_size([1024.0, 640.0])
            .with_maximized(true)
            .with_icon(window_icon()),
        ..Default::default()
    };
    // Windows 에서는 DirectX 12 로 그린다. wgpu 기본값은 Vulkan 을 먼저 고르는데, 내장 GPU 에서는
    // 캡처 도구처럼 화면을 덮는 창이 사라질 때 그리기 표면을 다시 만들면서 깜빡일 수 있다.
    // (환경 변수 WGPU_BACKEND 를 주면 그 값을 따른다)
    if cfg!(windows) && std::env::var("WGPU_BACKEND").is_err() {
        let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
        setup.instance_descriptor.backends = eframe::wgpu::Backends::DX12;
        options.wgpu_options.wgpu_setup = eframe::egui_wgpu::WgpuSetup::CreateNew(setup);
    }
    eframe::run_native(
        "마크 팩 스튜디오",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(app::App::new()))
        }),
    )
}
