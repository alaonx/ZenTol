<p align="center">
  <img src="assets/app_icon_512.png" alt="ZenTol Logo" width="72" height="72" />
</p>

<h1 align="center">ZenTol</h1>

<p align="center">
  <strong>可视化 1D 尺寸链与百万次蒙特卡洛公差分析器</strong>
</p>

<p align="center">
  完全本地离线 · 极值法 / RSS / 百万次蒙特卡洛 · A4 矢量 PDF 计算书 · 单文件 7.89 MB · 零 VC++ 依赖
</p>

<p align="center">
  <a href="https://github.com/alaonx/ZenTol/releases"><img src="https://img.shields.io/badge/version-v0.1.1-0d9488?style=flat-square" alt="Version" height="20" /></a>&nbsp;
  <a href="https://github.com/alaonx/ZenTol/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-10b981?style=flat-square" alt="License" height="20" /></a>&nbsp;
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-475569?style=flat-square" alt="Platform" height="20" />&nbsp;
  <img src="https://img.shields.io/badge/Windows%20x64-7.89%20MB-0f172a?style=flat-square" alt="Binary Size" height="20" />&nbsp;
  <a href="https://github.com/alaonx/ZenTol/stargazers"><img src="https://img.shields.io/github/stars/alaonx/ZenTol?style=flat-square&logo=github&label=Stars&color=f59e0b" alt="GitHub Stars" height="20" /></a>
</p>

<p align="center">
  <a href="https://github.com/alaonx/ZenTol/releases">下载最新版</a> ·
  <a href="https://github.com/alaonx/ZenTol/issues">反馈问题与建议</a> ·
  觉得好用？欢迎点个 <a href="https://github.com/alaonx/ZenTol">⭐ Star</a> 支持开源
</p>

## 界面预览

### 深色主题 · 1D 闭合环画布 + 蒙特卡洛直方图与敏感度龙卷风图
![ZenTol 深色主题界面](assets/screenshots/preview_dark.png)

### 浅色高定主题 · 参数编辑与公差分析仪表盘
![ZenTol 浅色主题界面](assets/screenshots/preview_light.png)

---

## 核心特性

- **交互式 1D 尺寸链闭合环画布**
  - 按名义尺寸比例自动绘制增环、减环与封闭环，状态徽章实时反馈合格或超差风险；
  - 支持导入 PNG/JPG 装配剖面图作为半透明参考底图，画布、组成环表格与敏感度排行三向点击高亮联动，并可上下拖拽环层级防止标注遮挡。
- **内置 GB/T 1800 (ISO 286) 与 GB/T 1804 (ISO 2768) 标准查表**
  - 在组成环单元格中直接键入 `40H7`、`25g6`、`50s6`、`100JS7` 或 `GB/T 1804-m` 回车即可自动解析精确上下偏差；
  - 内置极限配合速查与未注公差一键填充弹窗。
- **三合一高速公差求解引擎**
  - 同步输出 **极值法 (WC)**、**概率法 (RSS / Bender 修正 k×RSS)** 与 **100 万次毫秒级蒙特卡洛仿真**（支持正态、均匀、对称三角分布）；
  - 实时绘制分布直方图（拟合高斯曲线 + LSL/USL 规格线 + 超差区标红）与 **方差贡献度龙卷风排行**，一眼定位关键公差环。
- **印刷级 A4 矢量 PDF 工程计算书与工程持久化**
  - 纯原生生成清晰锐利的 A4 矢量 PDF 评审计算书（含闭合环示意图、组成环明细表、求解汇总、直方图、龙卷风图及签核栏）；
  - 同步支持 Markdown 计算书、Excel 友好型 CSV 明细及 `.zentol` 工程文件存取；
  - 内置 3 套经典机械装配尺寸链模板，支持中英双语与深/浅双主题。

---

## 从源码构建

```bash
cargo test --workspace
cargo build --release -p tol-app
```

## 支持与反馈

> [!TIP]
> 如果 **ZenTol** 帮到了你的日常尺寸链校核、公差仿真或计算书输出工作，欢迎点击页面右上角的 **⭐ Star** 支持一下！
> 你的每一颗 Star 都是我们持续维护这一套纯原生、完全离线、无广告开源工业工具的最大动力。
>
> 如有新的公差分布模型需求或工程计算书优化建议，欢迎随时提交 [GitHub Issues](https://github.com/alaonx/ZenTol/issues)，也欢迎把项目分享给身边的机械 / 结构工程师同行。

## Zen 极简工业工具家族

全部纯 Rust 原生构建、完全本地离线、Apache-2.0 开源——如果喜欢这一套极简工业工具，欢迎逐个点亮 ⭐ Star：

| 项目 | 核心定位 | 格式 / 能力亮点 |
| :--- | :--- | :--- |
| **[ZenCAD](https://github.com/alaonx/ZenCAD)** | 旗舰轻量级完整 2D + 3D 离线 CAD | DWG / DXF / STEP / IGES / STL / 3MF / glTF / PDF 创建与编辑 |
| **[Zen2D](https://github.com/alaonx/Zen2D)** | 2D CAD 无限画布极速看图器 | DWG / DXF + 原生多页 PDF + 图片混排、叠图比对与精准测量 |
| **[Zen3D](https://github.com/alaonx/Zen3D)** | 离线轻量 3D CAD 看图与审图器 | STEP / IGES / STL / OBJ / 3MF / glTF 实心剖切、爆炸图与算重 |
| **[ZenSpec](https://github.com/alaonx/ZenSpec)** | 机械工程师 Spotlight 级离线速查面板 | 公差配合、螺纹底孔、标准件、型材算重与切削参数秒查 |
| **[ZenTol](https://github.com/alaonx/ZenTol)**（当前仓库） | 可视化 1D 尺寸链与公差分析器 | 极值法 / RSS / 百万次蒙特卡洛仿真与 A4 矢量 PDF 计算书 |
| **[ZenNest](https://github.com/alaonx/ZenNest)** | 激光钣金审图核价与下料排料工具 | DXF / DWG 工艺质检高亮、自动算量报价与 1D 型材排料 |

## 隐私与开源协议

- **完全离线**：所有尺寸链工程与仿真数据 100% 本地处理，绝不上传；仅在「关于」窗口支持用户手动检查 GitHub Releases 新版本。
- **开源协议**：[Apache License 2.0](LICENSE)
