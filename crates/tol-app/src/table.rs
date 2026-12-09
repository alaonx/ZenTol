//! 下半左区：组成环快捷编辑表 + ISO 286 极限配合速查弹窗 + GB/T 1804 未注公差弹窗。

use std::collections::HashMap;

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};
use tol_core::{
    AnalysisReport, COMMON_HOLE_ZONES, COMMON_SHAFT_ZONES, ChainDim, Direction, Distribution,
    GeneralTolClass, TolProject, lookup_gbt1804, parse_iso286_spec,
};

use crate::i18n::Lang;
use crate::theme::{ThemePalette, mini_check, mini_icon_btn, primary_btn, section_header, toolbar_btn};

/// ISO 286 配合弹窗状态
pub struct IsoPopupState {
    pub open: bool,
    pub target_dim_idx: usize,
    pub nominal_input: f64,
    pub selected_zone: String,
    pub custom_spec: String,
    pub show_hole: bool,
    pub error_msg: Option<String>,
}

impl Default for IsoPopupState {
    fn default() -> Self {
        Self {
            open: false,
            target_dim_idx: 0,
            nominal_input: 40.0,
            selected_zone: "H7".to_string(),
            custom_spec: "40H7".to_string(),
            show_hole: true,
            error_msg: None,
        }
    }
}

/// GB/T 1804 未注公差弹窗状态
#[derive(Default)]
pub struct Gbt1804PopupState {
    pub open: bool,
    pub target_dim_idx: usize,
}

/// 表格 UI 状态（快捷代号缓存与弹窗）
#[derive(Default)]
pub struct DimTableState {
    pub iso_popup: IsoPopupState,
    pub gbt_popup: Gbt1804PopupState,
    pub quick_spec_bufs: HashMap<usize, String>,
    pub quick_spec_error: Option<String>,
}

impl DimTableState {
    /// 渲染下半左区（规格窗控制条 + 组成环编辑表 + 标准弹窗），返回是否发生数据变更（需重算）
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        lang: Lang,
        project: &mut TolProject,
        report: &AnalysisReport,
        selected_dim: &mut Option<usize>,
    ) -> bool {
        let mut dirty = false;

        // 1. 分区标题与增删排序工具条
        ui.horizontal(|ui| {
            let count_badge = format!(
                "{}/{}",
                report.active_dim_count,
                project.dims.len()
            );
            section_header(
                ui,
                p,
                lang.t("组成环参数表", "Chain Dimensions"),
                Some(&count_badge),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let has_sel = selected_dim.map(|i| i < project.dims.len()).unwrap_or(false);

                if toolbar_btn(ui, p, lang.t("删除", "Del"), has_sel && project.dims.len() > 1)
                    .clicked()
                {
                    if let Some(idx) = *selected_dim {
                        if idx < project.dims.len() && project.dims.len() > 1 {
                            project.dims.remove(idx);
                            self.quick_spec_bufs.clear();
                            *selected_dim = Some(idx.min(project.dims.len() - 1));
                            dirty = true;
                        }
                    }
                }
                if toolbar_btn(
                    ui,
                    p,
                    lang.t("下移", "Down"),
                    selected_dim
                        .map(|i| i + 1 < project.dims.len())
                        .unwrap_or(false),
                )
                .clicked()
                {
                    if let Some(idx) = *selected_dim {
                        if idx + 1 < project.dims.len() {
                            project.dims.swap(idx, idx + 1);
                            self.quick_spec_bufs.clear();
                            *selected_dim = Some(idx + 1);
                            dirty = true;
                        }
                    }
                }
                if toolbar_btn(
                    ui,
                    p,
                    lang.t("上移", "Up"),
                    selected_dim.map(|i| i > 0).unwrap_or(false),
                )
                .clicked()
                {
                    if let Some(idx) = *selected_dim {
                        if idx > 0 {
                            project.dims.swap(idx, idx - 1);
                            self.quick_spec_bufs.clear();
                            *selected_dim = Some(idx - 1);
                            dirty = true;
                        }
                    }
                }
                if primary_btn(ui, p, lang.t("+ 添加环", "+ Add Dim")).clicked() {
                    let next_id = project.next_dim_id();
                    let y_lvl = ((project.dims.len() as i32) % 3) + 1;
                    project.dims.push(ChainDim {
                        id: next_id,
                        name: lang.t("新增组成环", "New Dimension").to_string(),
                        part_name: String::new(),
                        direction: Direction::Positive,
                        nominal: 10.0,
                        upper_dev: 0.05,
                        lower_dev: -0.05,
                        source_tag: lang.t("手动", "Manual").to_string(),
                        distribution: Distribution::Normal { cp: 1.0 },
                        y_level: y_lvl,
                        enabled: true,
                    });
                    *selected_dim = Some(project.dims.len() - 1);
                    dirty = true;
                }
            });
        });

        ui.add_space(4.0);

        // 2. 规格窗口 (LSL/USL) + 修正系数 k + MC 样本数紧凑配置条
        egui::Frame::new()
            .fill(p.surface_subtle)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    // LSL
                    let mut use_lsl = project.target_min.is_some();
                    if mini_check(ui, p, &mut use_lsl).changed() {
                        project.target_min = if use_lsl {
                            Some((report.wc.mean - 0.15).max(0.0))
                        } else {
                            None
                        };
                        dirty = true;
                    }
                    ui.label(egui::RichText::new("LSL").size(11.5).strong().color(p.text_secondary));
                    if let Some(ref mut lsl) = project.target_min {
                        let resp = ui.add(
                            egui::DragValue::new(lsl)
                                .speed(0.005)
                                .fixed_decimals(3)
                                .suffix(" mm"),
                        );
                        if resp.changed() {
                            dirty = true;
                        }
                    }

                    ui.add_space(4.0);
                    // USL
                    let mut use_usl = project.target_max.is_some();
                    if mini_check(ui, p, &mut use_usl).changed() {
                        project.target_max = if use_usl {
                            Some(report.wc.mean + 0.15)
                        } else {
                            None
                        };
                        dirty = true;
                    }
                    ui.label(egui::RichText::new("USL").size(11.5).strong().color(p.text_secondary));
                    if let Some(ref mut usl) = project.target_max {
                        let resp = ui.add(
                            egui::DragValue::new(usl)
                                .speed(0.005)
                                .fixed_decimals(3)
                                .suffix(" mm"),
                        );
                        if resp.changed() {
                            dirty = true;
                        }
                    }

                    ui.add_space(6.0);
                    // RSS 修正系数 k
                    ui.label(egui::RichText::new("k(RSS)").size(11.5).color(p.text_secondary));
                    let k_resp = ui.add(
                        egui::DragValue::new(&mut project.rss_k)
                            .speed(0.05)
                            .range(0.5..=2.5)
                            .fixed_decimals(2),
                    );
                    if k_resp.changed() {
                        dirty = true;
                    }

                    ui.add_space(6.0);
                    // MC 迭代次数快捷切换胶囊
                    ui.label(egui::RichText::new("MC").size(11.5).color(p.text_secondary));
                    for &(cnt, lbl) in &[
                        (100_000_usize, "100k"),
                        (200_000, "200k"),
                        (500_000, "500k"),
                        (1_000_000, "1M"),
                    ] {
                        let active = project.mc_samples == cnt;
                        let btn = egui::Button::new(
                            egui::RichText::new(lbl)
                                .size(11.0)
                                .color(if active { p.accent_text } else { p.text_secondary }),
                        )
                        .fill(if active { p.accent_soft } else { Color32::TRANSPARENT })
                        .stroke(if active {
                            Stroke::new(1.0, p.accent_border)
                        } else {
                            Stroke::new(1.0, p.border)
                        })
                        .corner_radius(CornerRadius::same(5))
                        .min_size(Vec2::new(0.0, 20.0));
                        if ui.add(btn).clicked() && !active {
                            project.mc_samples = cnt;
                            dirty = true;
                        }
                    }
                });
            });

        if let Some(ref err) = self.quick_spec_error {
            ui.label(egui::RichText::new(err).size(11.0).color(p.danger));
        }

        ui.add_space(4.0);

        // 3. 组成环滚动编辑表
        let contrib_map: HashMap<usize, f64> = report
            .rss
            .contributions
            .iter()
            .map(|c| (c.dim_index, c.variance_pct))
            .collect();

        egui::Frame::new()
            .fill(p.surface_elevated)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(6))
            .show(ui, |ui| {
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("zentol_dim_table_grid")
                            .striped(true)
                            .spacing([5.0, 5.0])
                            .min_col_width(22.0)
                            .show(ui, |ui| {
                                // 表头
                                let headers = [
                                    "",
                                    lang.t("编号", "ID"),
                                    lang.t("名称", "Name"),
                                    lang.t("方向", "Dir"),
                                    lang.t("名义(mm)", "Nom"),
                                    lang.t("上偏差", "Upper"),
                                    lang.t("下偏差", "Lower"),
                                    lang.t("公差速查 (如40H7)", "Tol Spec"),
                                    lang.t("分布", "Dist"),
                                    lang.t("贡献%", "Var%"),
                                ];
                                for h in headers {
                                    ui.label(
                                        egui::RichText::new(h)
                                            .size(11.2)
                                            .strong()
                                            .color(p.text_secondary),
                                    );
                                }
                                ui.end_row();

                                let dim_count = project.dims.len();
                                for idx in 0..dim_count {
                                    let is_sel = *selected_dim == Some(idx);
                                    let dim = &mut project.dims[idx];

                                    // 0: 启用勾选
                                    if mini_check(ui, p, &mut dim.enabled).changed() {
                                        dirty = true;
                                    }

                                    // 1: 编号（点击选中并高亮）
                                    let id_btn = egui::Button::new(
                                        egui::RichText::new(&dim.id)
                                            .size(11.5)
                                            .strong()
                                            .color(if is_sel { p.accent_text } else { p.text_primary }),
                                    )
                                    .fill(if is_sel { p.accent_soft } else { Color32::TRANSPARENT })
                                    .stroke(if is_sel {
                                        Stroke::new(1.0, p.accent)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(Vec2::new(34.0, 22.0));
                                    if ui.add(id_btn).clicked() {
                                        *selected_dim = Some(idx);
                                    }

                                    // 2: 名称输入（强定列宽防止 Grid 压缩汉字）
                                    let name_resp = ui.add_sized(
                                        Vec2::new(124.0, 22.0),
                                        egui::TextEdit::singleline(&mut dim.name)
                                            .font(egui::TextStyle::Body),
                                    );
                                    if name_resp.gained_focus() {
                                        *selected_dim = Some(idx);
                                    }

                                    // 3: 增/减环一键切换胶囊
                                    let is_pos = dim.direction == Direction::Positive;
                                    let dir_text = if is_pos {
                                        lang.t("+ 增", "+ Pos")
                                    } else {
                                        lang.t("- 减", "- Neg")
                                    };
                                    let (dfill, dfg) = if is_pos {
                                        (p.pos_soft, p.pos_blue)
                                    } else {
                                        (p.neg_soft, p.neg_amber)
                                    };
                                    let dir_btn = egui::Button::new(
                                        egui::RichText::new(dir_text).size(11.0).strong().color(dfg),
                                    )
                                    .fill(dfill)
                                    .stroke(Stroke::new(1.0, dfg.gamma_multiply(0.35)))
                                    .corner_radius(CornerRadius::same(5))
                                    .min_size(Vec2::new(42.0, 22.0));
                                    if ui.add(dir_btn).clicked() {
                                        dim.direction = dim.direction.toggle();
                                        dim.y_level = -dim.y_level;
                                        *selected_dim = Some(idx);
                                        dirty = true;
                                    }

                                    // 4: 名义尺寸
                                    let nom_resp = ui.add(
                                        egui::DragValue::new(&mut dim.nominal)
                                            .speed(0.05)
                                            .range(0.001..=5000.0)
                                            .fixed_decimals(3),
                                    );
                                    if nom_resp.gained_focus() {
                                        *selected_dim = Some(idx);
                                    }
                                    if nom_resp.changed() {
                                        dirty = true;
                                    }

                                    // 5: 上偏差
                                    let up_resp = ui.add(
                                        egui::DragValue::new(&mut dim.upper_dev)
                                            .speed(0.001)
                                            .fixed_decimals(4),
                                    );
                                    if up_resp.changed() {
                                        dim.source_tag = lang.t("手动", "Manual").to_string();
                                        dirty = true;
                                    }

                                    // 6: 下偏差
                                    let lo_resp = ui.add(
                                        egui::DragValue::new(&mut dim.lower_dev)
                                            .speed(0.001)
                                            .fixed_decimals(4),
                                    );
                                    if lo_resp.changed() {
                                        dim.source_tag = lang.t("手动", "Manual").to_string();
                                        dirty = true;
                                    }

                                    // 7: 快捷公差代号输入（如 40H7 回车即填）+ ISO 弹窗按钮 + 1804 弹窗按钮
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        let buf = self
                                            .quick_spec_bufs
                                            .entry(idx)
                                            .or_insert_with(|| dim.source_tag.clone());
                                        let spec_edit = ui.add_sized(
                                            Vec2::new(66.0, 22.0),
                                            egui::TextEdit::singleline(buf).hint_text("40H7"),
                                        );
                                        let submitted = spec_edit.lost_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        if submitted {
                                            let trimmed = buf.trim().to_string();
                                            if let Ok(res) = parse_iso286_spec(&trimmed) {
                                                dim.nominal = res.nominal;
                                                dim.upper_dev = res.upper_dev;
                                                dim.lower_dev = res.lower_dev;
                                                dim.source_tag = res.spec_label.clone();
                                                *buf = res.spec_label;
                                                self.quick_spec_error = None;
                                                dirty = true;
                                            } else if let Some(cls) =
                                                tol_core::parse_gbt1804_spec(&trimmed)
                                            {
                                                match lookup_gbt1804(dim.nominal, cls) {
                                                    Ok(half) => {
                                                        dim.upper_dev = half;
                                                        dim.lower_dev = -half;
                                                        dim.source_tag = cls.tag().to_string();
                                                        *buf = cls.tag().to_string();
                                                        self.quick_spec_error = None;
                                                        dirty = true;
                                                    }
                                                    Err(e) => {
                                                        self.quick_spec_error = Some(e.to_string());
                                                    }
                                                }
                                            } else if !trimmed.is_empty() {
                                                self.quick_spec_error = Some(format!(
                                                    "{}: {}",
                                                    lang.t("无法识别公差代号", "Invalid spec"),
                                                    trimmed
                                                ));
                                            }
                                        }

                                        if mini_icon_btn(
                                            ui,
                                            p,
                                            "ISO",
                                            false,
                                            lang.t(
                                                "打开 ISO 286 / GB/T 1800 极限配合查表弹窗",
                                                "Open ISO 286 Fit Lookup Popup",
                                            ),
                                        )
                                        .clicked()
                                        {
                                            self.iso_popup.open = true;
                                            self.iso_popup.target_dim_idx = idx;
                                            self.iso_popup.nominal_input = dim.nominal;
                                            self.iso_popup.custom_spec =
                                                format!("{}{}", dim.nominal, self.iso_popup.selected_zone);
                                            self.iso_popup.error_msg = None;
                                            *selected_dim = Some(idx);
                                        }

                                        if mini_icon_btn(
                                            ui,
                                            p,
                                            "GB",
                                            false,
                                            lang.t(
                                                "一键套用 GB/T 1804 (ISO 2768) 未注线性公差",
                                                "Apply GB/T 1804 / ISO 2768 General Tolerance",
                                            ),
                                        )
                                        .clicked()
                                        {
                                            self.gbt_popup.open = true;
                                            self.gbt_popup.target_dim_idx = idx;
                                            *selected_dim = Some(idx);
                                        }
                                    });

                                    // 8: 分布切换下拉（用 ComboBox，避免使用 U+25BE 字符）
                                    let cur_dist_lbl = match dim.distribution {
                                        Distribution::Normal { cp } if (cp - 1.0).abs() < 0.05 => {
                                            lang.t("正态 1.0", "Norm 1.0")
                                        }
                                        Distribution::Normal { cp } if (cp - 1.33).abs() < 0.05 => {
                                            lang.t("正态 1.33", "Norm 1.33")
                                        }
                                        Distribution::Normal { cp } if (cp - 1.67).abs() < 0.05 => {
                                            lang.t("正态 1.67", "Norm 1.67")
                                        }
                                        Distribution::Normal { .. } => lang.t("正态", "Normal"),
                                        Distribution::Uniform => lang.t("均匀", "Uniform"),
                                        Distribution::Triangular => lang.t("三角", "Triang"),
                                    };
                                    egui::ComboBox::from_id_salt(("dist_cb", idx))
                                        .width(74.0)
                                        .selected_text(cur_dist_lbl)
                                        .show_ui(ui, |ui| {
                                            let choices = [
                                                (
                                                    Distribution::Normal { cp: 1.0 },
                                                    lang.t("正态 (Cp=1.0, ±3σ)", "Normal (Cp=1.0)"),
                                                ),
                                                (
                                                    Distribution::Normal { cp: 1.33 },
                                                    lang.t("正态 (Cp=1.33, ±4σ)", "Normal (Cp=1.33)"),
                                                ),
                                                (
                                                    Distribution::Normal { cp: 1.67 },
                                                    lang.t("正态 (Cp=1.67, ±5σ)", "Normal (Cp=1.67)"),
                                                ),
                                                (
                                                    Distribution::Uniform,
                                                    lang.t("均匀分布 (最保守)", "Uniform"),
                                                ),
                                                (
                                                    Distribution::Triangular,
                                                    lang.t("对称三角分布", "Triangular"),
                                                ),
                                            ];
                                            for (d_val, d_txt) in choices {
                                                if ui
                                                    .selectable_label(dim.distribution == d_val, d_txt)
                                                    .clicked()
                                                {
                                                    dim.distribution = d_val;
                                                    dirty = true;
                                                }
                                            }
                                        });

                                    // 9: 实时方差贡献度
                                    let pct = if dim.enabled {
                                        contrib_map.get(&idx).copied().unwrap_or(0.0)
                                    } else {
                                        0.0
                                    };
                                    let pct_c = if !dim.enabled {
                                        p.text_muted
                                    } else if pct >= 35.0 {
                                        p.danger
                                    } else if pct >= 15.0 {
                                        p.warning
                                    } else {
                                        p.accent_text
                                    };
                                    ui.label(
                                        egui::RichText::new(format!("{:.1}%", pct))
                                            .size(11.5)
                                            .strong()
                                            .color(pct_c),
                                    );

                                    ui.end_row();
                                }
                            });
                    });
            });

        // 4. ISO 286 极限与配合查表弹窗
        if self.show_iso286_popup(ui.ctx(), p, lang, project) {
            dirty = true;
        }

        // 5. GB/T 1804 未注公差快捷套用弹窗
        if self.show_gbt1804_popup(ui.ctx(), p, lang, project) {
            dirty = true;
        }

        dirty
    }

    fn show_iso286_popup(
        &mut self,
        ctx: &egui::Context,
        p: &ThemePalette,
        lang: Lang,
        project: &mut TolProject,
    ) -> bool {
        if !self.iso_popup.open {
            return false;
        }
        let mut applied = false;
        let mut open = self.iso_popup.open;
        let mut close_req = false;

        egui::Window::new(lang.t("ISO 286 / GB/T 1800 极限配合查表", "ISO 286 Fit Lookup"))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(lang.t("名义尺寸 (mm):", "Nominal (mm):"));
                    if ui
                        .add(
                            egui::DragValue::new(&mut self.iso_popup.nominal_input)
                                .speed(0.5)
                                .range(0.5..=3150.0)
                                .fixed_decimals(2),
                        )
                        .changed()
                    {
                        self.iso_popup.custom_spec = format!(
                            "{}{}",
                            self.iso_popup.nominal_input, self.iso_popup.selected_zone
                        );
                    }
                    ui.add_space(8.0);
                    ui.label(lang.t("或直接输入:", "Or Type:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.iso_popup.custom_spec)
                            .desired_width(90.0)
                            .hint_text("40H7"),
                    );
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(self.iso_popup.show_hole, lang.t("常用孔 (A..ZC)", "Holes (A..ZC)"))
                        .clicked()
                    {
                        self.iso_popup.show_hole = true;
                    }
                    if ui
                        .selectable_label(!self.iso_popup.show_hole, lang.t("常用轴 (a..zc)", "Shafts (a..zc)"))
                        .clicked()
                    {
                        self.iso_popup.show_hole = false;
                    }
                });

                ui.add_space(4.0);
                let zones = if self.iso_popup.show_hole {
                    COMMON_HOLE_ZONES
                } else {
                    COMMON_SHAFT_ZONES
                };
                egui::Frame::new()
                    .fill(p.surface_subtle)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for &z in zones {
                                let sel = self.iso_popup.selected_zone == z;
                                let btn = egui::Button::new(
                                    egui::RichText::new(z)
                                        .size(11.5)
                                        .color(if sel { Color32::WHITE } else { p.text_primary }),
                                )
                                .fill(if sel { p.accent } else { p.surface_elevated })
                                .corner_radius(CornerRadius::same(5))
                                .min_size(Vec2::new(42.0, 24.0));
                                if ui.add(btn).clicked() {
                                    self.iso_popup.selected_zone = z.to_string();
                                    self.iso_popup.custom_spec =
                                        format!("{}{}", self.iso_popup.nominal_input, z);
                                }
                            }
                        });
                    });

                ui.add_space(6.0);
                // 实时查表预览
                let parsed = parse_iso286_spec(&self.iso_popup.custom_spec);
                match &parsed {
                    Ok(res) => {
                        egui::Frame::new()
                            .fill(p.accent_soft)
                            .stroke(Stroke::new(1.0, p.accent_border))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}  ->  ES/es = {:+.4} mm,  EI/ei = {:+.4} mm  (IT = {:.4} mm)",
                                        res.spec_label, res.upper_dev, res.lower_dev, res.it_mm
                                    ))
                                    .size(12.0)
                                    .strong()
                                    .color(p.accent_text),
                                );
                            });
                    }
                    Err(e) => {
                        ui.label(egui::RichText::new(e.to_string()).size(11.5).color(p.danger));
                    }
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if let Ok(res) = parsed {
                        if primary_btn(ui, p, lang.t("应用到当前组成环", "Apply to Dimension"))
                            .clicked()
                        {
                            let idx = self.iso_popup.target_dim_idx;
                            if let Some(dim) = project.dims.get_mut(idx) {
                                dim.nominal = res.nominal;
                                dim.upper_dev = res.upper_dev;
                                dim.lower_dev = res.lower_dev;
                                dim.source_tag = res.spec_label.clone();
                                self.quick_spec_bufs.insert(idx, res.spec_label);
                                self.quick_spec_error = None;
                                applied = true;
                            }
                            close_req = true;
                        }
                    }
                    if toolbar_btn(ui, p, lang.t("取消", "Cancel"), true).clicked() {
                        close_req = true;
                    }
                });
            });

        if close_req {
            open = false;
        }
        self.iso_popup.open = open;
        applied
    }

    fn show_gbt1804_popup(
        &mut self,
        ctx: &egui::Context,
        p: &ThemePalette,
        lang: Lang,
        project: &mut TolProject,
    ) -> bool {
        if !self.gbt_popup.open {
            return false;
        }
        let mut applied = false;
        let mut open = self.gbt_popup.open;
        let mut close_req = false;
        let idx = self.gbt_popup.target_dim_idx;
        let nominal = project.dims.get(idx).map(|d| d.nominal).unwrap_or(10.0);

        egui::Window::new(lang.t("GB/T 1804 / ISO 2768 未注线性公差", "GB/T 1804 General Tolerance"))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {:.3} mm",
                        lang.t("当前组成环名义尺寸", "Current Nominal"),
                        nominal
                    ))
                    .strong()
                    .color(p.text_primary),
                );
                ui.add_space(6.0);

                for cls in [
                    GeneralTolClass::Fine,
                    GeneralTolClass::Medium,
                    GeneralTolClass::Coarse,
                    GeneralTolClass::VeryCoarse,
                ] {
                    ui.horizontal(|ui| {
                        match lookup_gbt1804(nominal, cls) {
                            Ok(half) => {
                                let txt = format!(
                                    "{}  ·  {}  ->  ±{:.2} mm",
                                    cls.tag(),
                                    cls.label_zh(),
                                    half
                                );
                                if ui
                                    .add(
                                        egui::Button::new(txt)
                                            .min_size(Vec2::new(300.0, 28.0)),
                                    )
                                    .clicked()
                                {
                                    if let Some(dim) = project.dims.get_mut(idx) {
                                        dim.upper_dev = half;
                                        dim.lower_dev = -half;
                                        dim.source_tag = cls.tag().to_string();
                                        self.quick_spec_bufs.insert(idx, cls.tag().to_string());
                                        self.quick_spec_error = None;
                                        applied = true;
                                    }
                                    close_req = true;
                                }
                            }
                            Err(_) => {
                                ui.add_enabled(
                                    false,
                                    egui::Button::new(format!(
                                        "{}  ·  {}  ->  {}",
                                        cls.tag(),
                                        cls.label_zh(),
                                        lang.t("该尺寸段无定义", "N/A")
                                    ))
                                    .min_size(Vec2::new(300.0, 26.0)),
                                );
                            }
                        }
                    });
                }
            });

        if close_req {
            open = false;
        }
        self.gbt_popup.open = open;
        applied
    }
}
