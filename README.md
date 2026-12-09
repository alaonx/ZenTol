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
  <img src="https://img.shields.io/badge/version-v0.1.1-0d9488?style=flat-square" alt="Version" height="20" />&nbsp;
  <img src="https://img.shields.io/badge/license-Apache--2.0-10b981?style=flat-square" alt="License" height="20" />&nbsp;
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-475569?style=flat-square" alt="Platform" height="20" />&nbsp;
  <img src="https://img.shields.io/badge/Windows%20x64-7.89%20MB-0f172a?style=flat-square" alt="Binary Size" height="20" />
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

## 隐私与开源协议

- **完全离线**：所有尺寸链工程与仿真数据 100% 本地处理，绝不上传；仅在「关于」窗口支持用户手动检查 GitHub Releases 新版本。
- **开源协议**：[Apache License 2.0](LICENSE)
