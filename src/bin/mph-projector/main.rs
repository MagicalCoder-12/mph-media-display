mod app;
mod ffmpeg;
mod fonts;
mod icons;
mod ribbon_ui;
mod theme;
mod thumbnails;
mod video;

use std::path::PathBuf;

fn main() -> eframe::Result {
    let mut data_dir: Option<PathBuf> = None;
    let mut screenshot: Option<PathBuf> = None;
    let mut start_tab: Option<String> = None;
    let mut start_workspace: Option<String> = None;
    let mut open_projector = false;
    let mut inner_size = [1360.0_f32, 860.0];
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => data_dir = args.next().map(PathBuf::from),
            "--screenshot" => screenshot = args.next().map(PathBuf::from),
            "--tab" => start_tab = args.next(),
            "--workspace" => start_workspace = args.next(),
            "--projector" => open_projector = true,
            "--size" => {
                if let Some(value) = args.next() {
                    if let Some((width, height)) = value.split_once('x') {
                        if let (Ok(width), Ok(height)) = (width.parse(), height.parse()) {
                            inner_size = [width, height];
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let icon = image::load_from_memory(include_bytes!("../../../assets/app-icon.png"))
        .expect("embedded application icon")
        .to_rgba8();
    let icon = eframe::egui::IconData {
        width: icon.width(),
        height: icon.height(),
        rgba: icon.into_raw(),
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("MPH media display")
            .with_icon(icon)
            .with_decorations(false)
            .with_resizable(true)
            .with_inner_size(inner_size)
            .with_min_inner_size([1080.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "MPH media display",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::ProjectorApp::new(
                cc,
                app::StartupOptions {
                    data_dir,
                    screenshot_path: screenshot,
                    start_tab,
                    start_workspace,
                    open_projector,
                },
            )))
        }),
    )
}
