//! 内置 3 套开箱即用的真实机械工程 1D 尺寸链示例模板。

use crate::model::{BackdropConfig, ChainDim, Direction, Distribution, TolProject};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateKind {
    /// 1. 轴承端盖轴向游隙尺寸链（5 环经典装配链，默认加载）
    BearingEndCap,
    /// 2. 伺服电机法兰止口配合间隙链（4 环高精度定位链）
    ServoFlangeSpigot,
    /// 3. 钣金机箱门板装配缝隙链（6 环激光折弯钣金链）
    SheetMetalDoorGap,
}

impl TemplateKind {
    pub const ALL: [Self; 3] = [
        Self::BearingEndCap,
        Self::ServoFlangeSpigot,
        Self::SheetMetalDoorGap,
    ];

    pub fn title_zh(self) -> &'static str {
        match self {
            Self::BearingEndCap => "轴承端盖轴向游隙尺寸链",
            Self::ServoFlangeSpigot => "伺服电机法兰止口配合间隙链",
            Self::SheetMetalDoorGap => "钣金机箱门板装配缝隙链",
        }
    }

    pub fn title_en(self) -> &'static str {
        match self {
            Self::BearingEndCap => "Bearing End-Cap Axial Clearance",
            Self::ServoFlangeSpigot => "Servo Flange Spigot Fit Clearance",
            Self::SheetMetalDoorGap => "Sheet-Metal Enclosure Door Gap",
        }
    }
}

pub fn create_template_project(kind: TemplateKind) -> TolProject {
    match kind {
        TemplateKind::BearingEndCap => bearing_end_cap_template(),
        TemplateKind::ServoFlangeSpigot => servo_flange_template(),
        TemplateKind::SheetMetalDoorGap => sheet_metal_door_template(),
    }
}

/// 模板 1：轴承端盖轴向游隙尺寸链（含 40H7、GB/T 1804-m、规格窗口 0.05 ~ 0.35 mm）
fn bearing_end_cap_template() -> TolProject {
    TolProject {
        schema_version: 1,
        name: "轴承端盖轴向游隙尺寸链".to_string(),
        drawing_no: "ZT-ASM-2026-01".to_string(),
        revision: "Rev A".to_string(),
        author: "ME-Design".to_string(),
        date: "2026-04-01".to_string(),
        notes: "6206 深沟球轴承固定端轴向游隙校核：验证极值法与统计公差下的热膨胀游隙余量。"
            .to_string(),
        target_name: "A0 轴承端盖轴向游隙".to_string(),
        target_min: Some(0.05),
        target_max: Some(0.35),
        rss_k: 1.0,
        mc_samples: 200_000,
        mc_seed: 20260401,
        backdrop: BackdropConfig::default(),
        dims: vec![
            ChainDim {
                id: "A1".to_string(),
                name: "轴承座端面至挡肩深度".to_string(),
                part_name: "主箱体轴承座".to_string(),
                direction: Direction::Positive,
                nominal: 40.0,
                upper_dev: 0.025,
                lower_dev: 0.0,
                source_tag: "40H7".to_string(),
                distribution: Distribution::Normal { cp: 1.0 },
                y_level: 2,
                enabled: true,
            },
            ChainDim {
                id: "A2".to_string(),
                name: "不锈钢调整垫片厚度".to_string(),
                part_name: "调整垫片".to_string(),
                direction: Direction::Positive,
                nominal: 1.2,
                upper_dev: 0.025,
                lower_dev: -0.025,
                source_tag: "手动".to_string(),
                distribution: Distribution::Triangular,
                y_level: 1,
                enabled: true,
            },
            ChainDim {
                id: "A3".to_string(),
                name: "6206 深沟球轴承外圈宽度".to_string(),
                part_name: "6206 轴承".to_string(),
                direction: Direction::Negative,
                nominal: 16.0,
                upper_dev: 0.0,
                lower_dev: -0.12,
                source_tag: "ISO 492".to_string(),
                distribution: Distribution::Normal { cp: 1.33 },
                y_level: -1,
                enabled: true,
            },
            ChainDim {
                id: "A4".to_string(),
                name: "轴向定位隔套总长".to_string(),
                part_name: "定位隔套".to_string(),
                direction: Direction::Negative,
                nominal: 15.05,
                upper_dev: 0.03,
                lower_dev: -0.03,
                source_tag: "手动".to_string(),
                distribution: Distribution::Normal { cp: 1.0 },
                y_level: -2,
                enabled: true,
            },
            ChainDim {
                id: "A5".to_string(),
                name: "端盖凸台伸入止口长度".to_string(),
                part_name: "轴承端盖".to_string(),
                direction: Direction::Negative,
                nominal: 10.0,
                upper_dev: 0.20,
                lower_dev: -0.20,
                source_tag: "GB/T 1804-m".to_string(),
                distribution: Distribution::Normal { cp: 1.0 },
                y_level: -1,
                enabled: true,
            },
        ],
    }
}

/// 模板 2：伺服电机法兰止口配合间隙链（4 环高精度 CNC 加工链）
fn servo_flange_template() -> TolProject {
    TolProject {
        schema_version: 1,
        name: "伺服电机法兰止口配合间隙链".to_string(),
        drawing_no: "ZT-SRV-2026-02".to_string(),
        revision: "Rev B".to_string(),
        author: "ME-Design".to_string(),
        date: "2026-04-01".to_string(),
        notes: "80 法兰伺服电机与行星减速机安装座止口单边配合间隙与同轴余量校核。".to_string(),
        target_name: "A0 止口配合间隙".to_string(),
        target_min: Some(0.01),
        target_max: Some(0.10),
        rss_k: 1.0,
        mc_samples: 200_000,
        mc_seed: 20260402,
        backdrop: BackdropConfig::default(),
        dims: vec![
            ChainDim {
                id: "A1".to_string(),
                name: "减速机法兰止口内孔".to_string(),
                part_name: "减速机法兰座".to_string(),
                direction: Direction::Positive,
                nominal: 50.0,
                upper_dev: 0.025,
                lower_dev: 0.0,
                source_tag: "50H7".to_string(),
                distribution: Distribution::Normal { cp: 1.33 },
                y_level: 2,
                enabled: true,
            },
            ChainDim {
                id: "A2".to_string(),
                name: "热膨胀补偿余量".to_string(),
                part_name: "工况折算".to_string(),
                direction: Direction::Positive,
                nominal: 0.03,
                upper_dev: 0.008,
                lower_dev: -0.008,
                source_tag: "手动".to_string(),
                distribution: Distribution::Uniform,
                y_level: 1,
                enabled: true,
            },
            ChainDim {
                id: "A3".to_string(),
                name: "伺服电机止口外径".to_string(),
                part_name: "伺服电机前盖".to_string(),
                direction: Direction::Negative,
                nominal: 50.0,
                upper_dev: -0.009,
                lower_dev: -0.025,
                source_tag: "50g6".to_string(),
                distribution: Distribution::Normal { cp: 1.33 },
                y_level: -1,
                enabled: true,
            },
            ChainDim {
                id: "A4".to_string(),
                name: "表面阳极氧化膜厚(双边)".to_string(),
                part_name: "表面处理".to_string(),
                direction: Direction::Negative,
                nominal: 0.015,
                upper_dev: 0.005,
                lower_dev: -0.005,
                source_tag: "工艺标准".to_string(),
                distribution: Distribution::Triangular,
                y_level: -2,
                enabled: true,
            },
        ],
    }
}

/// 模板 3：钣金机箱门板装配缝隙链（6 环激光下料与折弯装配链）
fn sheet_metal_door_template() -> TolProject {
    TolProject {
        schema_version: 1,
        name: "钣金机箱门板装配缝隙链".to_string(),
        drawing_no: "ZT-CAB-2026-03".to_string(),
        revision: "Rev A".to_string(),
        author: "ME-Design".to_string(),
        date: "2026-04-01".to_string(),
        notes: "控制柜门板与立柱之间外观及防干涉缝隙校核（要求 0.60 ~ 2.40 mm）。".to_string(),
        target_name: "A0 门板外观缝隙".to_string(),
        target_min: Some(0.60),
        target_max: Some(2.40),
        rss_k: 1.25,
        mc_samples: 200_000,
        mc_seed: 20260403,
        backdrop: BackdropConfig::default(),
        dims: vec![
            ChainDim {
                id: "A1".to_string(),
                name: "柜体门框内口宽度".to_string(),
                part_name: "焊接主柜架".to_string(),
                direction: Direction::Positive,
                nominal: 320.0,
                upper_dev: 0.50,
                lower_dev: -0.50,
                source_tag: "GB/T 1804-m".to_string(),
                distribution: Distribution::Normal { cp: 1.0 },
                y_level: 2,
                enabled: true,
            },
            ChainDim {
                id: "A2".to_string(),
                name: "左侧铰链安装偏置".to_string(),
                part_name: "隐藏式铰链".to_string(),
                direction: Direction::Positive,
                nominal: 1.5,
                upper_dev: 0.15,
                lower_dev: -0.15,
                source_tag: "手动".to_string(),
                distribution: Distribution::Triangular,
                y_level: 1,
                enabled: true,
            },
            ChainDim {
                id: "A3".to_string(),
                name: "门板激光折弯外宽".to_string(),
                part_name: "前门板".to_string(),
                direction: Direction::Negative,
                nominal: 317.5,
                upper_dev: 0.30,
                lower_dev: -0.30,
                source_tag: "激光折弯".to_string(),
                distribution: Distribution::Normal { cp: 1.0 },
                y_level: -1,
                enabled: true,
            },
            ChainDim {
                id: "A4".to_string(),
                name: "左侧喷塑漆膜厚度(双面)".to_string(),
                part_name: "粉末喷涂".to_string(),
                direction: Direction::Negative,
                nominal: 0.20,
                upper_dev: 0.06,
                lower_dev: -0.04,
                source_tag: "喷涂工艺".to_string(),
                distribution: Distribution::Uniform,
                y_level: -2,
                enabled: true,
            },
            ChainDim {
                id: "A5".to_string(),
                name: "右侧锁舌防尘条压缩余量".to_string(),
                part_name: "柜门密封条".to_string(),
                direction: Direction::Negative,
                nominal: 1.80,
                upper_dev: 0.20,
                lower_dev: -0.20,
                source_tag: "GB/T 1804-m".to_string(),
                distribution: Distribution::Normal { cp: 1.0 },
                y_level: -1,
                enabled: true,
            },
            ChainDim {
                id: "A6".to_string(),
                name: "铰链螺钉过孔定位间隙".to_string(),
                part_name: "紧固件装配".to_string(),
                direction: Direction::Negative,
                nominal: 0.50,
                upper_dev: 0.25,
                lower_dev: -0.25,
                source_tag: "装配定位".to_string(),
                distribution: Distribution::Uniform,
                y_level: -2,
                enabled: true,
            },
        ],
    }
}
