//! ZenTol 现代工业精密视觉色板（Studio Light / Precision Dark 双高定主题，严格适配 egui 0.35）。

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, Pos2, Sense, Stroke, StrokeKind, Vec2,
};

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub dark: bool,
    pub surface_bar: Color32,
    pub surface_panel: Color32,
    pub surface_elevated: Color32,
    pub surface_subtle: Color32,
    pub surface_hover: Color32,
    pub canvas_bg: Color32,
    pub canvas_dot: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    /// 品牌主色：深青绿/翡翠蓝
    pub accent: Color32,
    pub accent_soft: Color32,
    pub accent_border: Color32,
    pub accent_text: Color32,
    /// 增环工业蓝
    pub pos_blue: Color32,
    pub pos_soft: Color32,
    /// 减环琥珀橙
    pub neg_amber: Color32,
    pub neg_soft: Color32,
    /// 合格翠绿 / 警告琥珀 / 超差猩红
    pub success: Color32,
    pub success_soft: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
}

impl ThemePalette {
    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            surface_bar: Color32::from_rgb(255, 255, 255),
            surface_panel: Color32::from_rgb(248, 250, 252),
            surface_elevated: Color32::from_rgb(255, 255, 255),
            surface_subtle: Color32::from_rgb(240, 244, 248),
            surface_hover: Color32::from_rgb(228, 235, 243),
            canvas_bg: Color32::from_rgb(245, 248, 251),
            canvas_dot: Color32::from_rgba_unmultiplied(100, 116, 139, 52),
            border: Color32::from_rgb(226, 232, 240),
            border_strong: Color32::from_rgb(203, 213, 225),
            accent: Color32::from_rgb(13, 148, 136),
            accent_soft: Color32::from_rgb(204, 251, 241),
            accent_border: Color32::from_rgb(94, 234, 212),
            accent_text: Color32::from_rgb(15, 118, 110),
            pos_blue: Color32::from_rgb(37, 99, 235),
            pos_soft: Color32::from_rgb(219, 234, 254),
            neg_amber: Color32::from_rgb(217, 119, 6),
            neg_soft: Color32::from_rgb(254, 243, 199),
            success: Color32::from_rgb(5, 150, 105),
            success_soft: Color32::from_rgb(209, 250, 229),
            warning: Color32::from_rgb(217, 119, 6),
            warning_soft: Color32::from_rgb(254, 243, 199),
            danger: Color32::from_rgb(220, 38, 38),
            danger_soft: Color32::from_rgb(254, 226, 226),
            text_primary: Color32::from_rgb(15, 23, 42),
            text_secondary: Color32::from_rgb(71, 85, 105),
            text_muted: Color32::from_rgb(148, 163, 184),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            surface_bar: Color32::from_rgb(20, 25, 34),
            surface_panel: Color32::from_rgb(23, 29, 39),
            surface_elevated: Color32::from_rgb(29, 36, 48),
            surface_subtle: Color32::from_rgb(16, 20, 28),
            surface_hover: Color32::from_rgb(38, 47, 63),
            canvas_bg: Color32::from_rgb(13, 17, 24),
            canvas_dot: Color32::from_rgba_unmultiplied(148, 163, 184, 34),
            border: Color32::from_rgb(39, 48, 63),
            border_strong: Color32::from_rgb(58, 70, 92),
            accent: Color32::from_rgb(20, 184, 166),
            accent_soft: Color32::from_rgba_unmultiplied(20, 184, 166, 44),
            accent_border: Color32::from_rgba_unmultiplied(45, 212, 191, 130),
            accent_text: Color32::from_rgb(94, 234, 212),
            pos_blue: Color32::from_rgb(96, 165, 250),
            pos_soft: Color32::from_rgba_unmultiplied(59, 130, 246, 44),
            neg_amber: Color32::from_rgb(251, 191, 36),
            neg_soft: Color32::from_rgba_unmultiplied(245, 158, 11, 44),
            success: Color32::from_rgb(52, 211, 153),
            success_soft: Color32::from_rgba_unmultiplied(16, 185, 129, 44),
            warning: Color32::from_rgb(251, 191, 36),
            warning_soft: Color32::from_rgba_unmultiplied(245, 158, 11, 46),
            danger: Color32::from_rgb(248, 113, 113),
            danger_soft: Color32::from_rgba_unmultiplied(239, 68, 68, 46),
            text_primary: Color32::from_rgb(241, 245, 249),
            text_secondary: Color32::from_rgb(148, 163, 184),
            text_muted: Color32::from_rgb(100, 116, 139),
        }
    }
}

/// 应用 ZenTol 主题至 `egui 0.35`（严格通过 `ctx.set_theme` 与 `ctx.style_mut_of`）
pub fn apply_zentol_theme(ctx: &egui::Context, dark: bool) {
    let p = ThemePalette::for_mode(dark);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = p.surface_panel;
    visuals.window_fill = p.surface_elevated;
    visuals.faint_bg_color = p.surface_subtle;
    visuals.extreme_bg_color = if dark {
        Color32::from_rgb(12, 16, 23)
    } else {
        Color32::from_rgb(255, 255, 255)
    };
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0, p.border_strong);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if dark { 115 } else { 26 }),
    };
    visuals.window_shadow = visuals.popup_shadow;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, p.accent);

    let r6 = CornerRadius::same(6);
    visuals.widgets.noninteractive.bg_fill = p.surface_panel;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_subtle;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = r6;

    visuals.widgets.inactive.bg_fill = if dark {
        Color32::from_rgb(33, 40, 54)
    } else {
        Color32::from_rgb(241, 245, 249)
    };
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.corner_radius = r6;

    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = p.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.corner_radius = r6;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.accent_text);
    visuals.widgets.active.corner_radius = r6;
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = p.surface_hover;
    visuals.widgets.open.weak_bg_fill = p.surface_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, p.accent_border);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.open.corner_radius = r6;

    let egui_theme = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(egui_theme);
    ctx.style_mut_of(egui_theme, |s| {
        s.visuals = visuals;
        s.spacing.item_spacing = Vec2::new(6.0, 5.0);
        s.spacing.button_padding = Vec2::new(8.5, 4.0);
        s.spacing.interact_size.y = 24.0;
        s.spacing.scroll.bar_width = 7.0;
        s.spacing.scroll.floating = true;
        s.visuals.button_frame = true;
    });
}

/// 顶栏轻通透按钮
pub fn toolbar_btn(ui: &mut egui::Ui, p: &ThemePalette, text: &str, enabled: bool) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(text)
            .size(12.5)
            .color(if enabled { p.text_primary } else { p.text_muted }),
    )
    .fill(Color32::TRANSPARENT)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(6))
    .min_size(Vec2::new(0.0, 26.0));
    ui.add_enabled(enabled, btn)
}

/// 顶栏胶囊开关按钮
pub fn toolbar_toggle(ui: &mut egui::Ui, p: &ThemePalette, active: bool, text: &str) -> egui::Response {
    let (fill, stroke, fg) = if active {
        (p.accent_soft, Stroke::new(1.0, p.accent_border), p.accent_text)
    } else {
        (Color32::TRANSPARENT, Stroke::NONE, p.text_secondary)
    };
    let btn = egui::Button::new(egui::RichText::new(text).size(12.5).color(fg))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(0.0, 26.0));
    ui.add(btn)
}

/// 分段胶囊槽内的子选项按钮（如 关于 / 快捷键）
pub fn segment_tab(ui: &mut egui::Ui, p: &ThemePalette, active: bool, text: &str) -> egui::Response {
    let (fill, stroke, fg) = if active {
        (
            p.surface_elevated,
            Stroke::new(1.0, if p.dark { p.accent_border } else { p.border_strong }),
            p.accent_text,
        )
    } else {
        (Color32::TRANSPARENT, Stroke::NONE, p.text_secondary)
    };
    let btn = egui::Button::new(egui::RichText::new(text).size(12.5).color(fg))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(5))
        .min_size(Vec2::new(0.0, 23.0));
    ui.add(btn)
}

/// 品牌主强调按钮
pub fn primary_btn(ui: &mut egui::Ui, p: &ThemePalette, text: &str) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(text)
            .size(12.0)
            .strong()
            .color(Color32::WHITE),
    )
    .fill(p.accent)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(6))
    .min_size(Vec2::new(0.0, 24.0));
    ui.add(btn)
}

/// 柔和竖分割线
pub fn subtle_vsep(ui: &mut egui::Ui, p: &ThemePalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 18.0), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [Pos2::new(x, rect.min.y + 1.0), Pos2::new(x, rect.max.y - 1.0)],
        Stroke::new(1.0, p.border),
    );
}

/// 小圆角复选框（14x14 矢量绘制）
pub fn mini_check(ui: &mut egui::Ui, p: &ThemePalette, checked: &mut bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::click());
    if resp.clicked() {
        *checked = !*checked;
    }
    let painter = ui.painter();
    let box_rect = rect.shrink(0.5);
    if *checked {
        painter.rect_filled(box_rect, CornerRadius::same(4), p.accent);
        let c = box_rect.center();
        let tick = Stroke::new(1.6, Color32::WHITE);
        painter.line_segment([Pos2::new(c.x - 3.3, c.y + 0.1), Pos2::new(c.x - 0.8, c.y + 2.6)], tick);
        painter.line_segment([Pos2::new(c.x - 0.8, c.y + 2.6), Pos2::new(c.x + 3.5, c.y - 2.5)], tick);
    } else {
        let fill = if resp.hovered() { p.surface_hover } else { Color32::TRANSPARENT };
        painter.rect_filled(box_rect, CornerRadius::same(4), fill);
        painter.rect_stroke(
            box_rect,
            CornerRadius::same(4),
            Stroke::new(1.2, p.border_strong),
            StrokeKind::Inside,
        );
    }
    resp
}

/// 分区小标题与右侧轻徽章
pub fn section_header(ui: &mut egui::Ui, p: &ThemePalette, title: &str, badge: Option<&str>) {
    ui.horizontal(|ui| {
        let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 13.0), Sense::hover());
        ui.painter()
            .rect_filled(bar_rect, CornerRadius::same(2), p.accent);
        ui.label(
            egui::RichText::new(title)
                .size(12.5)
                .strong()
                .color(p.text_primary),
        );
        if let Some(b) = badge {
            egui::Frame::new()
                .fill(p.surface_subtle)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(6, 1))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(b)
                            .size(10.5)
                            .color(p.text_secondary),
                    );
                });
        }
    });
}

/// 圆角徽章标签
pub fn pill_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).strong().color(fg));
        });
}

/// 在矩形内绘制高质感点阵网格
pub fn paint_dot_grid(painter: &egui::Painter, rect: egui::Rect, p: &ThemePalette) {
    let step = 22.0_f32;
    let x0 = (rect.min.x / step).ceil() * step;
    let y0 = (rect.min.y / step).ceil() * step;
    let mut x = x0;
    while x < rect.max.x {
        let mut y = y0;
        while y < rect.max.y {
            painter.circle_filled(Pos2::new(x, y), 1.0, p.canvas_dot);
            y += step;
        }
        x += step;
    }
}

/// 渲染小号图标按钮（20x20）
pub fn mini_icon_btn(
    ui: &mut egui::Ui,
    p: &ThemePalette,
    glyph: &str,
    danger_hover: bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        let bg = if danger_hover {
            p.danger_soft
        } else {
            p.surface_hover
        };
        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
    }
    let fg = if hovered && danger_hover {
        p.danger
    } else if hovered {
        p.text_primary
    } else {
        p.text_muted
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(12.0),
        fg,
    );
    resp.on_hover_text(tooltip)
}
