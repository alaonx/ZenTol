//! 自包含 GB/T 1800 / ISO 286-1/2 极限与配合查表 + GB/T 1804 / ISO 2768-1 未注线性公差查询。
//!
//! - 覆盖 0..=3150 mm 全部 ISO 286 主分段与细分子分段；
//! - 支持标准公差等级 IT01、IT0、IT1..IT18；
//! - 支持孔 A..ZC 与轴 a..zc 基本偏差（含 K/M/N/P..ZC 孔的 Δ 修正项）；
//! - 支持工程简写直接解析，如 `40H7`、`Φ25g6`、`50s6`、`100JS7`。

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum TolLookupError {
    #[error("名义尺寸 {0} mm 超出标准范围 (0 < D <= {1} mm)")]
    OutOfRange(f64, f64),
    #[error("无法解析公差代号: {0}")]
    InvalidFormat(String),
    #[error("不支持的基本偏差代号: {0}")]
    UnsupportedZone(String),
    #[error("不支持的标准公差等级 IT{0}（或该尺寸段无定义）")]
    UnsupportedGrade(String),
    #[error("该尺寸段无对应的 GB/T 1804 未注公差定义")]
    GeneralTolUndefined,
}

/// ISO 286 查表结果（单位：mm）
#[derive(Debug, Clone, PartialEq)]
pub struct Iso286Result {
    pub nominal: f64,
    pub zone: String,
    pub grade_label: String,
    pub is_hole: bool,
    /// 上偏差 ES / es（mm）
    pub upper_dev: f64,
    /// 下偏差 EI / ei（mm）
    pub lower_dev: f64,
    /// 公差带宽 IT（mm）
    pub it_mm: f64,
    /// 规范化显示标签，如 `40H7`
    pub spec_label: String,
}

/// 常用孔公差带（供配合速查弹窗使用）
pub const COMMON_HOLE_ZONES: &[&str] = &[
    "H6", "H7", "H8", "H9", "H11", "JS6", "JS7", "G6", "G7", "F7", "F8", "E8", "D9", "K6", "K7",
    "M6", "M7", "N6", "N7", "P6", "P7",
];

/// 常用轴公差带（供配合速查弹窗使用）
pub const COMMON_SHAFT_ZONES: &[&str] = &[
    "h5", "h6", "h7", "h8", "h9", "js5", "js6", "js7", "g5", "g6", "f6", "f7", "e7", "e8", "d8",
    "d9", "k5", "k6", "m5", "m6", "n5", "n6", "p6", "r6", "s6", "u6",
];

/// ISO 286 主分段上界（共 21 段，覆盖 0 < D <= 3150 mm）
const MAIN_UPPER: [f64; 21] = [
    3.0, 6.0, 10.0, 18.0, 30.0, 50.0, 80.0, 120.0, 180.0, 250.0, 315.0, 400.0, 500.0, 630.0,
    800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0,
];

/// ISO 286 基本偏差细分子分段上界（共 33 段，0..=500 mm 占前 25 段，500..=3150 mm 占后 8 段）
const SUB_UPPER: [f64; 33] = [
    3.0, 6.0, 10.0, 14.0, 18.0, 24.0, 30.0, 40.0, 50.0, 65.0, 80.0, 100.0, 120.0, 140.0, 160.0,
    180.0, 200.0, 225.0, 250.0, 280.0, 315.0, 355.0, 400.0, 450.0, 500.0, 630.0, 800.0, 1000.0,
    1250.0, 1600.0, 2000.0, 2500.0, 3150.0,
];

fn main_band_index(d: f64) -> Result<usize, TolLookupError> {
    if !d.is_finite() || d <= 0.0 || d > 3150.0 {
        return Err(TolLookupError::OutOfRange(d, 3150.0));
    }
    for (idx, &upper) in MAIN_UPPER.iter().enumerate() {
        if d <= upper {
            return Ok(idx);
        }
    }
    Err(TolLookupError::OutOfRange(d, 3150.0))
}

fn sub_band_index(d: f64) -> Result<usize, TolLookupError> {
    if !d.is_finite() || d <= 0.0 || d > 3150.0 {
        return Err(TolLookupError::OutOfRange(d, 3150.0));
    }
    for (idx, &upper) in SUB_UPPER.iter().enumerate() {
        if d <= upper {
            return Ok(idx);
        }
    }
    Err(TolLookupError::OutOfRange(d, 3150.0))
}

/// 标准公差等级（内部编码：-1 = IT01, 0 = IT0, 1..=18 = IT1..IT18）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItGrade {
    It01,
    It0,
    Numeric(u8),
}

impl ItGrade {
    pub fn parse(s: &str) -> Result<Self, TolLookupError> {
        let trimmed = s.trim();
        if trimmed == "01" {
            return Ok(Self::It01);
        }
        if trimmed == "0" {
            return Ok(Self::It0);
        }
        let n: u8 = trimmed
            .parse()
            .map_err(|_| TolLookupError::UnsupportedGrade(trimmed.to_string()))?;
        if (1..=18).contains(&n) {
            Ok(Self::Numeric(n))
        } else {
            Err(TolLookupError::UnsupportedGrade(trimmed.to_string()))
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::It01 => "01".to_string(),
            Self::It0 => "0".to_string(),
            Self::Numeric(n) => n.to_string(),
        }
    }
}

/// 查询标准公差 IT 数值（单位：μm），严格遵循 GB/T 1800.1 / ISO 286-1 表 1
pub fn standard_tolerance_um(d: f64, grade: ItGrade) -> Result<f64, TolLookupError> {
    let idx = main_band_index(d)?;

    const IT01: [f64; 13] = [0.3, 0.4, 0.4, 0.5, 0.6, 0.6, 0.8, 1.0, 1.2, 2.0, 2.5, 3.0, 4.0];
    const IT0: [f64; 13] = [0.5, 0.6, 0.6, 0.8, 1.0, 1.0, 1.2, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0];
    const IT1: [f64; 21] = [
        0.8, 1.0, 1.0, 1.2, 1.5, 1.5, 2.0, 2.5, 3.5, 4.5, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 13.0,
        15.0, 18.0, 22.0, 26.0,
    ];
    const IT2: [f64; 21] = [
        1.2, 1.5, 1.5, 2.0, 2.5, 2.5, 3.0, 4.0, 5.0, 7.0, 8.0, 9.0, 10.0, 11.0, 13.0, 15.0, 18.0,
        21.0, 25.0, 30.0, 36.0,
    ];
    const IT3: [f64; 21] = [
        2.0, 2.5, 2.5, 3.0, 4.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 13.0, 15.0, 16.0, 18.0, 21.0,
        24.0, 29.0, 35.0, 41.0, 50.0,
    ];
    const IT4: [f64; 21] = [
        3.0, 4.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 25.0, 28.0,
        33.0, 39.0, 46.0, 55.0, 68.0,
    ];
    const IT5: [f64; 21] = [
        4.0, 5.0, 6.0, 8.0, 9.0, 11.0, 13.0, 15.0, 18.0, 20.0, 23.0, 25.0, 27.0, 32.0, 36.0, 40.0,
        47.0, 55.0, 65.0, 78.0, 96.0,
    ];
    const IT6: [f64; 21] = [
        6.0, 8.0, 9.0, 11.0, 13.0, 16.0, 19.0, 22.0, 25.0, 29.0, 32.0, 36.0, 40.0, 44.0, 50.0,
        56.0, 66.0, 78.0, 92.0, 110.0, 135.0,
    ];
    const IT7: [f64; 21] = [
        10.0, 12.0, 15.0, 18.0, 21.0, 25.0, 30.0, 35.0, 40.0, 46.0, 52.0, 57.0, 63.0, 70.0, 80.0,
        90.0, 105.0, 125.0, 150.0, 175.0, 210.0,
    ];
    const IT8: [f64; 21] = [
        14.0, 18.0, 22.0, 27.0, 33.0, 39.0, 46.0, 54.0, 63.0, 72.0, 81.0, 89.0, 97.0, 110.0, 125.0,
        140.0, 165.0, 195.0, 230.0, 280.0, 330.0,
    ];
    const IT9: [f64; 21] = [
        25.0, 30.0, 36.0, 43.0, 52.0, 62.0, 74.0, 87.0, 100.0, 115.0, 130.0, 140.0, 155.0, 175.0,
        200.0, 230.0, 260.0, 310.0, 370.0, 440.0, 540.0,
    ];
    const IT10: [f64; 21] = [
        40.0, 48.0, 58.0, 70.0, 84.0, 100.0, 120.0, 140.0, 160.0, 185.0, 210.0, 230.0, 250.0,
        280.0, 320.0, 360.0, 420.0, 500.0, 600.0, 700.0, 860.0,
    ];
    const IT11: [f64; 21] = [
        60.0, 75.0, 90.0, 110.0, 130.0, 160.0, 190.0, 220.0, 250.0, 290.0, 320.0, 360.0, 400.0,
        440.0, 500.0, 560.0, 660.0, 780.0, 920.0, 1100.0, 1350.0,
    ];

    match grade {
        ItGrade::It01 => IT01
            .get(idx)
            .copied()
            .ok_or_else(|| TolLookupError::UnsupportedGrade("01".into())),
        ItGrade::It0 => IT0
            .get(idx)
            .copied()
            .ok_or_else(|| TolLookupError::UnsupportedGrade("0".into())),
        ItGrade::Numeric(1) => Ok(IT1[idx]),
        ItGrade::Numeric(2) => Ok(IT2[idx]),
        ItGrade::Numeric(3) => Ok(IT3[idx]),
        ItGrade::Numeric(4) => Ok(IT4[idx]),
        ItGrade::Numeric(5) => Ok(IT5[idx]),
        ItGrade::Numeric(6) => Ok(IT6[idx]),
        ItGrade::Numeric(7) => Ok(IT7[idx]),
        ItGrade::Numeric(8) => Ok(IT8[idx]),
        ItGrade::Numeric(9) => Ok(IT9[idx]),
        ItGrade::Numeric(10) => Ok(IT10[idx]),
        ItGrade::Numeric(11) => Ok(IT11[idx]),
        ItGrade::Numeric(12) => Ok(IT7[idx] * 10.0),
        ItGrade::Numeric(13) => Ok(IT8[idx] * 10.0),
        ItGrade::Numeric(14) => Ok(IT9[idx] * 10.0),
        ItGrade::Numeric(15) => Ok(IT10[idx] * 10.0),
        ItGrade::Numeric(16) => Ok(IT11[idx] * 10.0),
        ItGrade::Numeric(17) => Ok(IT7[idx] * 100.0),
        ItGrade::Numeric(18) => Ok(IT8[idx] * 100.0),
        ItGrade::Numeric(n) => Err(TolLookupError::UnsupportedGrade(n.to_string())),
    }
}

/// 轴基本偏差 `a..h`（返回上偏差 `es <= 0`，单位 μm；`None` 表示该尺寸段无标准定义）
fn shaft_es_a_to_h(zone_lower: &str, sub: usize, main: usize) -> Result<Option<f64>, TolLookupError> {
    // 针对仅按 21 个主分段变化的常用偏差（d, e, f, g, h）
    const D_ES: [f64; 21] = [
        -20.0, -30.0, -40.0, -50.0, -65.0, -80.0, -100.0, -120.0, -145.0, -170.0, -190.0, -210.0,
        -230.0, -260.0, -290.0, -320.0, -350.0, -390.0, -430.0, -480.0, -520.0,
    ];
    const E_ES: [f64; 21] = [
        -14.0, -20.0, -25.0, -32.0, -40.0, -50.0, -60.0, -72.0, -85.0, -100.0, -110.0, -125.0,
        -135.0, -145.0, -160.0, -170.0, -195.0, -220.0, -240.0, -260.0, -290.0,
    ];
    const F_ES: [f64; 21] = [
        -6.0, -10.0, -13.0, -16.0, -20.0, -25.0, -30.0, -36.0, -43.0, -50.0, -56.0, -62.0, -68.0,
        -76.0, -80.0, -86.0, -98.0, -110.0, -120.0, -130.0, -145.0,
    ];
    const G_ES: [f64; 21] = [
        -2.0, -4.0, -5.0, -6.0, -7.0, -9.0, -10.0, -12.0, -14.0, -15.0, -17.0, -18.0, -20.0,
        -22.0, -24.0, -26.0, -28.0, -30.0, -32.0, -34.0, -38.0,
    ];
    // 细分子分段（前 25 段，0..=500 mm）
    const A_ES: [f64; 25] = [
        -270.0, -270.0, -280.0, -290.0, -290.0, -300.0, -300.0, -310.0, -320.0, -340.0, -360.0,
        -380.0, -410.0, -460.0, -520.0, -580.0, -660.0, -740.0, -820.0, -920.0, -1050.0, -1200.0,
        -1350.0, -1500.0, -1650.0,
    ];
    const B_ES: [f64; 25] = [
        -140.0, -140.0, -150.0, -150.0, -150.0, -160.0, -160.0, -170.0, -180.0, -190.0, -200.0,
        -220.0, -240.0, -260.0, -280.0, -310.0, -340.0, -380.0, -420.0, -480.0, -540.0, -600.0,
        -680.0, -760.0, -840.0,
    ];
    const C_ES: [f64; 25] = [
        -60.0, -70.0, -80.0, -95.0, -95.0, -110.0, -110.0, -120.0, -130.0, -140.0, -150.0, -170.0,
        -180.0, -200.0, -210.0, -230.0, -240.0, -260.0, -280.0, -300.0, -330.0, -360.0, -400.0,
        -440.0, -480.0,
    ];
    // 精密中间带（D <= 10 mm）
    const CD_ES: [f64; 3] = [-34.0, -46.0, -56.0];
    const EF_ES: [f64; 3] = [-10.0, -14.0, -18.0];
    const FG_ES: [f64; 3] = [-4.0, -6.0, -8.0];

    let val = match zone_lower {
        "a" => A_ES.get(sub).copied(),
        "b" => B_ES.get(sub).copied(),
        "c" => C_ES.get(sub).copied(),
        "cd" => CD_ES.get(sub).copied(),
        "d" => Some(D_ES[main]),
        "e" => Some(E_ES[main]),
        "ef" => EF_ES.get(sub).copied(),
        "f" => Some(F_ES[main]),
        "fg" => FG_ES.get(sub).copied(),
        "g" => Some(G_ES[main]),
        "h" => Some(0.0),
        _ => return Err(TolLookupError::UnsupportedZone(zone_lower.to_string())),
    };
    Ok(val)
}

/// 轴基本偏差 `k..zc`（返回下偏差 `ei >= 0`，单位 μm；`None` 表示该尺寸段无标准定义）
fn shaft_ei_k_to_zc(
    zone_lower: &str,
    sub: usize,
    main: usize,
    grade: ItGrade,
) -> Result<Option<f64>, TolLookupError> {
    // k 轴：D<=500 且 IT4..IT7 时用 K_4_7，其余等级（IT<=3 或 IT>=8）以及 D>500 全部为 0
    const K_4_7: [f64; 13] = [
        0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0, 5.0,
    ];
    const M_EI: [f64; 21] = [
        2.0, 4.0, 6.0, 7.0, 8.0, 9.0, 11.0, 13.0, 15.0, 17.0, 20.0, 21.0, 23.0, 26.0, 30.0, 34.0,
        40.0, 48.0, 58.0, 68.0, 76.0,
    ];
    const N_EI: [f64; 21] = [
        4.0, 8.0, 10.0, 12.0, 15.0, 17.0, 20.0, 23.0, 27.0, 31.0, 34.0, 37.0, 40.0, 44.0, 50.0,
        56.0, 66.0, 78.0, 92.0, 110.0, 135.0,
    ];
    const P_EI: [f64; 21] = [
        6.0, 12.0, 15.0, 18.0, 22.0, 26.0, 32.0, 37.0, 43.0, 50.0, 56.0, 62.0, 68.0, 78.0, 88.0,
        100.0, 120.0, 140.0, 170.0, 195.0, 240.0,
    ];
    // 细分子分段（33 段全覆盖 0..=3150 mm）
    const R_EI: [f64; 33] = [
        10.0, 15.0, 19.0, 23.0, 23.0, 28.0, 28.0, 34.0, 34.0, 41.0, 43.0, 51.0, 54.0, 63.0, 65.0,
        68.0, 77.0, 80.0, 84.0, 94.0, 98.0, 108.0, 114.0, 126.0, 132.0, 150.0, 175.0, 210.0, 250.0,
        300.0, 370.0, 440.0, 550.0,
    ];
    const S_EI: [f64; 33] = [
        14.0, 19.0, 23.0, 28.0, 28.0, 35.0, 35.0, 43.0, 43.0, 53.0, 59.0, 71.0, 79.0, 92.0, 100.0,
        108.0, 122.0, 130.0, 140.0, 158.0, 170.0, 190.0, 208.0, 232.0, 252.0, 280.0, 310.0, 350.0,
        400.0, 460.0, 540.0, 640.0, 760.0,
    ];
    // t 轴从 >24 mm 起定义（sub >= 6）
    const T_EI: [Option<f64>; 33] = [
        None,
        None,
        None,
        None,
        None,
        None,
        Some(41.0),
        Some(48.0),
        Some(54.0),
        Some(66.0),
        Some(75.0),
        Some(91.0),
        Some(104.0),
        Some(122.0),
        Some(134.0),
        Some(146.0),
        Some(166.0),
        Some(180.0),
        Some(196.0),
        Some(218.0),
        Some(240.0),
        Some(268.0),
        Some(294.0),
        Some(330.0),
        Some(360.0),
        Some(400.0),
        Some(450.0),
        Some(520.0),
        Some(600.0),
        Some(700.0),
        Some(820.0),
        Some(980.0),
        Some(1180.0),
    ];
    const U_EI: [f64; 33] = [
        18.0, 23.0, 28.0, 33.0, 33.0, 41.0, 48.0, 60.0, 70.0, 87.0, 102.0, 124.0, 144.0, 170.0,
        190.0, 210.0, 236.0, 258.0, 284.0, 315.0, 350.0, 390.0, 435.0, 490.0, 540.0, 600.0, 700.0,
        840.0, 1000.0, 1200.0, 1450.0, 1750.0, 2100.0,
    ];
    // v, x, y, z, za, zb, zc（0..=500 mm，前 25 段）
    const V_EI: [Option<f64>; 25] = [
        None,
        None,
        None,
        None,
        Some(39.0),
        Some(47.0),
        Some(55.0),
        Some(68.0),
        Some(81.0),
        Some(102.0),
        Some(120.0),
        Some(146.0),
        Some(172.0),
        Some(202.0),
        Some(228.0),
        Some(252.0),
        Some(284.0),
        Some(310.0),
        Some(340.0),
        Some(385.0),
        Some(425.0),
        Some(475.0),
        Some(530.0),
        Some(595.0),
        Some(660.0),
    ];
    const X_EI: [f64; 25] = [
        20.0, 28.0, 34.0, 40.0, 45.0, 54.0, 64.0, 80.0, 97.0, 122.0, 146.0, 178.0, 210.0, 248.0,
        280.0, 310.0, 350.0, 385.0, 425.0, 475.0, 525.0, 590.0, 660.0, 740.0, 820.0,
    ];
    const Y_EI: [Option<f64>; 25] = [
        None,
        None,
        None,
        None,
        None,
        Some(63.0),
        Some(75.0),
        Some(94.0),
        Some(114.0),
        Some(144.0),
        Some(174.0),
        Some(214.0),
        Some(254.0),
        Some(300.0),
        Some(340.0),
        Some(380.0),
        Some(425.0),
        Some(470.0),
        Some(520.0),
        Some(580.0),
        Some(650.0),
        Some(730.0),
        Some(820.0),
        Some(920.0),
        Some(1000.0),
    ];
    const Z_EI: [f64; 25] = [
        26.0, 35.0, 42.0, 50.0, 60.0, 73.0, 88.0, 112.0, 136.0, 172.0, 210.0, 258.0, 310.0, 365.0,
        415.0, 465.0, 520.0, 575.0, 640.0, 710.0, 790.0, 900.0, 1000.0, 1100.0, 1250.0,
    ];
    const ZA_EI: [f64; 25] = [
        32.0, 42.0, 52.0, 64.0, 77.0, 98.0, 118.0, 148.0, 180.0, 226.0, 274.0, 335.0, 400.0, 475.0,
        535.0, 600.0, 670.0, 740.0, 820.0, 920.0, 1000.0, 1150.0, 1300.0, 1450.0, 1600.0,
    ];
    const ZB_EI: [f64; 25] = [
        40.0, 50.0, 67.0, 90.0, 108.0, 136.0, 160.0, 200.0, 242.0, 300.0, 360.0, 445.0, 525.0,
        620.0, 700.0, 780.0, 880.0, 960.0, 1050.0, 1200.0, 1300.0, 1500.0, 1650.0, 1850.0, 2100.0,
    ];
    const ZC_EI: [f64; 25] = [
        60.0, 80.0, 97.0, 130.0, 150.0, 188.0, 218.0, 274.0, 325.0, 405.0, 480.0, 585.0, 690.0,
        800.0, 900.0, 1000.0, 1150.0, 1250.0, 1350.0, 1550.0, 1700.0, 1900.0, 2100.0, 2400.0,
        2600.0,
    ];

    let val = match zone_lower {
        "k" => {
            if main < 13 {
                match grade {
                    ItGrade::Numeric(4..=7) => Some(K_4_7[main]),
                    _ => Some(0.0),
                }
            } else {
                Some(0.0)
            }
        }
        "m" => Some(M_EI[main]),
        "n" => Some(N_EI[main]),
        "p" => Some(P_EI[main]),
        "r" => Some(R_EI[sub]),
        "s" => Some(S_EI[sub]),
        "t" => T_EI[sub],
        "u" => Some(U_EI[sub]),
        "v" => V_EI.get(sub).copied().flatten(),
        "x" => X_EI.get(sub).copied(),
        "y" => Y_EI.get(sub).copied().flatten(),
        "z" => Z_EI.get(sub).copied(),
        "za" => ZA_EI.get(sub).copied(),
        "zb" => ZB_EI.get(sub).copied(),
        "zc" => ZC_EI.get(sub).copied(),
        _ => return Err(TolLookupError::UnsupportedZone(zone_lower.to_string())),
    };
    Ok(val)
}

/// 特殊偏差带 `j`（轴，返回下偏差 `ei`）与 `J`（孔，返回上偏差 `ES`），单位 μm（D <= 500 mm）
fn special_j_shaft_ei(main: usize, grade: ItGrade) -> Option<f64> {
    if main >= 13 {
        return None;
    }
    const J5_6: [f64; 13] = [
        -2.0, -2.0, -2.0, -3.0, -4.0, -5.0, -7.0, -9.0, -11.0, -13.0, -16.0, -18.0, -20.0,
    ];
    const J7: [f64; 13] = [
        -4.0, -4.0, -5.0, -6.0, -8.0, -10.0, -12.0, -15.0, -18.0, -21.0, -26.0, -28.0, -32.0,
    ];
    const J8: [f64; 13] = [
        -6.0, -8.0, -10.0, -12.0, -13.0, -15.0, -18.0, -20.0, -25.0, -30.0, -36.0, -40.0, -45.0,
    ];
    match grade {
        ItGrade::Numeric(5) | ItGrade::Numeric(6) => Some(J5_6[main]),
        ItGrade::Numeric(7) => Some(J7[main]),
        ItGrade::Numeric(8) => Some(J8[main]),
        _ => None,
    }
}

fn special_j_hole_es(main: usize, grade: ItGrade) -> Option<f64> {
    if main >= 13 {
        return None;
    }
    const J6: [f64; 13] = [
        2.0, 5.0, 5.0, 6.0, 8.0, 10.0, 13.0, 16.0, 18.0, 22.0, 25.0, 29.0, 33.0,
    ];
    const J7: [f64; 13] = [
        4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 18.0, 22.0, 26.0, 30.0, 36.0, 39.0, 43.0,
    ];
    const J8: [f64; 13] = [
        6.0, 10.0, 12.0, 15.0, 20.0, 24.0, 28.0, 34.0, 41.0, 47.0, 55.0, 60.0, 66.0,
    ];
    match grade {
        ItGrade::Numeric(6) => Some(J6[main]),
        ItGrade::Numeric(7) => Some(J7[main]),
        ItGrade::Numeric(8) => Some(J8[main]),
        _ => None,
    }
}

/// ISO 286-1 孔的 Δ 修正值（单位 μm）：`Δ = IT_n - IT_{n-1}`，仅当 D <= 500 mm 且 IT3..IT8 时使用
fn hole_delta_um(d: f64, grade: ItGrade) -> f64 {
    if d > 500.0 {
        return 0.0;
    }
    match grade {
        ItGrade::Numeric(n @ 3..=8) => {
            let it_n = standard_tolerance_um(d, ItGrade::Numeric(n)).unwrap_or(0.0);
            let it_prev = standard_tolerance_um(d, ItGrade::Numeric(n - 1)).unwrap_or(0.0);
            it_n - it_prev
        }
        _ => 0.0,
    }
}

/// 按名义尺寸、公差带字母（孔大写如 `"H"` / `"JS"`，轴小写如 `"g"` / `"js"`）和公差等级查询精确上下偏差
pub fn lookup_iso286(
    nominal_mm: f64,
    zone: &str,
    grade: ItGrade,
) -> Result<Iso286Result, TolLookupError> {
    let zone_trim = zone.trim();
    if zone_trim.is_empty() || !zone_trim.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(TolLookupError::UnsupportedZone(zone_trim.to_string()));
    }
    let is_all_upper = zone_trim.chars().all(|c| c.is_ascii_uppercase());
    let is_all_lower = zone_trim.chars().all(|c| c.is_ascii_lowercase());
    if !is_all_upper && !is_all_lower {
        return Err(TolLookupError::UnsupportedZone(zone_trim.to_string()));
    }
    let is_hole = is_all_upper;
    let zl = zone_trim.to_ascii_lowercase();

    let main = main_band_index(nominal_mm)?;
    let sub = sub_band_index(nominal_mm)?;
    let it_um = standard_tolerance_um(nominal_mm, grade)?;

    let (upper_um, lower_um) = if zl == "js" {
        let half = it_um * 0.5;
        (half, -half)
    } else if zl == "j" {
        if is_hole {
            let es = special_j_hole_es(main, grade).ok_or_else(|| {
                TolLookupError::UnsupportedGrade(format!("{}{}", zone_trim, grade.label()))
            })?;
            (es, es - it_um)
        } else {
            let ei = special_j_shaft_ei(main, grade).ok_or_else(|| {
                TolLookupError::UnsupportedGrade(format!("{}{}", zone_trim, grade.label()))
            })?;
            (ei + it_um, ei)
        }
    } else if matches!(
        zl.as_str(),
        "a" | "b" | "c" | "cd" | "d" | "e" | "ef" | "f" | "fg" | "g" | "h"
    ) {
        let es_shaft = shaft_es_a_to_h(&zl, sub, main)?
            .ok_or_else(|| TolLookupError::OutOfRange(nominal_mm, 500.0))?;
        if is_hole {
            let ei = -es_shaft;
            (ei + it_um, ei)
        } else {
            (es_shaft, es_shaft - it_um)
        }
    } else {
        // k..zc / K..ZC
        let ei_shaft = shaft_ei_k_to_zc(&zl, sub, main, grade)?
            .ok_or_else(|| TolLookupError::OutOfRange(nominal_mm, 500.0))?;
        if is_hole {
            let delta = hole_delta_um(nominal_mm, grade);
            let es_hole = match zl.as_str() {
                "k" => {
                    if nominal_mm <= 500.0 {
                        match grade {
                            ItGrade::Numeric(3..=8) => -ei_shaft + delta,
                            _ => 0.0,
                        }
                    } else {
                        -ei_shaft
                    }
                }
                "m" => {
                    if nominal_mm <= 500.0 {
                        match grade {
                            ItGrade::Numeric(3..=8) => -ei_shaft + delta,
                            _ => -ei_shaft,
                        }
                    } else {
                        -ei_shaft
                    }
                }
                "n" => {
                    if nominal_mm <= 500.0 {
                        match grade {
                            ItGrade::Numeric(3..=8) => -ei_shaft + delta,
                            _ if nominal_mm <= 3.0 => -ei_shaft,
                            _ => 0.0,
                        }
                    } else {
                        -ei_shaft
                    }
                }
                _ => {
                    // P..ZC：D<=500 且 IT3..IT7 加 Δ 修正，其余为 -ei
                    if nominal_mm <= 500.0 && matches!(grade, ItGrade::Numeric(3..=7)) {
                        -ei_shaft + delta
                    } else {
                        -ei_shaft
                    }
                }
            };
            (es_hole, es_hole - it_um)
        } else {
            (ei_shaft + it_um, ei_shaft)
        }
    };

    let upper_dev = (upper_um * 1e-3 * 1e6).round() / 1e6;
    let lower_dev = (lower_um * 1e-3 * 1e6).round() / 1e6;
    let it_mm = (it_um * 1e-3 * 1e6).round() / 1e6;

    let nom_str = format_clean_nominal(nominal_mm);
    let grade_label = grade.label();
    let spec_label = format!("{}{}{}", nom_str, zone_trim, grade_label);

    Ok(Iso286Result {
        nominal: nominal_mm,
        zone: zone_trim.to_string(),
        grade_label,
        is_hole,
        upper_dev,
        lower_dev,
        it_mm,
        spec_label,
    })
}

fn format_clean_nominal(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.4}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// 解析工程简写公差字符串，例如 `40H7`、`Φ25g6`、`Ø50 s6`、`100JS7`、`12cd7`
pub fn parse_iso286_spec(input: &str) -> Result<Iso286Result, TolLookupError> {
    let cleaned: String = input
        .trim()
        .trim_start_matches(['Φ', 'φ', 'Ø', 'ø', '∅', 'D', 'd'])
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Err(TolLookupError::InvalidFormat(input.to_string()));
    }

    // 1. 前缀数字（含小数点）
    let mut i = 0;
    let bytes = cleaned.as_bytes();
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
        i += 1;
    }
    if i == 0 || i >= bytes.len() {
        return Err(TolLookupError::InvalidFormat(input.to_string()));
    }
    let nominal: f64 = cleaned[..i]
        .parse()
        .map_err(|_| TolLookupError::InvalidFormat(input.to_string()))?;

    // 2. 中间基本偏差字母（1~2 位 ASCII 字母）
    let zone_start = i;
    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
        i += 1;
    }
    if i == zone_start || i >= bytes.len() {
        return Err(TolLookupError::InvalidFormat(input.to_string()));
    }
    let zone = &cleaned[zone_start..i];
    let grade_str = &cleaned[i..];
    let grade = ItGrade::parse(grade_str)?;

    lookup_iso286(nominal, zone, grade)
}

/// GB/T 1804 / ISO 2768-1 未注线性公差等级
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneralTolClass {
    /// 精密级 f
    Fine,
    /// 中等级 m（机械制造最常用）
    Medium,
    /// 粗糙级 c
    Coarse,
    /// 最粗级 v
    VeryCoarse,
}

impl GeneralTolClass {
    pub fn code(self) -> &'static str {
        match self {
            Self::Fine => "f",
            Self::Medium => "m",
            Self::Coarse => "c",
            Self::VeryCoarse => "v",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fine => "精密级 (f)",
            Self::Medium => "中等级 (m)",
            Self::Coarse => "粗糙级 (c)",
            Self::VeryCoarse => "最粗级 (v)",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Fine => "GB/T 1804-f",
            Self::Medium => "GB/T 1804-m",
            Self::Coarse => "GB/T 1804-c",
            Self::VeryCoarse => "GB/T 1804-v",
        }
    }
}

/// 查询 GB/T 1804-2000 / ISO 2768-1 线性尺寸极限偏差（返回对称 ±half_tol，单位 mm）
pub fn lookup_gbt1804(nominal_mm: f64, class: GeneralTolClass) -> Result<f64, TolLookupError> {
    if !nominal_mm.is_finite() || nominal_mm < 0.5 || nominal_mm > 4000.0 {
        return Err(TolLookupError::OutOfRange(nominal_mm, 4000.0));
    }
    // 分段：0.5..=3, 3..=6, 6..=30, 30..=120, 120..=400, 400..=1000, 1000..=2000, 2000..=4000
    let band = if nominal_mm <= 3.0 {
        0
    } else if nominal_mm <= 6.0 {
        1
    } else if nominal_mm <= 30.0 {
        2
    } else if nominal_mm <= 120.0 {
        3
    } else if nominal_mm <= 400.0 {
        4
    } else if nominal_mm <= 1000.0 {
        5
    } else if nominal_mm <= 2000.0 {
        6
    } else {
        7
    };

    let val: Option<f64> = match class {
        GeneralTolClass::Fine => [
            Some(0.05),
            Some(0.05),
            Some(0.10),
            Some(0.15),
            Some(0.20),
            Some(0.30),
            Some(0.50),
            None,
        ][band],
        GeneralTolClass::Medium => [
            Some(0.10),
            Some(0.10),
            Some(0.20),
            Some(0.30),
            Some(0.50),
            Some(0.80),
            Some(1.20),
            Some(2.00),
        ][band],
        GeneralTolClass::Coarse => [
            Some(0.20),
            Some(0.30),
            Some(0.50),
            Some(0.80),
            Some(1.20),
            Some(2.00),
            Some(3.00),
            Some(4.00),
        ][band],
        GeneralTolClass::VeryCoarse => [
            None,
            Some(0.50),
            Some(1.00),
            Some(1.50),
            Some(2.50),
            Some(4.00),
            Some(6.00),
            Some(8.00),
        ][band],
    };
    val.ok_or(TolLookupError::GeneralTolUndefined)
}

/// 解析简写如 `GB/T 1804-m`、`1804-f`、`ISO 2768-c`、`2768-v`
pub fn parse_gbt1804_spec(input: &str) -> Option<GeneralTolClass> {
    let low = input.trim().to_ascii_lowercase();
    if low.ends_with("-f") || low == "f" {
        Some(GeneralTolClass::Fine)
    } else if low.ends_with("-m") || low == "m" {
        Some(GeneralTolClass::Medium)
    } else if low.ends_with("-c") || low == "c" {
        Some(GeneralTolClass::Coarse)
    } else if low.ends_with("-v") || low == "v" {
        Some(GeneralTolClass::VeryCoarse)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "expected {}, got {}",
            expected,
            actual
        );
    }

    #[test]
    fn test_classic_iso286_lookups() {
        // 40H7: +0.025 / 0
        let r = parse_iso286_spec("40H7").unwrap();
        assert_close(r.nominal, 40.0);
        assert!(r.is_hole);
        assert_close(r.upper_dev, 0.025);
        assert_close(r.lower_dev, 0.0);

        // 25g6: -0.007 / -0.020
        let r = parse_iso286_spec("Φ25g6").unwrap();
        assert_close(r.nominal, 25.0);
        assert!(!r.is_hole);
        assert_close(r.upper_dev, -0.007);
        assert_close(r.lower_dev, -0.020);

        // 50s6: +0.059 / +0.043
        let r = parse_iso286_spec("50s6").unwrap();
        assert_close(r.upper_dev, 0.059);
        assert_close(r.lower_dev, 0.043);

        // 100JS7: +0.0175 / -0.0175
        let r = parse_iso286_spec("100JS7").unwrap();
        assert_close(r.upper_dev, 0.0175);
        assert_close(r.lower_dev, -0.0175);

        // 40K7 (含 Δ=25-16=9 修正): ES = -2 + 9 = +7 μm, EI = -18 μm
        let r = parse_iso286_spec("40K7").unwrap();
        assert_close(r.upper_dev, 0.007);
        assert_close(r.lower_dev, -0.018);

        // 40P7 (含 Δ=9 修正): ES = -26 + 9 = -17 μm, EI = -42 μm
        let r = parse_iso286_spec("40P7").unwrap();
        assert_close(r.upper_dev, -0.017);
        assert_close(r.lower_dev, -0.042);

        // 大尺寸 800H8: +0.125 / 0
        let r = parse_iso286_spec("800H8").unwrap();
        assert_close(r.upper_dev, 0.125);
        assert_close(r.lower_dev, 0.0);

        // 大尺寸 2500g6: es = -34 μm, IT6 = 110 μm -> -0.034 / -0.144
        let r = parse_iso286_spec("2500g6").unwrap();
        assert_close(r.upper_dev, -0.034);
        assert_close(r.lower_dev, -0.144);

        // 特殊带 J7 / j6 / cd7
        let r = parse_iso286_spec("30J7").unwrap();
        assert_close(r.upper_dev, 0.012);
        assert_close(r.lower_dev, -0.009);
        let r = parse_iso286_spec("30j6").unwrap();
        assert_close(r.upper_dev, 0.009);
        assert_close(r.lower_dev, -0.004);
        let r = parse_iso286_spec("8cd7").unwrap();
        assert_close(r.upper_dev, -0.056);
        assert_close(r.lower_dev, -0.071);
    }

    #[test]
    fn test_iso286_invalid_inputs() {
        assert!(parse_iso286_spec("0H7").is_err());
        assert!(parse_iso286_spec("3500H7").is_err());
        assert!(parse_iso286_spec("40Q7").is_err());
        assert!(parse_iso286_spec("40H19").is_err());
        assert!(parse_iso286_spec("40H").is_err());
        assert!(parse_iso286_spec("invalid").is_err());
    }

    #[test]
    fn test_gbt1804_table() {
        assert_close(lookup_gbt1804(2.5, GeneralTolClass::Fine).unwrap(), 0.05);
        assert_close(lookup_gbt1804(10.0, GeneralTolClass::Medium).unwrap(), 0.20);
        assert_close(lookup_gbt1804(45.0, GeneralTolClass::Medium).unwrap(), 0.30);
        assert_close(lookup_gbt1804(250.0, GeneralTolClass::Coarse).unwrap(), 1.20);
        assert_close(lookup_gbt1804(1500.0, GeneralTolClass::VeryCoarse).unwrap(), 6.0);
        assert!(lookup_gbt1804(2.0, GeneralTolClass::VeryCoarse).is_err());
        assert!(lookup_gbt1804(3000.0, GeneralTolClass::Fine).is_err());
    }
}
