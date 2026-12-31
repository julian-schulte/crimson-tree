#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod analytics;
mod app;
mod export;
mod i18n;
mod model;
mod scanner;
mod theme;
mod treemap;

use app::CrimsonTreeApp;
use std::path::PathBuf;
use std::sync::Arc;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn load_app_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

struct CliArgs {
    screenshot: Option<PathBuf>,
    initial_path: PathBuf,
}

fn parse_args() -> CliArgs {
    let mut args = std::env::args().skip(1);
    let mut screenshot: Option<PathBuf> = None;
    let mut initial_path: Option<PathBuf> = None;

    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            if let Some(p) = args.next() {
                screenshot = Some(PathBuf::from(p));
            }
        } else if let Some(p) = arg.strip_prefix("--screenshot=") {
            screenshot = Some(PathBuf::from(p));
        } else if !arg.starts_with('-') && initial_path.is_none() {
            let candidate = PathBuf::from(&arg);
            if candidate.exists() {
                initial_path = Some(candidate);
            }
        }
    }

    let initial_path = initial_path.unwrap_or_else(|| {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    });

    CliArgs {
        screenshot,
        initial_path,
    }
}

fn main() -> eframe::Result<()> {
    let cli = parse_args();
    let is_screenshot = cli.screenshot.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("CrimsonTree — Disk Space Analyzer")
        .with_inner_size([1360.0, 840.0])
        .with_min_inner_size([920.0, 600.0]);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[cfg(target_os = "macos")]
    let mut native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(not(target_os = "macos"))]
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    if is_screenshot {
        native_options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    let initial_path = cli.initial_path;
    let screenshot_path = cli.screenshot;

    eframe::run_native(
        "CrimsonTree",
        native_options,
        Box::new(move |cc| {
            theme::install_modern_fonts(&cc.egui_ctx);
            Ok(Box::new(CrimsonTreeApp::new(initial_path, screenshot_path)))
        }),
    )
}
