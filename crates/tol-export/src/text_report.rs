//! Markdown 工程计算书与 Excel 友好型 CSV（UTF-8 BOM）导出。

use std::collections::HashMap;
use std::path::Path;

use tol_core::{AnalysisReport, Direction, SpecStatus, TolProject};

use crate::pdf::ExportError;

/// 生成结构化 Markdown 工程计算书
pub fn export_markdown(project: &TolProject, report: &AnalysisReport) -> String {
    let mut md = String::with_capacity(4096);

    let status_text = match report.status {
        SpecStatus::Pass => "PASS（极值法 100% 满足规格窗口）",
        SpecStatus::StatisticalPass => "STAT PASS（极值超差，统计能力与良率达标）",
        SpecStatus::Fail => "FAIL（存在显著超差风险，建议收紧关键组成环）",
        SpecStatus::NoSpec => "INFO（未设定封闭环规格上下限）",
    };

    let spec_window = match (project.target_min, project.target_max) {
        (Some(l), Some(u)) => format!("{:.4} ~ {:.4} mm", l, u),
        (Some(l), None) => format!(">= {:.4} mm", l),
        (None, Some(u)) => format!("<= {:.4} mm", u),
        (None, None) => "未设定".to_string(),
    };

    md.push_str(&format!("# ZenTol 1D 尺寸链公差分析计算书 — {}\n\n", project.name));
    md.push_str(&format!("> **判定结论**：{}\n\n", status_text));

    md.push_str("## 1. 工程基本信息\n\n");
    md.push_str("| 项目属性 | 内容 |\n|---|---|\n");
    md.push_str(&format!("| 工程名称 | {} |\n", project.name));
    md.push_str(&format!("| 图号 / 版本 | {} ({}) |\n", project.drawing_no, project.revision));
    md.push_str(&format!("| 设计 / 日期 | {} / {} |\n", project.author, project.date));
    md.push_str(&format!("| 封闭环名称 | {} |\n", project.target_name));
    md.push_str(&format!("| 目标规格窗口 | {} |\n", spec_window));
    md.push_str(&format!(
        "| 求解配置 | RSS 修正系数 k = {:.2} · 蒙特卡洛 {} 次 (Seed = {}, 耗时 {:.1} ms) |\n\n",
        report.rss.rss_k, project.mc_samples, project.mc_seed, report.mc.elapsed_ms
    ));
    if !project.notes.trim().is_empty() {
        md.push_str(&format!("**工程备注**：{}\n\n", project.notes.trim()));
    }

    md.push_str("## 2. 三合一求解汇总对比\n\n");
    md.push_str("| 分析方法 | 均值 (mm) | 标准差 σ (mm) | 下限 (mm) | 上限 (mm) | Cp / Cpk | 预估良率 | 不良率 (PPM) |\n");
    md.push_str("|---|---:|---:|---:|---:|---:|---:|---:|\n");

    md.push_str(&format!(
        "| 极值法 (WC) | {:.4} | - | {:.4} | {:.4} | - | {} | - |\n",
        report.wc.mean,
        report.wc.min,
        report.wc.max,
        match report.wc.spec_ok {
            Some(true) => "100.000%",
            Some(false) => "超差",
            None => "-",
        }
    ));

    let rss_cp_cpk = format!(
        "{} / {}",
        report.rss.cp.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "-".into()),
        report.rss.cpk.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "-".into()),
    );
    md.push_str(&format!(
        "| 概率法 (RSS ±3σ) | {:.4} | {:.5} | {:.4} | {:.4} | {} | {:.3}% | {:.1} |\n",
        report.rss.mean,
        report.rss.sigma,
        report.rss.rss_min,
        report.rss.rss_max,
        rss_cp_cpk,
        report.rss.yield_pct,
        report.rss.ppm_total
    ));

    md.push_str(&format!(
        "| 修正 RSS (k={:.2}) | {:.4} | {:.5} | {:.4} | {:.4} | - | - | - |\n",
        report.rss.rss_k,
        report.rss.mean,
        report.rss.sigma,
        report.rss.modified_min,
        report.rss.modified_max
    ));

    let mc_cp_cpk = format!(
        "{} / {}",
        report.mc.cp.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "-".into()),
        report.mc.cpk.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "-".into()),
    );
    md.push_str(&format!(
        "| 蒙特卡洛 (MC {} 次) | {:.4} | {:.5} | {:.4} (0.135%) | {:.4} (99.865%) | {} | {:.3}% | {:.1} |\n\n",
        report.mc.samples_count,
        report.mc.mean,
        report.mc.sigma,
        report.mc.p0135,
        report.mc.p99865,
        mc_cp_cpk,
        report.mc.yield_pct,
        report.mc.ppm_total
    ));

    let contrib_map: HashMap<usize, f64> = report
        .rss
        .contributions
        .iter()
        .map(|c| (c.dim_index, c.variance_pct))
        .collect();

    md.push_str("## 3. 组成环参数明细\n\n");
    md.push_str("| 编号 | 名称 | 所属零件 | 方向 | 名义 (mm) | 上偏差 (mm) | 下偏差 (mm) | 分布 | 来源 | 方差贡献 |\n");
    md.push_str("|---|---|---|:---:|---:|---:|---:|---|---|---:|\n");
    for (idx, d) in project.dims.iter().enumerate() {
        let dir = match d.direction {
            Direction::Positive => "+ 增环",
            Direction::Negative => "- 减环",
        };
        let (hi, lo) = d.ordered_devs();
        let pct = if d.enabled {
            format!("{:.2}%", contrib_map.get(&idx).copied().unwrap_or(0.0))
        } else {
            "已停用".to_string()
        };
        md.push_str(&format!(
            "| {} | {} | {} | {} | {:.4} | {:+.4} | {:+.4} | {} | {} | {} |\n",
            d.id,
            d.name,
            d.part_name,
            dir,
            d.nominal,
            hi,
            lo,
            d.distribution.label_zh(),
            d.source_tag,
            pct
        ));
    }

    md.push_str("\n## 4. 方差敏感度贡献排行（优化优先级）\n\n");
    for (rank, c) in report.rss.contributions.iter().enumerate() {
        md.push_str(&format!(
            "{}. **{} {}** — 方差贡献 **{:.2}%**（极值公差占比 {:.1}%，T = {:.4} mm，σ = {:.5} mm）\n",
            rank + 1,
            c.dim_id,
            c.dim_name,
            c.variance_pct,
            c.wc_pct,
            c.tolerance,
            c.sigma
        ));
    }

    md.push_str("\n---\n*Generated by ZenTol v0.1.0 (100% Offline Tolerance Stack-up Analyzer)*\n");
    md
}

/// 生成带 UTF-8 BOM 的 CSV 明细表（Windows Excel 双击直接无乱码打开）
pub fn export_csv(project: &TolProject, report: &AnalysisReport) -> String {
    let mut csv = String::with_capacity(2048);
    // UTF-8 BOM
    csv.push('\u{FEFF}');
    csv.push_str("编号,名称,所属零件,启用,方向,名义(mm),上偏差(mm),下偏差(mm),公差带T(mm),标准差σ(mm),分布假设,公差来源,方差贡献(%)\n");

    let contrib_map: HashMap<usize, f64> = report
        .rss
        .contributions
        .iter()
        .map(|c| (c.dim_index, c.variance_pct))
        .collect();

    for (idx, d) in project.dims.iter().enumerate() {
        let (hi, lo) = d.ordered_devs();
        let dir = match d.direction {
            Direction::Positive => "+",
            Direction::Negative => "-",
        };
        let pct = if d.enabled {
            format!("{:.2}", contrib_map.get(&idx).copied().unwrap_or(0.0))
        } else {
            "0.00".to_string()
        };
        csv.push_str(&format!(
            "{},{},{},{},{},{:.4},{:+.4},{:+.4},{:.4},{:.6},{},{},{}\n",
            csv_escape(&d.id),
            csv_escape(&d.name),
            csv_escape(&d.part_name),
            if d.enabled { "Y" } else { "N" },
            dir,
            d.nominal,
            hi,
            lo,
            d.tolerance(),
            d.sigma(),
            csv_escape(&d.distribution.label_zh()),
            csv_escape(&d.source_tag),
            pct
        ));
    }

    csv.push_str("\n汇总指标,均值(mm),标准差σ(mm),下限(mm),上限(mm),Cp,Cpk,良率(%),PPM\n");
    csv.push_str(&format!(
        "极值法(WC),{:.4},,{:.4},{:.4},,,,\n",
        report.wc.mean, report.wc.min, report.wc.max
    ));
    csv.push_str(&format!(
        "概率法(RSS ±3σ),{:.4},{:.6},{:.4},{:.4},{},{},{:.4},{:.2}\n",
        report.rss.mean,
        report.rss.sigma,
        report.rss.rss_min,
        report.rss.rss_max,
        report.rss.cp.map(|v| format!("{:.3}", v)).unwrap_or_default(),
        report.rss.cpk.map(|v| format!("{:.3}", v)).unwrap_or_default(),
        report.rss.yield_pct,
        report.rss.ppm_total
    ));
    csv.push_str(&format!(
        "蒙特卡洛(MC {}次),{:.4},{:.6},{:.4},{:.4},{},{},{:.4},{:.2}\n",
        report.mc.samples_count,
        report.mc.mean,
        report.mc.sigma,
        report.mc.p0135,
        report.mc.p99865,
        report.mc.cp.map(|v| format!("{:.3}", v)).unwrap_or_default(),
        report.mc.cpk.map(|v| format!("{:.3}", v)).unwrap_or_default(),
        report.mc.yield_pct,
        report.mc.ppm_total
    ));
    csv
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn write_markdown_file(
    path: &Path,
    project: &TolProject,
    report: &AnalysisReport,
) -> Result<(), ExportError> {
    let md = export_markdown(project, report);
    std::fs::write(path, md.as_bytes()).map_err(|e| ExportError::IoError(e.to_string()))
}

pub fn write_csv_file(
    path: &Path,
    project: &TolProject,
    report: &AnalysisReport,
) -> Result<(), ExportError> {
    let csv = export_csv(project, report);
    std::fs::write(path, csv.as_bytes()).map_err(|e| ExportError::IoError(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tol_core::{TemplateKind, analyze_project, create_template_project};

    #[test]
    fn test_export_pdf_markdown_csv() {
        for kind in TemplateKind::ALL {
            let mut proj = create_template_project(kind);
            proj.mc_samples = 50_000;
            let report = analyze_project(&proj);

            // 1. 矢量 PDF 导出至文件验证
            let pdf_path = std::env::temp_dir().join(format!("zentol_test_{:?}.pdf", kind));
            crate::pdf::export_pdf(&pdf_path, &proj, &report, None).unwrap();
            let pdf_bytes = std::fs::read(&pdf_path).unwrap();
            let _ = std::fs::remove_file(&pdf_path);
            assert!(pdf_bytes.starts_with(b"%PDF-"), "PDF header invalid");
            assert!(
                pdf_bytes.len() > 2_000,
                "PDF size unexpectedly small: {} bytes",
                pdf_bytes.len()
            );

            // 2. Markdown 与 CSV 完整性验证
            let md = export_markdown(&proj, &report);
            assert!(md.contains(&proj.name));
            assert!(md.contains("蒙特卡洛"));

            let csv = export_csv(&proj, &report);
            assert!(csv.starts_with('\u{FEFF}'));
            assert!(csv.contains("蒙特卡洛"));
        }
    }
}
