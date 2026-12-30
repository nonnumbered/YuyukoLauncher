use crate::model::ThemeVariant;
use egui::{
    epaint::{Mesh, Vertex},
    Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2,
};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg_top: Color32,
    pub bg_mid: Color32,
    pub bg_bottom: Color32,
    pub card_fill: Color32,
    pub card_fill_hover: Color32,
    pub card_stroke: Color32,
    pub card_stroke_active: Color32,
    pub panel_fill: Color32,
    pub surface_tint: Color32,
    pub chip_fill: Color32,
    pub chip_active: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub pink: Color32,
    pub pink_soft: Color32,
    pub pink_deep: Color32,
    pub blue: Color32,
    pub blue_soft: Color32,
    pub blue_deep: Color32,
    pub ready_green: Color32,
    pub running_gold: Color32,
    pub missing_rose: Color32,
    pub shadow: Color32,
    pub is_dark: bool,
    pub twilight_t: f32,
}

impl Palette {
    pub fn for_variant(variant: ThemeVariant) -> Self {
        match variant {
            ThemeVariant::Hakugyokurou => Self {
                // Yuyuko's iconic airy light-blue kimono & pale sakura pink palette
                bg_top: Color32::from_rgb(209, 236, 252),
                bg_mid: Color32::from_rgb(233, 243, 255),
                bg_bottom: Color32::from_rgb(253, 224, 240),
                card_fill: Color32::from_rgba_unmultiplied(255, 252, 255, 226),
                card_fill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 246),
                card_stroke: Color32::from_rgba_unmultiplied(150, 206, 240, 175),
                card_stroke_active: Color32::from_rgb(240, 114, 166),
                panel_fill: Color32::from_rgba_unmultiplied(249, 252, 255, 232),
                surface_tint: Color32::from_rgba_unmultiplied(252, 231, 243, 180),
                chip_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 196),
                chip_active: Color32::from_rgb(240, 118, 168),
                text_primary: Color32::from_rgb(44, 38, 76),
                text_secondary: Color32::from_rgb(89, 82, 124),
                text_muted: Color32::from_rgb(131, 124, 162),
                pink: Color32::from_rgb(239, 108, 162),
                pink_soft: Color32::from_rgb(252, 205, 227),
                pink_deep: Color32::from_rgb(201, 70, 129),
                blue: Color32::from_rgb(90, 182, 234),
                blue_soft: Color32::from_rgb(196, 233, 253),
                blue_deep: Color32::from_rgb(42, 126, 184),
                ready_green: Color32::from_rgb(42, 168, 134),
                running_gold: Color32::from_rgb(230, 148, 42),
                missing_rose: Color32::from_rgb(214, 96, 122),
                shadow: Color32::from_rgba_unmultiplied(128, 152, 202, 46),
                is_dark: false,
                twilight_t: 0.0,
            },
            ThemeVariant::SaigyouTwilight => Self {
                // Soft twilight blue-periwinkle sky with luminous sakura pink blossoms
                bg_top: Color32::from_rgb(40, 52, 92),
                bg_mid: Color32::from_rgb(56, 58, 104),
                bg_bottom: Color32::from_rgb(92, 58, 96),
                card_fill: Color32::from_rgba_unmultiplied(46, 54, 90, 218),
                card_fill_hover: Color32::from_rgba_unmultiplied(60, 68, 110, 238),
                card_stroke: Color32::from_rgba_unmultiplied(140, 206, 245, 110),
                card_stroke_active: Color32::from_rgb(255, 152, 198),
                panel_fill: Color32::from_rgba_unmultiplied(36, 44, 78, 236),
                surface_tint: Color32::from_rgba_unmultiplied(122, 84, 124, 96),
                chip_fill: Color32::from_rgba_unmultiplied(62, 74, 118, 210),
                chip_active: Color32::from_rgb(240, 122, 176),
                text_primary: Color32::from_rgb(245, 246, 255),
                text_secondary: Color32::from_rgb(206, 214, 240),
                text_muted: Color32::from_rgb(154, 166, 204),
                pink: Color32::from_rgb(252, 142, 192),
                pink_soft: Color32::from_rgb(112, 66, 102),
                pink_deep: Color32::from_rgb(255, 182, 216),
                blue: Color32::from_rgb(125, 211, 252),
                blue_soft: Color32::from_rgb(52, 92, 134),
                blue_deep: Color32::from_rgb(176, 230, 255),
                ready_green: Color32::from_rgb(96, 224, 184),
                running_gold: Color32::from_rgb(255, 198, 92),
                missing_rose: Color32::from_rgb(248, 132, 158),
                shadow: Color32::from_rgba_unmultiplied(14, 16, 36, 95),
                is_dark: true,
                twilight_t: 1.0,
            },
        }
    }

    pub fn blended(twilight_t: f32) -> Self {
        let t = twilight_t.clamp(0.0, 1.0);
        if t <= 0.001 {
            return Self::for_variant(ThemeVariant::Hakugyokurou);
        }
        if t >= 0.999 {
            return Self::for_variant(ThemeVariant::SaigyouTwilight);
        }
        let a = Self::for_variant(ThemeVariant::Hakugyokurou);
        let b = Self::for_variant(ThemeVariant::SaigyouTwilight);
        Self {
            bg_top: lerp_color(a.bg_top, b.bg_top, t),
            bg_mid: lerp_color(a.bg_mid, b.bg_mid, t),
            bg_bottom: lerp_color(a.bg_bottom, b.bg_bottom, t),
            card_fill: lerp_color(a.card_fill, b.card_fill, t),
            card_fill_hover: lerp_color(a.card_fill_hover, b.card_fill_hover, t),
            card_stroke: lerp_color(a.card_stroke, b.card_stroke, t),
            card_stroke_active: lerp_color(a.card_stroke_active, b.card_stroke_active, t),
            panel_fill: lerp_color(a.panel_fill, b.panel_fill, t),
            surface_tint: lerp_color(a.surface_tint, b.surface_tint, t),
            chip_fill: lerp_color(a.chip_fill, b.chip_fill, t),
            chip_active: lerp_color(a.chip_active, b.chip_active, t),
            text_primary: lerp_color(a.text_primary, b.text_primary, t),
            text_secondary: lerp_color(a.text_secondary, b.text_secondary, t),
            text_muted: lerp_color(a.text_muted, b.text_muted, t),
            pink: lerp_color(a.pink, b.pink, t),
            pink_soft: lerp_color(a.pink_soft, b.pink_soft, t),
            pink_deep: lerp_color(a.pink_deep, b.pink_deep, t),
            blue: lerp_color(a.blue, b.blue, t),
            blue_soft: lerp_color(a.blue_soft, b.blue_soft, t),
            blue_deep: lerp_color(a.blue_deep, b.blue_deep, t),
            ready_green: lerp_color(a.ready_green, b.ready_green, t),
            running_gold: lerp_color(a.running_gold, b.running_gold, t),
            missing_rose: lerp_color(a.missing_rose, b.missing_rose, t),
            shadow: lerp_color(a.shadow, b.shadow, t),
            is_dark: t >= 0.5,
            twilight_t: t,
        }
    }
}

/// Frame-rate independent exponential smoothing toward `target`.
/// Returns `true` while still moving, and snaps cleanly when settled.
#[inline]
pub fn exp_approach(current: &mut f32, target: f32, speed: f32, dt: f32) -> bool {
    let diff = target - *current;
    if diff.abs() <= 0.0015 {
        *current = target;
        false
    } else {
        let factor = 1.0 - (-speed * dt.clamp(0.0, 0.08)).exp();
        *current += diff * factor;
        true
    }
}

#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

#[inline]
pub fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

pub fn apply_egui_style(ctx: &egui::Context, p: &Palette) {
    let mut visuals = if p.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = p.panel_fill;
    visuals.window_stroke = Stroke::new(1.2, p.card_stroke);
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.extreme_bg_color = if p.is_dark {
        Color32::from_rgb(30, 36, 66)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 225)
    };
    visuals.faint_bg_color = p.surface_tint;
    visuals.selection.bg_fill = if p.is_dark {
        Color32::from_rgba_unmultiplied(252, 142, 192, 90)
    } else {
        Color32::from_rgba_unmultiplied(239, 108, 162, 68)
    };
    visuals.selection.stroke = Stroke::new(1.2, p.pink);

    visuals.widgets.noninteractive.bg_fill = p.card_fill;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.card_stroke);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(12);

    visuals.widgets.inactive.bg_fill = p.chip_fill;
    visuals.widgets.inactive.weak_bg_fill = p.chip_fill;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.card_stroke);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = if p.is_dark {
        Color32::from_rgb(76, 86, 134)
    } else {
        Color32::from_rgb(255, 240, 248)
    };
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.4, p.pink);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

    visuals.widgets.active.bg_fill = p.pink_soft;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, p.pink_deep);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    visuals.override_text_color = Some(p.text_primary);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 7.0;
    style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(12.0));
    style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(egui::TextStyle::Button, semibold_font(13.0));
    style.text_styles.insert(egui::TextStyle::Heading, semibold_font(18.0));
    style.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(13.0));
    ctx.set_style(style);
}

pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

pub fn load_windows_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::empty();

    // Load primary Latin UI font (Segoe UI, with safe Windows fallbacks) + Semibold,
    // and only the FIRST available Japanese font (~10-14 MB instead of loading redundant CJK fonts).
    let mut regular_font: Option<&'static str> = None;
    for (name, path) in [
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("arial", r"C:\Windows\Fonts\arial.ttf"),
        ("tahoma", r"C:\Windows\Fonts\tahoma.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_string(), egui::FontData::from_owned(bytes).into());
            regular_font = Some(name);
            break;
        }
    }

    let mut semibold_loaded = false;
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisb.ttf") {
        fonts
            .font_data
            .insert("segoe_sb".to_string(), egui::FontData::from_owned(bytes).into());
        semibold_loaded = true;
    }

    let mut jp_font: Option<&'static str> = None;
    for (name, path) in [
        ("yu_gothic_m", r"C:\Windows\Fonts\YuGothM.ttc"),
        ("noto_jp", r"C:\Windows\Fonts\NotoSansJP-VF.ttf"),
        ("meiryo", r"C:\Windows\Fonts\meiryo.ttc"),
        ("ms_gothic", r"C:\Windows\Fonts\msgothic.ttc"),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_string(), egui::FontData::from_owned(bytes).into());
            jp_font = Some(name);
            break;
        }
    }

    // Proportional family: Segoe UI Regular -> primary JP font
    let mut prop = Vec::with_capacity(2);
    if let Some(reg) = regular_font {
        prop.push(reg.to_string());
    }
    if let Some(jp) = jp_font {
        prop.push(jp.to_string());
    }

    // Semibold family: Segoe UI Semibold -> Segoe UI -> primary JP font
    let mut sb_family = Vec::with_capacity(3);
    if semibold_loaded {
        sb_family.push("segoe_sb".to_string());
    }
    if let Some(reg) = regular_font {
        sb_family.push(reg.to_string());
    }
    if let Some(jp) = jp_font {
        sb_family.push(jp.to_string());
    }
    if sb_family.is_empty() {
        sb_family = prop.clone();
    }

    // Monospace reuses the loaded proportional fonts (avoids loading an unused monospace TTF into RAM)
    let mono = prop.clone();

    fonts.families.insert(egui::FontFamily::Proportional, prop);
    fonts
        .families
        .insert(egui::FontFamily::Name("semibold".into()), sb_family);
    fonts.families.insert(egui::FontFamily::Monospace, mono);

    ctx.set_fonts(fonts);
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    // `egui::Color32` stores premultiplied RGBA channels, so interpolating channels linearly
    // and reconstructing with `from_rgba_premultiplied` avoids double-premultiplying alpha.
    let r = (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8;
    let g = (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8;
    let bl = (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8;
    let al = (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(r, g, bl, al)
}

pub fn paint_vertical_gradient(painter: &Painter, rect: Rect, top: Color32, mid: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    let mid_y = rect.top() + rect.height() * 0.48;
    let tl = Vertex { pos: rect.left_top(), uv: Pos2::ZERO, color: top };
    let tr = Vertex { pos: rect.right_top(), uv: Pos2::ZERO, color: top };
    let ml = Vertex { pos: Pos2::new(rect.left(), mid_y), uv: Pos2::ZERO, color: mid };
    let mr = Vertex { pos: Pos2::new(rect.right(), mid_y), uv: Pos2::ZERO, color: mid };
    let bl = Vertex { pos: rect.left_bottom(), uv: Pos2::ZERO, color: bottom };
    let br = Vertex { pos: rect.right_bottom(), uv: Pos2::ZERO, color: bottom };

    mesh.vertices.extend_from_slice(&[tl, tr, ml, mr, bl, br]);
    mesh.indices.extend_from_slice(&[0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5]);
    painter.add(mesh);
}

fn bilerp_color(rect: Rect, pos: Pos2, c_tl: Color32, c_tr: Color32, c_bl: Color32, c_br: Color32) -> Color32 {
    let tx = if rect.width() > 0.0 {
        ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ty = if rect.height() > 0.0 {
        ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let top = lerp_color(c_tl, c_tr, tx);
    let bottom = lerp_color(c_bl, c_br, tx);
    lerp_color(top, bottom, ty)
}

// Precomputed quarter-arc unit circle points (cos, sin) for 0..=PI/2 (7 segments).
const QUARTER_ARC_8: [(f32, f32); 8] = [
    (1.0, 0.0),
    (0.974_927_9, 0.222_520_9),
    (0.900_968_9, 0.433_883_7),
    (0.781_831_5, 0.623_489_8),
    (0.623_489_8, 0.781_831_5),
    (0.433_883_7, 0.900_968_9),
    (0.222_520_9, 0.974_927_9),
    (0.0, 1.0),
];

// Precomputed 24-segment unit circle for radial glows (zero per-frame trig).
const UNIT_CIRCLE_24: [(f32, f32); 24] = {
    use std::f32::consts::FRAC_1_SQRT_2;
    [
        (1.0, 0.0),
        (0.965_925_8, 0.258_819),
        (0.866_025_4, 0.5),
        (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (0.5, 0.866_025_4),
        (0.258_819, 0.965_925_8),
        (0.0, 1.0),
        (-0.258_819, 0.965_925_8),
        (-0.5, 0.866_025_4),
        (-FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (-0.866_025_4, 0.5),
        (-0.965_925_8, 0.258_819),
        (-1.0, 0.0),
        (-0.965_925_8, -0.258_819),
        (-0.866_025_4, -0.5),
        (-FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
        (-0.5, -0.866_025_4),
        (-0.258_819, -0.965_925_8),
        (0.0, -1.0),
        (0.258_819, -0.965_925_8),
        (0.5, -0.866_025_4),
        (FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
        (0.866_025_4, -0.5),
        (0.965_925_8, -0.258_819),
    ]
};

// Precomputed 5-fold symmetry unit directions for sakura blossoms.
const PETAL_DIRS_5: [(f32, f32); 5] = [
    (1.0, 0.0),
    (0.309_017, 0.951_056_5),
    (-0.809_017, 0.587_785_3),
    (-0.809_017, -0.587_785_3),
    (0.309_017, -0.951_056_5),
];

// Precomputed 10-point star unit directions starting at -PI/2.
const STAR_DIRS_10: [(f32, f32); 10] = [
    (0.0, -1.0),
    (0.587_785_3, -0.809_017),
    (0.951_056_5, -0.309_017),
    (0.951_056_5, 0.309_017),
    (0.587_785_3, 0.809_017),
    (0.0, 1.0),
    (-0.587_785_3, 0.809_017),
    (-0.951_056_5, 0.309_017),
    (-0.951_056_5, -0.309_017),
    (-0.587_785_3, -0.809_017),
];

/// Paints a rounded rectangle with a smooth bilinear corner gradient and zero sharp overhang.
#[allow(clippy::too_many_arguments)]
pub fn paint_rounded_gradient(
    painter: &Painter,
    rect: Rect,
    r_nw: f32,
    r_ne: f32,
    r_se: f32,
    r_sw: f32,
    c_tl: Color32,
    c_tr: Color32,
    c_bl: Color32,
    c_br: Color32,
) {
    let max_r = (rect.width().min(rect.height()) * 0.5).max(0.0);
    let r_nw = r_nw.clamp(0.0, max_r);
    let r_ne = r_ne.clamp(0.0, max_r);
    let r_se = r_se.clamp(0.0, max_r);
    let r_sw = r_sw.clamp(0.0, max_r);

    let mut ring = [Pos2::ZERO; 32];
    let mut ring_len = 0usize;

    // Clockwise perimeter using precomputed quarter-arc table (zero trig & zero heap Vec)
    let nw_c = Pos2::new(rect.left() + r_nw, rect.top() + r_nw);
    if r_nw <= 0.1 {
        ring[ring_len] = nw_c;
        ring_len += 1;
    } else {
        for &(c, s) in &QUARTER_ARC_8 {
            ring[ring_len] = Pos2::new(nw_c.x - c * r_nw, nw_c.y - s * r_nw);
            ring_len += 1;
        }
    }

    let ne_c = Pos2::new(rect.right() - r_ne, rect.top() + r_ne);
    if r_ne <= 0.1 {
        ring[ring_len] = ne_c;
        ring_len += 1;
    } else {
        for &(c, s) in &QUARTER_ARC_8 {
            ring[ring_len] = Pos2::new(ne_c.x + s * r_ne, ne_c.y - c * r_ne);
            ring_len += 1;
        }
    }

    let se_c = Pos2::new(rect.right() - r_se, rect.bottom() - r_se);
    if r_se <= 0.1 {
        ring[ring_len] = se_c;
        ring_len += 1;
    } else {
        for &(c, s) in &QUARTER_ARC_8 {
            ring[ring_len] = Pos2::new(se_c.x + c * r_se, se_c.y + s * r_se);
            ring_len += 1;
        }
    }

    let sw_c = Pos2::new(rect.left() + r_sw, rect.bottom() - r_sw);
    if r_sw <= 0.1 {
        ring[ring_len] = sw_c;
        ring_len += 1;
    } else {
        for &(c, s) in &QUARTER_ARC_8 {
            ring[ring_len] = Pos2::new(sw_c.x - s * r_sw, sw_c.y + c * r_sw);
            ring_len += 1;
        }
    }

    let center = rect.center();
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(ring_len + 1);
    mesh.indices.reserve(ring_len * 3);
    mesh.vertices.push(Vertex {
        pos: center,
        uv: Pos2::ZERO,
        color: bilerp_color(rect, center, c_tl, c_tr, c_bl, c_br),
    });

    for &pt in &ring[..ring_len] {
        mesh.vertices.push(Vertex {
            pos: pt,
            uv: Pos2::ZERO,
            color: bilerp_color(rect, pt, c_tl, c_tr, c_bl, c_br),
        });
    }

    let n = ring_len as u32;
    for i in 0..n {
        let next = (i + 1) % n;
        mesh.indices.extend_from_slice(&[0, 1 + i, 1 + next]);
    }

    painter.add(mesh);
}

/// Paints a sleek custom Yuyuko title-bar button (minimize, maximize/restore, close).
pub fn paint_window_control_icon(
    painter: &Painter,
    center: Pos2,
    kind: u8, // 0 = min, 1 = max, 2 = restore, 3 = close
    color: Color32,
) {
    let stroke = Stroke::new(1.35, color);
    match kind {
        0 => {
            painter.line_segment(
                [Pos2::new(center.x - 5.0, center.y + 0.5), Pos2::new(center.x + 5.0, center.y + 0.5)],
                stroke,
            );
        }
        1 => {
            let r = Rect::from_center_size(center, Vec2::splat(9.5));
            painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Middle);
        }
        2 => {
            let back = Rect::from_center_size(center + Vec2::new(1.8, -1.8), Vec2::splat(7.5));
            let front = Rect::from_center_size(center + Vec2::new(-1.5, 1.5), Vec2::splat(7.5));
            painter.line_segment([back.left_top(), back.right_top()], stroke);
            painter.line_segment([back.right_top(), back.right_bottom()], stroke);
            painter.rect_stroke(front, CornerRadius::same(1), stroke, StrokeKind::Middle);
        }
        _ => {
            let d = 4.6;
            painter.line_segment(
                [Pos2::new(center.x - d, center.y - d), Pos2::new(center.x + d, center.y + d)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(center.x + d, center.y - d), Pos2::new(center.x - d, center.y + d)],
                stroke,
            );
        }
    }
}

/// Crisp vector UI icons (13x13 optical box) for consistent alignment across toolbars.
pub fn paint_ui_icon(painter: &Painter, center: Pos2, kind: &str, color: Color32, active: bool) {
    paint_ui_icon_rotated(painter, center, kind, color, active, 0.0);
}

/// Vector UI icon with optional rotation (used for subtle gear spin & theme transitions).
pub fn paint_ui_icon_rotated(
    painter: &Painter,
    center: Pos2,
    kind: &str,
    color: Color32,
    active: bool,
    angle_offset: f32,
) {
    let c = Pos2::new(center.x.round(), center.y.round());
    let stroke = Stroke::new(1.25, color);
    match kind {
        "sun" => {
            painter.circle_filled(c, 2.7, color);
            for i in 0..8 {
                let a = angle_offset + (i as f32) * (TAU / 8.0);
                let dir = Vec2::new(a.cos(), a.sin());
                painter.line_segment([c + dir * 4.5, c + dir * 6.3], Stroke::new(1.2, color));
            }
        }
        "moon" => {
            let segs = 18;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = angle_offset - 0.35 + (i as f32 / segs as f32) * (PI * 1.38);
                pts.push(c + Vec2::new(a.cos() * 5.2, a.sin() * 5.2));
            }
            painter.add(egui::Shape::line(pts, stroke));
            let mut inner = Vec::with_capacity(15);
            let ca = angle_offset.cos();
            let sa = angle_offset.sin();
            let offset = c + Vec2::new(2.2 * ca - (-1.8) * sa, 2.2 * sa + (-1.8) * ca);
            for i in 0..=14 {
                let a = angle_offset + 0.65 + (i as f32 / 14.0) * (PI * 0.92);
                inner.push(offset + Vec2::new(a.cos() * 4.1, a.sin() * 4.1));
            }
            painter.add(egui::Shape::line(inner, stroke));
        }
        "gear" => {
            // Single clean 6-tooth cog outline (no overlapping strokes) + crisp center hole
            let mut pts = Vec::with_capacity(36);
            let r_valley = 4.25_f32;
            let r_tooth = 6.05_f32;
            for i in 0..6 {
                let a0 = angle_offset + (i as f32) * (TAU / 6.0) - PI * 0.5;
                let profile = [
                    (a0 - 0.30, r_valley),
                    (a0 - 0.21, r_valley),
                    (a0 - 0.13, r_tooth),
                    (a0 + 0.13, r_tooth),
                    (a0 + 0.21, r_valley),
                    (a0 + 0.30, r_valley),
                ];
                for (a, r) in profile {
                    pts.push(c + Vec2::new(a.cos() * r, a.sin() * r));
                }
            }
            painter.add(egui::Shape::closed_line(pts, stroke));
            painter.circle_stroke(c, 2.0, stroke);
        }
        "list" => {
            for dy in [-3.5_f32, 0.0, 3.5] {
                painter.line_segment(
                    [Pos2::new(c.x - 5.5, c.y + dy), Pos2::new(c.x + 5.5, c.y + dy)],
                    Stroke::new(1.3, color),
                );
            }
        }
        "grid" => {
            for gx in [-3.2_f32, 3.2] {
                for gy in [-3.2_f32, 3.2] {
                    let sq = Rect::from_center_size(c + Vec2::new(gx, gy), Vec2::splat(4.4));
                    painter.rect_stroke(sq, CornerRadius::same(1), Stroke::new(1.2, color), StrokeKind::Middle);
                }
            }
        }
        "sidebar" => {
            let outer = Rect::from_center_size(c, Vec2::new(12.5, 10.5));
            painter.rect_stroke(outer, CornerRadius::same(2), Stroke::new(1.3, color), StrokeKind::Middle);
            let div_x = (outer.right() - 4.4).round();
            if active {
                let pane = Rect::from_min_max(
                    Pos2::new(div_x, outer.top() + 1.0),
                    Pos2::new(outer.right() - 1.0, outer.bottom() - 1.0),
                );
                painter.rect_filled(pane, CornerRadius::same(1), color.gamma_multiply(0.55));
            }
            painter.line_segment(
                [Pos2::new(div_x, outer.top()), Pos2::new(div_x, outer.bottom())],
                Stroke::new(1.25, color),
            );
        }
        "chevron_down" => {
            if angle_offset.abs() <= 0.001 {
                painter.line_segment(
                    [Pos2::new(c.x - 3.5, c.y - 1.4), Pos2::new(c.x, c.y + 2.0)],
                    Stroke::new(1.3, color),
                );
                painter.line_segment(
                    [Pos2::new(c.x, c.y + 2.0), Pos2::new(c.x + 3.5, c.y - 1.4)],
                    Stroke::new(1.3, color),
                );
            } else {
                let (sa, ca) = angle_offset.sin_cos();
                let rot = |dx: f32, dy: f32| Pos2::new(c.x + dx * ca - dy * sa, c.y + dx * sa + dy * ca);
                painter.add(egui::Shape::line(
                    vec![rot(-3.5, -1.4), rot(0.0, 2.0), rot(3.5, -1.4)],
                    Stroke::new(1.3, color),
                ));
            }
        }
        "plus" => {
            let s = Stroke::new(1.55, color);
            painter.line_segment([Pos2::new(c.x - 4.8, c.y), Pos2::new(c.x + 4.8, c.y)], s);
            painter.line_segment([Pos2::new(c.x, c.y - 4.8), Pos2::new(c.x, c.y + 4.8)], s);
        }
        "check" => {
            let s = Stroke::new(1.65, color);
            painter.line_segment(
                [Pos2::new(c.x - 3.8, c.y + 0.2), Pos2::new(c.x - 1.1, c.y + 3.0)],
                s,
            );
            painter.line_segment(
                [Pos2::new(c.x - 1.1, c.y + 3.0), Pos2::new(c.x + 4.0, c.y - 2.8)],
                s,
            );
        }
        "folder" => {
            let pts = vec![
                Pos2::new(c.x - 5.5, c.y - 3.8),
                Pos2::new(c.x - 1.6, c.y - 3.8),
                Pos2::new(c.x - 0.3, c.y - 2.2),
                Pos2::new(c.x + 5.5, c.y - 2.2),
                Pos2::new(c.x + 5.5, c.y + 4.2),
                Pos2::new(c.x - 5.5, c.y + 4.2),
            ];
            painter.add(egui::Shape::closed_line(pts, Stroke::new(1.25, color)));
        }
        "scan" => {
            // Crisp 4-corner viewfinder brackets + soft center dot
            let s = Stroke::new(1.3, color);
            let o = 5.2;
            let l = 2.6;
            // Top-left
            painter.line_segment([Pos2::new(c.x - o, c.y - o + l), Pos2::new(c.x - o, c.y - o)], s);
            painter.line_segment([Pos2::new(c.x - o, c.y - o), Pos2::new(c.x - o + l, c.y - o)], s);
            // Top-right
            painter.line_segment([Pos2::new(c.x + o - l, c.y - o), Pos2::new(c.x + o, c.y - o)], s);
            painter.line_segment([Pos2::new(c.x + o, c.y - o), Pos2::new(c.x + o, c.y - o + l)], s);
            // Bottom-left
            painter.line_segment([Pos2::new(c.x - o, c.y + o - l), Pos2::new(c.x - o, c.y + o)], s);
            painter.line_segment([Pos2::new(c.x - o, c.y + o), Pos2::new(c.x - o + l, c.y + o)], s);
            // Bottom-right
            painter.line_segment([Pos2::new(c.x + o - l, c.y + o), Pos2::new(c.x + o, c.y + o)], s);
            painter.line_segment([Pos2::new(c.x + o, c.y + o), Pos2::new(c.x + o, c.y + o - l)], s);
            painter.circle_filled(c, 1.5, color);
        }
        _ => {}
    }
}

/// Paints a smooth spinning arc indicator (used during async background folder scanning).
pub fn paint_spinner(painter: &Painter, center: Pos2, radius: f32, time: f32, color: Color32) {
    let segs = 12usize;
    let start = time * 5.2;
    let arc_len = PI * 1.35;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = start + (i as f32 / segs as f32) * arc_len;
        pts.push(center + Vec2::new(a.cos() * radius, a.sin() * radius));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(1.6, color)));
}

/// Paints a status dot with an optional soft animated pulsing halo (for running games).
pub fn paint_pulsing_dot(painter: &Painter, center: Pos2, radius: f32, color: Color32, time: f32, pulse: bool) {
    if pulse {
        let phase = (time * 2.2) % 1.0;
        let ring_r = radius + phase * 6.5;
        let ring_a = (1.0 - phase).powf(1.6) * 0.55;
        painter.circle_stroke(center, ring_r, Stroke::new(1.3, color.gamma_multiply(ring_a)));
        let glow_a = 0.20 + 0.14 * (time * 4.0).sin();
        painter.circle_filled(center, radius * 1.85, color.gamma_multiply(glow_a));
    }
    painter.circle_filled(center, radius, color);
}

/// Paints a soft radial gradient glow fading smoothly from `center_color` to transparent at `radius`.
pub fn paint_radial_glow(painter: &Painter, center: Pos2, radius: f32, center_color: Color32) {
    if radius <= 1.0 || center_color.a() == 0 {
        return;
    }
    let edge = Color32::from_rgba_unmultiplied(center_color.r(), center_color.g(), center_color.b(), 0);
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(25);
    mesh.indices.reserve(72);
    mesh.vertices.push(Vertex {
        pos: center,
        uv: Pos2::ZERO,
        color: center_color,
    });
    for &(cx, sy) in &UNIT_CIRCLE_24 {
        mesh.vertices.push(Vertex {
            pos: Pos2::new(center.x + cx * radius, center.y + sy * radius),
            uv: Pos2::ZERO,
            color: edge,
        });
    }
    for i in 0..24u32 {
        let next = (i + 1) % 24;
        mesh.indices.extend_from_slice(&[0, 1 + i, 1 + next]);
    }
    painter.add(mesh);
}

/// Paints an optically centered 5-pointed star (filled or crisp outline).
pub fn paint_star_icon(painter: &Painter, center: Pos2, radius: f32, filled: bool, color: Color32) {
    // Shift down slightly so the star's visual bounding box is dead-center inside circles/squares
    let c = Pos2::new(center.x, center.y + radius * 0.08);
    let inner_r = radius * 0.43;

    if filled {
        let mut mesh = Mesh::default();
        mesh.vertices.reserve(11);
        mesh.indices.reserve(30);
        mesh.vertices.push(Vertex { pos: c, uv: Pos2::ZERO, color });
        for (i, &(dx, dy)) in STAR_DIRS_10.iter().enumerate() {
            let r = if i % 2 == 0 { radius } else { inner_r };
            mesh.vertices.push(Vertex {
                pos: Pos2::new(c.x + dx * r, c.y + dy * r),
                uv: Pos2::ZERO,
                color,
            });
        }
        for i in 0..10u32 {
            mesh.indices.extend_from_slice(&[0, 1 + i, 1 + ((i + 1) % 10)]);
        }
        painter.add(mesh);
    } else {
        let mut pts = Vec::with_capacity(10);
        for (i, &(dx, dy)) in STAR_DIRS_10.iter().enumerate() {
            let r = if i % 2 == 0 { radius } else { inner_r };
            pts.push(Pos2::new(c.x + dx * r, c.y + dy * r));
        }
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.25, color)));
    }
}

/// Paints a crisp, optically centered right-pointing Play triangle.
pub fn paint_play_triangle(painter: &Painter, center: Pos2, half_h: f32, color: Color32) {
    let left_x = center.x - half_h * 0.65;
    let right_x = center.x + half_h * 0.95;
    let pts = vec![
        Pos2::new(left_x, center.y - half_h),
        Pos2::new(right_x, center.y),
        Pos2::new(left_x, center.y + half_h),
    ];
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Generates a cohesive light-blue / sakura-pink gradient pair per game entry,
/// smoothly interpolated across the Day <-> Twilight theme transition.
pub fn card_art_colors(shift: f32, twilight_t: f32) -> (Color32, Color32) {
    let t = shift.clamp(0.0, 1.0);
    let day_c1 = lerp_color(Color32::from_rgb(138, 212, 250), Color32::from_rgb(252, 174, 212), t);
    let day_c2 = lerp_color(Color32::from_rgb(252, 198, 224), Color32::from_rgb(164, 220, 252), t);
    let night_c1 = lerp_color(Color32::from_rgb(54, 120, 178), Color32::from_rgb(186, 86, 146), t);
    let night_c2 = lerp_color(Color32::from_rgb(154, 86, 144), Color32::from_rgb(66, 118, 176), t);
    (
        lerp_color(day_c1, night_c1, twilight_t),
        lerp_color(day_c2, night_c2, twilight_t),
    )
}

/// Appends a single properly triangulated notched sakura petal into a batched mesh
/// (avoids concave polygon fan artifacts and eliminates per-petal draw calls).
fn append_notched_petal_to_mesh(
    mesh: &mut Mesh,
    center: Pos2,
    dir: Vec2,
    perp: Vec2,
    length: f32,
    width: f32,
    color: Color32,
) {
    let base_idx = mesh.vertices.len() as u32;
    // Hub slightly inside the petal so every radial segment is strictly inside the contour
    let hub = center + dir * (length * 0.12);
    let ring = [
        center - dir * (length * 0.65),
        center + perp * (width * 0.46),
        center + dir * (length * 0.86) + perp * (width * 0.16),
        center + dir * (length * 0.56),
        center + dir * (length * 0.86) - perp * (width * 0.16),
        center - perp * (width * 0.46),
    ];
    mesh.vertices.push(Vertex { pos: hub, uv: Pos2::ZERO, color });
    for pt in ring {
        mesh.vertices.push(Vertex { pos: pt, uv: Pos2::ZERO, color });
    }
    for i in 0..6u32 {
        let next = (i + 1) % 6;
        mesh.indices.extend_from_slice(&[base_idx, base_idx + 1 + i, base_idx + 1 + next]);
    }
}

/// Draws a soft frosted 5-petal sakura blossom in a single batched mesh (zero concave artifacts).
pub fn paint_sakura_blossom(painter: &Painter, center: Pos2, radius: f32, rotation: f32, fill: Color32, core: Color32) {
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(40);
    mesh.indices.reserve(105);

    let (rot_s, rot_c) = rotation.sin_cos();
    for &(ux, uy) in &PETAL_DIRS_5 {
        let dir = Vec2::new(ux * rot_c - uy * rot_s, ux * rot_s + uy * rot_c);
        let perp = Vec2::new(-dir.y, dir.x);
        let base_idx = mesh.vertices.len() as u32;

        let hub = center + dir * (radius * 0.54);
        let tip = center + dir * radius;
        let ring = [
            center + dir * (radius * 0.14) + perp * (radius * 0.15),
            center + dir * (radius * 0.72) + perp * (radius * 0.36),
            tip + perp * (radius * 0.10),
            center + dir * (radius * 0.80),
            tip - perp * (radius * 0.10),
            center + dir * (radius * 0.72) - perp * (radius * 0.36),
            center + dir * (radius * 0.14) - perp * (radius * 0.15),
        ];

        mesh.vertices.push(Vertex { pos: hub, uv: Pos2::ZERO, color: fill });
        for pt in ring {
            mesh.vertices.push(Vertex { pos: pt, uv: Pos2::ZERO, color: fill });
        }
        for k in 0..7u32 {
            let next = (k + 1) % 7;
            mesh.indices.extend_from_slice(&[base_idx, base_idx + 1 + k, base_idx + 1 + next]);
        }
    }

    painter.add(mesh);
    painter.circle_filled(center, radius * 0.18, core);
}

/// Appends an ethereal Yuyuko ghost butterfly (4 wings + body quad) into a batched mesh.
fn append_butterfly_to_mesh(
    mesh: &mut Mesh,
    center: Pos2,
    size: f32,
    angle: f32,
    flap: f32,
    wing_fill: Color32,
    rim: Color32,
) {
    let (sa, ca) = angle.sin_cos();
    let dir = Vec2::new(ca, sa);
    let side = Vec2::new(-dir.y, dir.x);
    let wing_span = size * (0.45 + 0.55 * flap.abs());
    let lower_fill = wing_fill.gamma_multiply(0.88);

    for s in [-1.0_f32, 1.0_f32] {
        // Upper wing triangle
        let b = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex { pos: center + dir * (size * 0.12), uv: Pos2::ZERO, color: wing_fill });
        mesh.vertices.push(Vertex { pos: center + dir * (size * 0.72) + side * (s * wing_span * 1.05), uv: Pos2::ZERO, color: wing_fill });
        mesh.vertices.push(Vertex { pos: center - dir * (size * 0.08) + side * (s * wing_span * 0.92), uv: Pos2::ZERO, color: wing_fill });
        mesh.indices.extend_from_slice(&[b, b + 1, b + 2]);

        // Lower wing triangle
        let b2 = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex { pos: center - dir * (size * 0.06), uv: Pos2::ZERO, color: lower_fill });
        mesh.vertices.push(Vertex { pos: center - dir * (size * 0.12) + side * (s * wing_span * 0.72), uv: Pos2::ZERO, color: lower_fill });
        mesh.vertices.push(Vertex { pos: center - dir * (size * 0.70) + side * (s * wing_span * 0.42), uv: Pos2::ZERO, color: lower_fill });
        mesh.indices.extend_from_slice(&[b2, b2 + 1, b2 + 2]);
    }

    // Delicate body quad
    let half_w = (size * 0.06).max(0.55);
    let b3 = mesh.vertices.len() as u32;
    let p0 = center - dir * (size * 0.42);
    let p1 = center + dir * (size * 0.42);
    mesh.vertices.push(Vertex { pos: p0 - side * half_w, uv: Pos2::ZERO, color: rim });
    mesh.vertices.push(Vertex { pos: p0 + side * half_w, uv: Pos2::ZERO, color: rim });
    mesh.vertices.push(Vertex { pos: p1 + side * half_w, uv: Pos2::ZERO, color: rim });
    mesh.vertices.push(Vertex { pos: p1 - side * half_w, uv: Pos2::ZERO, color: rim });
    mesh.indices.extend_from_slice(&[b3, b3 + 1, b3 + 2, b3, b3 + 2, b3 + 3]);
}

/// Draws an ethereal Yuyuko ghost butterfly with animated wing flap in a single mesh.
pub fn paint_butterfly(
    painter: &Painter,
    center: Pos2,
    size: f32,
    angle: f32,
    flap: f32,
    wing_fill: Color32,
    rim: Color32,
) {
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(16);
    mesh.indices.reserve(18);
    append_butterfly_to_mesh(&mut mesh, center, size, angle, flap, wing_fill, rim);
    painter.add(mesh);
}

/// Draws the original Yuyuko-inspired header emblem (folding fan arc + sakura + butterfly).
pub fn paint_yuyuko_crest(painter: &Painter, center: Pos2, radius: f32, time: f32, p: &Palette) {
    // Soft luminous halo
    painter.circle_filled(center, radius * 1.15, p.blue_soft.gamma_multiply(0.55));
    painter.circle_filled(center, radius * 0.95, p.pink_soft.gamma_multiply(0.75));
    painter.circle_stroke(center, radius * 0.98, Stroke::new(1.5, Color32::WHITE.gamma_multiply(0.85)));

    // Subtle folding fan ribs at lower half
    let rib_origin = center + Vec2::new(0.0, radius * 0.56);
    for i in -3..=3 {
        let a = -PI * 0.5 + (i as f32) * 0.24;
        let tip = rib_origin + Vec2::new(a.cos(), a.sin()) * (radius * 1.05);
        painter.line_segment(
            [rib_origin, tip],
            Stroke::new(1.1, p.blue_deep.gamma_multiply(0.32)),
        );
    }

    // Main cherry blossom centered inside emblem
    paint_sakura_blossom(
        painter,
        center + Vec2::new(0.0, -radius * 0.04),
        radius * 0.56,
        time * 0.12,
        Color32::from_rgba_unmultiplied(255, 240, 248, 235),
        p.pink,
    );

    // Floating spirit butterfly perched at top-right of crest
    let flap = (time * 3.4).sin();
    paint_butterfly(
        painter,
        center + Vec2::new(radius * 0.42, -radius * 0.36 + (time * 2.0).sin() * 1.5),
        radius * 0.34,
        -0.55,
        flap,
        p.blue.gamma_multiply(0.92),
        Color32::WHITE.gamma_multiply(0.92),
    );
}

/// Draws a clean code monogram & decorative motif on a game card banner with rounded corners matching its container.
#[allow(clippy::too_many_arguments)]
pub fn paint_game_banner_art(
    painter: &Painter,
    rect: Rect,
    top_radius: f32,
    bottom_radius: f32,
    code: &str,
    jp_title: &str,
    accent_shift: f32,
    p: &Palette,
    hover_t: f32,
    time: f32,
) {
    let ht = hover_t.clamp(0.0, 1.0);
    let (base_c1, base_c2) = card_art_colors(accent_shift, p.twilight_t);
    let lift_tint = lerp_color(
        Color32::from_rgb(255, 255, 255),
        Color32::from_rgb(235, 224, 255),
        p.twilight_t,
    );
    let c1 = lerp_color(base_c1, lift_tint, ht * 0.10);
    let c2 = lerp_color(base_c2, lift_tint, ht * 0.08);

    paint_rounded_gradient(
        painter,
        rect,
        top_radius,
        top_radius,
        bottom_radius,
        bottom_radius,
        c1,
        c2,
        c2.gamma_multiply(0.92),
        c1.gamma_multiply(0.95),
    );

    let clip = painter.with_clip_rect(rect.shrink(1.0));

    // Delicate diagonal shimmer sweep while hovering
    if ht > 0.01 && ht < 0.995 {
        let sweep_x = lerp_f32(rect.left() - 60.0, rect.right() + 60.0, ease_out_cubic(ht));
        let alpha = (ht * (1.0 - ht) * 4.0) * lerp_f32(0.28, 0.16, p.twilight_t);
        let shimmer_col = Color32::WHITE.gamma_multiply(alpha);
        let pts = vec![
            Pos2::new(sweep_x - 18.0, rect.top()),
            Pos2::new(sweep_x + 22.0, rect.top()),
            Pos2::new(sweep_x - 6.0, rect.bottom()),
            Pos2::new(sweep_x - 46.0, rect.bottom()),
        ];
        clip.add(egui::Shape::convex_polygon(pts, shimmer_col, Stroke::NONE));
    }

    // Subtle sakura watermark on the right; gently scales & rotates smoothly with hover_t
    let rot = accent_shift * TAU + ht * 0.65 + ht * (time * 0.35).sin() * 0.18;
    let base_r = (rect.height() * 0.28).min(22.0);
    let blossom_r = base_r * (1.0 + 0.12 * ht);
    let blossom_alpha = lerp_f32(0.28, 0.11, p.twilight_t) + ht * 0.09;
    paint_sakura_blossom(
        &clip,
        Pos2::new(rect.right() - 32.0, rect.center().y + 2.0),
        blossom_r,
        rot,
        Color32::WHITE.gamma_multiply(blossom_alpha),
        p.pink.gamma_multiply(0.32 + ht * 0.14),
    );

    // Japanese title subtle subtitle
    let jp_col = lerp_color(
        Color32::from_rgba_unmultiplied(54, 42, 92, 195),
        Color32::from_rgba_unmultiplied(255, 255, 255, 210),
        p.twilight_t,
    );
    clip.text(
        Pos2::new(rect.left() + 14.0, (rect.bottom() - 16.0).round()),
        egui::Align2::LEFT_CENTER,
        jp_title,
        semibold_font(12.0),
        jp_col,
    );

    // Crisp stylized TH code
    let code_col = lerp_color(Color32::from_rgb(46, 38, 82), Color32::WHITE, p.twilight_t);
    clip.text(
        Pos2::new(rect.left() + 14.0, (rect.top() + 25.0).round()),
        egui::Align2::LEFT_CENTER,
        code,
        semibold_font(22.0),
        code_col,
    );

    // Soft hairline divider (only when banner sits at top of a card)
    let line_alpha = lerp_f32(0.38, 0.12, p.twilight_t);
    if bottom_radius <= 0.1 {
        clip.line_segment(
            [Pos2::new(rect.left(), rect.bottom() - 0.5), Pos2::new(rect.right(), rect.bottom() - 0.5)],
            Stroke::new(1.0, Color32::WHITE.gamma_multiply(line_alpha)),
        );
    } else {
        painter.rect_stroke(
            rect,
            CornerRadius::same(top_radius as u8),
            Stroke::new(1.0, Color32::WHITE.gamma_multiply(lerp_f32(0.45, 0.14, p.twilight_t))),
            StrokeKind::Inside,
        );
    }
}

/// Paints a miniature Yuyuko launcher preview swatch inside a Settings theme card.
pub fn paint_theme_preview_art(
    painter: &Painter,
    rect: Rect,
    variant: ThemeVariant,
    hover_t: f32,
    time: f32,
) {
    let vp = Palette::for_variant(variant);
    let ht = hover_t.clamp(0.0, 1.0);

    paint_rounded_gradient(
        painter,
        rect,
        9.0,
        9.0,
        0.0,
        0.0,
        vp.bg_top,
        vp.bg_mid,
        vp.bg_bottom,
        vp.bg_bottom,
    );

    let clip = painter.with_clip_rect(rect.shrink(0.5));

    // Soft ambient sakura & sky glow
    paint_radial_glow(
        &clip,
        Pos2::new(rect.right() - 18.0, rect.top() + 14.0),
        34.0,
        vp.pink.gamma_multiply(if vp.is_dark { 0.24 } else { 0.30 }),
    );
    paint_sakura_blossom(
        &clip,
        Pos2::new(rect.right() - 18.0, rect.top() + 18.0),
        14.0 + ht * 1.6,
        0.35 + ht * 0.45 + time * 0.08,
        Color32::WHITE.gamma_multiply(if vp.is_dark { 0.16 } else { 0.42 }),
        vp.pink.gamma_multiply(0.45),
    );

    // Subtle sun / moon emblem at top-left
    let icon_pos = Pos2::new(rect.left() + 15.0, rect.top() + 14.0);
    paint_ui_icon_rotated(
        &clip,
        icon_pos,
        if vp.is_dark { "moon" } else { "sun" },
        if vp.is_dark { vp.blue } else { vp.pink_deep },
        false,
        ht * 0.25,
    );

    // Miniature frosted launcher mockup cards along bottom half
    let card_y = rect.top() + 26.0;
    let card_h = (rect.bottom() - card_y - 7.0).max(16.0);
    let left_card = Rect::from_min_size(Pos2::new(rect.left() + 10.0, card_y), Vec2::new(56.0, card_h));
    let right_card = Rect::from_min_size(Pos2::new(left_card.right() + 6.0, card_y), Vec2::new(56.0, card_h));
    let side_card = Rect::from_min_size(
        Pos2::new(right_card.right() + 6.0, card_y),
        Vec2::new((rect.right() - right_card.right() - 16.0).max(24.0), card_h),
    );

    for (idx, cr) in [left_card, right_card, side_card].into_iter().enumerate() {
        clip.rect_filled(cr, CornerRadius::same(5), vp.card_fill);
        let stripe_h = (cr.height() * 0.42).max(6.0);
        let stripe = Rect::from_min_size(cr.min, Vec2::new(cr.width(), stripe_h));
        let stripe_col = if idx == 0 {
            vp.pink.gamma_multiply(0.75)
        } else if idx == 1 {
            vp.blue.gamma_multiply(0.75)
        } else {
            vp.panel_fill
        };
        if idx < 2 {
            clip.rect_filled(
                stripe,
                CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 },
                stripe_col,
            );
            // Tiny text bar line
            clip.rect_filled(
                Rect::from_min_size(
                    Pos2::new(cr.left() + 5.0, stripe.bottom() + 4.0),
                    Vec2::new((cr.width() * 0.56).max(12.0), 3.0),
                ),
                CornerRadius::same(2),
                vp.text_primary.gamma_multiply(0.45),
            );
        } else {
            // Miniature detail drawer preview
            clip.rect_filled(
                Rect::from_min_size(
                    Pos2::new(cr.left() + 5.0, cr.top() + 5.0),
                    Vec2::new((cr.width() - 10.0).max(8.0), 4.0),
                ),
                CornerRadius::same(2),
                vp.text_primary.gamma_multiply(0.42),
            );
            clip.rect_filled(
                Rect::from_min_size(
                    Pos2::new(cr.left() + 5.0, cr.bottom() - 9.0),
                    Vec2::new((cr.width() - 10.0).max(8.0), 5.0),
                ),
                CornerRadius::same(3),
                vp.pink,
            );
        }
        clip.rect_stroke(
            cr,
            CornerRadius::same(5),
            Stroke::new(0.8, vp.card_stroke.gamma_multiply(0.65)),
            StrokeKind::Inside,
        );
    }

    // Subtle hairline separator at bottom of preview strip
    clip.line_segment(
        [Pos2::new(rect.left(), rect.bottom() - 0.5), Pos2::new(rect.right(), rect.bottom() - 0.5)],
        Stroke::new(1.0, Color32::WHITE.gamma_multiply(if vp.is_dark { 0.10 } else { 0.45 })),
    );
}

pub struct SakuraField {
    petals: Vec<Petal>,
    butterflies: Vec<Butterfly>,
    bursts: Vec<BurstPetal>,
    last_cursor: Option<Pos2>,
    burst_seed: u32,
}

struct Petal {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    breeze_vx: f32,
    breeze_vy: f32,
    size: f32,
    depth: f32,
    angle: f32,
    spin: f32,
    tumble_speed: f32,
    phase: f32,
    is_blue: bool,
}

struct Butterfly {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    phase: f32,
    is_pink: bool,
}

struct BurstPetal {
    pos: Pos2,
    vel: Vec2,
    size: f32,
    angle: f32,
    spin: f32,
    age: f32,
    lifetime: f32,
    color: Color32,
}

fn hash01(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277_803_737);
    x = (x >> 22) ^ x;
    (x as f32) / (u32::MAX as f32)
}

impl Default for SakuraField {
    fn default() -> Self {
        let mut petals = Vec::with_capacity(22);
        for i in 0..22u32 {
            let depth = 0.52 + hash01(i * 11 + 9) * 0.48;
            petals.push(Petal {
                x: hash01(i * 11 + 1),
                y: hash01(i * 11 + 2),
                vx: (0.006 + hash01(i * 11 + 3) * 0.012) * depth,
                vy: (0.015 + hash01(i * 11 + 4) * 0.020) * depth,
                breeze_vx: 0.0,
                breeze_vy: 0.0,
                size: (4.4 + hash01(i * 11 + 5) * 4.8) * depth,
                depth,
                angle: hash01(i * 11 + 6) * TAU,
                spin: (hash01(i * 11 + 7) - 0.5) * 1.15,
                tumble_speed: 1.3 + hash01(i * 11 + 10) * 1.8,
                phase: hash01(i * 11 + 8) * TAU,
                is_blue: i % 5 == 0,
            });
        }

        let mut butterflies = Vec::with_capacity(3);
        for i in 0..3u32 {
            butterflies.push(Butterfly {
                x: hash01(i * 17 + 201),
                y: 0.14 + hash01(i * 17 + 202) * 0.72,
                vx: if i % 2 == 0 { 0.013 } else { -0.011 } * (0.7 + hash01(i * 17 + 203) * 0.5),
                vy: (hash01(i * 17 + 204) - 0.5) * 0.007,
                size: 7.5 + hash01(i * 17 + 205) * 3.8,
                phase: hash01(i * 17 + 206) * TAU,
                is_pink: i % 2 == 0,
            });
        }

        Self {
            petals,
            butterflies,
            bursts: Vec::new(),
            last_cursor: None,
            burst_seed: 1,
        }
    }
}

impl SakuraField {
    /// Spawns a delicate burst of miniature sakura petals from a UI interaction (favorite / launch).
    pub fn spawn_burst(&mut self, origin: Pos2, count: usize, primary: Color32, secondary: Color32) {
        for i in 0..count {
            self.burst_seed = self.burst_seed.wrapping_add(1);
            let s = self.burst_seed;
            let angle = (i as f32 / count.max(1) as f32) * TAU + (hash01(s * 13 + 1) - 0.5) * 0.55;
            let speed = 42.0 + hash01(s * 13 + 2) * 54.0;
            self.bursts.push(BurstPetal {
                pos: origin,
                vel: Vec2::new(angle.cos() * speed, angle.sin() * speed - 18.0),
                size: 3.4 + hash01(s * 13 + 3) * 2.4,
                angle: hash01(s * 13 + 4) * TAU,
                spin: (hash01(s * 13 + 5) - 0.5) * 5.2,
                age: 0.0,
                lifetime: 0.52 + hash01(s * 13 + 6) * 0.28,
                color: if i % 2 == 0 { primary } else { secondary },
            });
        }
        // Cap burst particle count so rapid clicks stay super lightweight
        if self.bursts.len() > 64 {
            let overflow = self.bursts.len() - 64;
            self.bursts.drain(0..overflow);
        }
    }

    pub fn has_active_bursts(&self) -> bool {
        !self.bursts.is_empty()
    }

    /// Steps and renders click-burst petals on a foreground layer so they float cleanly over cards.
    pub fn step_and_paint_bursts(&mut self, painter: &Painter, dt: f32) {
        if self.bursts.is_empty() {
            return;
        }
        let dt = dt.clamp(0.0, 0.05);
        let drag = (-3.6 * dt).exp();
        let mut mesh = Mesh::default();
        mesh.vertices.reserve(self.bursts.len() * 7);
        mesh.indices.reserve(self.bursts.len() * 18);

        self.bursts.retain_mut(|b| {
            b.age += dt;
            if b.age >= b.lifetime {
                return false;
            }
            b.vel *= drag;
            b.vel.y += 46.0 * dt; // soft sakura drift downward
            b.pos += b.vel * dt;
            b.angle += b.spin * dt;

            let progress = b.age / b.lifetime;
            let alpha = (1.0 - progress * progress).clamp(0.0, 1.0);
            let scale = 0.75 + 0.35 * (1.0 - progress);
            let dir = Vec2::new(b.angle.cos(), b.angle.sin());
            let perp = Vec2::new(-dir.y, dir.x);
            let flutter = 0.45 + 0.55 * (b.age * 9.0 + b.angle).cos().abs();
            append_notched_petal_to_mesh(
                &mut mesh,
                b.pos,
                dir,
                perp,
                b.size * scale,
                b.size * scale * flutter,
                b.color.gamma_multiply(alpha),
            );
            true
        });

        if !mesh.vertices.is_empty() {
            painter.add(mesh);
        }
    }

    /// Steps and renders background petals (batched into 1 mesh) and ghost butterflies.
    pub fn step_and_paint(
        &mut self,
        painter: &Painter,
        rect: Rect,
        dt: f32,
        time: f32,
        p: &Palette,
        cursor_pos: Option<Pos2>,
    ) {
        let dt = dt.clamp(0.0, 0.05);
        let w = rect.width().max(1.0);
        let h = rect.height().max(1.0);

        // Compute whisper-gentle cursor breeze velocity
        let cursor_vel = match (cursor_pos, self.last_cursor) {
            (Some(cur), Some(prev)) if dt > 0.0005 => {
                let raw = (cur - prev) / dt;
                Vec2::new(raw.x.clamp(-650.0, 650.0), raw.y.clamp(-650.0, 650.0))
            }
            _ => Vec2::ZERO,
        };
        self.last_cursor = cursor_pos;

        let breeze_decay = (-3.2 * dt).exp();
        let mut ambient_mesh = Mesh::default();
        ambient_mesh
            .vertices
            .reserve(self.petals.len() * 7 + self.butterflies.len() * 16);
        ambient_mesh
            .indices
            .reserve(self.petals.len() * 18 + self.butterflies.len() * 18);

        let blue_col = lerp_color(
            Color32::from_rgba_unmultiplied(136, 212, 252, 175),
            Color32::from_rgba_unmultiplied(150, 224, 255, 128),
            p.twilight_t,
        );
        let pink_col = lerp_color(
            Color32::from_rgba_unmultiplied(252, 166, 206, 188),
            Color32::from_rgba_unmultiplied(255, 174, 214, 138),
            p.twilight_t,
        );

        for petal in &mut self.petals {
            // Subtle cursor breeze nudge when pointer sweeps near a petal
            if let Some(cpos) = cursor_pos {
                if cursor_vel.length_sq() > 2500.0 {
                    let px = rect.left() + petal.x * w;
                    let py = rect.top() + petal.y * h;
                    let dist_sq = (px - cpos.x).powi(2) + (py - cpos.y).powi(2);
                    let radius_sq = 130.0 * 130.0;
                    if dist_sq < radius_sq {
                        let influence = (1.0 - dist_sq / radius_sq) * petal.depth;
                        petal.breeze_vx += (cursor_vel.x / w) * influence * 0.032;
                        petal.breeze_vy += (cursor_vel.y / h) * influence * 0.032;
                    }
                }
            }

            petal.breeze_vx *= breeze_decay;
            petal.breeze_vy *= breeze_decay;

            let sway = (time * 1.15 + petal.phase).sin() * 0.013 * petal.depth;
            petal.x += (petal.vx + sway + petal.breeze_vx) * dt;
            petal.y += (petal.vy + petal.breeze_vy) * dt;
            petal.angle += (petal.spin + petal.breeze_vx * 18.0) * dt;

            if petal.y > 1.06 {
                petal.y = -0.05;
                petal.x = (petal.x + 0.37) % 1.0;
                petal.breeze_vx = 0.0;
                petal.breeze_vy = 0.0;
            } else if petal.y < -0.08 {
                petal.y = 1.04;
            }
            if petal.x > 1.06 {
                petal.x = -0.05;
            } else if petal.x < -0.06 {
                petal.x = 1.05;
            }

            let center = Pos2::new(rect.left() + petal.x * w, rect.top() + petal.y * h);
            let base_col = if petal.is_blue { blue_col } else { pink_col };
            let fill = base_col.gamma_multiply(0.65 + 0.35 * petal.depth);

            let (sa, ca) = petal.angle.sin_cos();
            let dir = Vec2::new(ca, sa);
            let perp = Vec2::new(-dir.y, dir.x);
            // Smooth 3D flutter tumble along the petal's minor axis
            let flutter = 0.38 + 0.62 * (time * petal.tumble_speed + petal.phase).cos().abs();
            append_notched_petal_to_mesh(
                &mut ambient_mesh,
                center,
                dir,
                perp,
                petal.size,
                petal.size * flutter,
                fill,
            );
        }

        let pink_wing = lerp_color(
            Color32::from_rgba_unmultiplied(248, 152, 198, 150),
            Color32::from_rgba_unmultiplied(255, 166, 210, 145),
            p.twilight_t,
        );
        let blue_wing = lerp_color(
            Color32::from_rgba_unmultiplied(112, 206, 252, 155),
            Color32::from_rgba_unmultiplied(135, 222, 255, 145),
            p.twilight_t,
        );
        let rim = Color32::WHITE.gamma_multiply(lerp_f32(0.72, 0.55, p.twilight_t));

        for b in &mut self.butterflies {
            let drift_y = (time * 1.35 + b.phase).sin() * 0.015;
            b.x += b.vx * dt;
            b.y += (b.vy + drift_y) * dt;

            if b.x > 1.08 {
                b.x = -0.06;
            } else if b.x < -0.08 {
                b.x = 1.06;
            }
            if b.y > 0.94 {
                b.vy = -b.vy.abs() - 0.004;
            } else if b.y < 0.09 {
                b.vy = b.vy.abs() + 0.004;
            }

            let center = Pos2::new(rect.left() + b.x * w, rect.top() + b.y * h);
            let heading = (b.vy + drift_y).atan2(b.vx);
            // Smooth butterfly flap curve with slight pause at top of wingbeat
            let flap = ((time * 4.8 + b.phase).sin() * 0.85 + 0.15 * (time * 9.6 + b.phase).sin()).clamp(-1.0, 1.0);
            let wing = if b.is_pink { pink_wing } else { blue_wing };
            append_butterfly_to_mesh(&mut ambient_mesh, center, b.size, heading, flap, wing, rim);
        }

        if !ambient_mesh.vertices.is_empty() {
            painter.add(ambient_mesh);
        }
    }
}

/// Paints a calm, minimal Yuyuko gradient backdrop with soft radial ambient aura.
pub fn paint_backdrop(painter: &Painter, rect: Rect, time: f32, p: &Palette) {
    paint_vertical_gradient(painter, rect, p.bg_top, p.bg_mid, p.bg_bottom);

    // Whisper-soft radial gradient glows (no hard circular edges!) with serene slow breath
    let drift_a = Vec2::new((time * 0.22).sin() * 14.0, (time * 0.17).cos() * 10.0);
    let drift_b = Vec2::new((time * 0.19 + 1.4).cos() * 16.0, (time * 0.23 + 0.8).sin() * 12.0);
    let glow_blue = lerp_color(
        Color32::from_rgba_unmultiplied(128, 212, 255, 76),
        Color32::from_rgba_unmultiplied(96, 186, 240, 42),
        p.twilight_t,
    );
    let glow_pink = lerp_color(
        Color32::from_rgba_unmultiplied(255, 174, 216, 82),
        Color32::from_rgba_unmultiplied(242, 128, 186, 46),
        p.twilight_t,
    );
    paint_radial_glow(
        painter,
        Pos2::new(rect.left() + rect.width() * 0.14, rect.top() + rect.height() * 0.12) + drift_a,
        rect.width().max(600.0) * 0.34,
        glow_blue,
    );
    paint_radial_glow(
        painter,
        Pos2::new(rect.right() - rect.width() * 0.10, rect.bottom() - rect.height() * 0.16) + drift_b,
        rect.width().max(600.0) * 0.38,
        glow_pink,
    );

    // Faint corner sakura watermarks with imperceptibly slow graceful turn
    let blossom_tint = lerp_color(
        Color32::from_rgba_premultiplied(36, 36, 36, 36),
        Color32::from_rgba_premultiplied(16, 12, 15, 14),
        p.twilight_t,
    );
    paint_sakura_blossom(
        painter,
        Pos2::new(rect.right() - 56.0, rect.top() + 86.0),
        68.0,
        0.4 + time * 0.018,
        blossom_tint,
        p.pink_soft.gamma_multiply(0.22),
    );
    paint_sakura_blossom(
        painter,
        Pos2::new(rect.left() + 68.0, rect.bottom() - 54.0),
        78.0,
        1.1 - time * 0.015,
        blossom_tint,
        p.blue_soft.gamma_multiply(0.22),
    );
}

/// Generates a crisp 32x32 RGBA window icon matching the embedded Yuyuko taskbar/exe icon.
pub fn build_window_icon_rgba() -> (Vec<u8>, u32, u32) {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    let samples = 2usize;
    let inv_s = 1.0 / (samples as f32);
    let inv_n = 1.0 / ((samples * samples) as f32);
    let inv_size = 1.0 / (size as f32);

    for y in 0..size {
        for x in 0..size {
            let mut acc_r = 0.0_f32;
            let mut acc_g = 0.0_f32;
            let mut acc_b = 0.0_f32;
            let mut acc_a = 0.0_f32;

            for sy in 0..samples {
                let v = ((y as f32 + (sy as f32 + 0.5) * inv_s) * inv_size) * 2.0 - 1.0;
                let ay_p = v.abs().powf(2.6);
                for sx in 0..samples {
                    let u = ((x as f32 + (sx as f32 + 0.5) * inv_s) * inv_size) * 2.0 - 1.0;

                    let rr = (u.abs().powf(2.6) + ay_p).powf(1.0 / 2.6);
                    if rr > 0.94 {
                        continue;
                    }
                    let badge_a = ((0.94 - rr) / 0.045).clamp(0.0, 1.0);
                    let gt = ((u * 0.32 + v * 0.68) * 0.5 + 0.5).clamp(0.0, 1.0);
                    let mut r = 114.0 + (250.0 - 114.0) * gt;
                    let mut g = 204.0 + (150.0 - 204.0) * gt;
                    let mut b = 252.0 + (202.0 - 252.0) * gt;

                    let dist = (u * u + v * v).sqrt();
                    let top_glow = ((-v - 0.15) * 1.1).clamp(0.0, 1.0) * (1.0 - dist).clamp(0.0, 1.0);
                    r += top_glow * 38.0;
                    g += top_glow * 32.0;
                    b += top_glow * 24.0;

                    if rr > 0.80 && rr < 0.885 {
                        r = 255.0;
                        g = 248.0;
                        b = 253.0;
                    } else if rr >= 0.885 {
                        r = 104.0 + (214.0 - 104.0) * gt;
                        g = 152.0 + (98.0 - 152.0) * gt;
                        b = 216.0 + (152.0 - 216.0) * gt;
                    } else if dist <= 0.145 {
                        let inner_glow = (1.0 - dist / 0.145).clamp(0.0, 1.0);
                        r = 236.0 + 19.0 * inner_glow;
                        g = 86.0 + 68.0 * inner_glow;
                        b = 154.0 + 44.0 * inner_glow;
                    } else if dist < 0.70 {
                        let theta = v.atan2(u) + PI * 0.5;
                        let (s5, c5) = (5.0 * theta).sin_cos();
                        let lobe = ((c5 + 1.0) * 0.5).clamp(0.0, 1.0).powf(0.52);
                        let tip_notch = (1.0 - (s5.abs() * 3.8).clamp(0.0, 1.0)) * 0.085;
                        let petal_r = 0.24 + 0.44 * lobe - tip_notch * (lobe * lobe);

                        if dist < petal_r {
                            let t_rad = ((dist - 0.145) / (petal_r - 0.145).max(0.01)).clamp(0.0, 1.0);
                            r = 255.0;
                            g = 216.0 + 34.0 * t_rad;
                            b = 236.0 + 16.0 * t_rad;
                        }

                        if dist > 0.16 && dist < 0.27 && (dist - 0.215).abs() < 0.032 {
                            let s_wave = (5.0 * (theta + PI / 5.0)).cos();
                            if s_wave > 0.94 {
                                r = 248.0;
                                g = 128.0;
                                b = 178.0;
                            }
                        }
                    }

                    acc_r += r.clamp(0.0, 255.0) * badge_a;
                    acc_g += g.clamp(0.0, 255.0) * badge_a;
                    acc_b += b.clamp(0.0, 255.0) * badge_a;
                    acc_a += badge_a;
                }
            }

            let idx = (y * size + x) * 4;
            if acc_a > 0.0 {
                rgba[idx] = (acc_r / acc_a).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = (acc_g / acc_a).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = (acc_b / acc_a).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = (acc_a * inv_n * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    (rgba, size as u32, size as u32)
}

/// Paints a rounded pill badge and returns its rect.
pub fn draw_pill(painter: &Painter, text: &str, pos: Pos2, bg: Color32, fg: Color32, stroke: Option<Stroke>) -> Rect {
    let galley = painter.layout_no_wrap(text.to_string(), semibold_font(12.0), fg);
    let pad = Vec2::new(8.0, 3.0);
    let rect = Rect::from_min_size(Pos2::new(pos.x.round(), pos.y.round()), galley.size() + pad * 2.0);
    painter.rect_filled(rect, CornerRadius::same(9), bg);
    if let Some(s) = stroke {
        painter.rect_stroke(rect, CornerRadius::same(9), s, StrokeKind::Inside);
    }
    painter.galley(rect.min + pad, galley, fg);
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exp_approach_converges_and_snaps() {
        let mut val = 0.0_f32;
        let mut steps = 0;
        while exp_approach(&mut val, 1.0, 14.0, 1.0 / 60.0) {
            steps += 1;
            assert!(steps < 200, "spring failed to settle");
        }
        assert_eq!(val, 1.0);
        // Once settled, subsequent call must return false (allows 0% CPU idle!)
        assert!(!exp_approach(&mut val, 1.0, 14.0, 1.0 / 60.0));
    }

    #[test]
    fn palette_blended_endpoints_match_variants() {
        let day = Palette::for_variant(ThemeVariant::Hakugyokurou);
        let dusk = Palette::for_variant(ThemeVariant::SaigyouTwilight);
        let b0 = Palette::blended(0.0);
        let b1 = Palette::blended(1.0);
        let mid = Palette::blended(0.5);
        assert_eq!(b0.bg_top, day.bg_top);
        assert_eq!(b1.bg_top, dusk.bg_top);
        assert!(mid.is_dark);
        assert_ne!(mid.bg_top, day.bg_top);
        assert_ne!(mid.bg_top, dusk.bg_top);
    }

    #[test]
    fn lerp_color_preserves_translucent_identity() {
        let translucent = Color32::from_rgba_unmultiplied(255, 252, 255, 160);
        assert_eq!(lerp_color(translucent, translucent, 0.0), translucent);
        assert_eq!(lerp_color(translucent, translucent, 0.5), translucent);
        assert_eq!(lerp_color(translucent, translucent, 1.0), translucent);
    }

    #[test]
    fn sakura_bursts_expire_cleanly() {
        let mut field = SakuraField::default();
        assert!(!field.has_active_bursts());
        field.spawn_burst(Pos2::new(100.0, 100.0), 8, Color32::WHITE, Color32::LIGHT_BLUE);
        assert!(field.has_active_bursts());

        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            for _ in 0..80 {
                field.step_and_paint_bursts(&painter, 0.02);
            }
        });
        assert!(!field.has_active_bursts());
    }
}
