//! Varaq — Mac va Windows uchun PDF ko'ruvchi va muharrir.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod document;
mod engine;

use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    env_logger::init();

    let pdfium = match engine::load() {
        Ok(p) => p,
        Err(e) => {
            let message = format!("{e:#}");
            log::error!("{message}");
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Varaq")
                .set_description(&message)
                .show();
            std::process::exit(1);
        }
    };

    // Buyruq qatoridan yoki "Bilan ochish" orqali berilgan fayl.
    let initial = std::env::args_os().nth(1).map(PathBuf::from);

    // Asosiy renderer — wgpu (Mac'da Metal, Windows'da DirectX 12/Vulkan).
    // U ishga tushmasa (eski drayverlar), OpenGL (glow) bilan qayta urinamiz.
    let forced_glow = std::env::var("VARAQ_RENDERER").is_ok_and(|v| v.eq_ignore_ascii_case("glow"));
    let first = if forced_glow {
        eframe::Renderer::Glow
    } else {
        eframe::Renderer::Wgpu
    };

    match run(pdfium, initial.clone(), first) {
        Err(e) if first == eframe::Renderer::Wgpu => {
            log::warn!("wgpu ishga tushmadi ({e}), OpenGL bilan urinilmoqda");
            run(pdfium, initial, eframe::Renderer::Glow)
        }
        other => other,
    }
}

fn run(
    pdfium: &'static pdfium_render::prelude::Pdfium,
    initial: Option<PathBuf>,
    renderer: eframe::Renderer,
) -> eframe::Result<()> {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Varaq")
        .with_inner_size([1200.0, 850.0])
        .with_min_inner_size([640.0, 420.0])
        .with_drag_and_drop(true);
    match eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        Err(e) => log::warn!("Ikonka yuklanmadi: {e}"),
    }

    let options = eframe::NativeOptions {
        renderer,
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Varaq",
        options,
        Box::new(move |cc| Ok(Box::new(app::VaraqApp::new(cc, pdfium, initial)))),
    )
}
