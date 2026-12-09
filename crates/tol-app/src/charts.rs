//! 下半右区：实时公差分析仪表盘（4 张 KPI 卡片 + 矢量蒙特卡洛直方图 + 龙卷风方差贡献条形图）。

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, Vec2,
};
use tol_core::{AnalysisReport, SpecStatus, TolProject};

use crate::i18n::Lang;
use crate::theme::{ThemePalette, pill_badge, section_header};

/// 渲染下半右区实时分析仪表盘；点击龙卷风条形可双向选中对应组成环
pub fn show_dashboard(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    lang: Lang,
    project: &TolProject,
    report: &AnalysisReport,
    selected_dim: &mut Option<usize>,
) {
    // 1. 顶排标题与状态结论徽章
    ui.horizontal(|ui| {
        section_header(
            ui,
            p,
            lang.t("实时公差分析仪表盘", "Real-Time Tolerance Dashboard"),
            None,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (txt, bg, fg) = match report.status {
                SpecStatus::Pass => (
                    lang.t("PASS · 极值 100% 合格", "PASS · Worst-Case OK"),
                    p.success_soft,
                    p.success,
                ),
                SpecStatus::StatisticalPass => (
                    lang.t("STAT PASS · 统计合格", "STAT PASS · Capable"),
                    p.warning_soft,
                    p.warning,
                ),
                SpecStatus::Fail => (
                    lang.t("FAIL · 超差风险", "FAIL · Out of Spec"),
                    p.danger_soft,
                    p.danger,
                ),
                SpecStatus::NoSpec => (
                    lang.t("未设规格窗口", "No Spec Limits"),
                    p.surface_subtle,
                    p.text_secondary,
                ),
            };
            pill_badge(ui, txt, bg, fg);
        });
    });

    ui.add_space(5.0);

    // 2. 顶排 4 张 KPI 汇总卡片
    let avail_w = ui.available_width().max(320.0);
    let card_gap = 6.0;
    let card_w = ((avail_w - 3.0 * card_gap) / 4.0).max(76.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = card_gap;

        // KPI 1: 极值法 WC
        let wc_accent = match report.wc.spec_ok {
            Some(true) => p.success,
            Some(false) => p.danger,
            None => p.pos_blue,
        };
        draw_kpi_card(
            ui,
            p,
            card_w,
            lang.t("极值法 (WC)", "Worst-Case"),
            &format!("{:.3} ~ {:.3}", report.wc.min, report.wc.max),
            &format!("T = {:.3} mm", report.wc.tolerance),
            wc_accent,
        );

        // KPI 2: 概率法 RSS ±3σ
        draw_kpi_card(
            ui,
            p,
            card_w,
            &format!("RSS (±3σ / k={:.2})", report.rss.rss_k),
            &format!("{:.3} ± {:.3}", report.rss.mean, report.rss.three_sigma),
            &format!(
                "k×RSS: [{:.3}, {:.3}]",
                report.rss.modified_min, report.rss.modified_max
            ),
            p.accent,
        );

        // KPI 3: 蒙特卡洛良率与 PPM
        let mc_accent = if report.mc.yield_pct >= 99.73 {
            p.success
        } else if report.mc.yield_pct >= 95.0 {
            p.warning
        } else {
            p.danger
        };
        draw_kpi_card(
            ui,
            p,
            card_w,
            &format!(
                "MC ({} · {:.1}ms)",
                format_k(report.mc.samples_count),
                report.mc.elapsed_ms
            ),
            &format!("{:.3}%", report.mc.yield_pct),
            &format!("{:.0} PPM", report.mc.ppm_total),
            mc_accent,
        );

        // KPI 4: Cpk / Cp
        let cpk_val = report.mc.cpk.or(report.rss.cpk);
        let cp_val = report.mc.cp.or(report.rss.cp);
        let cpk_accent = match cpk_val {
            Some(v) if v >= 1.33 => p.success,
            Some(v) if v >= 1.0 => p.warning,
            Some(_) => p.danger,
            None => p.text_secondary,
        };
        draw_kpi_card(
            ui,
            p,
            card_w,
            lang.t("过程能力 Cpk", "Capability Cpk"),
            &cpk_val.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "-".into()),
            &format!(
                "Cp = {}  |  σ = {:.4}",
                cp_val.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "-".into()),
                report.mc.sigma
            ),
            cpk_accent,
        );
    });

    ui.add_space(6.0);

    // 3. 中部自绘矢量蒙特卡洛分布直方图 + 下部龙卷风敏感度排行
    let rem_h = ui.available_height().max(220.0);
    let hist_h = (rem_h * 0.48).clamp(128.0, 205.0);

    draw_histogram_widget(ui, p, lang, project, report, hist_h);

    ui.add_space(6.0);

    draw_tornado_widget(ui, p, lang, report, selected_dim);
}

fn draw_kpi_card(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    width: f32,
    title: &str,
    main_val: &str,
    sub_val: &str,
    accent: Color32,
) {
    let inner_w = (width - 16.0).max(60.0);
    egui::Frame::new()
        .fill(p.surface_elevated)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, 54.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_max_width(inner_w);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (dot, _) =
                            ui.allocate_exact_size(Vec2::new(6.0, 6.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.0, accent);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title)
                                    .size(10.5)
                                    .color(p.text_secondary),
                            )
                            .truncate(),
                        );
                    });
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(main_val)
                                .size(13.8)
                                .strong()
                                .color(accent),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(sub_val)
                                .size(10.2)
                                .color(p.text_muted),
                        )
                        .truncate(),
                    );
                },
            );
        });
}

fn draw_histogram_widget(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    lang: Lang,
    project: &TolProject,
    report: &AnalysisReport,
    height: f32,
) {
    egui::Frame::new()
        .fill(p.surface_elevated)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(lang.t(
                        "蒙特卡洛分布直方图（拟合高斯 + LSL/USL）",
                        "Monte Carlo Histogram (Gaussian Fit + LSL/USL)",
                    ))
                    .size(11.8)
                    .strong()
                    .color(p.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "0.135%~99.865%: [{:.3}, {:.3}] mm",
                            report.mc.p0135, report.mc.p99865
                        ))
                        .size(10.8)
                        .color(p.text_secondary),
                    );
                });
            });

            let plot_h = (height - 32.0).max(95.0);
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), plot_h),
                Sense::hover(),
            );
            let painter = ui.painter_at(rect);

            let pad_l = 14.0;
            let pad_r = 14.0;
            let pad_t = 18.0;
            let pad_b = 20.0;
            let plot = Rect::from_min_max(
                Pos2::new(rect.min.x + pad_l, rect.min.y + pad_t),
                Pos2::new(rect.max.x - pad_r, rect.max.y - pad_b),
            );
            if plot.width() < 20.0 || plot.height() < 20.0 {
                return;
            }

            let mut x_min = report.mc.hist_min;
            let mut x_max = report.mc.hist_max;
            if let Some(l) = project.target_min {
                x_min = x_min.min(l);
            }
            if let Some(u) = project.target_max {
                x_max = x_max.max(u);
            }
            let x_pad = ((x_max - x_min) * 0.06).max(1e-4);
            x_min -= x_pad;
            x_max += x_pad;
            let x_span = (x_max - x_min).max(1e-9);

            let max_density = report
                .mc
                .bins
                .iter()
                .map(|b| b.density)
                .chain(report.mc.gaussian_curve.iter().map(|pt| pt[1]))
                .fold(0.0_f64, f64::max)
                .max(1e-9);

            let to_x = |v: f64| -> f32 { plot.min.x + ((v - x_min) / x_span) as f32 * plot.width() };
            let to_y = |d: f64| -> f32 {
                plot.max.y - ((d / (max_density * 1.08)) as f32).clamp(0.0, 1.0) * plot.height()
            };

            // 背景网格线
            for i in 0..=3 {
                let gy = plot.min.y + (i as f32 / 3.0) * plot.height();
                painter.line_segment(
                    [Pos2::new(plot.min.x, gy), Pos2::new(plot.max.x, gy)],
                    Stroke::new(0.8, p.border),
                );
            }

            // 检测鼠标悬停柱条
            let hover_pos = resp.hover_pos();
            let mut hovered_bin: Option<usize> = None;

            for (bi, b) in report.mc.bins.iter().enumerate() {
                let bx0 = to_x(b.x_start);
                let bx1 = to_x(b.x_end);
                let bw = (bx1 - bx0 - 1.0).max(1.5);
                let by = to_y(b.density);
                let bar_rect = Rect::from_min_max(Pos2::new(bx0, by), Pos2::new(bx0 + bw, plot.max.y));

                let is_hov = hover_pos
                    .map(|hp| hp.x >= bx0 && hp.x <= bx1 && plot.contains(hp))
                    .unwrap_or(false);
                if is_hov {
                    hovered_bin = Some(bi);
                }

                let out_low = project.target_min.map(|l| b.x_mid < l).unwrap_or(false);
                let out_high = project.target_max.map(|u| b.x_mid > u).unwrap_or(false);
                let mut fill = if out_low || out_high {
                    p.danger.gamma_multiply(0.82)
                } else {
                    p.accent.gamma_multiply(0.75)
                };
                if is_hov {
                    fill = if out_low || out_high { p.danger } else { p.pos_blue };
                }
                if b.count > 0 {
                    painter.rect_filled(bar_rect, CornerRadius::same(1), fill);
                }
            }

            // 拟合高斯曲线
            if report.mc.gaussian_curve.len() >= 2 {
                let pts: Vec<Pos2> = report
                    .mc
                    .gaussian_curve
                    .iter()
                    .map(|pt| Pos2::new(to_x(pt[0]), to_y(pt[1])))
                    .collect();
                painter.add(egui::Shape::line(
                    pts,
                    Stroke::new(1.8, if p.dark { Color32::from_rgb(226, 232, 240) } else { Color32::from_rgb(15, 23, 42) }),
                ));
            }

            // 均值虚线
            let mx = to_x(report.mc.mean);
            draw_v_dash(&painter, mx, plot.min.y, plot.max.y, p.success, 1.3);
            painter.text(
                Pos2::new(mx, plot.min.y - 3.0),
                Align2::CENTER_BOTTOM,
                format!("μ={:.3}", report.mc.mean),
                FontId::proportional(10.0),
                p.success,
            );

            // LSL / USL 红线
            if let Some(l) = project.target_min {
                let lx = to_x(l);
                draw_v_dash(&painter, lx, plot.min.y, plot.max.y, p.danger, 1.7);
                painter.text(
                    Pos2::new(lx, plot.min.y - 3.0),
                    Align2::CENTER_BOTTOM,
                    format!("LSL {:.3}", l),
                    FontId::proportional(10.0),
                    p.danger,
                );
            }
            if let Some(u) = project.target_max {
                let ux = to_x(u);
                draw_v_dash(&painter, ux, plot.min.y, plot.max.y, p.danger, 1.7);
                painter.text(
                    Pos2::new(ux, plot.min.y - 3.0),
                    Align2::CENTER_BOTTOM,
                    format!("USL {:.3}", u),
                    FontId::proportional(10.0),
                    p.danger,
                );
            }

            // 底轴与 5 刻度
            painter.line_segment(
                [Pos2::new(plot.min.x, plot.max.y), Pos2::new(plot.max.x, plot.max.y)],
                Stroke::new(1.1, p.border_strong),
            );
            for ti in 0..=4 {
                let f = ti as f64 / 4.0;
                let v = x_min + f * x_span;
                let tx = plot.min.x + (f as f32) * plot.width();
                painter.line_segment(
                    [Pos2::new(tx, plot.max.y), Pos2::new(tx, plot.max.y + 3.5)],
                    Stroke::new(1.0, p.border_strong),
                );
                let align = if ti == 0 {
                    Align2::LEFT_TOP
                } else if ti == 4 {
                    Align2::RIGHT_TOP
                } else {
                    Align2::CENTER_TOP
                };
                painter.text(
                    Pos2::new(tx, plot.max.y + 5.0),
                    align,
                    format!("{:.3}", v),
                    FontId::proportional(10.0),
                    p.text_secondary,
                );
            }

            // 悬停区间与计数提示
            if let Some(bi) = hovered_bin {
                let b = &report.mc.bins[bi];
                let pct = (b.count as f64) / (report.mc.samples_count.max(1) as f64) * 100.0;
                resp.on_hover_ui_at_pointer(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "[{:.4}, {:.4}] mm",
                            b.x_start, b.x_end
                        ))
                        .strong()
                        .color(p.text_primary),
                    );
                    ui.label(format!(
                        "{}: {} ({:.2}%)",
                        lang.t("落入样本", "Count"),
                        b.count,
                        pct
                    ));
                });
            }
        });
}

fn draw_tornado_widget(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    lang: Lang,
    report: &AnalysisReport,
    selected_dim: &mut Option<usize>,
) {
    egui::Frame::new()
        .fill(p.surface_elevated)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(lang.t(
                        "敏感度贡献排行（方差贡献度 · 点击选中该环）",
                        "Sensitivity Tornado (Variance % · Click to Select)",
                    ))
                    .size(11.8)
                    .strong()
                    .color(p.text_primary),
                );
            });
            ui.add_space(4.0);

            if report.rss.contributions.is_empty() {
                ui.label(
                    egui::RichText::new(lang.t("暂无有效方差数据", "No variance data"))
                        .color(p.text_muted),
                );
                return;
            }

            let max_pct = report
                .rss
                .contributions
                .iter()
                .map(|c| c.variance_pct)
                .fold(1.0_f64, f64::max);

            egui::ScrollArea::vertical()
                .id_salt("tornado_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for item in &report.rss.contributions {
                        let is_sel = *selected_dim == Some(item.dim_index);
                        let row_h = 22.0;
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), row_h),
                            Sense::click(),
                        );
                        if resp.clicked() {
                            *selected_dim = Some(item.dim_index);
                        }

                        let painter = ui.painter();
                        if is_sel || resp.hovered() {
                            painter.rect_filled(
                                rect,
                                CornerRadius::same(5),
                                if is_sel { p.accent_soft } else { p.surface_hover },
                            );
                        }

                        let label_w = (rect.width() * 0.36).clamp(90.0, 170.0);
                        let pct_w = 50.0;
                        let bar_x0 = rect.min.x + label_w + 6.0;
                        let bar_max_w = (rect.width() - label_w - pct_w - 14.0).max(40.0);

                        // 左侧环标签
                        let raw_lbl = format!("{} {}", item.dim_id, item.dim_name);
                        let clipped: String = if raw_lbl.chars().count() > 16 {
                            let mut s: String = raw_lbl.chars().take(15).collect();
                            s.push('…');
                            s
                        } else {
                            raw_lbl
                        };
                        painter.text(
                            Pos2::new(rect.min.x + 6.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            clipped,
                            FontId::proportional(11.3),
                            if is_sel { p.accent_text } else { p.text_primary },
                        );

                        // 中间条形槽与填充条
                        let track_rect = Rect::from_min_size(
                            Pos2::new(bar_x0, rect.center().y - 5.5),
                            Vec2::new(bar_max_w, 11.0),
                        );
                        painter.rect_filled(track_rect, CornerRadius::same(4), p.surface_subtle);

                        let bar_c = if item.variance_pct >= 40.0 {
                            p.danger
                        } else if item.variance_pct >= 18.0 {
                            p.warning
                        } else {
                            p.accent
                        };
                        let fill_w = ((item.variance_pct / max_pct) as f32 * bar_max_w).max(3.0);
                        let fill_rect = Rect::from_min_size(track_rect.min, Vec2::new(fill_w, 11.0));
                        painter.rect_filled(fill_rect, CornerRadius::same(4), bar_c);

                        // 右侧百分比数值
                        painter.text(
                            Pos2::new(rect.max.x - 6.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            format!("{:.1}%", item.variance_pct),
                            FontId::proportional(11.3),
                            bar_c,
                        );

                        resp.on_hover_text(format!(
                            "{} {} · {}: {:.2}% | {}: {:.1}% | T={:.4}mm",
                            item.dim_id,
                            item.dim_name,
                            lang.t("方差贡献", "Var%"),
                            item.variance_pct,
                            lang.t("极值占比", "WC%"),
                            item.wc_pct,
                            item.tolerance
                        ));
                    }
                });
        });
}

fn draw_v_dash(painter: &egui::Painter, x: f32, y0: f32, y1: f32, color: Color32, width: f32) {
    let mut y = y0;
    while y < y1 {
        let next = (y + 4.5).min(y1);
        painter.line_segment([Pos2::new(x, y), Pos2::new(x, next)], Stroke::new(width, color));
        y += 8.0;
    }
}

fn format_k(n: usize) -> String {
    if n >= 1_000_000 {
        format!("{}M", n / 1_000_000)
    } else if n >= 1_000 {
        format!("{}k", n / 1_000)
    } else {
        n.to_string()
    }
}
