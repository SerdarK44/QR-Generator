mod app;
mod content;
mod qr;

use app::QrStudioApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([900.0, 640.0]),
        ..Default::default()
    };

    eframe::run_native(
        "QR Studio Pro",
        options,
        Box::new(|cc| Ok(Box::new(QrStudioApp::new(cc)))),
    )
}
