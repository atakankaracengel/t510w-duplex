mod app;
mod cups;
mod duplex;
mod pdf;
mod preview;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 980.0])
            .with_min_inner_size([680.0, 640.0]),
        ..Default::default()
    };

    eframe::run_native(
        "T510W Manual Duplex",
        options,
        Box::new(|_creation_context| {
            let mut app = app::T510wDuplexApp::default();
            if let Some(path) = std::env::args_os().nth(1).map(std::path::PathBuf::from) {
                app.load_pdf(path);
            }
            Ok(Box::new(app))
        }),
    )
}
