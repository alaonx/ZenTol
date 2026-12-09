#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod charts;
mod i18n;
mod shell_ext;
mod single_instance;
mod table;
mod theme;
mod updater;

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use single_instance::InstanceOutcome;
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
    let raw_args: Vec<String> = std::env::args().skip(1).collect();

    if raw_args.iter().any(|a| a == "--register-context-menu") {
        match shell_ext::register_context_menu() {
            Ok(exe) => shell_ext::show_cli_notice(
                "ZenTol 系统集成",
                &format!(
                    "已成功注册 .zentol 文件关联与右键菜单「用 ZenTol 打开」（当前用户 HKCU，免管理员）。\n程序路径：{}",
                    exe
                ),
                false,
            ),
            Err(err) => shell_ext::show_cli_notice("ZenTol 系统集成失败", &err, true),
        }
        return Ok(());
    }

    if raw_args.iter().any(|a| a == "--unregister-context-menu") {
        match shell_ext::unregister_context_menu() {
            Ok(()) => shell_ext::show_cli_notice(
                "ZenTol 系统集成",
                "已成功移除 .zentol 文件关联与右键菜单注册项。",
                false,
            ),
            Err(err) => shell_ext::show_cli_notice("ZenTol 移除集成失败", &err, true),
        }
        return Ok(());
    }

    let mut dark_theme = false;
    let mut open_about_on_start = false;
    let mut initial_paths: Vec<PathBuf> = Vec::new();

    for arg in raw_args {
        if arg == "--light" {
            dark_theme = false;
        } else if arg == "--dark" {
            dark_theme = true;
        } else if arg == "--about" {
            open_about_on_start = true;
        } else if !arg.starts_with('-') {
            initial_paths.push(PathBuf::from(arg));
        }
    }

    // 单实例检查：若已有运行中的主窗口，自动将 .zentol 路径转发过去并唤醒聚焦，然后静默退出
    let instance_guard = match single_instance::acquire_or_forward(&initial_paths) {
        InstanceOutcome::ForwardedToExisting => return Ok(()),
        InstanceOutcome::Primary(guard) => guard,
    };

    let initial_file = initial_paths.into_iter().next();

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
            app::apply_theme(&cc.egui_ctx, dark_theme);
            instance_guard.attach_egui_context(cc.egui_ctx.clone());
            Ok(Box::new(app::ZenTolApp::new(
                cc,
                dark_theme,
                initial_file,
                open_about_on_start,
                instance_guard,
            )))
        }),
    )
}
