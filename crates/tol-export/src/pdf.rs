//! 印刷级 A4 矢量 PDF 工程计算书渲染器（纯 Rust `pdf-writer 0.15` + `ab_glyph 0.2`）。
//!
//! - 所有文字均以真矢量贝塞尔轮廓写入（完整支持中文与工程符号 ± / σ / μ，零阅读器字体依赖）；
//! - 自动绘制矢量 1D 尺寸链闭合环示意图、组成环明细表、三合一求解对比卡片、
//!   蒙特卡洛分布直方图（含 LSL/USL 红线与高斯拟合线）与方差贡献度龙卷风条形图。

use std::collections::HashMap;
use std::path::Path;

use ab_glyph::{Font, FontVec, OutlineCurve, PxScale, ScaleFont};
use pdf_writer::{Content, Name, Pdf, Rect, Ref, Str};
use thiserror::Error;
use tol_core::{AnalysisReport, Direction, SpecStatus, TolProject};

use crate::font::load_system_cjk_font;

const MM_TO_PT: f32 = 72.0 / 25.4;
const PAGE_W_MM: f32 = 210.0;
const PAGE_H_MM: f32 = 297.0;
const MARGIN_X: f32 = 14.0;
const CONTENT_W: f32 = PAGE_W_MM - 2.0 * MARGIN_X; // 182 mm

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("写入导出文件失败: {0}")]
    IoError(String),
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

/// 毫米坐标系（原点左上角，Y 向下）的 PDF 矢量绘图画布
struct PdfCanvas<'a> {
    content: Content,
    font: Option<&'a FontVec>,
}

impl<'a> PdfCanvas<'a> {
    fn new(font: Option<&'a FontVec>) -> Self {
        let mut content = Content::new();
        content.set_line_cap(pdf_writer::types::LineCapStyle::RoundCap);
        content.set_line_join(pdf_writer::types::LineJoinStyle::RoundJoin);
        Self { content, font }
    }

    #[inline]
    fn px(&self, x_mm: f32) -> f32 {
        x_mm * MM_TO_PT
    }

    #[inline]
    fn py(&self, y_mm: f32) -> f32 {
        (PAGE_H_MM - y_mm) * MM_TO_PT
    }

    fn set_fill(&mut self, rgb: [f32; 3]) {
        self.content.set_fill_rgb(rgb[0], rgb[1], rgb[2]);
    }

    fn set_stroke(&mut self, rgb: [f32; 3], width_mm: f32) {
        self.content.set_stroke_rgb(rgb[0], rgb[1], rgb[2]);
        self.content.set_line_width(width_mm * MM_TO_PT);
    }

    fn set_dash(&mut self, dash_mm: &[f32]) {
        let pts: Vec<f32> = dash_mm.iter().map(|&d| d * MM_TO_PT).collect();
        self.content.set_dash_pattern(pts, 0.0);
    }

    fn clear_dash(&mut self) {
        self.content.set_dash_pattern([], 0.0);
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: [f32; 3]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        self.set_fill(rgb);
        self.content
            .rect(self.px(x), self.py(y + h), w * MM_TO_PT, h * MM_TO_PT);
        self.content.fill_nonzero();
    }

    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: [f32; 3], lw_mm: f32) {
        self.set_stroke(rgb, lw_mm);
        self.content
            .rect(self.px(x), self.py(y + h), w * MM_TO_PT, h * MM_TO_PT);
        self.content.stroke();
    }

    fn rounded_rect_path(&mut self, x: f32, y: f32, w: f32, h: f32, r_mm: f32) {
        let r = r_mm.min(w * 0.5).min(h * 0.5);
        let k = 0.552_284_8 * r;
        let x0 = x;
        let y0 = y;
        let x1 = x + w;
        let y1 = y + h;

        self.content.move_to(self.px(x0 + r), self.py(y0));
        self.content.line_to(self.px(x1 - r), self.py(y0));
        self.content.cubic_to(
            self.px(x1 - r + k),
            self.py(y0),
            self.px(x1),
            self.py(y0 + r - k),
            self.px(x1),
            self.py(y0 + r),
        );
        self.content.line_to(self.px(x1), self.py(y1 - r));
        self.content.cubic_to(
            self.px(x1),
            self.py(y1 - r + k),
            self.px(x1 - r + k),
            self.py(y1),
            self.px(x1 - r),
            self.py(y1),
        );
        self.content.line_to(self.px(x0 + r), self.py(y1));
        self.content.cubic_to(
            self.px(x0 + r - k),
            self.py(y1),
            self.px(x0),
            self.py(y1 - r + k),
            self.px(x0),
            self.py(y1 - r),
        );
        self.content.line_to(self.px(x0), self.py(y0 + r));
        self.content.cubic_to(
            self.px(x0),
            self.py(y0 + r - k),
            self.px(x0 + r - k),
            self.py(y0),
            self.px(x0 + r),
            self.py(y0),
        );
        self.content.close_path();
    }

    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: [f32; 3]) {
        self.set_fill(rgb);
        self.rounded_rect_path(x, y, w, h, r);
        self.content.fill_nonzero();
    }

    fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        rgb: [f32; 3],
        lw: f32,
    ) {
        self.set_stroke(rgb, lw);
        self.rounded_rect_path(x, y, w, h, r);
        self.content.stroke();
    }

    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: [f32; 3], lw_mm: f32) {
        self.set_stroke(rgb, lw_mm);
        self.content.move_to(self.px(x0), self.py(y0));
        self.content.line_to(self.px(x1), self.py(y1));
        self.content.stroke();
    }

    fn polyline(&mut self, pts: &[[f32; 2]], rgb: [f32; 3], lw_mm: f32) {
        if pts.len() < 2 {
            return;
        }
        self.set_stroke(rgb, lw_mm);
        self.content.move_to(self.px(pts[0][0]), self.py(pts[0][1]));
        for p in &pts[1..] {
            self.content.line_to(self.px(p[0]), self.py(p[1]));
        }
        self.content.stroke();
    }

    /// 水平实心箭头（指向 dir_right = true 向右，false 向左）
    fn arrow_head_h(&mut self, tip_x: f32, tip_y: f32, dir_right: bool, len: f32, half_h: f32, rgb: [f32; 3]) {
        let base_x = if dir_right { tip_x - len } else { tip_x + len };
        self.set_fill(rgb);
        self.content.move_to(self.px(tip_x), self.py(tip_y));
        self.content.line_to(self.px(base_x), self.py(tip_y - half_h));
        self.content.line_to(self.px(base_x), self.py(tip_y + half_h));
        self.content.close_path();
        self.content.fill_nonzero();
    }

    /// 估算文本宽度（mm）
    fn measure_text_mm(&self, text: &str, size_pt: f32) -> f32 {
        let size_mm = size_pt / MM_TO_PT;
        if let Some(font) = self.font {
            let px_unit = 100.0_f32;
            let scaled = font.as_scaled(PxScale::from(px_unit));
            let mut w = 0.0_f32;
            for ch in text.chars() {
                let gid = font.glyph_id(ch);
                w += (scaled.h_advance(gid) / px_unit).max(0.24) * size_mm * 1.12;
            }
            w
        } else {
            text.chars().count() as f32 * size_mm * 0.52
        }
    }

    /// 在指定毫米位置绘制矢量文字（y_baseline_mm 为文本基线位置）
    fn text(&mut self, text: &str, x_mm: f32, y_baseline_mm: f32, size_pt: f32, rgb: [f32; 3], align: Align) {
        if text.is_empty() {
            return;
        }
        let Some(font) = self.font else {
            // 无系统字体时的 ASCII 安全回退（使用 PDF 内置 Helvetica F1）
            let ascii: String = text
                .chars()
                .map(|c| if c.is_ascii() { c } else { '?' })
                .collect();
            let w_mm = self.measure_text_mm(&ascii, size_pt);
            let start_x = match align {
                Align::Left => x_mm,
                Align::Center => x_mm - 0.5 * w_mm,
                Align::Right => x_mm - w_mm,
            };
            self.set_fill(rgb);
            self.content.begin_text();
            self.content.set_font(Name(b"F1"), size_pt);
            self.content
                .next_line(self.px(start_x), self.py(y_baseline_mm));
            self.content.show(Str(ascii.as_bytes()));
            self.content.end_text();
            return;
        };

        let size_mm = size_pt / MM_TO_PT;
        let h_mm = size_mm * 1.12;
        let total_w_mm = self.measure_text_mm(text, size_pt);
        let start_x_mm = match align {
            Align::Left => x_mm,
            Align::Center => x_mm - 0.5 * total_w_mm,
            Align::Right => x_mm - total_w_mm,
        };

        let px_unit = 100.0_f32;
        let scaled = font.as_scaled(PxScale::from(px_unit));
        let inv_em = 1.0 / font.height_unscaled().max(1.0);
        let base_x_pt = self.px(start_x_mm);
        let base_y_pt = self.py(y_baseline_mm);
        let h_pt = h_mm * MM_TO_PT;

        self.set_fill(rgb);
        let mut pen_x_pt = 0.0_f32;

        for ch in text.chars() {
            let gid = font.glyph_id(ch);
            let adv_pt = (scaled.h_advance(gid) / px_unit).max(0.24) * h_pt;

            if let Some(outline) = font.outline(gid) {
                let mut cur_pt: Option<[f32; 2]> = None;
                let mut has_path = false;
                let to_pdf = |p: ab_glyph::Point| -> [f32; 2] {
                    [
                        base_x_pt + pen_x_pt + p.x * inv_em * h_pt,
                        base_y_pt + p.y * inv_em * h_pt,
                    ]
                };

                for curve in &outline.curves {
                    match *curve {
                        OutlineCurve::Line(p0, p1) => {
                            let a = to_pdf(p0);
                            let b = to_pdf(p1);
                            if cur_pt
                                .map(|c| (c[0] - a[0]).abs() + (c[1] - a[1]).abs() > 1e-3)
                                .unwrap_or(true)
                            {
                                self.content.move_to(a[0], a[1]);
                            }
                            self.content.line_to(b[0], b[1]);
                            cur_pt = Some(b);
                            has_path = true;
                        }
                        OutlineCurve::Quad(p0, p1, p2) => {
                            let a = to_pdf(p0);
                            let q = to_pdf(p1);
                            let b = to_pdf(p2);
                            if cur_pt
                                .map(|c| (c[0] - a[0]).abs() + (c[1] - a[1]).abs() > 1e-3)
                                .unwrap_or(true)
                            {
                                self.content.move_to(a[0], a[1]);
                            }
                            let c1 = [
                                a[0] + (2.0 / 3.0) * (q[0] - a[0]),
                                a[1] + (2.0 / 3.0) * (q[1] - a[1]),
                            ];
                            let c2 = [
                                b[0] + (2.0 / 3.0) * (q[0] - b[0]),
                                b[1] + (2.0 / 3.0) * (q[1] - b[1]),
                            ];
                            self.content
                                .cubic_to(c1[0], c1[1], c2[0], c2[1], b[0], b[1]);
                            cur_pt = Some(b);
                            has_path = true;
                        }
                        OutlineCurve::Cubic(p0, p1, p2, p3) => {
                            let a = to_pdf(p0);
                            let c1 = to_pdf(p1);
                            let c2 = to_pdf(p2);
                            let b = to_pdf(p3);
                            if cur_pt
                                .map(|c| (c[0] - a[0]).abs() + (c[1] - a[1]).abs() > 1e-3)
                                .unwrap_or(true)
                            {
                                self.content.move_to(a[0], a[1]);
                            }
                            self.content
                                .cubic_to(c1[0], c1[1], c2[0], c2[1], b[0], b[1]);
                            cur_pt = Some(b);
                            has_path = true;
                        }
                    }
                }
                if has_path {
                    self.content.fill_nonzero();
                }
            }
            pen_x_pt += adv_pt;
        }
    }

    /// 截断文本使其不超过 `max_w_mm`
    fn clip_text(&self, text: &str, size_pt: f32, max_w_mm: f32) -> String {
        if self.measure_text_mm(text, size_pt) <= max_w_mm {
            return text.to_string();
        }
        let mut out = String::new();
        for ch in text.chars() {
            let mut next = out.clone();
            next.push(ch);
            next.push('…');
            if self.measure_text_mm(&next, size_pt) > max_w_mm {
                break;
            }
            out.push(ch);
        }
        out.push('…');
        out
    }

    fn finish(self) -> Vec<u8> {
        self.content.finish().to_vec()
    }
}

// 品牌与工程报告配色常量（白底印刷级高对比）
const C_BRAND: [f32; 3] = [0.051, 0.580, 0.533]; // #0D9488 翡翠青绿
const C_BRAND_DARK: [f32; 3] = [0.043, 0.251, 0.353]; // #0B405A 深海蓝
const C_TEXT: [f32; 3] = [0.094, 0.133, 0.204]; // #182234 深炭灰
const C_SUBTEXT: [f32; 3] = [0.345, 0.412, 0.506]; // #586981 次要灰
const C_MUTED: [f32; 3] = [0.580, 0.639, 0.722]; // #94A3B8 淡灰
const C_BORDER: [f32; 3] = [0.855, 0.886, 0.925]; // #DAE2EC 细边框
const C_BG_SOFT: [f32; 3] = [0.969, 0.980, 0.992]; // #F7FAFD 卡片柔底
const C_BG_STRIPE: [f32; 3] = [0.949, 0.965, 0.984]; // #F2F6FB 表格斑马底
const C_POS_BLUE: [f32; 3] = [0.145, 0.388, 0.922]; // #2563EB 增环蓝
const C_NEG_AMBER: [f32; 3] = [0.851, 0.467, 0.024]; // #D97706 减环橙
const C_PASS: [f32; 3] = [0.020, 0.588, 0.412]; // #059669 合格翠绿
const C_WARN: [f32; 3] = [0.851, 0.467, 0.024]; // #D97706 警告琥珀
const C_FAIL: [f32; 3] = [0.863, 0.149, 0.149]; // #DC2626 超差猩红

/// 生成完整的 A4 矢量 PDF 字节流（内部自动加载系统 CJK 字体）
pub fn render_pdf_bytes(
    project: &TolProject,
    report: &AnalysisReport,
    font_override: Option<&FontVec>,
) -> Vec<u8> {
    let loaded = if font_override.is_none() {
        load_system_cjk_font()
    } else {
        None
    };
    let font_ref = font_override.or(loaded.as_deref());

    let mut cv = PdfCanvas::new(font_ref);

    // 1. 页眉标题块 (y: 10..33 mm)
    draw_header(&mut cv, project, report);

    // 2. 矢量 1D 尺寸链闭合环示意图 (y: 36..80 mm)
    draw_chain_diagram(&mut cv, project, report, 36.0, 44.0);

    // 3. 组成环参数明细表 (y: 84..150 mm)
    draw_dims_table(&mut cv, project, report, 84.0, 66.0);

    // 4. 三合一求解汇总对比卡片 (y: 154..188 mm)
    draw_summary_cards(&mut cv, project, report, 154.0, 34.0);

    // 5. 双图表并排矢量绘制 (y: 192..266 mm)
    draw_histogram_chart(&mut cv, project, report, MARGIN_X, 192.0, 98.0, 74.0);
    draw_tornado_chart(&mut cv, report, MARGIN_X + 102.0, 192.0, 80.0, 74.0);

    // 6. 页脚工程签核栏 (y: 272..287 mm)
    draw_footer(&mut cv, 272.0);

    let stream_bytes = cv.finish();

    let mut pdf = Pdf::new();
    let catalog_id = Ref::new(1);
    let page_tree_id = Ref::new(2);
    let page_id = Ref::new(3);
    let content_id = Ref::new(4);
    let font_id = Ref::new(5);

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id).kids([page_id]).count(1);
    {
        let mut page = pdf.page(page_id);
        page.parent(page_tree_id);
        page.media_box(Rect::new(0.0, 0.0, PAGE_W_MM * MM_TO_PT, PAGE_H_MM * MM_TO_PT));
        page.contents(content_id);
        page.resources().fonts().pair(Name(b"F1"), font_id);
    }
    pdf.type1_font(font_id).base_font(Name(b"Helvetica"));
    pdf.stream(content_id, &stream_bytes);

    pdf.finish()
}

/// 导出 A4 矢量 PDF 工程计算书至磁盘文件
pub fn export_pdf(
    path: &Path,
    project: &TolProject,
    report: &AnalysisReport,
    font_override: Option<&FontVec>,
) -> Result<(), ExportError> {
    let bytes = render_pdf_bytes(project, report, font_override);
    std::fs::write(path, bytes).map_err(|e| ExportError::IoError(e.to_string()))
}

fn draw_header(cv: &mut PdfCanvas<'_>, project: &TolProject, report: &AnalysisReport) {
    // 顶部品牌双色条
    cv.fill_rect(MARGIN_X, 10.0, CONTENT_W * 0.65, 2.0, C_BRAND_DARK);
    cv.fill_rect(MARGIN_X + CONTENT_W * 0.65, 10.0, CONTENT_W * 0.35, 2.0, C_BRAND);

    // 标题与副标题
    cv.text(
        "ZenTol  1D 尺寸链公差分析计算书",
        MARGIN_X,
        18.2,
        13.5,
        C_BRAND_DARK,
        Align::Left,
    );

    // 右侧状态结论徽章
    let (badge_txt, badge_bg, badge_fg) = match report.status {
        SpecStatus::Pass => ("PASS · 极值合格", [0.878, 0.969, 0.933], C_PASS),
        SpecStatus::StatisticalPass => ("STAT PASS · 统计合格", [0.996, 0.945, 0.855], C_WARN),
        SpecStatus::Fail => ("FAIL · 超差风险", [0.996, 0.886, 0.886], C_FAIL),
        SpecStatus::NoSpec => ("INFO · 未设规格窗", C_BG_STRIPE, C_SUBTEXT),
    };
    let bw = 44.0;
    let bx = MARGIN_X + CONTENT_W - bw;
    cv.fill_rounded_rect(bx, 13.5, bw, 7.2, 2.0, badge_bg);
    cv.stroke_rounded_rect(bx, 13.5, bw, 7.2, 2.0, badge_fg, 0.25);
    cv.text(badge_txt, bx + bw * 0.5, 18.2, 8.0, badge_fg, Align::Center);

    // 项目元信息细卡
    cv.fill_rounded_rect(MARGIN_X, 22.5, CONTENT_W, 10.5, 1.5, C_BG_SOFT);
    cv.stroke_rounded_rect(MARGIN_X, 22.5, CONTENT_W, 10.5, 1.5, C_BORDER, 0.22);

    let proj_title = cv.clip_text(&format!("项目: {}", project.name), 7.8, 72.0);
    cv.text(&proj_title, MARGIN_X + 3.0, 26.8, 7.8, C_TEXT, Align::Left);
    let dwg = format!("图号/版本: {} ({})", project.drawing_no, project.revision);
    cv.text(&dwg, MARGIN_X + 78.0, 26.8, 7.5, C_SUBTEXT, Align::Left);
    let author = format!("设计: {}   日期: {}", project.author, project.date);
    cv.text(&author, MARGIN_X + CONTENT_W - 3.0, 26.8, 7.5, C_SUBTEXT, Align::Right);

    let spec_str = match (project.target_min, project.target_max) {
        (Some(l), Some(u)) => format!("{:.4} ~ {:.4} mm", l, u),
        (Some(l), None) => format!(">= {:.4} mm", l),
        (None, Some(u)) => format!("<= {:.4} mm", u),
        (None, None) => "未设定".to_string(),
    };
    let target_line = format!(
        "封闭环: {}   |   目标规格窗口: {}   |   MC 仿真: {} 次 (Seed={})",
        project.target_name, spec_str, project.mc_samples, project.mc_seed
    );
    let target_clipped = cv.clip_text(&target_line, 7.2, CONTENT_W - 6.0);
    cv.text(&target_clipped, MARGIN_X + 3.0, 31.0, 7.2, C_BRAND_DARK, Align::Left);
}

fn draw_section_title(cv: &mut PdfCanvas<'_>, x: f32, y: f32, title: &str) {
    cv.fill_rect(x, y - 2.9, 1.4, 3.4, C_BRAND);
    cv.text(title, x + 2.8, y, 8.6, C_BRAND_DARK, Align::Left);
}

fn draw_chain_diagram(
    cv: &mut PdfCanvas<'_>,
    project: &TolProject,
    report: &AnalysisReport,
    y_top: f32,
    height: f32,
) {
    draw_section_title(cv, MARGIN_X, y_top + 2.6, "1. 1D 尺寸链闭合环矢量示意图");

    // 右侧图例
    let leg_y = y_top + 2.3;
    let rx = MARGIN_X + CONTENT_W;
    cv.fill_rect(rx - 74.0, leg_y - 1.9, 3.2, 1.6, C_POS_BLUE);
    cv.text("增环 (+)", rx - 69.8, leg_y, 6.8, C_SUBTEXT, Align::Left);
    cv.fill_rect(rx - 52.0, leg_y - 1.9, 3.2, 1.6, C_NEG_AMBER);
    cv.text("减环 (-)", rx - 47.8, leg_y, 6.8, C_SUBTEXT, Align::Left);
    let close_c = if report.status == SpecStatus::Fail { C_FAIL } else { C_PASS };
    cv.fill_rect(rx - 30.0, leg_y - 1.9, 3.2, 1.6, close_c);
    cv.text("封闭环 (A0)", rx - 25.8, leg_y, 6.8, C_SUBTEXT, Align::Left);

    let box_y = y_top + 4.5;
    let box_h = height - 4.5;
    cv.fill_rounded_rect(MARGIN_X, box_y, CONTENT_W, box_h, 1.5, [1.0, 1.0, 1.0]);
    cv.stroke_rounded_rect(MARGIN_X, box_y, CONTENT_W, box_h, 1.5, C_BORDER, 0.25);

    let active: Vec<&tol_core::ChainDim> = project.dims.iter().filter(|d| d.enabled).collect();
    if active.is_empty() {
        cv.text(
            "暂无启用的组成环",
            MARGIN_X + CONTENT_W * 0.5,
            box_y + box_h * 0.5,
            8.5,
            C_MUTED,
            Align::Center,
        );
        return;
    }

    // 计算首尾相连的 1D 坐标点（起点为 0）
    let mut nodes: Vec<f64> = Vec::with_capacity(active.len() + 1);
    let mut cur = 0.0_f64;
    nodes.push(cur);
    for d in &active {
        cur += d.direction.sign() * d.nominal.abs();
        nodes.push(cur);
    }

    let min_x = nodes.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = nodes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max_x - min_x).max(1.0);

    let pad_l = 12.0;
    let pad_r = 12.0;
    let plot_x0 = MARGIN_X + pad_l;
    let plot_w = CONTENT_W - pad_l - pad_r;
    let map_x = |val: f64| -> f32 { plot_x0 + ((val - min_x) / span) as f32 * plot_w };

    // 基准中轴线
    let axis_y = box_y + box_h * 0.50;
    cv.set_dash(&[1.6, 1.2]);
    cv.line(MARGIN_X + 4.0, axis_y, MARGIN_X + CONTENT_W - 4.0, axis_y, C_BORDER, 0.22);
    cv.clear_dash();

    // 绘制各组成环箭头（增环在上方、减环在下方，按 y_level 错层防文字重叠）
    let mut pos_slot = 0_i32;
    let mut neg_slot = 0_i32;

    for (i, d) in active.iter().enumerate() {
        let x0 = map_x(nodes[i]);
        let x1 = map_x(nodes[i + 1]);
        let is_pos = d.direction == Direction::Positive;
        let color = if is_pos { C_POS_BLUE } else { C_NEG_AMBER };

        let slot = if d.y_level != 0 {
            d.y_level.clamp(-3, 3)
        } else if is_pos {
            pos_slot += 1;
            ((pos_slot - 1) % 2) + 1
        } else {
            neg_slot += 1;
            -(((neg_slot - 1) % 2) + 1)
        };

        let y_line = axis_y - (slot as f32) * 5.6;
        let y_clamped = y_line.clamp(box_y + 5.8, box_y + box_h - 6.8);

        // 竖向引出线（淡灰虚线）
        cv.set_dash(&[0.8, 0.8]);
        cv.line(x0, axis_y, x0, y_clamped, C_BORDER, 0.16);
        cv.line(x1, axis_y, x1, y_clamped, C_BORDER, 0.16);
        cv.clear_dash();

        // 箭头主线段（最小视觉长度保证极短环也可见）
        let (dx0, dx1) = if (x1 - x0).abs() < 3.0 {
            let mid = 0.5 * (x0 + x1);
            if is_pos { (mid - 1.8, mid + 1.8) } else { (mid + 1.8, mid - 1.8) }
        } else {
            (x0, x1)
        };

        cv.line(dx0, y_clamped, dx1, y_clamped, color, 0.45);
        cv.arrow_head_h(dx1, y_clamped, dx1 >= dx0, 1.9, 0.8, color);

        // 标注文字
        let (hi, lo) = d.ordered_devs();
        let lbl = format!("{} {:.2} ({:+.3}/{:+.3})", d.id, d.nominal, hi, lo);
        let mid_x = (0.5 * (dx0 + dx1)).clamp(MARGIN_X + 20.0, MARGIN_X + CONTENT_W - 20.0);
        let text_y = if y_clamped < axis_y { y_clamped - 1.3 } else { y_clamped + 3.1 };
        cv.text(&lbl, mid_x, text_y, 6.2, color, Align::Center);
    }

    // 封闭环 A0（从终点指向起点，位于中轴线上）
    let x_start = map_x(nodes[0]);
    let x_end = map_x(*nodes.last().unwrap_or(&0.0));
    let (cx0, cx1) = if (x_end - x_start).abs() < 6.0 {
        let mid = 0.5 * (x_start + x_end);
        (mid - 3.5, mid + 3.5)
    } else {
        (x_start.min(x_end), x_start.max(x_end))
    };
    cv.set_dash(&[1.4, 0.9]);
    cv.line(cx0, axis_y, cx1, axis_y, close_c, 0.65);
    cv.clear_dash();
    cv.arrow_head_h(cx0, axis_y, false, 1.9, 0.85, close_c);
    cv.arrow_head_h(cx1, axis_y, true, 1.9, 0.85, close_c);

    let a0_lbl = format!(
        "A0={:.3} [WC {:.3}~{:.3}]",
        report.wc.nominal, report.wc.min, report.wc.max
    );
    cv.fill_rounded_rect(
        MARGIN_X + CONTENT_W - 50.0,
        box_y + box_h - 6.0,
        48.0,
        4.8,
        1.0,
        C_BG_SOFT,
    );
    cv.text(
        &a0_lbl,
        MARGIN_X + CONTENT_W - 26.0,
        box_y + box_h - 2.6,
        6.4,
        close_c,
        Align::Center,
    );
}

fn draw_dims_table(
    cv: &mut PdfCanvas<'_>,
    project: &TolProject,
    report: &AnalysisReport,
    y_top: f32,
    max_height: f32,
) {
    draw_section_title(cv, MARGIN_X, y_top + 2.6, "2. 组成环参数明细与敏感度表");

    // 建立 dim_index -> variance_pct 映射
    let contrib_map: HashMap<usize, f64> = report
        .rss
        .contributions
        .iter()
        .map(|c| (c.dim_index, c.variance_pct))
        .collect();

    let tbl_y = y_top + 4.8;
    let header_h = 6.0;
    // 列宽总计 182 mm: ID(12), 名称与零件(48), 方向(10), 名义(18), 上偏差(17), 下偏差(17), 分布(22), 来源(22), 方差%(16)
    let cols: [(&str, f32, Align); 9] = [
        ("编号", 11.0, Align::Center),
        ("尺寸名称 / 所属零件", 49.0, Align::Left),
        ("方向", 10.0, Align::Center),
        ("名义(mm)", 18.0, Align::Right),
        ("上偏差", 17.0, Align::Right),
        ("下偏差", 17.0, Align::Right),
        ("分布假设", 22.0, Align::Center),
        ("公差来源", 22.0, Align::Center),
        ("方差贡献", 16.0, Align::Right),
    ];

    // 表头背景
    cv.fill_rect(MARGIN_X, tbl_y, CONTENT_W, header_h, C_BRAND_DARK);
    let mut cx = MARGIN_X;
    for &(title, w, align) in &cols {
        let tx = match align {
            Align::Left => cx + 1.8,
            Align::Center => cx + w * 0.5,
            Align::Right => cx + w - 1.8,
        };
        cv.text(title, tx, tbl_y + 4.1, 7.0, [1.0, 1.0, 1.0], align);
        cx += w;
    }

    let max_rows = project.dims.len().min(12);
    let avail_h = (max_height - 4.8 - header_h).max(12.0);
    let row_h = (avail_h / (max_rows.max(1) as f32)).clamp(4.4, 7.2);

    let mut ry = tbl_y + header_h;
    for (idx, dim) in project.dims.iter().take(max_rows).enumerate() {
        let bg = if idx % 2 == 1 { C_BG_STRIPE } else { [1.0, 1.0, 1.0] };
        cv.fill_rect(MARGIN_X, ry, CONTENT_W, row_h, bg);
        cv.line(MARGIN_X, ry + row_h, MARGIN_X + CONTENT_W, ry + row_h, C_BORDER, 0.14);

        let text_c = if dim.enabled { C_TEXT } else { C_MUTED };
        let base_y = ry + row_h * 0.68;

        let mut x = MARGIN_X;
        // 0: ID
        cv.text(&dim.id, x + cols[0].1 * 0.5, base_y, 7.0, text_c, Align::Center);
        x += cols[0].1;

        // 1: 名称 / 零件
        let desc = if dim.part_name.trim().is_empty() {
            dim.name.clone()
        } else {
            format!("{} ({})", dim.name, dim.part_name)
        };
        let desc_clipped = cv.clip_text(&desc, 6.8, cols[1].1 - 3.0);
        cv.text(&desc_clipped, x + 1.8, base_y, 6.8, text_c, Align::Left);
        x += cols[1].1;

        // 2: 方向
        let (dir_txt, dir_c) = match dim.direction {
            Direction::Positive => ("+ 增", C_POS_BLUE),
            Direction::Negative => ("- 减", C_NEG_AMBER),
        };
        cv.text(
            dir_txt,
            x + cols[2].1 * 0.5,
            base_y,
            6.8,
            if dim.enabled { dir_c } else { C_MUTED },
            Align::Center,
        );
        x += cols[2].1;

        // 3: 名义
        cv.text(
            &format!("{:.3}", dim.nominal),
            x + cols[3].1 - 1.8,
            base_y,
            6.9,
            text_c,
            Align::Right,
        );
        x += cols[3].1;

        // 4 & 5: 上/下偏差
        let (hi, lo) = dim.ordered_devs();
        cv.text(
            &format!("{:+.4}", hi),
            x + cols[4].1 - 1.8,
            base_y,
            6.8,
            text_c,
            Align::Right,
        );
        x += cols[4].1;
        cv.text(
            &format!("{:+.4}", lo),
            x + cols[5].1 - 1.8,
            base_y,
            6.8,
            text_c,
            Align::Right,
        );
        x += cols[5].1;

        // 6: 分布
        let dist_lbl = cv.clip_text(&dim.distribution.label_zh(), 6.5, cols[6].1 - 2.0);
        cv.text(&dist_lbl, x + cols[6].1 * 0.5, base_y, 6.5, C_SUBTEXT, Align::Center);
        x += cols[6].1;

        // 7: 来源
        let src_lbl = cv.clip_text(&dim.source_tag, 6.5, cols[7].1 - 2.0);
        cv.text(&src_lbl, x + cols[7].1 * 0.5, base_y, 6.5, C_SUBTEXT, Align::Center);
        x += cols[7].1;

        // 8: 方差贡献 %
        let pct_str = if dim.enabled {
            format!("{:.1}%", contrib_map.get(&idx).copied().unwrap_or(0.0))
        } else {
            "停用".to_string()
        };
        let pct_val = contrib_map.get(&idx).copied().unwrap_or(0.0);
        let pct_c = if !dim.enabled {
            C_MUTED
        } else if pct_val >= 35.0 {
            C_FAIL
        } else {
            C_BRAND_DARK
        };
        cv.text(&pct_str, x + cols[8].1 - 1.8, base_y, 7.0, pct_c, Align::Right);

        ry += row_h;
    }

    // 表格外框
    cv.stroke_rect(MARGIN_X, tbl_y, CONTENT_W, ry - tbl_y, C_BORDER, 0.25);

    if project.dims.len() > max_rows {
        cv.text(
            &format!("* 注：工程共 {} 个环，表内显示前 {} 环（完整明细见 CSV/Markdown）", project.dims.len(), max_rows),
            MARGIN_X,
            ry + 3.0,
            6.2,
            C_SUBTEXT,
            Align::Left,
        );
    }
}

fn draw_summary_cards(
    cv: &mut PdfCanvas<'_>,
    project: &TolProject,
    report: &AnalysisReport,
    y_top: f32,
    height: f32,
) {
    draw_section_title(cv, MARGIN_X, y_top + 2.6, "3. 三合一求解结果对比（WC vs RSS vs 蒙特卡洛）");

    let cy = y_top + 4.8;
    let ch = height - 4.8;
    let gap = 4.0;
    let cw = (CONTENT_W - 2.0 * gap) / 3.0;

    // 卡片 1：极值法 WC
    let x1 = MARGIN_X;
    draw_kpi_card(
        cv,
        x1,
        cy,
        cw,
        ch,
        "极值法 (Worst-Case)",
        C_POS_BLUE,
        &[
            ("封闭环名义 / 均值", format!("{:.4} / {:.4} mm", report.wc.nominal, report.wc.mean)),
            ("极值极限 [Min, Max]", format!("[{:.4}, {:.4}] mm", report.wc.min, report.wc.max)),
            ("极值总公差带 T", format!("{:.4} mm (±{:.4})", report.wc.tolerance, report.wc.tolerance * 0.5)),
            (
                "100% 互换判定",
                match report.wc.spec_ok {
                    Some(true) => "全部满足规格窗口".to_string(),
                    Some(false) => "存在极值超差风险".to_string(),
                    None => "未设定规格窗口".to_string(),
                },
            ),
        ],
    );

    // 卡片 2：概率法 RSS & Modified RSS
    let x2 = x1 + cw + gap;
    draw_kpi_card(
        cv,
        x2,
        cy,
        cw,
        ch,
        &format!("概率法 (RSS / k={:.2})", report.rss.rss_k),
        C_BRAND,
        &[
            ("合成均值 / 标准差 σ", format!("{:.4} / {:.5} mm", report.rss.mean, report.rss.sigma)),
            ("RSS ±3σ 区间", format!("[{:.4}, {:.4}] mm", report.rss.rss_min, report.rss.rss_max)),
            ("修正 k×RSS 区间", format!("[{:.4}, {:.4}] mm", report.rss.modified_min, report.rss.modified_max)),
            (
                "理论良率 / PPM",
                format!("{:.3}%  ({:.0} PPM)", report.rss.yield_pct, report.rss.ppm_total),
            ),
        ],
    );

    // 卡片 3：蒙特卡洛仿真
    let x3 = x2 + cw + gap;
    let cp_str = report
        .mc
        .cp
        .map(|v| format!("{:.2}", v))
        .unwrap_or_else(|| "-".to_string());
    let cpk_str = report
        .mc
        .cpk
        .map(|v| format!("{:.2}", v))
        .unwrap_or_else(|| "-".to_string());
    draw_kpi_card(
        cv,
        x3,
        cy,
        cw,
        ch,
        &format!("蒙特卡洛 ({} 次)", project.mc_samples),
        if report.status == SpecStatus::Fail { C_FAIL } else { C_PASS },
        &[
            ("样本均值 / 样本 σ", format!("{:.4} / {:.5} mm", report.mc.mean, report.mc.sigma)),
            ("0.135%~99.865% 分位", format!("[{:.4}, {:.4}] mm", report.mc.p0135, report.mc.p99865)),
            ("过程能力 Cp / Cpk", format!("Cp = {}  |  Cpk = {}", cp_str, cpk_str)),
            (
                "实测良率 / 不良 PPM",
                format!("{:.3}%  ({:.0} PPM)", report.mc.yield_pct, report.mc.ppm_total),
            ),
        ],
    );
}

fn draw_kpi_card(
    cv: &mut PdfCanvas<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    accent: [f32; 3],
    rows: &[(&str, String)],
) {
    cv.fill_rounded_rect(x, y, w, h, 1.6, C_BG_SOFT);
    cv.stroke_rounded_rect(x, y, w, h, 1.6, C_BORDER, 0.24);
    cv.fill_rect(x, y, w, 1.2, accent);
    cv.text(title, x + 2.6, y + 5.2, 7.6, accent, Align::Left);
    cv.line(x + 2.0, y + 6.8, x + w - 2.0, y + 6.8, C_BORDER, 0.16);

    let mut ry = y + 11.0;
    let step = (h - 9.0) / (rows.len().max(1) as f32);
    for (k, v) in rows {
        cv.text(k, x + 2.6, ry, 6.4, C_SUBTEXT, Align::Left);
        cv.text(v, x + w - 2.4, ry, 6.6, C_TEXT, Align::Right);
        ry += step;
    }
}

fn draw_histogram_chart(
    cv: &mut PdfCanvas<'_>,
    project: &TolProject,
    report: &AnalysisReport,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    draw_section_title(cv, x, y + 2.6, "4. 蒙特卡洛分布直方图与规格窗");

    let box_y = y + 4.8;
    let box_h = h - 4.8;
    cv.fill_rounded_rect(x, box_y, w, box_h, 1.5, [1.0, 1.0, 1.0]);
    cv.stroke_rounded_rect(x, box_y, w, box_h, 1.5, C_BORDER, 0.24);

    let px0 = x + 6.0;
    let py0 = box_y + 7.5;
    let pw = w - 10.0;
    let ph = box_h - 17.5;

    // 计算统一横轴范围（囊括直方图与 LSL/USL）
    let mut x_min = report.mc.hist_min;
    let mut x_max = report.mc.hist_max;
    if let Some(l) = project.target_min {
        x_min = x_min.min(l);
    }
    if let Some(u) = project.target_max {
        x_max = x_max.max(u);
    }
    let pad = ((x_max - x_min) * 0.06).max(1e-4);
    x_min -= pad;
    x_max += pad;
    let x_span = (x_max - x_min).max(1e-9);

    let max_density = report
        .mc
        .bins
        .iter()
        .map(|b| b.density)
        .chain(report.mc.gaussian_curve.iter().map(|p| p[1]))
        .fold(0.0_f64, f64::max)
        .max(1e-9);

    let to_x = |v: f64| -> f32 { px0 + ((v - x_min) / x_span) as f32 * pw };
    let to_y = |d: f64| -> f32 { py0 + ph - ((d / (max_density * 1.10)) as f32).clamp(0.0, 1.0) * ph };

    // 水平参考网格线
    for gi in 0..=3 {
        let gy = py0 + (gi as f32 / 3.0) * ph;
        cv.line(px0, gy, px0 + pw, gy, C_BG_STRIPE, 0.18);
    }

    // 直方图柱条（规格内青蓝，超限猩红）
    for b in &report.mc.bins {
        if b.count == 0 {
            continue;
        }
        let bx0 = to_x(b.x_start);
        let bx1 = to_x(b.x_end);
        let bw = (bx1 - bx0 - 0.12).max(0.25);
        let by = to_y(b.density);
        let bh = (py0 + ph - by).max(0.1);
        let out_low = project.target_min.map(|l| b.x_mid < l).unwrap_or(false);
        let out_high = project.target_max.map(|u| b.x_mid > u).unwrap_or(false);
        let bar_c = if out_low || out_high {
            [0.937, 0.267, 0.267]
        } else {
            [0.125, 0.659, 0.620]
        };
        cv.fill_rect(bx0, by, bw, bh, bar_c);
    }

    // 叠加拟合高斯曲线
    if report.mc.gaussian_curve.len() >= 2 {
        let pts: Vec<[f32; 2]> = report
            .mc
            .gaussian_curve
            .iter()
            .map(|p| [to_x(p[0]), to_y(p[1])])
            .collect();
        cv.polyline(&pts, C_BRAND_DARK, 0.42);
    }

    // 均值绿色虚线
    let mx = to_x(report.mc.mean);
    cv.set_dash(&[1.2, 1.0]);
    cv.line(mx, py0, mx, py0 + ph, C_PASS, 0.30);

    // LSL / USL 猩红虚线
    if let Some(l) = project.target_min {
        let lx = to_x(l);
        cv.line(lx, py0, lx, py0 + ph, C_FAIL, 0.38);
        cv.text(&format!("LSL {:.3}", l), lx, py0 - 1.4, 5.8, C_FAIL, Align::Center);
    }
    if let Some(u) = project.target_max {
        let ux = to_x(u);
        cv.line(ux, py0, ux, py0 + ph, C_FAIL, 0.38);
        cv.text(&format!("USL {:.3}", u), ux, py0 - 1.4, 5.8, C_FAIL, Align::Center);
    }
    cv.clear_dash();

    // 底部 X 轴基线与 5 个刻度标签
    cv.line(px0, py0 + ph, px0 + pw, py0 + ph, C_SUBTEXT, 0.25);
    for ti in 0..=4 {
        let frac = ti as f64 / 4.0;
        let val = x_min + frac * x_span;
        let tx = px0 + (frac as f32) * pw;
        cv.line(tx, py0 + ph, tx, py0 + ph + 1.2, C_SUBTEXT, 0.20);
        cv.text(&format!("{:.3}", val), tx, py0 + ph + 4.4, 6.0, C_SUBTEXT, Align::Center);
    }
    cv.text(
        &format!("均值 μ={:.4}  |  σ={:.5}  |  单位: mm", report.mc.mean, report.mc.sigma),
        x + w * 0.5,
        box_y + box_h - 1.8,
        6.1,
        C_BRAND_DARK,
        Align::Center,
    );
}

fn draw_tornado_chart(
    cv: &mut PdfCanvas<'_>,
    report: &AnalysisReport,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    draw_section_title(cv, x, y + 2.6, "5. 方差贡献度排行（龙卷风图）");

    let box_y = y + 4.8;
    let box_h = h - 4.8;
    cv.fill_rounded_rect(x, box_y, w, box_h, 1.5, [1.0, 1.0, 1.0]);
    cv.stroke_rounded_rect(x, box_y, w, box_h, 1.5, C_BORDER, 0.24);

    if report.rss.contributions.is_empty() {
        cv.text(
            "无有效方差数据",
            x + w * 0.5,
            box_y + box_h * 0.5,
            8.0,
            C_MUTED,
            Align::Center,
        );
        return;
    }

    let items: Vec<_> = report.rss.contributions.iter().take(8).collect();
    let max_pct = items
        .iter()
        .map(|c| c.variance_pct)
        .fold(1.0_f64, f64::max);

    let pad_t = 6.0;
    let pad_b = 7.0;
    let avail_h = (box_h - pad_t - pad_b).max(12.0);
    let step = avail_h / (items.len().max(1) as f32);
    let bar_h = (step * 0.44).clamp(2.4, 5.2);

    let bar_x0 = x + 4.0;
    let bar_max_w = w - 18.0;

    for (i, item) in items.iter().enumerate() {
        let row_y = box_y + pad_t + (i as f32) * step;
        let label = cv.clip_text(&format!("{} {}", item.dim_id, item.dim_name), 6.4, w - 22.0);
        cv.text(&label, bar_x0, row_y + 2.2, 6.4, C_TEXT, Align::Left);

        let bar_y = row_y + 3.2;
        // 轨道底槽
        cv.fill_rounded_rect(bar_x0, bar_y, bar_max_w, bar_h, 0.8, C_BG_STRIPE);
        let fill_w = ((item.variance_pct / max_pct) as f32 * bar_max_w).max(0.8);
        let fill_c = if item.variance_pct >= 40.0 {
            C_FAIL
        } else if item.variance_pct >= 18.0 {
            C_NEG_AMBER
        } else {
            C_BRAND
        };
        cv.fill_rounded_rect(bar_x0, bar_y, fill_w, bar_h, 0.8, fill_c);

        cv.text(
            &format!("{:.1}%", item.variance_pct),
            x + w - 3.2,
            bar_y + bar_h * 0.78,
            6.6,
            fill_c,
            Align::Right,
        );
    }

    cv.text(
        "提示：优先收紧排名前列的高贡献环以低成本提升 Cpk",
        x + w * 0.5,
        box_y + box_h - 1.8,
        5.9,
        C_SUBTEXT,
        Align::Center,
    );
}

fn draw_footer(cv: &mut PdfCanvas<'_>, y_top: f32) {
    cv.line(MARGIN_X, y_top, MARGIN_X + CONTENT_W, y_top, C_BORDER, 0.25);

    let box_y = y_top + 2.5;
    let box_h = 8.5;
    let labels = ["设计 (Design):", "校对 (Check):", "审核 (Approve):", "日期 (Date):"];
    let cell_w = CONTENT_W / (labels.len() as f32);
    for (i, &lbl) in labels.iter().enumerate() {
        let cx = MARGIN_X + (i as f32) * cell_w;
        cv.stroke_rect(cx, box_y, cell_w, box_h, C_BORDER, 0.2);
        cv.text(lbl, cx + 2.0, box_y + 3.5, 6.4, C_SUBTEXT, Align::Left);
    }

    cv.text(
        "Generated by ZenTol v0.1.0  ·  100% Offline Tolerance Stack-up Engine (Apache-2.0)",
        MARGIN_X + CONTENT_W,
        box_y + box_h + 4.0,
        6.2,
        C_MUTED,
        Align::Right,
    );
}
