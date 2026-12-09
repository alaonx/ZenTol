//! ZenTol 主应用：三区域工业级布局（顶栏 + 上半交互式尺寸链画布 + 下半左编辑表 / 下半右分析仪表盘）。

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui::{self, Margin, Stroke, Vec2};
use tol_core::{
    AnalysisReport, TemplateKind, TolProject, analyze_project, create_template_project,
    load_project, save_project,
};
use tol_export::{export_markdown, export_pdf, write_csv_file, write_markdown_file};

use crate::canvas::CanvasState;
use crate::charts::show_dashboard;
use crate::i18n::Lang;
use crate::table::DimTableState;
use crate::theme::{
    ThemePalette, apply_zentol_theme, primary_btn, subtle_vsep, toolbar_btn, toolbar_toggle,
};
use crate::updater::{
    GITHUB_RELEASES_FALLBACK_URL, GITHUB_REPO_URL, UpdateCheckResult, check_latest_release,
    open_url_in_browser,
};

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

    // 弹窗开关
    show_project_info: bool,
    show_about: bool,

    // 手动更新检查
    update_checking: bool,
    update_rx: Option<Receiver<UpdateCheckResult>>,
    update_result: Option<UpdateCheckResult>,

    // 状态提示 Toast
    toast: Option<(String, bool, Instant)>,
    app_icon_tex: Option<egui::TextureHandle>,
}

impl ZenTolApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        dark_theme: bool,
        initial_file: Option<PathBuf>,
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
                    toast = Some((format!("打开工程失败，已加载默认模板: {}", e), true, Instant::now()));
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
            show_about: false,
            update_checking: false,
            update_rx: None,
            update_result: None,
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
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_result = None;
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

    fn poll_background(&mut self) {
        if let Some(ref rx) = self.update_rx {
            if let Ok(res) = rx.try_recv() {
                self.update_result = Some(res);
                self.update_checking = false;
                self.update_rx = None;
            }
        }
        if let Some((_, _, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(5) {
                self.toast = None;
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

                    // 右侧：中英切换 / 主题切换 / 关于
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if toolbar_btn(ui, p, self.lang.t("关于", "About"), true).clicked() {
                            self.show_about = true;
                        }
                        let theme_lbl = if self.dark_theme {
                            self.lang.t("浅色", "Light")
                        } else {
                            self.lang.t("深色", "Dark")
                        };
                        if toolbar_toggle(ui, p, self.dark_theme, theme_lbl).clicked() {
                            self.dark_theme = !self.dark_theme;
                            apply_zentol_theme(&ctx, self.dark_theme);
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
        let mut open = self.show_about;
        egui::Window::new(self.lang.t("关于 ZenTol", "About ZenTol"))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(390.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(ref tex) = self.app_icon_tex {
                        ui.image((tex.id(), Vec2::splat(48.0)));
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!("ZenTol v{}", env!("CARGO_PKG_VERSION")))
                                .size(16.0)
                                .strong()
                                .color(p.accent),
                        );
                        ui.label(
                            egui::RichText::new(self.lang.t(
                                "可视化 1D 尺寸链与百万次蒙特卡洛公差分析器",
                                "Visual 1D Tolerance Stack-up & Monte Carlo Analyzer",
                            ))
                            .size(12.0)
                            .color(p.text_secondary),
                        );
                        ui.label(
                            egui::RichText::new("Apache-2.0 · 100% Offline · Pure Rust + egui")
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    });
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                ui.label(
                    egui::RichText::new(self.lang.t(
                        "隐私承诺：日常计算与图纸导出 100% 离线，绝不后台联网；仅在您点击下方按钮时查询 GitHub Releases 版本信息。",
                        "Privacy: 100% offline by default. Network access happens only when you manually click Check Updates.",
                    ))
                    .size(11.2)
                    .color(p.text_secondary),
                );

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let check_lbl = if self.update_checking {
                        self.lang.t("检查中...", "Checking...")
                    } else {
                        self.lang.t("检查更新", "Check Updates")
                    };
                    if ui
                        .add_enabled(!self.update_checking, egui::Button::new(check_lbl))
                        .clicked()
                    {
                        self.trigger_manual_update_check(ctx);
                    }
                    if toolbar_btn(ui, p, "GitHub", true).clicked() {
                        open_url_in_browser(GITHUB_REPO_URL);
                    }
                    if toolbar_btn(ui, p, "Releases", true).clicked() {
                        open_url_in_browser(GITHUB_RELEASES_FALLBACK_URL);
                    }
                });

                if let Some(ref res) = self.update_result {
                    ui.add_space(6.0);
                    match res {
                        UpdateCheckResult::UpToDate { latest_tag } => {
                            let msg = match latest_tag {
                                Some(t) => format!(
                                    "{} ({})",
                                    self.lang.t("当前已是最新版本", "Already up to date"),
                                    t
                                ),
                                None => self
                                    .lang
                                    .t("当前已是最新版本", "Already up to date")
                                    .to_string(),
                            };
                            ui.label(egui::RichText::new(msg).color(p.success));
                        }
                        UpdateCheckResult::Available(info) => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}: {}",
                                    self.lang.t("发现新版本", "New version available"),
                                    info.tag_name
                                ))
                                .strong()
                                .color(p.accent_text),
                            );
                            if let Some(ref sum) = info.summary {
                                ui.label(egui::RichText::new(sum).size(11.0).color(p.text_secondary));
                            }
                            if primary_btn(ui, p, self.lang.t("前往下载页面", "Open Download Page"))
                                .clicked()
                            {
                                open_url_in_browser(&info.html_url);
                            }
                        }
                        UpdateCheckResult::Failed(err) => {
                            ui.label(egui::RichText::new(err).color(p.danger));
                        }
                    }
                }
            });
        self.show_about = open;
    }
}

impl eframe::App for ZenTolApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_background();
        self.handle_dropped_files(&ctx);

        // 快捷键 Ctrl+S 保存 / Ctrl+O 打开
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
            self.save_current(false);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) {
            self.open_zentol_dialog();
        }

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
