//! ZenTol 核心 1D 尺寸链与蒙特卡洛公差分析引擎（零 UI 依赖、100% 自包含）。

pub mod iso286;
pub mod model;
pub mod solver;
pub mod templates;

pub use iso286::{
    GeneralTolClass, Iso286Result, TolLookupError, lookup_gbt1804, lookup_iso286,
    parse_gbt1804_spec, parse_iso286_spec, COMMON_HOLE_ZONES, COMMON_SHAFT_ZONES,
};
pub use model::{
    BackdropConfig, ChainDim, Direction, Distribution, TolProject, TolProjectError, load_project,
    save_project,
};
pub use solver::{
    AnalysisReport, ContributionItem, HistogramBin, MonteCarloResult, RssResult, SpecStatus,
    WorstCaseResult, analyze_project, erfc_approx,
};
pub use templates::{TemplateKind, create_template_project};
