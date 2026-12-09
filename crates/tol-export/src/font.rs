//! 跨平台系统 CJK 字体加载器（供 PDF 矢量文字轮廓与桌面端 UI 复用，零额外字体打包体积）。

use std::path::Path;
use std::sync::Arc;

use ab_glyph::FontVec;

/// 读取系统内置 CJK 字体原始字节（TTC/TTF）
pub fn load_system_cjk_font_bytes() -> Option<Vec<u8>> {
    #[cfg(target_os = "windows")]
    let candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
        r"C:\Windows\Fonts\Deng.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];

    #[cfg(target_os = "macos")]
    let candidates = [
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/STHeiti Medium.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/Library/Fonts/Arial Unicode.ttf",
        "/System/Library/Fonts/Supplemental/Songti.ttc",
    ];

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];

    for p in candidates {
        if Path::new(p).exists() {
            if let Ok(bytes) = std::fs::read(p) {
                if FontVec::try_from_vec_and_index(bytes.clone(), 0).is_ok() {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

/// 加载并解析为 `ab_glyph::FontVec`（兼容 TTC 字体集合 index 0）
pub fn load_system_cjk_font() -> Option<Arc<FontVec>> {
    let bytes = load_system_cjk_font_bytes()?;
    FontVec::try_from_vec_and_index(bytes, 0).ok().map(Arc::new)
}
