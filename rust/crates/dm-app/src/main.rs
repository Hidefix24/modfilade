#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod hero;
mod images;
mod lists;
mod setup;
mod theme;
mod views;
mod widgets;

use app::App;
use eframe::egui_wgpu::{wgpu::Backends, WgpuSetup};

fn main() -> eframe::Result {
    let first_launch = !std::path::Path::new(&dm_core::store::config_path()).exists();
    let mut config = dm_core::store::load_config();
    config.setup_pending |= first_launch;
    if config.game_root.is_empty() {
        if let Some(root) = dm_core::paths::discover_game_roots().into_iter().next() {
            config.game_root = root;
            let _ = dm_core::store::save_config(&config);
        }
    }
    let mut options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 840.0])
            .with_min_inner_size([960.0, 640.0])
            .with_title("Modfilade")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .expect("the bundled icon is a valid PNG"),
            ),
        ..Default::default()
    };
    // DirectX 12 is native to Windows; measured at 0% CPU when idle. GL is the fallback.
    if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = Backends::DX12 | Backends::GL;
    }
    eframe::run_native(
        "Modfilade",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            let mut app = App::new(config, &cc.egui_ctx);
            app.load_catalog();
            Ok(Box::new(app))
        }),
    )
}
