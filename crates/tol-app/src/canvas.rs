//! 上半主画布：交互式 1D 尺寸链闭合环矢量画布。
//!
//! - 用 `egui::Painter` 按名义尺寸比例绘制增环（工业蓝右箭头）、减环（琥珀橙左箭头）与封闭环（翠绿/猩红虚线双向箭头）；
//! - 支持导入装配剖面参考底图（PNG/JPG），可调透明度、缩放、显示开关与拖拽偏移；
//! - 支持点击任意组成环与下方表格双向高亮联动；
//! - 支持按住任意组成环上下拖拽调整其垂直标注层级 `y_level`，轻松防文字重叠。

use std::collections::HashMap;
use std::path::Path;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, Vec2,
};
use tol_core::{AnalysisReport, Direction, SpecStatus, TolProject};

use crate::i18n::Lang;
use crate::theme::{ThemePalette, mini_check, pill_badge, toolbar_btn};

/// 画布持久交互状态（纹理缓存 + 拖拽状态）
pub struct CanvasState {
    pub backdrop_tex: Option<TextureHandle>,
    pub backdrop_size: [f32; 2],
    pub loaded_backdrop_path: Option<String>,
    dragging_dim_idx: Option<usize>,
    dragging_backdrop: bool,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            backdrop_tex: None,
            backdrop_size: [0.0, 0.0],
            loaded_backdrop_path: None,
            dragging_dim_idx: None,
            dragging_backdrop: false,
        }
    }
}

/// 画布对外回传事件
#[derive(Default)]
pub struct CanvasAction {
    pub dirty: bool,
    pub request_import_backdrop: bool,
    pub request_clear_backdrop: bool,
}

impl CanvasState {
    /// 加载 PNG/JPG 剖面参考底图至 GPU 纹理
    pub fn load_backdrop_from_path(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
    ) -> Result<(), String> {
        let img = image::open(path).map_err(|e| format!("读取底图失败: {}", e))?;
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [w as usize, h as usize],
            rgba.as_raw(),
        );
        let tex = ctx.load_texture("zentol_backdrop", color_image, egui::TextureOptions::LINEAR);
        self.backdrop_tex = Some(tex);
        self.backdrop_size = [w as f32, h as f32];
        self.loaded_backdrop_path = Some(path.to_string_lossy().into_owned());
        Ok(())
    }

    pub fn clear_backdrop(&mut self) {
        self.backdrop_tex = None;
        self.backdrop_size = [0.0, 0.0];
        self.loaded_backdrop_path = None;
    }

    /// 渲染交互式 1D 尺寸链矢量画布
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        p: &ThemePalette,
        lang: Lang,
        project: &mut TolProject,
        report: &AnalysisReport,
        selected_dim: &mut Option<usize>,
    ) -> CanvasAction {
        let mut action = CanvasAction::default();

        // 若工程带有底图路径但纹理尚未加载，自动惰性加载一次
        if let Some(ref bp) = project.backdrop.image_path {
            if self.loaded_backdrop_path.as_deref() != Some(bp.as_str()) {
                let path = Path::new(bp);
                if path.exists() {
                    let _ = self.load_backdrop_from_path(ui.ctx(), path);
                } else {
                    self.loaded_backdrop_path = Some(bp.clone());
                }
            }
        }

        // 画布顶栏轻量控制条
        egui::Frame::new()
            .fill(p.surface_bar)
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(lang.t(
                            "1D 尺寸链闭合环画布",
                            "1D Tolerance Loop Canvas",
                        ))
                        .size(12.5)
                        .strong()
                        .color(p.text_primary),
                    );

                    // 图例
                    ui.add_space(6.0);
                    draw_legend_dot(ui, p.pos_blue, lang.t("增环(+)", "Pos(+)"), p.text_secondary);
                    draw_legend_dot(ui, p.neg_amber, lang.t("减环(-)", "Neg(-)"), p.text_secondary);
                    let close_color = match report.status {
                        SpecStatus::Fail => p.danger,
                        SpecStatus::StatisticalPass => p.warning,
                        _ => p.success,
                    };
                    draw_legend_dot(
                        ui,
                        close_color,
                        lang.t("封闭环(A0)", "Closing(A0)"),
                        p.text_secondary,
                    );

                    // 规格窗与状态微标
                    ui.add_space(6.0);
                    let spec_txt = match (project.target_min, project.target_max) {
                        (Some(l), Some(u)) => format!("A0 Spec: {:.3} ~ {:.3} mm", l, u),
                        (Some(l), None) => format!("A0 Spec: >= {:.3} mm", l),
                        (None, Some(u)) => format!("A0 Spec: <= {:.3} mm", u),
                        (None, None) => lang.t("未设规格窗", "No Spec").to_string(),
                    };
                    pill_badge(ui, &spec_txt, p.accent_soft, p.accent_text);

                    // 右侧底图与层级工具
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if toolbar_btn(ui, p, lang.t("重置层级", "Reset Levels"), true)
                            .on_hover_text(lang.t(
                                "将所有环恢复默认错层排版（也可在画布上直接上下拖拽任意环）",
                                "Reset all loop label levels (or drag any arrow vertically)",
                            ))
                            .clicked()
                        {
                            let mut pos_i = 0_i32;
                            let mut neg_i = 0_i32;
                            for d in &mut project.dims {
                                if d.direction == Direction::Positive {
                                    pos_i += 1;
                                    d.y_level = ((pos_i - 1) % 3) + 1;
                                } else {
                                    neg_i += 1;
                                    d.y_level = -(((neg_i - 1) % 3) + 1);
                                }
                            }
                            action.dirty = true;
                        }

                        if self.backdrop_tex.is_some() {
                            if toolbar_btn(ui, p, lang.t("清除底图", "Clear Bg"), true).clicked() {
                                action.request_clear_backdrop = true;
                            }
                            ui.add(
                                egui::Slider::new(&mut project.backdrop.scale, 0.25..=2.5)
                                    .max_decimals(2)
                                    .text(lang.t("缩放", "Scale")),
                            );
                            ui.add(
                                egui::Slider::new(&mut project.backdrop.opacity, 0.08..=1.0)
                                    .max_decimals(2)
                                    .text(lang.t("透明", "Alpha")),
                            );
                            ui.label(
                                egui::RichText::new(lang.t("显示", "Show"))
                                    .size(11.5)
                                    .color(p.text_secondary),
                            );
                            mini_check(ui, p, &mut project.backdrop.visible);
                        }

                        if toolbar_btn(ui, p, lang.t("导入剖面底图", "Import Backdrop"), true)
                            .on_hover_text(lang.t(
                                "导入 PNG/JPG 装配剖面参考图，直观对照尺寸链几何关系",
                                "Import PNG/JPG assembly cross-section image as translucent reference",
                            ))
                            .clicked()
                        {
                            action.request_import_backdrop = true;
                        }
                    });
                });
            });

        // 主矢量绘图区
        let avail = ui.available_size();
        let canvas_h = avail.y.max(180.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail.x, canvas_h), Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        // 背景与精密点阵
        painter.rect_filled(rect, CornerRadius::ZERO, p.canvas_bg);
        crate::theme::paint_dot_grid(&painter, rect, p);
        painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, p.border), StrokeKind::Inside);

        // 渲染可选参考剖面底图
        if project.backdrop.visible {
            if let Some(ref tex) = self.backdrop_tex {
                let [iw, ih] = self.backdrop_size;
                if iw > 1.0 && ih > 1.0 {
                    let fit = ((rect.width() * 0.85) / iw).min((rect.height() * 0.85) / ih);
                    let w = iw * fit * project.backdrop.scale;
                    let h = ih * fit * project.backdrop.scale;
                    let center = Pos2::new(
                        rect.center().x + project.backdrop.offset[0],
                        rect.center().y + project.backdrop.offset[1],
                    );
                    let img_rect = Rect::from_center_size(center, Vec2::new(w, h));
                    let alpha = (project.backdrop.opacity.clamp(0.05, 1.0) * 255.0).round() as u8;
                    painter.image(
                        tex.id(),
                        img_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                    );
                }
            }
        }

        // 建立方差贡献度索引供悬停提示显示
        let contrib_map: HashMap<usize, f64> = report
            .rss
            .contributions
            .iter()
            .map(|c| (c.dim_index, c.variance_pct))
            .collect();

        // 收集启用的组成环并计算首尾相连的 1D 拓扑坐标
        let active_indices: Vec<usize> = project
            .dims
            .iter()
            .enumerate()
            .filter(|(_, d)| d.enabled)
            .map(|(i, _)| i)
            .collect();

        if active_indices.is_empty() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                lang.t(
                    "暂无启用的组成环 — 请在左下角添加尺寸环",
                    "No enabled chain dimensions — add dimensions below",
                ),
                FontId::proportional(13.5),
                p.text_muted,
            );
            return action;
        }

        let mut nodes: Vec<f64> = Vec::with_capacity(active_indices.len() + 1);
        let mut cur = 0.0_f64;
        nodes.push(cur);
        for &idx in &active_indices {
            let d = &project.dims[idx];
            cur += d.direction.sign() * d.nominal.abs();
            nodes.push(cur);
        }

        let min_x = nodes.iter().copied().fold(f64::INFINITY, f64::min);
        let max_x = nodes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = (max_x - min_x).max(1.0);

        let pad_x = 58.0_f32.min(rect.width() * 0.12);
        let plot_x0 = rect.min.x + pad_x;
        let plot_w = (rect.width() - 2.0 * pad_x).max(80.0);
        let map_x = |val: f64| -> f32 { plot_x0 + ((val - min_x) / span) as f32 * plot_w };

        let axis_y = rect.center().y + 4.0;
        let level_step = ((rect.height() - 48.0) / 9.0).clamp(22.0, 34.0);

        // 绘制中央基准轴线
        draw_dashed_line(
            &painter,
            Pos2::new(rect.min.x + 18.0, axis_y),
            Pos2::new(rect.max.x - 18.0, axis_y),
            6.0,
            4.0,
            Stroke::new(1.0, p.border_strong),
        );

        // 先计算所有环的屏幕几何矩形，供命中检测与交互拖拽
        struct LoopGeom {
            dim_idx: usize,
            x0: f32,
            x1: f32,
            y: f32,
            hit_rect: Rect,
            is_pos: bool,
        }

        let mut geoms: Vec<LoopGeom> = Vec::with_capacity(active_indices.len());
        let mut fallback_pos = 0_i32;
        let mut fallback_neg = 0_i32;

        for (seq, &dim_idx) in active_indices.iter().enumerate() {
            let d = &project.dims[dim_idx];
            let is_pos = d.direction == Direction::Positive;
            let level = if d.y_level != 0 {
                d.y_level.clamp(-4, 4)
            } else if is_pos {
                fallback_pos += 1;
                ((fallback_pos - 1) % 3) + 1
            } else {
                fallback_neg += 1;
                -(((fallback_neg - 1) % 3) + 1)
            };

            let raw_x0 = map_x(nodes[seq]);
            let raw_x1 = map_x(nodes[seq + 1]);
            // 对极小垫片/膜厚环保障最小可见箭头长度（28px），避免看不见也点不到
            let (x0, x1) = if (raw_x1 - raw_x0).abs() < 28.0 {
                let mid = 0.5 * (raw_x0 + raw_x1);
                if is_pos { (mid - 14.0, mid + 14.0) } else { (mid + 14.0, mid - 14.0) }
            } else {
                (raw_x0, raw_x1)
            };

            let y = (axis_y - (level as f32) * level_step)
                .clamp(rect.min.y + 24.0, rect.max.y - 24.0);
            let min_hx = x0.min(x1) - 18.0;
            let max_hx = x0.max(x1) + 18.0;
            let hit_rect = Rect::from_min_max(
                Pos2::new(min_hx.min(0.5 * (x0 + x1) - 62.0), y - 15.0),
                Pos2::new(max_hx.max(0.5 * (x0 + x1) + 62.0), y + 15.0),
            );
            geoms.push(LoopGeom {
                dim_idx,
                x0,
                x1,
                y,
                hit_rect,
                is_pos,
            });
        }

        // 处理鼠标悬停、点击选中、垂直拖拽层级与底图平移
        let pointer_pos = ui.input(|i| i.pointer.hover_pos());
        let mut hovered_dim: Option<usize> = None;
        if let Some(pos) = pointer_pos {
            if rect.contains(pos) {
                for g in geoms.iter().rev() {
                    if g.hit_rect.contains(pos) {
                        hovered_dim = Some(g.dim_idx);
                        break;
                    }
                }
            }
        }

        if resp.drag_started() {
            if let Some(hit) = hovered_dim {
                self.dragging_dim_idx = Some(hit);
                *selected_dim = Some(hit);
            } else if project.backdrop.visible && self.backdrop_tex.is_some() {
                self.dragging_backdrop = true;
            }
        }

        if resp.dragged() {
            if let Some(drag_idx) = self.dragging_dim_idx {
                if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                    let raw_lvl = ((axis_y - pos.y) / level_step).round() as i32;
                    let clamped = if raw_lvl == 0 {
                        if pos.y <= axis_y { 1 } else { -1 }
                    } else {
                        raw_lvl.clamp(-4, 4)
                    };
                    if let Some(d) = project.dims.get_mut(drag_idx) {
                        if d.y_level != clamped {
                            d.y_level = clamped;
                        }
                    }
                }
            } else if self.dragging_backdrop {
                let delta = resp.drag_delta();
                project.backdrop.offset[0] += delta.x;
                project.backdrop.offset[1] += delta.y;
            }
        }

        if resp.drag_stopped() {
            self.dragging_dim_idx = None;
            self.dragging_backdrop = false;
        }

        if resp.clicked() {
            *selected_dim = hovered_dim;
        }

        // 1. 绘制竖向引出虚线（先画底层，不遮挡箭头）
        for g in &geoms {
            let is_sel = *selected_dim == Some(g.dim_idx);
            let ext_c = if is_sel {
                p.accent.gamma_multiply(0.7)
            } else {
                p.border_strong.gamma_multiply(0.75)
            };
            draw_dashed_line(
                &painter,
                Pos2::new(g.x0, axis_y),
                Pos2::new(g.x0, g.y),
                3.5,
                3.5,
                Stroke::new(if is_sel { 1.3 } else { 0.9 }, ext_c),
            );
            draw_dashed_line(
                &painter,
                Pos2::new(g.x1, axis_y),
                Pos2::new(g.x1, g.y),
                3.5,
                3.5,
                Stroke::new(if is_sel { 1.3 } else { 0.9 }, ext_c),
            );
        }

        // 2. 绘制封闭环 A0（位于中轴线）
        let x_start = map_x(nodes[0]);
        let x_end = map_x(*nodes.last().unwrap_or(&0.0));
        let close_color = match report.status {
            SpecStatus::Fail => p.danger,
            SpecStatus::StatisticalPass => p.warning,
            _ => p.success,
        };
        let (cx0, cx1) = if (x_end - x_start).abs() < 34.0 {
            let mid = 0.5 * (x_start + x_end);
            (mid - 18.0, mid + 18.0)
        } else {
            (x_start.min(x_end), x_start.max(x_end))
        };
        draw_dashed_line(
            &painter,
            Pos2::new(cx0 + 6.0, axis_y),
            Pos2::new(cx1 - 6.0, axis_y),
            5.5,
            3.5,
            Stroke::new(2.6, close_color),
        );
        draw_arrow_head(&painter, Pos2::new(cx0, axis_y), false, 8.5, 4.4, close_color);
        draw_arrow_head(&painter, Pos2::new(cx1, axis_y), true, 8.5, 4.4, close_color);

        // 封闭环胶囊标签
        let a0_text = format!(
            "A0 = {:.3}  (WC {:.3} ~ {:.3} mm)",
            report.wc.nominal, report.wc.min, report.wc.max
        );
        let a0_galley = painter.layout_no_wrap(a0_text, FontId::proportional(11.5), close_color);
        let a0_pos = Pos2::new(
            (0.5 * (cx0 + cx1)).clamp(rect.min.x + 120.0, rect.max.x - 120.0),
            axis_y + 15.0,
        );
        let a0_bg = Rect::from_center_size(a0_pos, a0_galley.size() + Vec2::new(14.0, 6.0));
        painter.rect_filled(a0_bg, CornerRadius::same(10), p.surface_elevated);
        painter.rect_stroke(a0_bg, CornerRadius::same(10), Stroke::new(1.1, close_color), StrokeKind::Inside);
        painter.galley(a0_bg.center() - a0_galley.size() * 0.5, a0_galley, close_color);

        // 3. 绘制每个组成环的箭头、起止节点与清晰胶囊标注
        for g in &geoms {
            let d = &project.dims[g.dim_idx];
            let is_sel = *selected_dim == Some(g.dim_idx);
            let is_hov = hovered_dim == Some(g.dim_idx);
            let base_c = if g.is_pos { p.pos_blue } else { p.neg_amber };

            // 选中高亮晕染
            if is_sel || is_hov {
                let glow_c = if is_sel {
                    base_c.gamma_multiply(0.22)
                } else {
                    base_c.gamma_multiply(0.12)
                };
                painter.line_segment(
                    [Pos2::new(g.x0, g.y), Pos2::new(g.x1, g.y)],
                    Stroke::new(8.0, glow_c),
                );
            }

            let stroke_w = if is_sel { 2.8 } else if is_hov { 2.4 } else { 1.9 };
            let dir_right = g.x1 >= g.x0;
            let shaft_end_x = if dir_right { g.x1 - 7.0 } else { g.x1 + 7.0 };
            painter.line_segment(
                [Pos2::new(g.x0, g.y), Pos2::new(shaft_end_x, g.y)],
                Stroke::new(stroke_w, base_c),
            );
            draw_arrow_head(&painter, Pos2::new(g.x1, g.y), dir_right, 8.5, 4.0, base_c);

            // 起点精密圆点
            painter.circle_filled(Pos2::new(g.x0, g.y), 3.2, p.surface_elevated);
            painter.circle_stroke(Pos2::new(g.x0, g.y), 3.2, Stroke::new(1.6, base_c));

            // 组成环尺寸胶囊标注（含名义与上下偏差）
            let (hi, lo) = d.ordered_devs();
            let dev_str = if (hi + lo).abs() < 1e-9 && hi > 0.0 {
                format!("±{:.3}", hi)
            } else {
                format!("{:+.3}/{:+.3}", hi, lo)
            };
            let label = format!("{}  {:.3} ({})", d.id, d.nominal, dev_str);
            let font = FontId::proportional(if is_sel { 11.5 } else { 10.8 });
            let galley = painter.layout_no_wrap(label, font, base_c);
            let mid_x = (0.5 * (g.x0 + g.x1))
                .clamp(rect.min.x + galley.size().x * 0.5 + 10.0, rect.max.x - galley.size().x * 0.5 - 10.0);
            let label_y = if g.y <= axis_y { g.y - 12.0 } else { g.y + 12.0 };
            let pill = Rect::from_center_size(
                Pos2::new(mid_x, label_y),
                galley.size() + Vec2::new(10.0, 4.0),
            );
            let bg_fill = if is_sel {
                if g.is_pos { p.pos_soft } else { p.neg_soft }
            } else {
                p.surface_elevated.gamma_multiply(0.94)
            };
            painter.rect_filled(pill, CornerRadius::same(6), bg_fill);
            painter.rect_stroke(
                pill,
                CornerRadius::same(6),
                Stroke::new(if is_sel { 1.4 } else { 0.8 }, if is_sel { base_c } else { p.border }),
                StrokeKind::Inside,
            );
            painter.galley(pill.center() - galley.size() * 0.5, galley, base_c);
        }

        // 左下角轻交互提示
        painter.text(
            Pos2::new(rect.min.x + 12.0, rect.max.y - 10.0),
            Align2::LEFT_BOTTOM,
            lang.t(
                "提示：点击环与下表双向联动 · 上下拖拽任意环可调整标注层级防重叠",
                "Tip: Click a loop to sync with table · Drag vertically to adjust label level",
            ),
            FontId::proportional(10.5),
            p.text_muted,
        );

        // 悬停气泡（显示完整参数与方差贡献度）
        if let Some(h_idx) = hovered_dim {
            if let Some(d) = project.dims.get(h_idx) {
                let (hi, lo) = d.ordered_devs();
                let pct = contrib_map.get(&h_idx).copied().unwrap_or(0.0);
                resp.on_hover_ui_at_pointer(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} · {}", d.id, d.name))
                            .strong()
                            .color(p.text_primary),
                    );
                    if !d.part_name.is_empty() {
                        ui.label(
                            egui::RichText::new(format!("{}: {}", lang.t("零件", "Part"), d.part_name))
                                .size(11.5)
                                .color(p.text_secondary),
                        );
                    }
                    ui.label(format!(
                        "{}: {:.4} ({:+.4} / {:+.4}) mm",
                        lang.t("尺寸", "Dim"),
                        d.nominal,
                        hi,
                        lo
                    ));
                    ui.label(format!(
                        "{}: {:.4} mm  |  σ = {:.5} mm",
                        lang.t("均值", "Mean"),
                        d.mean(),
                        d.sigma()
                    ));
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {:.1}%  ({})",
                            lang.t("方差贡献", "Var Contrib"),
                            pct,
                            d.source_tag
                        ))
                        .color(p.accent_text),
                    );
                });
            }
        }

        action
    }
}

fn draw_legend_dot(ui: &mut egui::Ui, color: Color32, text: &str, text_color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(9.0, 9.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 3.8, color);
    ui.label(egui::RichText::new(text).size(11.5).color(text_color));
}

fn draw_arrow_head(
    painter: &egui::Painter,
    tip: Pos2,
    dir_right: bool,
    len: f32,
    half_h: f32,
    color: Color32,
) {
    let bx = if dir_right { tip.x - len } else { tip.x + len };
    painter.add(egui::Shape::convex_polygon(
        vec![tip, Pos2::new(bx, tip.y - half_h), Pos2::new(bx, tip.y + half_h)],
        color,
        Stroke::NONE,
    ));
}

fn draw_dashed_line(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    dash_len: f32,
    gap_len: f32,
    stroke: Stroke,
) {
    let delta = b - a;
    let total = delta.length();
    if total < 1e-3 {
        return;
    }
    let dir = delta / total;
    let mut dist = 0.0_f32;
    while dist < total {
        let end = (dist + dash_len).min(total);
        painter.line_segment([a + dir * dist, a + dir * end], stroke);
        dist += dash_len + gap_len;
    }
}
