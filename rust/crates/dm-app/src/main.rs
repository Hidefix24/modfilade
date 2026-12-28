mod app;
mod theme;
mod widgets;

use app::App;

fn main() -> eframe::Result {
    let mut config = dm_core::store::load_config();
    if config.game_root.is_empty() {
        if let Some(root) = dm_core::paths::discover_game_roots().into_iter().next() {
            config.game_root = root;
            let _ = dm_core::store::save_config(&config);
        }
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1024.0, 720.0])
            .with_title("Defilade Mod Manager"),
        ..Default::default()
    };
    eframe::run_native(
        "Defilade Mod Manager",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(App::from_config(config)))
        }),
    )
}
