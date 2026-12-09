//! 1D 尺寸链工程数据模型与 `.zentol` JSON 无损持久化（无 BOM UTF-8）。

use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TolProjectError {
    #[error("读取工程文件失败: {0}")]
    IoRead(String),
    #[error("写入工程文件失败: {0}")]
    IoWrite(String),
    #[error("解析 .zentol 工程 JSON 失败: {0}")]
    JsonParse(String),
    #[error("序列化 .zentol 工程 JSON 失败: {0}")]
    JsonSerialize(String),
}

/// 组成环方向（增环 +1 / 减环 -1）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    /// 增环（与封闭环同向，+1）
    Positive,
    /// 减环（与封闭环反向，-1）
    Negative,
}

impl Direction {
    #[inline]
    pub fn sign(self) -> f64 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Positive => Self::Negative,
            Self::Negative => Self::Positive,
        }
    }
}

/// 组成环概率分布假设
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Distribution {
    /// 正态分布（默认 Cp = 1.0，即 ±3σ 覆盖公差带 T，σ = T / (6 * Cp)）
    Normal { cp: f64 },
    /// 均匀分布（最保守的统计分布，σ = T / √12）
    Uniform,
    /// 对称三角分布（σ = T / √24）
    Triangular,
}

impl Default for Distribution {
    fn default() -> Self {
        Self::Normal { cp: 1.0 }
    }
}

impl Distribution {
    pub fn label_zh(self) -> String {
        match self {
            Self::Normal { cp } => {
                if (cp - 1.0).abs() < 1e-3 {
                    "正态 (±3σ)".to_string()
                } else {
                    format!("正态 Cp={:.2}", cp)
                }
            }
            Self::Uniform => "均匀分布".to_string(),
            Self::Triangular => "三角分布".to_string(),
        }
    }

    pub fn label_en(self) -> String {
        match self {
            Self::Normal { cp } => {
                if (cp - 1.0).abs() < 1e-3 {
                    "Normal (±3σ)".to_string()
                } else {
                    format!("Normal Cp={:.2}", cp)
                }
            }
            Self::Uniform => "Uniform".to_string(),
            Self::Triangular => "Triangular".to_string(),
        }
    }
}

/// 单个 1D 尺寸链组成环
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChainDim {
    /// 环编号，如 `A1`、`A2`
    pub id: String,
    /// 尺寸描述名称
    pub name: String,
    /// 所属零件名
    #[serde(default)]
    pub part_name: String,
    /// 增环 / 减环
    pub direction: Direction,
    /// 名义基本尺寸（mm）
    pub nominal: f64,
    /// 上偏差 ES/es（mm）
    pub upper_dev: f64,
    /// 下偏差 EI/ei（mm）
    pub lower_dev: f64,
    /// 录入来源标签，如 `"手动"`、`"40H7"`、`"GB/T 1804-m"`
    #[serde(default = "default_source_tag")]
    pub source_tag: String,
    /// 统计分布类型
    #[serde(default)]
    pub distribution: Distribution,
    /// 交互画布中的垂直标注层级（正负整数，用于拖拽防重叠）
    #[serde(default)]
    pub y_level: i32,
    /// 是否参与尺寸链求解
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_source_tag() -> String {
    "手动".to_string()
}

fn default_true() -> bool {
    true
}

impl ChainDim {
    /// 规范化后的上下偏差（防止误输入 upper < lower 导致负公差）
    #[inline]
    pub fn ordered_devs(&self) -> (f64, f64) {
        if self.upper_dev >= self.lower_dev {
            (self.upper_dev, self.lower_dev)
        } else {
            (self.lower_dev, self.upper_dev)
        }
    }

    /// 组成环公差带宽 T = ES - EI (>= 0)
    #[inline]
    pub fn tolerance(&self) -> f64 {
        let (hi, lo) = self.ordered_devs();
        (hi - lo).max(0.0)
    }

    /// 组成环中值偏移 (ES + EI) / 2
    #[inline]
    pub fn mid_dev(&self) -> f64 {
        let (hi, lo) = self.ordered_devs();
        0.5 * (hi + lo)
    }

    /// 组成环均值（mm）
    #[inline]
    pub fn mean(&self) -> f64 {
        self.nominal + self.mid_dev()
    }

    /// 组成环最大极限尺寸（mm）
    #[inline]
    pub fn max_limit(&self) -> f64 {
        let (hi, _) = self.ordered_devs();
        self.nominal + hi
    }

    /// 组成环最小极限尺寸（mm）
    #[inline]
    pub fn min_limit(&self) -> f64 {
        let (_, lo) = self.ordered_devs();
        self.nominal + lo
    }

    /// 组成环标准差 σ（mm）
    #[inline]
    pub fn sigma(&self) -> f64 {
        let t = self.tolerance();
        if t <= 0.0 {
            return 0.0;
        }
        match self.distribution {
            Distribution::Normal { cp } => t / (6.0 * cp.clamp(0.1, 10.0)),
            Distribution::Uniform => t / 12.0_f64.sqrt(),
            Distribution::Triangular => t / 24.0_f64.sqrt(),
        }
    }

    /// 组成环方差 σ²（mm²）
    #[inline]
    pub fn variance(&self) -> f64 {
        let s = self.sigma();
        s * s
    }
}

/// 参考剖面底图配置（可选 PNG/JPG）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackdropConfig {
    /// 底图文件路径（相对或绝对路径）
    #[serde(default)]
    pub image_path: Option<String>,
    /// 是否显示底图
    #[serde(default = "default_true")]
    pub visible: bool,
    /// 底图透明度（0.05..=1.0）
    #[serde(default = "default_backdrop_opacity")]
    pub opacity: f32,
    /// 底图缩放倍率（0.1..=4.0）
    #[serde(default = "default_backdrop_scale")]
    pub scale: f32,
    /// 底图相对画布中心偏移（px）
    #[serde(default)]
    pub offset: [f32; 2],
}

fn default_backdrop_opacity() -> f32 {
    0.42
}

fn default_backdrop_scale() -> f32 {
    1.0
}

impl Default for BackdropConfig {
    fn default() -> Self {
        Self {
            image_path: None,
            visible: true,
            opacity: default_backdrop_opacity(),
            scale: default_backdrop_scale(),
            offset: [0.0, 0.0],
        }
    }
}

/// ZenTol 1D 尺寸链工程文档（`.zentol`）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TolProject {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// 项目/装配名称
    pub name: String,
    /// 图号
    #[serde(default)]
    pub drawing_no: String,
    /// 版本号
    #[serde(default = "default_revision")]
    pub revision: String,
    /// 负责人/作者
    #[serde(default)]
    pub author: String,
    /// 日期字符串
    #[serde(default)]
    pub date: String,
    /// 工程备注
    #[serde(default)]
    pub notes: String,
    /// 封闭环名称
    #[serde(default = "default_target_name")]
    pub target_name: String,
    /// 目标封闭环规格下限 LSL（mm）
    pub target_min: Option<f64>,
    /// 目标封闭环规格上限 USL（mm）
    pub target_max: Option<f64>,
    /// 修正 RSS 系数 k（默认 1.0，Bender 经典修正可设 1.5）
    #[serde(default = "default_rss_k")]
    pub rss_k: f64,
    /// 蒙特卡洛仿真样本数（默认 200_000）
    #[serde(default = "default_mc_samples")]
    pub mc_samples: usize,
    /// 确定性随机种子（保证报告 100% 可复现）
    #[serde(default = "default_mc_seed")]
    pub mc_seed: u64,
    /// 装配剖面底图设置
    #[serde(default)]
    pub backdrop: BackdropConfig,
    /// 组成环列表
    pub dims: Vec<ChainDim>,
}

fn default_schema_version() -> u32 {
    1
}
fn default_revision() -> String {
    "Rev A".to_string()
}
fn default_target_name() -> String {
    "A0 封闭环间隙".to_string()
}
fn default_rss_k() -> f64 {
    1.0
}
fn default_mc_samples() -> usize {
    200_000
}
fn default_mc_seed() -> u64 {
    20260401
}

impl TolProject {
    /// 生成下一个默认环编号（如已有 5 环则返回 `A6`）
    pub fn next_dim_id(&self) -> String {
        let mut max_n = self.dims.len();
        for d in &self.dims {
            if let Some(rest) = d.id.strip_prefix('A').or_else(|| d.id.strip_prefix('a')) {
                if let Ok(n) = rest.parse::<usize>() {
                    max_n = max_n.max(n);
                }
            }
        }
        format!("A{}", max_n + 1)
    }
}

/// 将工程保存为无 BOM UTF-8 格式化 JSON（`.zentol`）
pub fn save_project(path: &Path, project: &TolProject) -> Result<(), TolProjectError> {
    let json = serde_json::to_string_pretty(project)
        .map_err(|e| TolProjectError::JsonSerialize(e.to_string()))?;
    std::fs::write(path, json.as_bytes()).map_err(|e| TolProjectError::IoWrite(e.to_string()))
}

/// 从 `.zentol` JSON 文件加载工程（自动容错剥离 UTF-8 BOM）
pub fn load_project(path: &Path) -> Result<TolProject, TolProjectError> {
    let raw = std::fs::read_to_string(path).map_err(|e| TolProjectError::IoRead(e.to_string()))?;
    let trimmed = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    serde_json::from_str(trimmed).map_err(|e| TolProjectError::JsonParse(e.to_string()))
}
