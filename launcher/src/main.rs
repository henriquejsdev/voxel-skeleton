// Release: sem janela de console junto do launcher (a saída do jogo vai
// para a aba Logs). Em debug/teste o console fica, para `eprintln` e o
// relatório do cargo test continuarem visíveis.
#![cfg_attr(
    all(windows, not(debug_assertions), not(test)),
    windows_subsystem = "windows"
)]

mod app;

use app::LauncherApp;

fn main() {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([920.0, 620.0])
            .with_min_inner_size([720.0, 480.0])
            // Começa oculta: a janelinha de carregamento (app.rs)
            // aparece primeiro e revela esta ao terminar o boot.
            .with_visible(false),
        ..Default::default()
    };

    let result = eframe::run_native(
        "Voxel Launcher",
        options,
        Box::new(|cc: &eframe::CreationContext<'_>| {
            app::apply_theme(&cc.egui_ctx);
            Ok(Box::new(LauncherApp::new()) as Box<dyn eframe::App>)
        }),
    );

    if let Err(e) = result {
        eprintln!("Erro ao abrir o Voxel Launcher: {e}");
        std::process::exit(1);
    }
}
