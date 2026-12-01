#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod model;
#[cfg(windows)]
mod panels;
#[cfg(windows)]
mod process;

#[cfg(windows)]
fn main() -> eframe::Result {
    let native = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Tiến Đạt VPS")
            .with_inner_size([890.0, 590.0])
            .with_min_inner_size([550.0, 410.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Tiến Đạt VPS",
        native,
        Box::new(|cc| Ok(Box::new(app::QuanLyAcc::new(cc)))),
    )
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Tiến Đạt VPS hỗ trợ Windows.");
}
