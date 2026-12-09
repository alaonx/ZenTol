//! 三合一高速 1D 尺寸链求解器：极值法 (WC) + 概率法 (RSS / Modified RSS) + 百万次零依赖蒙特卡洛仿真。

use std::time::Instant;

use crate::model::{Distribution, TolProject};

/// 总体规格符合性状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecStatus {
    /// 未设置任何规格上下限
    NoSpec,
    /// 极值法 100% 满足规格窗口
    Pass,
    /// 极值法超差，但概率法/蒙特卡洛满足工程统计目标（Cpk >= 1.33 且良率 >= 99.73%）
    StatisticalPass,
    /// 存在显著超差风险（需要收紧高贡献环或调整名义中值）
    Fail,
}

/// 极值法（Worst-Case）结果
#[derive(Debug, Clone)]
pub struct WorstCaseResult {
    pub nominal: f64,
    pub mean: f64,
    pub min: f64,
    pub max: f64,
    pub tolerance: f64,
    pub spec_ok: Option<bool>,
}

/// 单个组成环对封闭环的敏感度与方差贡献项（按方差贡献降序排列）
#[derive(Debug, Clone)]
pub struct ContributionItem {
    pub dim_index: usize,
    pub dim_id: String,
    pub dim_name: String,
    pub tolerance: f64,
    pub sigma: f64,
    pub variance: f64,
    /// 方差贡献占比（0..=100%，所有有效环之和精确为 100%）
    pub variance_pct: f64,
    /// 极值公差带宽占比（0..=100%）
    pub wc_pct: f64,
}

/// 概率法（RSS & Modified RSS）结果
#[derive(Debug, Clone)]
pub struct RssResult {
    pub mean: f64,
    pub sigma: f64,
    pub three_sigma: f64,
    pub rss_min: f64,
    pub rss_max: f64,
    pub rss_k: f64,
    pub modified_half_tol: f64,
    pub modified_min: f64,
    pub modified_max: f64,
    pub cp: Option<f64>,
    pub cpk: Option<f64>,
    pub ppm_low: f64,
    pub ppm_high: f64,
    pub ppm_total: f64,
    pub yield_pct: f64,
    pub contributions: Vec<ContributionItem>,
}

/// 直方图单个分箱
#[derive(Debug, Clone)]
pub struct HistogramBin {
    pub x_start: f64,
    pub x_end: f64,
    pub x_mid: f64,
    pub count: u64,
    /// 概率密度值（与高斯 PDF 曲线同量纲，可直接叠加绘图）
    pub density: f64,
}

/// 蒙特卡洛仿真结果
#[derive(Debug, Clone)]
pub struct MonteCarloResult {
    pub samples_count: usize,
    pub elapsed_ms: f64,
    pub mean: f64,
    pub sigma: f64,
    pub min: f64,
    pub max: f64,
    /// 0.135% 分位数（对应正态 -3σ）
    pub p0135: f64,
    /// 50% 中位数
    pub p50: f64,
    /// 99.865% 分位数（对应正态 +3σ）
    pub p99865: f64,
    pub fail_low_count: u64,
    pub fail_high_count: u64,
    pub ppm_low: f64,
    pub ppm_high: f64,
    pub ppm_total: f64,
    pub yield_pct: f64,
    pub cp: Option<f64>,
    pub cpk: Option<f64>,
    pub hist_min: f64,
    pub hist_max: f64,
    pub bin_width: f64,
    pub bins: Vec<HistogramBin>,
    /// 平滑拟合高斯概率密度曲线点集 `[x, pdf(x)]`
    pub gaussian_curve: Vec<[f64; 2]>,
}

/// 综合公差分析报告
#[derive(Debug, Clone)]
pub struct AnalysisReport {
    pub active_dim_count: usize,
    pub wc: WorstCaseResult,
    pub rss: RssResult,
    pub mc: MonteCarloResult,
    pub status: SpecStatus,
}

/// 完整求解 1D 尺寸链工程（WC + RSS + 蒙特卡洛）
pub fn analyze_project(project: &TolProject) -> AnalysisReport {
    let active: Vec<(usize, &crate::model::ChainDim)> = project
        .dims
        .iter()
        .enumerate()
        .filter(|(_, d)| d.enabled)
        .collect();

    // 1. 极值法 (WC)
    let mut wc_nominal = 0.0_f64;
    let mut wc_mean = 0.0_f64;
    let mut wc_max = 0.0_f64;
    let mut wc_min = 0.0_f64;
    let mut total_tol = 0.0_f64;
    let mut total_var = 0.0_f64;

    for &(_, dim) in &active {
        let s = dim.direction.sign();
        wc_nominal += s * dim.nominal;
        wc_mean += s * dim.mean();
        let (hi, lo) = dim.ordered_devs();
        if s > 0.0 {
            wc_max += dim.nominal + hi;
            wc_min += dim.nominal + lo;
        } else {
            wc_max -= dim.nominal + lo;
            wc_min -= dim.nominal + hi;
        }
        total_tol += dim.tolerance();
        total_var += dim.variance();
    }

    let wc_tol = (wc_max - wc_min).max(0.0);
    let wc_spec_ok = check_spec_bounds(wc_min, wc_max, project.target_min, project.target_max);
    let wc = WorstCaseResult {
        nominal: wc_nominal,
        mean: wc_mean,
        min: wc_min,
        max: wc_max,
        tolerance: wc_tol,
        spec_ok: wc_spec_ok,
    };

    // 2. 概率法 (RSS & Modified RSS)
    let rss_sigma = total_var.sqrt();
    let three_sigma = 3.0 * rss_sigma;
    let rss_k = project.rss_k.clamp(0.5, 3.0);
    let modified_half_tol = rss_k * three_sigma;

    let (rss_cp, rss_cpk) = compute_cp_cpk(wc_mean, rss_sigma, project.target_min, project.target_max);
    let (rss_ppm_low, rss_ppm_high) =
        compute_normal_ppm(wc_mean, rss_sigma, project.target_min, project.target_max);
    let rss_ppm_total = (rss_ppm_low + rss_ppm_high).min(1_000_000.0);
    let rss_yield = (100.0 - rss_ppm_total / 10_000.0).clamp(0.0, 100.0);

    let mut contributions: Vec<ContributionItem> = active
        .iter()
        .map(|&(idx, dim)| {
            let tol = dim.tolerance();
            let sigma = dim.sigma();
            let var = sigma * sigma;
            let var_pct = if total_var > 1e-24 {
                (var / total_var) * 100.0
            } else if !active.is_empty() {
                100.0 / (active.len() as f64)
            } else {
                0.0
            };
            let wc_pct = if total_tol > 1e-24 {
                (tol / total_tol) * 100.0
            } else {
                0.0
            };
            ContributionItem {
                dim_index: idx,
                dim_id: dim.id.clone(),
                dim_name: dim.name.clone(),
                tolerance: tol,
                sigma,
                variance: var,
                variance_pct: var_pct,
                wc_pct,
            }
        })
        .collect();
    contributions.sort_by(|a, b| {
        b.variance_pct
            .partial_cmp(&a.variance_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let rss = RssResult {
        mean: wc_mean,
        sigma: rss_sigma,
        three_sigma,
        rss_min: wc_mean - three_sigma,
        rss_max: wc_mean + three_sigma,
        rss_k,
        modified_half_tol,
        modified_min: wc_mean - modified_half_tol,
        modified_max: wc_mean + modified_half_tol,
        cp: rss_cp,
        cpk: rss_cpk,
        ppm_low: rss_ppm_low,
        ppm_high: rss_ppm_high,
        ppm_total: rss_ppm_total,
        yield_pct: rss_yield,
        contributions,
    };

    // 3. 百万级高速蒙特卡洛仿真
    let mc = run_monte_carlo(project, &active, wc_mean);

    // 4. 综合判定结论
    let status = match (project.target_min, project.target_max) {
        (None, None) => SpecStatus::NoSpec,
        _ => {
            if wc.spec_ok == Some(true) {
                SpecStatus::Pass
            } else {
                let cpk_ok = mc.cpk.or(rss.cpk).map(|v| v >= 1.33).unwrap_or(false);
                if cpk_ok && mc.yield_pct >= 99.73 {
                    SpecStatus::StatisticalPass
                } else {
                    SpecStatus::Fail
                }
            }
        }
    };

    AnalysisReport {
        active_dim_count: active.len(),
        wc,
        rss,
        mc,
        status,
    }
}

fn check_spec_bounds(min: f64, max: f64, lsl: Option<f64>, usl: Option<f64>) -> Option<bool> {
    if lsl.is_none() && usl.is_none() {
        return None;
    }
    let low_ok = lsl.map(|l| min >= l - 1e-12).unwrap_or(true);
    let high_ok = usl.map(|u| max <= u + 1e-12).unwrap_or(true);
    Some(low_ok && high_ok)
}

fn compute_cp_cpk(
    mean: f64,
    sigma: f64,
    lsl: Option<f64>,
    usl: Option<f64>,
) -> (Option<f64>, Option<f64>) {
    if sigma <= 1e-15 {
        return (None, None);
    }
    let cp = match (lsl, usl) {
        (Some(l), Some(u)) if u > l => Some((u - l) / (6.0 * sigma)),
        _ => None,
    };
    let cpk = match (lsl, usl) {
        (Some(l), Some(u)) if u > l => {
            let cpu = (u - mean) / (3.0 * sigma);
            let cpl = (mean - l) / (3.0 * sigma);
            Some(cpu.min(cpl))
        }
        (Some(l), None) => Some((mean - l) / (3.0 * sigma)),
        (None, Some(u)) => Some((u - mean) / (3.0 * sigma)),
        _ => None,
    };
    (cp, cpk)
}

fn compute_normal_ppm(
    mean: f64,
    sigma: f64,
    lsl: Option<f64>,
    usl: Option<f64>,
) -> (f64, f64) {
    let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
    let ppm_low = match lsl {
        None => 0.0,
        Some(l) => {
            if sigma <= 1e-15 {
                if mean < l { 1_000_000.0 } else { 0.0 }
            } else {
                let z = (l - mean) / sigma;
                // P(X < l) = 0.5 * erfc(-z / sqrt(2))
                0.5 * erfc_approx(-z * inv_sqrt2) * 1_000_000.0
            }
        }
    };
    let ppm_high = match usl {
        None => 0.0,
        Some(u) => {
            if sigma <= 1e-15 {
                if mean > u { 1_000_000.0 } else { 0.0 }
            } else {
                let z = (u - mean) / sigma;
                // P(X > u) = 0.5 * erfc(z / sqrt(2))
                0.5 * erfc_approx(z * inv_sqrt2) * 1_000_000.0
            }
        }
    };
    (ppm_low.clamp(0.0, 1_000_000.0), ppm_high.clamp(0.0, 1_000_000.0))
}

/// 高精度互补误差函数 `erfc(x)`（最大相对误差 < 1.2e-7，全实数域单调平滑无溢出）
/// 采用 Numerical Recipes Chebyshev 有理逼近（Abramowitz & Stegun 改进版）
pub fn erfc_approx(x: f64) -> f64 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let poly = -1.26551223
        + t * (1.00002368
            + t * (0.37409196
                + t * (0.09678418
                    + t * (-0.18628806
                        + t * (0.27886807
                            + t * (-1.13520398
                                + t * (1.48851587
                                    + t * (-0.82215223 + t * 0.17087277))))))));
    let ans = t * (-z * z + poly).exp();
    if x >= 0.0 {
        ans.clamp(0.0, 2.0)
    } else {
        (2.0 - ans).clamp(0.0, 2.0)
    }
}

/// 零依赖高质量 PRNG：`Xoshiro256**`（由 SplitMix64 种子展开）
struct Xoshiro256StarStar {
    s: [u64; 4],
}

impl Xoshiro256StarStar {
    fn from_seed(mut seed: u64) -> Self {
        let mut next_sm = || -> u64 {
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        Self {
            s: [next_sm(), next_sm(), next_sm(), next_sm()],
        }
    }

    #[inline(always)]
    fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// 均匀分布 `[0, 1)`（53 位有效尾数）
    #[inline(always)]
    fn next_f64(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / ((1u64 << 53) as f64);
        ((self.next_u64() >> 11) as f64) * SCALE
    }

    /// Marsaglia 极坐标法成对生成 2 个独立标准正态 N(0, 1) 样本（无三角函数，性能极高）
    #[inline(always)]
    fn next_normal_pair(&mut self) -> (f64, f64) {
        loop {
            let u = 2.0 * self.next_f64() - 1.0;
            let v = 2.0 * self.next_f64() - 1.0;
            let s = u * u + v * v;
            if s > 1e-30 && s < 1.0 {
                let m = (-2.0 * s.ln() / s).sqrt();
                return (u * m, v * m);
            }
        }
    }

    /// 对称三角分布 `[-1, 1]` 逆变换采样
    #[inline(always)]
    fn next_triangular_unit(&mut self) -> f64 {
        let u = self.next_f64();
        if u < 0.5 {
            (2.0 * u).sqrt() - 1.0
        } else {
            1.0 - (2.0 * (1.0 - u)).sqrt()
        }
    }
}

fn run_monte_carlo(
    project: &TolProject,
    active: &[(usize, &crate::model::ChainDim)],
    base_mean: f64,
) -> MonteCarloResult {
    let t0 = Instant::now();
    let n = project.mc_samples.clamp(1_000, 5_000_000);
    const NUM_BINS: usize = 60;

    // 预编译热循环参数（按分布归类，彻底消除内层枚举分支）：
    // 注意：由于所有独立正态随机变量之和仍是精确正态变量 N(0, sqrt(sum(sigma_i^2)))，
    // 为真实模拟每一环的逐环随机抽样过程同时保证极致性能，我们直接对每个正态环按正态抽样，
    // 且每次迭代成对生成 2 个闭环样本（Marsaglia 每次产 2 个正态值，零浪费！）。
    let mut normal_sigmas: Vec<f64> = Vec::new();
    let mut uniform_halves: Vec<f64> = Vec::new();
    let mut tri_halves: Vec<f64> = Vec::new();

    for &(_, dim) in active {
        let tol = dim.tolerance();
        if tol <= 0.0 {
            continue;
        }
        let s = dim.direction.sign();
        match dim.distribution {
            Distribution::Normal { .. } => {
                normal_sigmas.push(s * dim.sigma());
            }
            Distribution::Uniform => {
                uniform_halves.push(s * (0.5 * tol));
            }
            Distribution::Triangular => {
                tri_halves.push(s * (0.5 * tol));
            }
        }
    }

    let mut rng = Xoshiro256StarStar::from_seed(project.mc_seed);
    let mut samples = Vec::with_capacity(n);

    let lsl = project.target_min;
    let usl = project.target_max;

    let mut sum = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut min_val = f64::INFINITY;
    let mut max_val = f64::NEG_INFINITY;
    let mut fail_low: u64 = 0;
    let mut fail_high: u64 = 0;

    let pairs = n / 2;
    let has_odd = (n & 1) == 1;

    for _ in 0..pairs {
        let mut x0 = base_mean;
        let mut x1 = base_mean;

        for &sig in &normal_sigmas {
            let (z0, z1) = rng.next_normal_pair();
            x0 += sig * z0;
            x1 += sig * z1;
        }
        for &half in &uniform_halves {
            x0 += half * (2.0 * rng.next_f64() - 1.0);
            x1 += half * (2.0 * rng.next_f64() - 1.0);
        }
        for &half in &tri_halves {
            x0 += half * rng.next_triangular_unit();
            x1 += half * rng.next_triangular_unit();
        }

        samples.push(x0);
        samples.push(x1);

        let d0 = x0 - base_mean;
        let d1 = x1 - base_mean;
        sum += d0 + d1;
        sum_sq += d0 * d0 + d1 * d1;
        if x0 < min_val {
            min_val = x0;
        }
        if x1 < min_val {
            min_val = x1;
        }
        if x0 > max_val {
            max_val = x0;
        }
        if x1 > max_val {
            max_val = x1;
        }
        if let Some(l) = lsl {
            if x0 < l {
                fail_low += 1;
            }
            if x1 < l {
                fail_low += 1;
            }
        }
        if let Some(u) = usl {
            if x0 > u {
                fail_high += 1;
            }
            if x1 > u {
                fail_high += 1;
            }
        }
    }

    if has_odd {
        let mut x0 = base_mean;
        for &sig in &normal_sigmas {
            let (z0, _) = rng.next_normal_pair();
            x0 += sig * z0;
        }
        for &half in &uniform_halves {
            x0 += half * (2.0 * rng.next_f64() - 1.0);
        }
        for &half in &tri_halves {
            x0 += half * rng.next_triangular_unit();
        }
        samples.push(x0);
        let d0 = x0 - base_mean;
        sum += d0;
        sum_sq += d0 * d0;
        if x0 < min_val {
            min_val = x0;
        }
        if x0 > max_val {
            max_val = x0;
        }
        if let Some(l) = lsl {
            if x0 < l {
                fail_low += 1;
            }
        }
        if let Some(u) = usl {
            if x0 > u {
                fail_high += 1;
            }
        }
    }

    let nf = n as f64;
    let delta_mean = sum / nf;
    let mean = base_mean + delta_mean;
    let variance = ((sum_sq / nf) - delta_mean * delta_mean).max(0.0);
    let sigma = variance.sqrt();

    // 统计直方图（60 bins）
    let (hist_min, hist_max) = if (max_val - min_val).abs() < 1e-12 {
        (mean - 0.05, mean + 0.05)
    } else {
        (min_val, max_val)
    };
    let span = (hist_max - hist_min).max(1e-12);
    let bin_width = span / (NUM_BINS as f64);
    let inv_bin_width = (NUM_BINS as f64) / span;
    let mut counts = [0u64; NUM_BINS];
    for &x in &samples {
        let mut bi = ((x - hist_min) * inv_bin_width) as usize;
        if bi >= NUM_BINS {
            bi = NUM_BINS - 1;
        }
        counts[bi] += 1;
    }

    let bins: Vec<HistogramBin> = (0..NUM_BINS)
        .map(|i| {
            let x_start = hist_min + (i as f64) * bin_width;
            let x_end = x_start + bin_width;
            let count = counts[i];
            let density = (count as f64) / (nf * bin_width);
            HistogramBin {
                x_start,
                x_end,
                x_mid: 0.5 * (x_start + x_end),
                count,
                density,
            }
        })
        .collect();

    // O(N) Quickselect 精确提取 0.135% / 50% / 99.865% 分位数（免全排序）
    let cmp_f64 = |a: &f64, b: &f64| a.total_cmp(b);
    let idx_lo = ((0.00135 * nf).round() as usize).min(n - 1);
    let idx_mid = (n / 2).min(n - 1);
    let idx_hi = ((0.99865 * nf).round() as usize).min(n - 1);

    let (_, mid_ref, right_slice) = samples.select_nth_unstable_by(idx_mid, cmp_f64);
    let p50 = *mid_ref;
    let p99865 = if idx_hi > idx_mid {
        *right_slice
            .select_nth_unstable_by(idx_hi - idx_mid - 1, cmp_f64)
            .1
    } else {
        p50
    };
    let p0135 = if idx_lo < idx_mid {
        *samples[..idx_mid]
            .select_nth_unstable_by(idx_lo, cmp_f64)
            .1
    } else {
        p50
    };

    // 拟合高斯曲线（96 点）
    let mut gaussian_curve = Vec::with_capacity(96);
    if sigma > 1e-12 {
        let inv_norm = 1.0 / (sigma * (2.0 * std::f64::consts::PI).sqrt());
        for i in 0..96 {
            let t = (i as f64) / 95.0;
            let x = hist_min + t * span;
            let z = (x - mean) / sigma;
            let y = inv_norm * (-0.5 * z * z).exp();
            gaussian_curve.push([x, y]);
        }
    }

    let ppm_low = (fail_low as f64) / nf * 1_000_000.0;
    let ppm_high = (fail_high as f64) / nf * 1_000_000.0;
    let ppm_total = ((fail_low + fail_high) as f64) / nf * 1_000_000.0;
    let yield_pct = (100.0 - ppm_total / 10_000.0).clamp(0.0, 100.0);
    let (cp, cpk) = compute_cp_cpk(mean, sigma, lsl, usl);

    MonteCarloResult {
        samples_count: n,
        elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
        mean,
        sigma,
        min: min_val,
        max: max_val,
        p0135,
        p50,
        p99865,
        fail_low_count: fail_low,
        fail_high_count: fail_high,
        ppm_low,
        ppm_high,
        ppm_total,
        yield_pct,
        cp,
        cpk,
        hist_min,
        hist_max,
        bin_width,
        bins,
        gaussian_curve,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{load_project, save_project};
    use crate::templates::{TemplateKind, create_template_project};

    #[test]
    fn test_erfc_accuracy() {
        // 标准正态 ±1σ / ±2σ / ±3σ 双尾概率校验
        let p_3sigma = erfc_approx(3.0 * std::f64::consts::FRAC_1_SQRT_2);
        // 理论值 ≈ 0.002699796 (2699.8 PPM)
        assert!((p_3sigma - 0.002699796).abs() < 1e-6, "got {}", p_3sigma);
        assert!((erfc_approx(0.0) - 1.0).abs() < 1e-6);
        assert!((erfc_approx(-10.0) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn test_wc_rss_and_contribution_sum() {
        let proj = create_template_project(TemplateKind::BearingEndCap);
        let report = analyze_project(&proj);

        assert_eq!(report.active_dim_count, 5);
        // 名义封闭环 = 40 + 1.2 - 16 - 15.05 - 10 = 0.15 mm
        assert!((report.wc.nominal - 0.15).abs() < 1e-9);
        // 均值 = 40.0125 + 1.2 - 15.94 - 15.05 - 10 = 0.2225 mm
        assert!((report.wc.mean - 0.2225).abs() < 1e-9);
        // 极值最大 = 40.025 + 1.225 - 15.88 - 15.02 - 9.8 = 0.55 mm
        assert!((report.wc.max - 0.55).abs() < 1e-9);
        // 极值最小 = 40.0 + 1.175 - 16.0 - 15.08 - 10.2 = -0.105 mm
        assert!((report.wc.min - (-0.105)).abs() < 1e-9);

        // 方差贡献度之和必须精确为 100% 且严格降序
        let sum_pct: f64 = report.rss.contributions.iter().map(|c| c.variance_pct).sum();
        assert!((sum_pct - 100.0).abs() < 1e-9, "sum_pct = {}", sum_pct);
        assert_eq!(report.rss.contributions[0].dim_id, "A5");
        for w in report.rss.contributions.windows(2) {
            assert!(w[0].variance_pct >= w[1].variance_pct);
        }
    }

    #[test]
    fn test_one_million_mc_convergence_and_speed() {
        let mut proj = create_template_project(TemplateKind::BearingEndCap);
        proj.mc_samples = 1_000_000;
        let report = analyze_project(&proj);

        println!(
            "MC 1,000,000 samples (5 dims) elapsed: {:.2} ms | RSS mean={:.6}, MC mean={:.6} | RSS sigma={:.6}, MC sigma={:.6}",
            report.mc.elapsed_ms,
            report.rss.mean,
            report.mc.mean,
            report.rss.sigma,
            report.mc.sigma
        );

        let mean_err_ratio = (report.mc.mean - report.rss.mean).abs() / report.rss.sigma;
        let sigma_err_pct = (report.mc.sigma - report.rss.sigma).abs() / report.rss.sigma * 100.0;
        assert!(
            mean_err_ratio < 0.01,
            "MC mean drift too large: {}",
            mean_err_ratio
        );
        assert!(
            sigma_err_pct < 0.5,
            "MC sigma error {:.4}% >= 0.5%",
            sigma_err_pct
        );

        let total_hist: u64 = report.mc.bins.iter().map(|b| b.count).sum();
        assert_eq!(total_hist, 1_000_000);
        assert!(report.mc.p0135 < report.mc.p50 && report.mc.p50 < report.mc.p99865);
    }

    #[test]
    fn test_zentol_json_roundtrip_no_bom() {
        let proj = create_template_project(TemplateKind::SheetMetalDoorGap);
        let tmp = std::env::temp_dir().join("zentol_roundtrip_test.zentol");
        save_project(&tmp, &proj).unwrap();

        let bytes = std::fs::read(&tmp).unwrap();
        assert!(
            !bytes.starts_with(&[0xEF, 0xBB, 0xBF]),
            ".zentol JSON 严禁包含 UTF-8 BOM"
        );

        let loaded = load_project(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(proj, loaded);
    }

    #[test]
    fn test_all_templates_and_determinism() {
        for kind in TemplateKind::ALL {
            let mut proj = create_template_project(kind);
            proj.mc_samples = 50_000;
            let r1 = analyze_project(&proj);
            let r2 = analyze_project(&proj);
            assert!(r1.active_dim_count >= 4);
            assert!((r1.mc.mean - r2.mc.mean).abs() < 1e-12);
            assert!((r1.mc.sigma - r2.mc.sigma).abs() < 1e-12);
            assert!(r1.rss.sigma.is_finite() && r1.rss.sigma > 0.0);
            let sum_pct: f64 = r1.rss.contributions.iter().map(|c| c.variance_pct).sum();
            assert!((sum_pct - 100.0).abs() < 1e-9);
        }
    }

    #[test]
    fn test_modified_rss_bender_factor() {
        let mut proj = create_template_project(TemplateKind::ServoFlangeSpigot);
        proj.rss_k = 1.5;
        proj.mc_samples = 20_000;
        let report = analyze_project(&proj);
        assert!((report.rss.modified_half_tol - 1.5 * report.rss.three_sigma).abs() < 1e-12);
        assert!((report.rss.modified_max - report.rss.mean - report.rss.modified_half_tol).abs() < 1e-12);
    }
}
