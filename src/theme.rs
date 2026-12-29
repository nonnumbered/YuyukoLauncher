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
            },
        }
    }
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
    let mut fonts = egui::FontDefinitions::default();

    // Load Segoe UI + Segoe UI Semibold for crisp UI text, and Yu Gothic Medium / Noto Sans JP
    // for smooth Japanese Touhou titles (avoiding Meiryo's thin/jagged strokes under ab_glyph).
    let files = [
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("segoe_sb", r"C:\Windows\Fonts\seguisb.ttf"),
        ("yu_gothic_m", r"C:\Windows\Fonts\YuGothM.ttc"),
        ("yu_gothic_b", r"C:\Windows\Fonts\YuGothB.ttc"),
        ("noto_jp", r"C:\Windows\Fonts\NotoSansJP-VF.ttf"),
        ("segoe_sym", r"C:\Windows\Fonts\seguisym.ttf"),
        ("meiryo", r"C:\Windows\Fonts\meiryo.ttc"),
    ];

    let mut loaded = std::collections::HashSet::new();
    for (name, path) in files {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_string(), egui::FontData::from_owned(bytes).into());
            loaded.insert(name);
        }
    }

    // Proportional family: Segoe UI Regular -> Yu Gothic Medium -> Noto Sans JP -> Symbols -> Meiryo
    let prop = fonts.families.entry(egui::FontFamily::Proportional).or_default();
    let prop_order = ["segoe_ui", "yu_gothic_m", "noto_jp", "segoe_sym", "meiryo"];
    for (idx, name) in prop_order.iter().filter(|n| loaded.contains(*n)).enumerate() {
        prop.insert(idx, (*name).to_string());
    }

    // Semibold family: Segoe UI Semibold -> Yu Gothic Bold/Medium -> Noto Sans JP -> Symbols
    let mut sb_family = Vec::new();
    for name in ["segoe_sb", "segoe_ui", "yu_gothic_b", "yu_gothic_m", "noto_jp", "segoe_sym", "meiryo"] {
        if loaded.contains(name) {
            sb_family.push(name.to_string());
        }
    }
    if sb_family.is_empty() {
        sb_family = prop.clone();
    }
    fonts
        .families
        .insert(egui::FontFamily::Name("semibold".into()), sb_family);

    // Monospace fallback for Japanese & symbols
    let mono = fonts.families.entry(egui::FontFamily::Monospace).or_default();
    for name in ["yu_gothic_m", "noto_jp", "segoe_sym", "meiryo"] {
        if loaded.contains(name) {
            mono.push(name.to_string());
        }
    }

    ctx.set_fonts(fonts);
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8;
    let g = (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8;
    let bl = (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8;
    let al = (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(r, g, bl, al)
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

    let segs = 10usize;
    let mut ring: Vec<Pos2> = Vec::with_capacity((segs + 1) * 4);

    let push_arc = |out: &mut Vec<Pos2>, center: Pos2, r: f32, start: f32, end: f32| {
        if r <= 0.1 {
            out.push(center);
            return;
        }
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            let a = start + (end - start) * t;
            out.push(center + Vec2::new(a.cos() * r, a.sin() * r));
        }
    };

    // Clockwise perimeter starting from top-left arc
    push_arc(&mut ring, Pos2::new(rect.left() + r_nw, rect.top() + r_nw), r_nw, PI, PI * 1.5);
    push_arc(&mut ring, Pos2::new(rect.right() - r_ne, rect.top() + r_ne), r_ne, PI * 1.5, TAU);
    push_arc(&mut ring, Pos2::new(rect.right() - r_se, rect.bottom() - r_se), r_se, 0.0, PI * 0.5);
    push_arc(&mut ring, Pos2::new(rect.left() + r_sw, rect.bottom() - r_sw), r_sw, PI * 0.5, PI);

    let center = rect.center();
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex {
        pos: center,
        uv: Pos2::ZERO,
        color: bilerp_color(rect, center, c_tl, c_tr, c_bl, c_br),
    });

    for &pt in &ring {
        mesh.vertices.push(Vertex {
            pos: pt,
            uv: Pos2::ZERO,
            color: bilerp_color(rect, pt, c_tl, c_tr, c_bl, c_br),
        });
    }

    let n = ring.len() as u32;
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
    let c = Pos2::new(center.x.round(), center.y.round());
    let stroke = Stroke::new(1.25, color);
    match kind {
        "sun" => {
            painter.circle_filled(c, 2.7, color);
            for i in 0..8 {
                let a = (i as f32) * (TAU / 8.0);
                let dir = Vec2::new(a.cos(), a.sin());
                painter.line_segment([c + dir * 4.5, c + dir * 6.3], Stroke::new(1.2, color));
            }
        }
        "moon" => {
            let segs = 20;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = -0.35 + (i as f32 / segs as f32) * (PI * 1.38);
                pts.push(c + Vec2::new(a.cos() * 5.2, a.sin() * 5.2));
            }
            painter.add(egui::Shape::line(pts, stroke));
            let mut inner = Vec::with_capacity(16);
            let offset = c + Vec2::new(2.2, -1.8);
            for i in 0..=16 {
                let a = 0.65 + (i as f32 / 16.0) * (PI * 0.92);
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
                let a0 = (i as f32) * (TAU / 6.0) - PI * 0.5;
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
            painter.line_segment(
                [Pos2::new(c.x - 3.5, c.y - 1.4), Pos2::new(c.x, c.y + 2.0)],
                Stroke::new(1.3, color),
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y + 2.0), Pos2::new(c.x + 3.5, c.y - 1.4)],
                Stroke::new(1.3, color),
            );
        }
        _ => {}
    }
}

/// Paints an optically centered 5-pointed star (filled or crisp outline).
pub fn paint_star_icon(painter: &Painter, center: Pos2, radius: f32, filled: bool, color: Color32) {
    // Shift down slightly so the star's visual bounding box is dead-center inside circles/squares
    let c = Pos2::new(center.x, center.y + radius * 0.08);
    let inner_r = radius * 0.43;
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let a = -PI * 0.5 + (i as f32) * (PI / 5.0);
        let r = if i % 2 == 0 { radius } else { inner_r };
        pts.push(c + Vec2::new(a.cos() * r, a.sin() * r));
    }

    if filled {
        let mut mesh = Mesh::default();
        mesh.vertices.push(Vertex { pos: c, uv: Pos2::ZERO, color });
        for &pt in &pts {
            mesh.vertices.push(Vertex { pos: pt, uv: Pos2::ZERO, color });
        }
        for i in 0..10u32 {
            mesh.indices.extend_from_slice(&[0, 1 + i, 1 + ((i + 1) % 10)]);
        }
        painter.add(mesh);
    } else {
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

/// Generates a cohesive light-blue / sakura-pink gradient pair per game entry.
pub fn card_art_colors(shift: f32, is_dark: bool) -> (Color32, Color32) {
    let t = shift.clamp(0.0, 1.0);
    if is_dark {
        let c1 = lerp_color(Color32::from_rgb(54, 120, 178), Color32::from_rgb(186, 86, 146), t);
        let c2 = lerp_color(Color32::from_rgb(154, 86, 144), Color32::from_rgb(66, 118, 176), t);
        (c1, c2)
    } else {
        let c1 = lerp_color(Color32::from_rgb(138, 212, 250), Color32::from_rgb(252, 174, 212), t);
        let c2 = lerp_color(Color32::from_rgb(252, 198, 224), Color32::from_rgb(164, 220, 252), t);
        (c1, c2)
    }
}

/// Draws a soft frosted sakura/butterfly medallion inside a banner rect.
pub fn paint_sakura_blossom(painter: &Painter, center: Pos2, radius: f32, rotation: f32, fill: Color32, core: Color32) {
    for i in 0..5 {
        let angle = rotation + (i as f32) * (TAU / 5.0);
        let dir = Vec2::new(angle.cos(), angle.sin());
        let perp = Vec2::new(-dir.y, dir.x);
        let tip = center + dir * radius;
        let lobe_l = center + dir * (radius * 0.72) + perp * (radius * 0.36);
        let lobe_r = center + dir * (radius * 0.72) - perp * (radius * 0.36);
        let notch = center + dir * (radius * 0.84);
        let base_l = center + dir * (radius * 0.14) + perp * (radius * 0.15);
        let base_r = center + dir * (radius * 0.14) - perp * (radius * 0.15);

        let pts = vec![base_l, lobe_l, tip + perp * (radius * 0.10), notch, tip - perp * (radius * 0.10), lobe_r, base_r];
        painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
    }
    painter.circle_filled(center, radius * 0.18, core);
}

/// Draws an ethereal Yuyuko ghost butterfly with animated wing flap.
pub fn paint_butterfly(
    painter: &Painter,
    center: Pos2,
    size: f32,
    angle: f32,
    flap: f32,
    wing_fill: Color32,
    rim: Color32,
) {
    let dir = Vec2::new(angle.cos(), angle.sin());
    let side = Vec2::new(-dir.y, dir.x);
    let wing_span = size * (0.45 + 0.55 * flap.abs());

    for s in [-1.0_f32, 1.0_f32] {
        // Upper wing
        let u1 = center + dir * (size * 0.12);
        let u2 = center + dir * (size * 0.72) + side * (s * wing_span * 1.05);
        let u3 = center - dir * (size * 0.08) + side * (s * wing_span * 0.92);
        painter.add(egui::Shape::convex_polygon(
            vec![u1, u2, u3],
            wing_fill,
            Stroke::new(0.8, rim),
        ));
        // Lower wing
        let l1 = center - dir * (size * 0.06);
        let l2 = center - dir * (size * 0.12) + side * (s * wing_span * 0.72);
        let l3 = center - dir * (size * 0.70) + side * (s * wing_span * 0.42);
        painter.add(egui::Shape::convex_polygon(
            vec![l1, l2, l3],
            wing_fill.gamma_multiply(0.88),
            Stroke::new(0.6, rim),
        ));
    }
    // Delicate body
    painter.line_segment(
        [center - dir * (size * 0.42), center + dir * (size * 0.42)],
        Stroke::new((size * 0.11).max(1.0), rim),
    );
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
    is_hovered: bool,
    time: f32,
) {
    let (c1, c2) = card_art_colors(accent_shift, p.is_dark);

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

    // Single subtle sakura watermark on the right for a calm, minimal look
    let rot = accent_shift * TAU + if is_hovered { time * 0.25 } else { 0.0 };
    paint_sakura_blossom(
        &clip,
        Pos2::new(rect.right() - 32.0, rect.center().y + 2.0),
        (rect.height() * 0.28).min(22.0),
        rot,
        Color32::WHITE.gamma_multiply(if p.is_dark { 0.10 } else { 0.28 }),
        p.pink.gamma_multiply(0.32),
    );

    // Japanese title subtle subtitle
    clip.text(
        Pos2::new(rect.left() + 14.0, (rect.bottom() - 16.0).round()),
        egui::Align2::LEFT_CENTER,
        jp_title,
        semibold_font(12.0),
        if p.is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 210)
        } else {
            Color32::from_rgba_unmultiplied(54, 42, 92, 195)
        },
    );

    // Crisp stylized TH code
    clip.text(
        Pos2::new(rect.left() + 14.0, (rect.top() + 25.0).round()),
        egui::Align2::LEFT_CENTER,
        code,
        semibold_font(22.0),
        if p.is_dark {
            Color32::WHITE
        } else {
            Color32::from_rgb(46, 38, 82)
        },
    );

    // Soft hairline divider (only when banner sits at top of a card)
    if bottom_radius <= 0.1 {
        clip.line_segment(
            [Pos2::new(rect.left(), rect.bottom() - 0.5), Pos2::new(rect.right(), rect.bottom() - 0.5)],
            Stroke::new(1.0, Color32::WHITE.gamma_multiply(if p.is_dark { 0.12 } else { 0.38 })),
        );
    } else {
        painter.rect_stroke(
            rect,
            CornerRadius::same(top_radius as u8),
            Stroke::new(1.0, Color32::WHITE.gamma_multiply(if p.is_dark { 0.14 } else { 0.45 })),
            StrokeKind::Inside,
        );
    }
}

pub struct SakuraField {
    petals: Vec<Petal>,
    butterflies: Vec<Butterfly>,
}

struct Petal {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    angle: f32,
    spin: f32,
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

fn hash01(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277_803_737);
    x = (x >> 22) ^ x;
    (x as f32) / (u32::MAX as f32)
}

impl Default for SakuraField {
    fn default() -> Self {
        let mut petals = Vec::with_capacity(18);
        for i in 0..18u32 {
            petals.push(Petal {
                x: hash01(i * 11 + 1),
                y: hash01(i * 11 + 2),
                vx: 0.008 + hash01(i * 11 + 3) * 0.014,
                vy: 0.018 + hash01(i * 11 + 4) * 0.024,
                size: 4.8 + hash01(i * 11 + 5) * 5.0,
                angle: hash01(i * 11 + 6) * TAU,
                spin: (hash01(i * 11 + 7) - 0.5) * 1.1,
                phase: hash01(i * 11 + 8) * TAU,
                is_blue: i % 5 == 0,
            });
        }

        let mut butterflies = Vec::with_capacity(3);
        for i in 0..3u32 {
            butterflies.push(Butterfly {
                x: hash01(i * 17 + 201),
                y: 0.12 + hash01(i * 17 + 202) * 0.78,
                vx: if i % 2 == 0 { 0.014 } else { -0.012 } * (0.7 + hash01(i * 17 + 203) * 0.5),
                vy: (hash01(i * 17 + 204) - 0.5) * 0.008,
                size: 7.5 + hash01(i * 17 + 205) * 4.0,
                phase: hash01(i * 17 + 206) * TAU,
                is_pink: i % 2 == 0,
            });
        }

        Self { petals, butterflies }
    }
}

impl SakuraField {
    pub fn step_and_paint(&mut self, painter: &Painter, rect: Rect, dt: f32, time: f32, p: &Palette) {
        let dt = dt.clamp(0.0, 0.08);
        let w = rect.width().max(1.0);
        let h = rect.height().max(1.0);

        for petal in &mut self.petals {
            let sway = (time * 1.15 + petal.phase).sin() * 0.014;
            petal.x += (petal.vx + sway) * dt;
            petal.y += petal.vy * dt;
            petal.angle += petal.spin * dt;

            if petal.y > 1.06 {
                petal.y = -0.05;
                petal.x = (petal.x + 0.37) % 1.0;
            }
            if petal.x > 1.06 {
                petal.x = -0.05;
            }
            if petal.x < -0.06 {
                petal.x = 1.05;
            }

            let center = Pos2::new(rect.left() + petal.x * w, rect.top() + petal.y * h);
            let fill = if petal.is_blue {
                if p.is_dark {
                    Color32::from_rgba_unmultiplied(150, 224, 255, 118)
                } else {
                    Color32::from_rgba_unmultiplied(136, 212, 252, 165)
                }
            } else if p.is_dark {
                Color32::from_rgba_unmultiplied(255, 174, 214, 128)
            } else {
                Color32::from_rgba_unmultiplied(252, 166, 206, 180)
            };

            let dir = Vec2::new(petal.angle.cos(), petal.angle.sin());
            let perp = Vec2::new(-dir.y, dir.x);
            let s = petal.size;
            let pts = vec![
                center - dir * (s * 0.65),
                center + perp * (s * 0.44),
                center + dir * (s * 0.85) + perp * (s * 0.14),
                center + dir * (s * 0.62),
                center + dir * (s * 0.85) - perp * (s * 0.14),
                center - perp * (s * 0.44),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
        }

        for b in &mut self.butterflies {
            let drift_y = (time * 1.4 + b.phase).sin() * 0.015;
            b.x += b.vx * dt;
            b.y += (b.vy + drift_y) * dt;

            if b.x > 1.08 {
                b.x = -0.06;
            } else if b.x < -0.08 {
                b.x = 1.06;
            }
            if b.y > 0.95 {
                b.vy = -b.vy.abs() - 0.005;
            } else if b.y < 0.08 {
                b.vy = b.vy.abs() + 0.005;
            }

            let center = Pos2::new(rect.left() + b.x * w, rect.top() + b.y * h);
            let heading = (b.vy + drift_y).atan2(b.vx);
            let flap = (time * 5.2 + b.phase).sin();
            let wing = if b.is_pink {
                if p.is_dark {
                    Color32::from_rgba_unmultiplied(255, 166, 210, 145)
                } else {
                    Color32::from_rgba_unmultiplied(248, 152, 198, 150)
                }
            } else if p.is_dark {
                Color32::from_rgba_unmultiplied(135, 222, 255, 145)
            } else {
                Color32::from_rgba_unmultiplied(112, 206, 252, 155)
            };
            let rim = Color32::WHITE.gamma_multiply(if p.is_dark { 0.55 } else { 0.72 });
            paint_butterfly(painter, center, b.size, heading, flap, wing, rim);
        }
    }
}

/// Paints a calm, minimal Yuyuko gradient backdrop with soft ambient aura.
pub fn paint_backdrop(painter: &Painter, rect: Rect, p: &Palette) {
    paint_vertical_gradient(painter, rect, p.bg_top, p.bg_mid, p.bg_bottom);

    // Whisper-soft ambient glows
    painter.circle_filled(
        Pos2::new(rect.left() + rect.width() * 0.14, rect.top() + rect.height() * 0.12),
        rect.width().max(600.0) * 0.22,
        if p.is_dark {
            Color32::from_rgba_unmultiplied(96, 186, 240, 16)
        } else {
            Color32::from_rgba_unmultiplied(134, 212, 252, 34)
        },
    );
    painter.circle_filled(
        Pos2::new(rect.right() - rect.width() * 0.10, rect.bottom() - rect.height() * 0.16),
        rect.width().max(600.0) * 0.25,
        if p.is_dark {
            Color32::from_rgba_unmultiplied(242, 128, 186, 18)
        } else {
            Color32::from_rgba_unmultiplied(252, 178, 216, 38)
        },
    );

    // Faint corner sakura watermark
    let blossom_tint = if p.is_dark {
        Color32::from_rgba_unmultiplied(255, 196, 224, 10)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 52)
    };
    paint_sakura_blossom(
        painter,
        Pos2::new(rect.right() - 56.0, rect.top() + 86.0),
        68.0,
        0.4,
        blossom_tint,
        p.pink_soft.gamma_multiply(0.22),
    );
    paint_sakura_blossom(
        painter,
        Pos2::new(rect.left() + 68.0, rect.bottom() - 54.0),
        78.0,
        1.1,
        blossom_tint,
        p.blue_soft.gamma_multiply(0.22),
    );
}

/// Generates a crisp 64x64 RGBA window icon matching the embedded Yuyuko taskbar/exe icon.
pub fn build_window_icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let samples = 4usize;
    let inv_s = 1.0 / (samples as f32);
    let inv_n = 1.0 / ((samples * samples) as f32);

    for y in 0..size {
        for x in 0..size {
            let mut acc_r = 0.0_f32;
            let mut acc_g = 0.0_f32;
            let mut acc_b = 0.0_f32;
            let mut acc_a = 0.0_f32;

            for sy in 0..samples {
                for sx in 0..samples {
                    let u = ((x as f32 + (sx as f32 + 0.5) * inv_s) / size as f32) * 2.0 - 1.0;
                    let v = ((y as f32 + (sy as f32 + 0.5) * inv_s) / size as f32) * 2.0 - 1.0;

                    let rr = (u.abs().powf(2.6) + v.abs().powf(2.6)).powf(1.0 / 2.6);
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
                    }

                    let theta = v.atan2(u) + PI * 0.5;
                    let petal_wave = (5.0 * theta).cos();
                    let lobe = ((petal_wave + 1.0) * 0.5).clamp(0.0, 1.0).powf(0.52);
                    let tip_notch = (1.0 - ((5.0 * theta).sin().abs() * 3.8).clamp(0.0, 1.0)) * 0.085;
                    let petal_r = 0.24 + 0.44 * lobe - tip_notch * lobe.powf(2.0);

                    if dist < petal_r && dist > 0.145 {
                        let t_rad = ((dist - 0.145) / (petal_r - 0.145).max(0.01)).clamp(0.0, 1.0);
                        r = 255.0;
                        g = 216.0 + 34.0 * t_rad;
                        b = 236.0 + 16.0 * t_rad;
                    } else if dist <= 0.145 {
                        let inner_glow = (1.0 - dist / 0.145).clamp(0.0, 1.0);
                        r = 236.0 + 19.0 * inner_glow;
                        g = 86.0 + 68.0 * inner_glow;
                        b = 154.0 + 44.0 * inner_glow;
                    }

                    if dist > 0.16 && dist < 0.27 {
                        let s_wave = (5.0 * (theta + PI / 5.0)).cos();
                        if s_wave > 0.94 && (dist - 0.215).abs() < 0.032 {
                            r = 248.0;
                            g = 128.0;
                            b = 178.0;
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

    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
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
