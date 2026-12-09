//! ZenTol 主应用：三区域工业级布局（顶栏 + 上半交互式尺寸链画布 + 下半左编辑表 / 下半右分析仪表盘）。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};
use tol_core::{
    AnalysisReport, TemplateKind, TolProject, analyze_project, create_template_project,
    load_project, save_project,
};
use tol_export::{export_markdown, export_pdf, write_csv_file, write_markdown_file};

use crate::canvas::CanvasState;
use crate::charts::show_dashboard;
use crate::i18n::Lang;
use crate::shell_ext::sync_native_titlebar_theme;
use crate::single_instance::SingleInstanceGuard;
use crate::table::DimTableState;
use crate::theme::{
    ThemePalette, apply_zentol_theme, mini_icon_btn, primary_btn, segment_tab, subtle_vsep,
    toolbar_btn, toolbar_toggle,
};
use crate::updater::{
    GITHUB_ISSUES_URL, GITHUB_REPO_URL, UpdateCheckResult, check_latest_release,
    open_url_in_browser,
};

const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const APP_LICENSE: &str = "Apache-2.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AboutTab {
    About,
    Shortcuts,
}

#[derive(Debug, Clone)]
enum UpdateUiState {
    Idle,
    Checking,
    Done(UpdateCheckResult),
}

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    apply_zentol_theme(ctx, dark);
    let _ = sync_native_titlebar_theme(dark);
}

pub struct ZenTolApp {
    project: TolProject,
    report: AnalysisReport,
    current_path: Option<PathBuf>,
    unsaved: bool,
    dark_theme: bool,
    lang: Lang,
    selected_dim: Option<usize>,

    canvas_state: CanvasState,
    table_state: DimTableState,

    // 弹窗开关与标签页
    show_project_info: bool,
    show_about: bool,
    about_tab: AboutTab,

    // 手动更新检查（五态状态机）
    update_state: UpdateUiState,
    update_rx: Option<Receiver<UpdateCheckResult>>,

    // 单实例守卫与原生标题栏同步状态
    instance_guard: SingleInstanceGuard,
    titlebar_synced: bool,

    // 状态提示 Toast
    toast: Option<(String, bool, Instant)>,
    app_icon_tex: Option<egui::TextureHandle>,
}

impl ZenTolApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        dark_theme: bool,
        initial_file: Option<PathBuf>,
        open_about_on_start: bool,
        instance_guard: SingleInstanceGuard,
    ) -> Self {
        let mut current_path = None;
        let mut toast = None;
        let project = if let Some(path) = initial_file {
            match load_project(&path) {
                Ok(p) => {
                    current_path = Some(path);
                    p
                }
                Err(e) => {
                    toast = Some((
                        format!("打开工程失败，已加载默认模板: {}", e),
                        true,
                        Instant::now(),
                    ));
                    create_template_project(TemplateKind::BearingEndCap)
                }
            }
        } else {
            create_template_project(TemplateKind::BearingEndCap)
        };

        let report = analyze_project(&project);

        // 加载内嵌图标供「关于」弹窗使用
        let app_icon_tex = image::load_from_memory_with_format(
            crate::APP_ICON_PNG,
            image::ImageFormat::Png,
        )
        .ok()
        .map(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [w as usize, h as usize],
                rgba.as_raw(),
            );
            cc.egui_ctx
                .load_texture("zentol_logo_64", ci, egui::TextureOptions::LINEAR)
        });

        Self {
            project,
            report,
            current_path,
            unsaved: false,
            dark_theme,
            lang: Lang::Zh,
            selected_dim: Some(0),
            canvas_state: CanvasState::default(),
            table_state: DimTableState::default(),
            show_project_info: false,
            show_about: open_about_on_start,
            about_tab: AboutTab::About,
            update_state: UpdateUiState::Idle,
            update_rx: None,
            instance_guard,
            titlebar_synced: false,
            toast,
            app_icon_tex,
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error, Instant::now()));
    }

    fn recompute(&mut self) {
        self.report = analyze_project(&self.project);
    }

    fn load_template(&mut self, kind: TemplateKind) {
        self.project = create_template_project(kind);
        self.current_path = None;
        self.unsaved = false;
        self.selected_dim = Some(0);
        self.canvas_state.clear_backdrop();
        self.table_state.quick_spec_bufs.clear();
        self.table_state.quick_spec_error = None;
        self.recompute();
        let name = match self.lang {
            Lang::Zh => kind.title_zh(),
            Lang::En => kind.title_en(),
        };
        self.set_toast(
            format!("{}: {}", self.lang.t("已加载工业模板", "Loaded template"), name),
            false,
        );
    }

    fn new_blank_project(&mut self) {
        let mut proj = create_template_project(TemplateKind::BearingEndCap);
        proj.name = self.lang.t("未命名 1D 尺寸链工程", "Untitled 1D Stack-up").to_string();
        proj.drawing_no = "ZT-NEW-001".to_string();
        proj.notes.clear();
        proj.dims.truncate(2);
        self.project = proj;
        self.current_path = None;
        self.unsaved = true;
        self.selected_dim = Some(0);
        self.canvas_state.clear_backdrop();
        self.table_state.quick_spec_bufs.clear();
        self.recompute();
        self.set_toast(self.lang.t("已新建空白尺寸链工程", "Created new project"), false);
    }

    fn open_zentol_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("ZenTol Project", &["zentol", "json"])
            .pick_file()
        {
            self.open_zentol_path(path);
        }
    }

    fn open_zentol_path(&mut self, path: PathBuf) {
        match load_project(&path) {
            Ok(proj) => {
                self.project = proj;
                self.current_path = Some(path.clone());
                self.unsaved = false;
                self.selected_dim = if self.project.dims.is_empty() { None } else { Some(0) };
                self.canvas_state.clear_backdrop();
                self.table_state.quick_spec_bufs.clear();
                self.recompute();
                self.set_toast(
                    format!("{}: {}", self.lang.t("已打开", "Opened"), path.display()),
                    false,
                );
            }
            Err(e) => {
                self.set_toast(format!("{}", e), true);
            }
        }
    }

    fn save_current(&mut self, force_dialog: bool) {
        let target = if !force_dialog {
            self.current_path.clone()
        } else {
            None
        };
        let path = match target {
            Some(p) => Some(p),
            None => rfd::FileDialog::new()
                .set_file_name(format!("{}.zentol", sanitize_filename(&self.project.name)))
                .add_filter("ZenTol Project", &["zentol"])
                .save_file(),
        };
        if let Some(p) = path {
            match save_project(&p, &self.project) {
                Ok(()) => {
                    self.current_path = Some(p.clone());
                    self.unsaved = false;
                    self.set_toast(
                        format!("{}: {}", self.lang.t("已保存", "Saved"), p.display()),
                        false,
                    );
                }
                Err(e) => self.set_toast(format!("{}", e), true),
            }
        }
    }

    fn export_pdf_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(format!("{}_公差计算书.pdf", sanitize_filename(&self.project.name)))
            .add_filter("PDF Document", &["pdf"])
            .save_file()
        {
            match export_pdf(&p, &self.project, &self.report, None) {
                Ok(()) => self.set_toast(
                    format!("{}: {}", self.lang.t("PDF 计算书已导出", "Exported PDF"), p.display()),
                    false,
                ),
                Err(e) => self.set_toast(format!("{}", e), true),
            }
        }
    }

    fn export_markdown_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(format!("{}_公差计算书.md", sanitize_filename(&self.project.name)))
            .add_filter("Markdown", &["md"])
            .save_file()
        {
            match write_markdown_file(&p, &self.project, &self.report) {
                Ok(()) => self.set_toast(
                    format!("{}: {}", self.lang.t("Markdown 已导出", "Exported Markdown"), p.display()),
                    false,
                ),
                Err(e) => self.set_toast(format!("{}", e), true),
            }
        }
    }

    fn export_csv_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(format!("{}_公差明细.csv", sanitize_filename(&self.project.name)))
            .add_filter("CSV (Excel)", &["csv"])
            .save_file()
        {
            match write_csv_file(&p, &self.project, &self.report) {
                Ok(()) => self.set_toast(
                    format!("{}: {}", self.lang.t("CSV 明细已导出", "Exported CSV"), p.display()),
                    false,
                ),
                Err(e) => self.set_toast(format!("{}", e), true),
            }
        }
    }

    fn copy_summary_clipboard(&mut self) {
        let md = export_markdown(&self.project, &self.report);
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(md)) {
            Ok(()) => self.set_toast(
                self.lang.t("已复制完整 Markdown 报告至剪贴板", "Copied Markdown report to clipboard"),
                false,
            ),
            Err(e) => self.set_toast(format!("剪贴板写入失败: {}", e), true),
        }
    }

    fn import_backdrop_dialog(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Images (PNG/JPG)", &["png", "jpg", "jpeg"])
            .pick_file()
        {
            match self.canvas_state.load_backdrop_from_path(ctx, &p) {
                Ok(()) => {
                    self.project.backdrop.image_path = Some(p.to_string_lossy().into_owned());
                    self.project.backdrop.visible = true;
                    self.unsaved = true;
                    self.set_toast(
                        self.lang.t("已加载装配剖面参考底图", "Loaded backdrop image"),
                        false,
                    );
                }
                Err(e) => self.set_toast(e, true),
            }
        }
    }

    fn trigger_manual_update_check(&mut self, ctx: &egui::Context) {
        if matches!(self.update_state, UpdateUiState::Checking) {
            return;
        }
        self.update_state = UpdateUiState::Checking;
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        let ctx_clone = ctx.clone();
        let ver = env!("CARGO_PKG_VERSION").to_string();
        std::thread::spawn(move || {
            let res = check_latest_release(&ver);
            let _ = tx.send(res);
            ctx_clone.request_repaint();
        });
    }

    fn poll_ipc_requests(&mut self, ctx: &egui::Context) {
        let mut incoming = Vec::new();
        while let Ok(paths) = self.instance_guard.rx.try_recv() {
            incoming.extend(paths);
        }
        for path in incoming {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                match self.canvas_state.load_backdrop_from_path(ctx, &path) {
                    Ok(()) => {
                        self.project.backdrop.image_path = Some(path.to_string_lossy().into_owned());
                        self.project.backdrop.visible = true;
                        self.unsaved = true;
                        self.set_toast(
                            self.lang.t("已加载装配剖面参考底图", "Loaded backdrop image"),
                            false,
                        );
                    }
                    Err(e) => self.set_toast(e, true),
                }
            } else {
                self.open_zentol_path(path);
            }
        }
    }

    fn poll_background(&mut self) {
        if let Some(ref rx) = self.update_rx {
            if let Ok(res) = rx.try_recv() {
                self.update_state = UpdateUiState::Done(res);
                self.update_rx = None;
            }
        }
        if let Some((_, _, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(5) {
                self.toast = None;
            }
        }
    }

    fn paint_brand_icon(&self, ui: &mut egui::Ui, size: f32) {
        if let Some(ref tex) = self.app_icon_tex {
            ui.add(egui::Image::new((tex.id(), Vec2::splat(size))));
        } else {
            let _ = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
        }
    }

    fn rerun_monte_carlo(&mut self) {
        self.project.mc_seed = self.project.mc_seed.wrapping_add(1);
        self.recompute();
        self.set_toast(
            format!(
                "{} ({} · {:.1} ms)",
                self.lang.t("蒙特卡洛仿真完成", "Monte Carlo Done"),
                self.report.mc.samples_count,
                self.report.mc.elapsed_ms
            ),
            false,
        );
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (cmd_n, cmd_o, cmd_s, cmd_shift_s, cmd_e, cmd_shift_c, f1, f5, alt_up, alt_down, esc) =
            ctx.input(|i| {
                let cmd = i.modifiers.command;
                let shift = i.modifiers.shift;
                let alt = i.modifiers.alt;
                (
                    cmd && !shift && i.key_pressed(egui::Key::N),
                    cmd && !shift && i.key_pressed(egui::Key::O),
                    cmd && !shift && i.key_pressed(egui::Key::S),
                    cmd && shift && i.key_pressed(egui::Key::S),
                    cmd && !shift && i.key_pressed(egui::Key::E),
                    cmd && shift && i.key_pressed(egui::Key::C),
                    i.key_pressed(egui::Key::F1),
                    i.key_pressed(egui::Key::F5),
                    alt && i.key_pressed(egui::Key::ArrowUp),
                    alt && i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::Escape),
                )
            });

        if f1 {
            self.show_about = !self.show_about;
            if self.show_about {
                self.about_tab = AboutTab::About;
            }
            return;
        }
        if self.show_about {
            return;
        }
        if cmd_n {
            self.new_blank_project();
        } else if cmd_o {
            self.open_zentol_dialog();
        } else if cmd_shift_s {
            self.save_current(true);
        } else if cmd_s {
            self.save_current(false);
        } else if cmd_e {
            self.export_pdf_dialog();
        } else if cmd_shift_c {
            self.copy_summary_clipboard();
        } else if f5 {
            self.rerun_monte_carlo();
        } else if !ctx.egui_wants_keyboard_input() && (alt_up || alt_down) {
            if let Some(idx) = self.selected_dim {
                if alt_up && idx > 0 && idx < self.project.dims.len() {
                    self.project.dims.swap(idx, idx - 1);
                    self.table_state.quick_spec_bufs.clear();
                    self.selected_dim = Some(idx - 1);
                    self.unsaved = true;
                    self.recompute();
                } else if alt_down && idx + 1 < self.project.dims.len() {
                    self.project.dims.swap(idx, idx + 1);
                    self.table_state.quick_spec_bufs.clear();
                    self.selected_dim = Some(idx + 1);
                    self.unsaved = true;
                    self.recompute();
                }
            }
        } else if esc {
            if self.show_project_info {
                self.show_project_info = false;
            } else if self.table_state.iso_popup.open {
                self.table_state.iso_popup.open = false;
            } else if self.table_state.gbt_popup.open {
                self.table_state.gbt_popup.open = false;
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for path in dropped {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "zentol" || ext == "json" {
                self.open_zentol_path(path);
                break;
            } else if matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                match self.canvas_state.load_backdrop_from_path(ctx, &path) {
                    Ok(()) => {
                        self.project.backdrop.image_path = Some(path.to_string_lossy().into_owned());
                        self.project.backdrop.visible = true;
                        self.unsaved = true;
                        self.set_toast(
                            self.lang.t("已拖入装配剖面参考底图", "Loaded dropped backdrop"),
                            false,
                        );
                    }
                    Err(e) => self.set_toast(e, true),
                }
                break;
            }
        }
    }

    fn show_top_bar(&mut self, ui: &mut egui::Ui, p: &ThemePalette) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("zentol_top_bar")
            .exact_size(42.0)
            .frame(
                egui::Frame::new()
                    .fill(p.surface_bar)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // 品牌标识
                    ui.label(
                        egui::RichText::new("ZenTol")
                            .size(15.0)
                            .strong()
                            .color(p.accent),
                    );
                    subtle_vsep(ui, p);

                    if toolbar_btn(ui, p, self.lang.t("新建", "New"), true).clicked() {
                        self.new_blank_project();
                    }

                    // 工业模板下拉菜单（避免微软雅黑缺字字符 U+25BE）
                    ui.menu_button(
                        egui::RichText::new(self.lang.t("模板", "Templates"))
                            .size(12.5)
                            .color(p.text_primary),
                        |ui| {
                            for kind in TemplateKind::ALL {
                                let title = match self.lang {
                                    Lang::Zh => kind.title_zh(),
                                    Lang::En => kind.title_en(),
                                };
                                if ui.button(title).clicked() {
                                    self.load_template(kind);
                                    ui.close();
                                }
                            }
                        },
                    );

                    if toolbar_btn(ui, p, self.lang.t("打开", "Open"), true).clicked() {
                        self.open_zentol_dialog();
                    }
                    let save_lbl = if self.unsaved {
                        self.lang.t("保存*", "Save*")
                    } else {
                        self.lang.t("保存", "Save")
                    };
                    if toolbar_btn(ui, p, save_lbl, true).clicked() {
                        self.save_current(false);
                    }
                    if toolbar_btn(ui, p, self.lang.t("另存为", "Save As"), true).clicked() {
                        self.save_current(true);
                    }

                    subtle_vsep(ui, p);

                    // 导出下拉菜单
                    ui.menu_button(
                        egui::RichText::new(self.lang.t("导出计算书", "Export"))
                            .size(12.5)
                            .color(p.accent_text),
                        |ui| {
                            if ui
                                .button(self.lang.t("导出 A4 矢量 PDF 计算书 (.pdf)", "Export A4 Vector PDF (.pdf)"))
                                .clicked()
                            {
                                self.export_pdf_dialog();
                                ui.close();
                            }
                            if ui
                                .button(self.lang.t("导出 Markdown 计算书 (.md)", "Export Markdown (.md)"))
                                .clicked()
                            {
                                self.export_markdown_dialog();
                                ui.close();
                            }
                            if ui
                                .button(self.lang.t("导出 CSV 明细表 (.csv)", "Export CSV (.csv)"))
                                .clicked()
                            {
                                self.export_csv_dialog();
                                ui.close();
                            }
                            ui.separator();
                            if ui
                                .button(self.lang.t("复制 Markdown 摘要到剪贴板", "Copy Summary to Clipboard"))
                                .clicked()
                            {
                                self.copy_summary_clipboard();
                                ui.close();
                            }
                        },
                    );

                    if toolbar_btn(ui, p, self.lang.t("工程信息", "Info"), true).clicked() {
                        self.show_project_info = !self.show_project_info;
                    }

                    if primary_btn(ui, p, self.lang.t("重跑仿真", "Run MC")).clicked() {
                        self.rerun_monte_carlo();
                    }

                    // 右侧：中英切换 / 主题切换 / 关于
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if toolbar_btn(ui, p, self.lang.t("关于", "About"), true).clicked() {
                            self.show_about = true;
                            self.about_tab = AboutTab::About;
                        }
                        let theme_lbl = if self.dark_theme {
                            self.lang.t("浅色", "Light")
                        } else {
                            self.lang.t("深色", "Dark")
                        };
                        if toolbar_toggle(ui, p, self.dark_theme, theme_lbl).clicked() {
                            self.dark_theme = !self.dark_theme;
                            apply_theme(&ctx, self.dark_theme);
                        }
                        let lang_lbl = match self.lang {
                            Lang::Zh => "EN",
                            Lang::En => "中文",
                        };
                        if toolbar_btn(ui, p, lang_lbl, true).clicked() {
                            self.lang = self.lang.toggle();
                        }

                        subtle_vsep(ui, p);
                        ui.label(
                            egui::RichText::new(&self.project.name)
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                    });
                });
            });
    }

    fn show_project_info_window(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.show_project_info {
            return;
        }
        let mut open = self.show_project_info;
        let mut close_req = false;
        egui::Window::new(self.lang.t("工程与签核属性", "Project Metadata"))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                egui::Grid::new("proj_meta_grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(self.lang.t("工程名称", "Project Name"));
                        if ui.text_edit_singleline(&mut self.project.name).changed() {
                            self.unsaved = true;
                        }
                        ui.end_row();

                        ui.label(self.lang.t("封闭环名称", "Target Name"));
                        if ui.text_edit_singleline(&mut self.project.target_name).changed() {
                            self.unsaved = true;
                        }
                        ui.end_row();

                        ui.label(self.lang.t("图号", "Drawing No."));
                        if ui.text_edit_singleline(&mut self.project.drawing_no).changed() {
                            self.unsaved = true;
                        }
                        ui.end_row();

                        ui.label(self.lang.t("版本", "Revision"));
                        if ui.text_edit_singleline(&mut self.project.revision).changed() {
                            self.unsaved = true;
                        }
                        ui.end_row();

                        ui.label(self.lang.t("设计负责人", "Author"));
                        if ui.text_edit_singleline(&mut self.project.author).changed() {
                            self.unsaved = true;
                        }
                        ui.end_row();

                        ui.label(self.lang.t("日期", "Date"));
                        if ui.text_edit_singleline(&mut self.project.date).changed() {
                            self.unsaved = true;
                        }
                        ui.end_row();

                        ui.label(self.lang.t("随机种子", "MC Seed"));
                        if ui
                            .add(egui::DragValue::new(&mut self.project.mc_seed))
                            .changed()
                        {
                            self.recompute();
                            self.unsaved = true;
                        }
                        ui.end_row();

                        ui.label(self.lang.t("工程备注", "Notes"));
                        if ui.text_edit_multiline(&mut self.project.notes).changed() {
                            self.unsaved = true;
                        }
                        ui.end_row();
                    });

                ui.add_space(6.0);
                if primary_btn(ui, p, self.lang.t("完成", "Done")).clicked() {
                    close_req = true;
                }
            });
        if close_req {
            open = false;
        }
        self.show_project_info = open;
    }

    fn show_about_window(&mut self, ctx: &egui::Context, p: &ThemePalette) {
        if !self.show_about {
            return;
        }
        let backdrop = if self.dark_theme {
            Color32::from_rgba_unmultiplied(0, 0, 0, 128)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 72)
        };
        let card_shadow = egui::epaint::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if self.dark_theme { 150 } else { 42 }),
        };
        let modal_frame = egui::Frame::new()
            .fill(p.surface_elevated)
            .stroke(Stroke::new(1.0, p.border_strong))
            .corner_radius(CornerRadius::same(12))
            .shadow(card_shadow)
            .inner_margin(Margin::same(18));

        let mut close_now = false;
        let modal = egui::Modal::new(egui::Id::new("about_zentol_modal"))
            .frame(modal_frame)
            .backdrop_color(backdrop)
            .show(ctx, |ui| {
                ui.set_width(430.0);

                // 顶栏：左侧「关于 / 快捷键」双标签胶囊，右侧极简关闭按钮
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(p.surface_subtle)
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(3, 2))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if segment_tab(
                                ui,
                                p,
                                self.about_tab == AboutTab::About,
                                self.lang.t("关于", "About"),
                            )
                            .clicked()
                            {
                                self.about_tab = AboutTab::About;
                            }
                            if segment_tab(
                                ui,
                                p,
                                self.about_tab == AboutTab::Shortcuts,
                                self.lang.t("快捷键", "Shortcuts"),
                            )
                            .clicked()
                            {
                                self.about_tab = AboutTab::Shortcuts;
                            }
                        });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if mini_icon_btn(
                            ui,
                            p,
                            "×",
                            false,
                            self.lang.t("关闭 (Esc)", "Close (Esc)"),
                        )
                        .clicked()
                        {
                            close_now = true;
                        }
                    });
                });

                ui.add_space(14.0);

                match self.about_tab {
                    AboutTab::About => {
                        // 1. 品牌标识头：Logo + ZenTol + 版本/协议胶囊 + 产品定位
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            self.paint_brand_icon(ui, 52.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 5.0;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;
                                    ui.label(
                                        egui::RichText::new("ZenTol")
                                            .size(20.0)
                                            .strong()
                                            .color(p.text_primary),
                                    );
                                    paint_pill(
                                        ui,
                                        p.accent_soft,
                                        Some(p.accent_border),
                                        p.accent_text,
                                        APP_VERSION,
                                    );
                                    paint_pill(
                                        ui,
                                        p.surface_subtle,
                                        Some(p.border),
                                        p.text_secondary,
                                        APP_LICENSE,
                                    );
                                });
                                ui.label(
                                    egui::RichText::new(self.lang.t(
                                        "可视化 1D 尺寸链与百万次蒙特卡洛公差分析器",
                                        "Visual 1D Tolerance Stack-up & Monte Carlo Analyzer",
                                    ))
                                    .size(13.0)
                                    .color(p.text_secondary),
                                );
                            });
                        });

                        ui.add_space(16.0);

                        // 2. 开源仓库、问题反馈与手动检查更新卡片
                        egui::Frame::new()
                            .fill(p.surface_subtle)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 8.0;

                                // 行 1：GitHub 开源仓库 + 复制按钮
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(self.lang.t("开源仓库", "Repository"))
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(6.0);
                                    let link = ui
                                        .add(
                                            egui::Label::new(
                                                egui::RichText::new("github.com/alaonx/ZenTol")
                                                    .size(12.5)
                                                    .color(p.accent_text),
                                            )
                                            .sense(egui::Sense::click()),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(format!(
                                            "{} {}",
                                            self.lang.t("在浏览器中打开", "Open in browser"),
                                            GITHUB_REPO_URL
                                        ));
                                    if link.clicked() {
                                        open_url_in_browser(GITHUB_REPO_URL);
                                        self.set_toast(
                                            self.lang.t(
                                                "正在浏览器打开 GitHub 开源仓库",
                                                "Opening GitHub repository in browser",
                                            ),
                                            false,
                                        );
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        egui::RichText::new(
                                                            self.lang.t("复制", "Copy"),
                                                        )
                                                        .size(11.5)
                                                        .color(p.text_secondary),
                                                    )
                                                    .min_size(Vec2::new(46.0, 22.0)),
                                                )
                                                .on_hover_text(self.lang.t(
                                                    "复制 GitHub 仓库地址",
                                                    "Copy GitHub repository URL",
                                                ))
                                                .clicked()
                                            {
                                                if let Ok(mut cb) = arboard::Clipboard::new() {
                                                    let _ = cb.set_text(GITHUB_REPO_URL.to_string());
                                                    self.set_toast(
                                                        format!(
                                                            "{}: {}",
                                                            self.lang.t(
                                                                "已复制仓库地址",
                                                                "Copied repository URL"
                                                            ),
                                                            GITHUB_REPO_URL
                                                        ),
                                                        false,
                                                    );
                                                }
                                            }
                                        },
                                    );
                                });

                                ui.separator();

                                // 行 2：问题反馈 (GitHub Issues)
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(self.lang.t("问题反馈", "Feedback"))
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(6.0);
                                    let issue_link = ui
                                        .add(
                                            egui::Label::new(
                                                egui::RichText::new(self.lang.t(
                                                    "GitHub Issues · 反馈公差算法或功能建议",
                                                    "GitHub Issues · Report bugs or suggestions",
                                                ))
                                                .size(12.5)
                                                .color(p.accent_text),
                                            )
                                            .sense(egui::Sense::click()),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(format!(
                                            "{} {}",
                                            self.lang.t("在浏览器中打开", "Open in browser"),
                                            GITHUB_ISSUES_URL
                                        ));
                                    if issue_link.clicked() {
                                        open_url_in_browser(GITHUB_ISSUES_URL);
                                        self.set_toast(
                                            self.lang.t(
                                                "正在浏览器打开 GitHub Issues",
                                                "Opening GitHub Issues in browser",
                                            ),
                                            false,
                                        );
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                egui::RichText::new("↗")
                                                    .size(12.0)
                                                    .color(p.text_muted),
                                            );
                                        },
                                    );
                                });

                                ui.separator();

                                // 行 3：纯手动检查更新（五态：Idle / Checking / UpToDate / Available / Failed）
                                let mut trigger_check = false;
                                let mut open_download: Option<String> = None;
                                let mut release_summary: Option<String> = None;

                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(self.lang.t("版本更新", "Updates"))
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(6.0);
                                    match &self.update_state {
                                        UpdateUiState::Idle => {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} {}",
                                                    self.lang.t("当前", "Current"),
                                                    APP_VERSION
                                                ))
                                                .size(12.0)
                                                .color(p.text_secondary),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                egui::RichText::new(self.lang.t(
                                                                    "检查更新",
                                                                    "Check Updates",
                                                                ))
                                                                .size(11.5)
                                                                .color(p.text_primary),
                                                            )
                                                            .min_size(Vec2::new(64.0, 22.0)),
                                                        )
                                                        .on_hover_text(self.lang.t(
                                                            "手动查询 GitHub Releases 是否有新版本（不会在后台自动联网）",
                                                            "Manually query GitHub Releases (never connects in the background)",
                                                        ))
                                                        .clicked()
                                                    {
                                                        trigger_check = true;
                                                    }
                                                },
                                            );
                                        }
                                        UpdateUiState::Checking => {
                                            ui.spinner();
                                            ui.label(
                                                egui::RichText::new(self.lang.t(
                                                    "正在检查 GitHub 最新版本...",
                                                    "Checking GitHub releases...",
                                                ))
                                                .size(12.0)
                                                .color(p.text_secondary),
                                            );
                                        }
                                        UpdateUiState::Done(UpdateCheckResult::UpToDate {
                                            latest_tag,
                                        }) => {
                                            let msg = match latest_tag {
                                                Some(tag) => format!(
                                                    "{} ({})",
                                                    self.lang.t("已是最新版本", "Already up to date"),
                                                    tag
                                                ),
                                                None => self
                                                    .lang
                                                    .t("已是最新版本", "Already up to date")
                                                    .to_string(),
                                            };
                                            ui.label(
                                                egui::RichText::new(msg)
                                                    .size(12.0)
                                                    .color(p.success),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                egui::RichText::new(self.lang.t(
                                                                    "重新检查",
                                                                    "Recheck",
                                                                ))
                                                                .size(11.5)
                                                                .color(p.text_secondary),
                                                            )
                                                            .min_size(Vec2::new(64.0, 22.0)),
                                                        )
                                                        .clicked()
                                                    {
                                                        trigger_check = true;
                                                    }
                                                },
                                            );
                                        }
                                        UpdateUiState::Done(UpdateCheckResult::Available(info)) => {
                                            release_summary = info.summary.clone();
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} {}",
                                                    self.lang.t("发现新版本", "New version"),
                                                    info.tag_name
                                                ))
                                                .size(12.5)
                                                .strong()
                                                .color(p.accent_text),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                egui::RichText::new(self.lang.t(
                                                                    "前往下载 ↗",
                                                                    "Download ↗",
                                                                ))
                                                                .size(11.5)
                                                                .strong()
                                                                .color(p.accent_text),
                                                            )
                                                            .fill(p.accent_soft)
                                                            .stroke(Stroke::new(
                                                                1.0,
                                                                p.accent_border,
                                                            ))
                                                            .min_size(Vec2::new(76.0, 22.0)),
                                                        )
                                                        .on_hover_text(&info.html_url)
                                                        .clicked()
                                                    {
                                                        open_download = Some(info.html_url.clone());
                                                    }
                                                },
                                            );
                                        }
                                        UpdateUiState::Done(UpdateCheckResult::Failed(err)) => {
                                            let err_w = (ui.available_width() - 62.0).max(80.0);
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(err_w, 20.0),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(err)
                                                                .size(11.5)
                                                                .color(p.danger),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(err);
                                                },
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                egui::RichText::new(
                                                                    self.lang.t("重试", "Retry"),
                                                                )
                                                                .size(11.5)
                                                                .color(p.text_secondary),
                                                            )
                                                            .min_size(Vec2::new(46.0, 22.0)),
                                                        )
                                                        .clicked()
                                                    {
                                                        trigger_check = true;
                                                    }
                                                },
                                            );
                                        }
                                    }
                                });

                                if let Some(summary) = release_summary {
                                    ui.add_space(4.0);
                                    egui::Frame::new()
                                        .fill(p.surface_elevated)
                                        .stroke(Stroke::new(1.0, p.border))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(9, 6))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                egui::RichText::new(summary)
                                                    .size(11.5)
                                                    .color(p.text_secondary),
                                            );
                                        });
                                }

                                if trigger_check {
                                    self.trigger_manual_update_check(ctx);
                                }
                                if let Some(url) = open_download {
                                    open_url_in_browser(&url);
                                    self.set_toast(
                                        self.lang.t(
                                            "正在浏览器打开 GitHub Releases 下载页",
                                            "Opening GitHub Releases download page",
                                        ),
                                        false,
                                    );
                                }
                            });

                        ui.add_space(14.0);

                        // 3. 底栏本地离线隐私承诺
                        ui.horizontal(|ui| {
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 3.2, p.success);
                            ui.label(
                                egui::RichText::new(self.lang.t(
                                    "完全本地离线 · 尺寸链工程与计算数据不上传",
                                    "100% local & offline · Stack-up data never leaves your device",
                                ))
                                .size(12.0)
                                .color(p.text_secondary),
                            );
                        });
                    }
                    AboutTab::Shortcuts => {
                        let sections: &[(&str, &[(&str, &str)])] = match self.lang {
                            Lang::Zh => &[
                                (
                                    "工程存取与导出",
                                    &[
                                        ("Ctrl+N", "新建空白尺寸链工程"),
                                        ("Ctrl+O", "打开 .zentol 工程文件"),
                                        ("Ctrl+S / Ctrl+Shift+S", "保存当前工程 / 另存为"),
                                        ("Ctrl+E", "导出 A4 矢量 PDF 工程计算书"),
                                        ("Ctrl+Shift+C", "复制 Markdown 计算书至剪贴板"),
                                    ],
                                ),
                                (
                                    "尺寸链编辑与仿真",
                                    &[
                                        ("Enter (公差速查)", "解析国标/ISO 公差（如 40H7、GB/T 1804-m）"),
                                        ("Alt+Up / Alt+Down", "上移 / 下移当前选中的组成环"),
                                        ("F5", "切换随机种子并重跑百万次蒙特卡洛仿真"),
                                    ],
                                ),
                                (
                                    "画布与视图",
                                    &[
                                        ("单击 / 上下拖拽环", "画布表格三向高亮联动 / 调整标注层级"),
                                        ("拖入文件到窗口", "打开 .zentol 工程或导入剖面参考底图"),
                                        ("F1 / Esc", "打开关于与快捷键 / 关闭当前弹窗"),
                                    ],
                                ),
                            ],
                            Lang::En => &[
                                (
                                    "Project & Export",
                                    &[
                                        ("Ctrl+N", "New blank tolerance stack-up project"),
                                        ("Ctrl+O", "Open .zentol project file"),
                                        ("Ctrl+S / Ctrl+Shift+S", "Save project / Save As"),
                                        ("Ctrl+E", "Export A4 vector PDF calculation report"),
                                        ("Ctrl+Shift+C", "Copy Markdown report to clipboard"),
                                    ],
                                ),
                                (
                                    "Chain & Simulation",
                                    &[
                                        ("Enter (Tol Spec)", "Parse ISO 286 / GB/T 1804 spec (e.g. 40H7)"),
                                        ("Alt+Up / Alt+Down", "Move selected chain dimension up / down"),
                                        ("F5", "Advance seed & rerun Monte Carlo simulation"),
                                    ],
                                ),
                                (
                                    "Canvas & View",
                                    &[
                                        ("Click / Vertical Drag", "Sync selection / adjust loop label level"),
                                        ("Drag & Drop File", "Open .zentol project or PNG/JPG backdrop"),
                                        ("F1 / Esc", "Toggle About & Shortcuts / close dialog"),
                                    ],
                                ),
                            ],
                        };

                        ui.spacing_mut().item_spacing.y = 10.0;
                        for (title, rows) in sections {
                            ui.label(
                                egui::RichText::new(*title)
                                    .size(12.0)
                                    .strong()
                                    .color(p.text_secondary),
                            );
                            egui::Frame::new()
                                .fill(p.surface_subtle)
                                .stroke(Stroke::new(1.0, p.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.spacing_mut().item_spacing.y = 5.0;
                                    for (keys, desc) in *rows {
                                        ui.horizontal(|ui| {
                                            paint_keycap(ui, p, keys);
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        egui::RichText::new(*desc)
                                                            .size(12.0)
                                                            .color(p.text_primary),
                                                    );
                                                },
                                            );
                                        });
                                    }
                                });
                        }
                    }
                }
            });

        if close_now || modal.should_close() {
            self.show_about = false;
        }
    }
}

impl eframe::App for ZenTolApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.titlebar_synced {
            if sync_native_titlebar_theme(self.dark_theme) {
                self.titlebar_synced = true;
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
        self.poll_ipc_requests(&ctx);
        self.poll_background();
        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);

        let p = ThemePalette::for_mode(self.dark_theme);

        // 1. 顶栏
        self.show_top_bar(ui, &p);

        // 2. 底部轻量状态条（显示 Toast 与当前文件路径）
        egui::Panel::bottom("zentol_status_bar")
            .exact_size(24.0)
            .frame(
                egui::Frame::new()
                    .fill(p.surface_bar)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(12, 3)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some((ref msg, is_err, _)) = self.toast {
                        ui.label(
                            egui::RichText::new(msg)
                                .size(11.2)
                                .color(if is_err { p.danger } else { p.accent_text }),
                        );
                    } else if let Some(ref fp) = self.current_path {
                        ui.label(
                            egui::RichText::new(fp.to_string_lossy())
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(self.lang.t(
                                "就绪 · 支持直接拖拽 .zentol 工程或 PNG/JPG 剖面底图到窗口",
                                "Ready · Drag & drop .zentol project or PNG/JPG backdrop",
                            ))
                            .size(11.0)
                            .color(p.text_muted),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "WC: {:.3}~{:.3} mm  |  RSS ±3σ: {:.3}~{:.3} mm  |  MC({}): {:.1} ms",
                                self.report.wc.min,
                                self.report.wc.max,
                                self.report.rss.rss_min,
                                self.report.rss.rss_max,
                                self.report.mc.samples_count,
                                self.report.mc.elapsed_ms
                            ))
                            .size(11.0)
                            .color(p.text_secondary),
                        );
                    });
                });
            });

        // 3. 主工作区：上半主画布（约 39% 高度） + 下半左右分割（左 54% 表格，右 46% 仪表盘）
        let mut need_recompute = false;

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.surface_panel).inner_margin(Margin::same(8)))
            .show(ui, |ui| {
                let total_h = ui.available_height().max(420.0);
                let canvas_section_h = (total_h * 0.36).clamp(200.0, 330.0);

                // 上半主画布区
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), canvas_section_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let act = self.canvas_state.show(
                            ui,
                            &p,
                            self.lang,
                            &mut self.project,
                            &self.report,
                            &mut self.selected_dim,
                        );
                        if act.dirty {
                            self.unsaved = true;
                        }
                        if act.request_import_backdrop {
                            self.import_backdrop_dialog(&ctx);
                        }
                        if act.request_clear_backdrop {
                            self.canvas_state.clear_backdrop();
                            self.project.backdrop.image_path = None;
                            self.unsaved = true;
                        }
                    },
                );

                ui.add_space(8.0);

                // 下半左右双栏区
                let bottom_h = ui.available_height().max(220.0);
                let total_w = ui.available_width().max(640.0);
                let gap = 8.0;
                let left_w = ((total_w - gap) * 0.54).max(360.0);
                let right_w = (total_w - gap - left_w).max(280.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;

                    // 下半左区：组成环快捷编辑表
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, bottom_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            if self.table_state.show(
                                ui,
                                &p,
                                self.lang,
                                &mut self.project,
                                &self.report,
                                &mut self.selected_dim,
                            ) {
                                need_recompute = true;
                            }
                        },
                    );

                    // 下半右区：实时公差分析仪表盘
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, bottom_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            show_dashboard(
                                ui,
                                &p,
                                self.lang,
                                &self.project,
                                &self.report,
                                &mut self.selected_dim,
                            );
                        },
                    );
                });
            });

        if need_recompute {
            self.unsaved = true;
            self.recompute();
        }

        // 4. 辅助弹窗
        self.show_project_info_window(&ctx, &p);
        self.show_about_window(&ctx, &p);
    }
}

fn paint_pill(
    ui: &mut egui::Ui,
    fill: Color32,
    border: Option<Color32>,
    fg: Color32,
    text: &str,
) {
    let mut frame = egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(7, 2));
    if let Some(b) = border {
        frame = frame.stroke(Stroke::new(1.0, b));
    }
    frame.show(ui, |ui| {
        ui.label(egui::RichText::new(text).size(11.0).strong().color(fg));
    });
}

fn paint_keycap(ui: &mut egui::Ui, p: &ThemePalette, text: &str) {
    egui::Frame::new()
        .fill(p.surface_elevated)
        .stroke(Stroke::new(1.0, p.border_strong))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .size(11.0)
                    .monospace()
                    .color(p.text_primary),
            );
        });
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if cleaned.trim().is_empty() {
        "ZenTol_Project".to_string()
    } else {
        cleaned
    }
}
