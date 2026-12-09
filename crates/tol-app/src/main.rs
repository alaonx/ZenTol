#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod charts;
mod i18n;
mod table;
mod theme;
mod updater;

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use tol_export::load_system_cjk_font_bytes;

pub const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/app_icon_64.png");

fn setup_cjk_fonts(ctx: &egui::Context) {
    if let Some(bytes) = load_system_cjk_font_bytes() {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "system_cjk".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            prop.insert(0, "system_cjk".to_owned());
        }
        if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            mono.push("system_cjk".to_owned());
        }
        ctx.set_fonts(fonts);
    }
}

fn load_app_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory_with_format(APP_ICON_PNG, image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut dark_theme = false;
    let mut initial_file: Option<PathBuf> = None;

    for arg in std::env::args().skip(1) {
        if arg == "--light" {
            dark_theme = false;
        } else if arg == "--dark" {
            dark_theme = true;
        } else if !arg.starts_with('-') && initial_file.is_none() {
            initial_file = Some(PathBuf::from(arg));
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ZenTol — 1D 尺寸链与蒙特卡洛公差分析器")
        .with_inner_size([1380.0, 860.0])
        .with_min_inner_size([960.0, 620.0])
        .with_drag_and_drop(true);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "ZenTol",
        native_options,
        Box::new(move |cc| {
            setup_cjk_fonts(&cc.egui_ctx);
            theme::apply_zentol_theme(&cc.egui_ctx, dark_theme);
            Ok(Box::new(app::ZenTolApp::new(
                cc,
                dark_theme,
                initial_file,
            )))
        }),
    )
}
