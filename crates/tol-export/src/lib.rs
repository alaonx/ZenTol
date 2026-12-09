//! ZenTol 工程计算书导出模块：纯 Rust 矢量 A4 PDF（含中文字形轮廓与双图表）+ Markdown + CSV。

pub mod font;
pub mod pdf;
pub mod text_report;

pub use ab_glyph::FontVec;
pub use font::{load_system_cjk_font, load_system_cjk_font_bytes};
pub use pdf::{ExportError, export_pdf, render_pdf_bytes};
pub use text_report::{export_csv, export_markdown, write_csv_file, write_markdown_file};
