use crate::app::UltimateApp;
use crate::device::Transport;
use crate::model::*;
use crate::protocol::{
    format_keycode, short_keycode_label, COMBO_BITS, KEYCODE_TABLE, PHYSICAL_BUTTONS,
};
use crate::views::micro_header;
use gpui_kit::*;

const STAGE_W: f32 = 900.0;
const STAGE_H: f32 = 342.0;
const CX: f32 = 450.0;

#[derive(Clone, Copy)]
enum RouteStyle {
    /// Pill -> horizontal to target_x -> vertical down to target_y
    OverTop,
    /// Pill -> horizontal to mid_x -> vertical to target_y -> horizontal to target_x
    Standard(f32),
    /// Pill -> horizontal to mid_x -> vertical to via_y -> horizontal to target_x -> vertical to target_y
    UnderRoute(f32, f32),
}

#[derive(Clone, Copy)]
struct CalloutSpec {
    idx: usize,
    phys: &'static str,
    pill_y: f32,
    target_x: f32,
    target_y: f32,
    is_left: bool,
    route: RouteStyle,
}

// Left pill right edge = 142.0; Right pill left edge = 758.0
// Controller body spans x = 272..628, y = 76..304 (centered at x = 450)
// LT/RT triggers sit at y = 30..54, LB/RB bumpers sit at y = 56..78 (distinct physical layers!)
// Vertical live trigger gauges flank outer shoulders at x = 216 & x = 654, y = 46..118
const FRONT_CALLOUTS: &[CalloutSpec] = &[
    // Left column
    CalloutSpec { idx: 10, phys: "View",  pill_y: 22.0,  target_x: 414.0, target_y: 102.0, is_left: true,  route: RouteStyle::OverTop },
    CalloutSpec { idx: 8,  phys: "L3",    pill_y: 78.0,  target_x: 314.0, target_y: 134.0, is_left: true,  route: RouteStyle::Standard(184.0) },
    CalloutSpec { idx: 14, phys: "Up",    pill_y: 130.0, target_x: 380.0, target_y: 176.0, is_left: true,  route: RouteStyle::Standard(176.0) },
    CalloutSpec { idx: 16, phys: "Left",  pill_y: 182.0, target_x: 360.0, target_y: 198.0, is_left: true,  route: RouteStyle::Standard(168.0) },
    CalloutSpec { idx: 15, phys: "Down",  pill_y: 234.0, target_x: 380.0, target_y: 220.0, is_left: true,  route: RouteStyle::Standard(176.0) },
    CalloutSpec { idx: 17, phys: "Right", pill_y: 286.0, target_x: 412.0, target_y: 210.0, is_left: true,  route: RouteStyle::UnderRoute(186.0, 246.0) },
    // Right column
    CalloutSpec { idx: 11, phys: "Menu",  pill_y: 22.0,  target_x: 486.0, target_y: 102.0, is_left: false, route: RouteStyle::OverTop },
    CalloutSpec { idx: 3,  phys: "Y",     pill_y: 78.0,  target_x: 567.0, target_y: 106.0, is_left: false, route: RouteStyle::Standard(716.0) },
    CalloutSpec { idx: 1,  phys: "B",     pill_y: 130.0, target_x: 595.0, target_y: 130.0, is_left: false, route: RouteStyle::Standard(724.0) },
    CalloutSpec { idx: 0,  phys: "A",     pill_y: 182.0, target_x: 567.0, target_y: 154.0, is_left: false, route: RouteStyle::Standard(716.0) },
    CalloutSpec { idx: 2,  phys: "X",     pill_y: 234.0, target_x: 526.0, target_y: 143.0, is_left: false, route: RouteStyle::UnderRoute(706.0, 172.0) },
    CalloutSpec { idx: 9,  phys: "R3",    pill_y: 286.0, target_x: 538.0, target_y: 206.0, is_left: false, route: RouteStyle::Standard(696.0) },
];

const BACK_CALLOUTS: &[CalloutSpec] = &[
    // LT connects to the top trigger cap (y = 40); LB connects separately to the lower bumper strip (y = 66)
    CalloutSpec { idx: 6,  phys: "LT", pill_y: 22.0,  target_x: 342.0, target_y: 34.0,  is_left: true,  route: RouteStyle::OverTop },
    CalloutSpec { idx: 4,  phys: "LB", pill_y: 108.0, target_x: 304.0, target_y: 70.0,  is_left: true,  route: RouteStyle::Standard(184.0) },
    CalloutSpec { idx: 20, phys: "L4", pill_y: 190.0, target_x: 336.0, target_y: 116.0, is_left: true,  route: RouteStyle::Standard(174.0) },
    CalloutSpec { idx: 19, phys: "PL", pill_y: 270.0, target_x: 332.0, target_y: 210.0, is_left: true,  route: RouteStyle::Standard(184.0) },

    CalloutSpec { idx: 7,  phys: "RT", pill_y: 22.0,  target_x: 558.0, target_y: 34.0,  is_left: false, route: RouteStyle::OverTop },
    CalloutSpec { idx: 5,  phys: "RB", pill_y: 108.0, target_x: 596.0, target_y: 70.0,  is_left: false, route: RouteStyle::Standard(716.0) },
    CalloutSpec { idx: 21, phys: "R4", pill_y: 190.0, target_x: 564.0, target_y: 116.0, is_left: false, route: RouteStyle::Standard(726.0) },
    CalloutSpec { idx: 18, phys: "PR", pill_y: 270.0, target_x: 568.0, target_y: 210.0, is_left: false, route: RouteStyle::Standard(716.0) },
];

/// Samples a cubic Bézier curve into an existing polyline point list.
fn sample_cubic(
    pts: &mut Vec<(f32, f32)>,
    p0: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    p3: (f32, f32),
    steps: usize,
) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let mt = 1.0 - t;
        let mt2 = mt * mt;
        let t2 = t * t;
        let x = mt2 * mt * p0.0
            + 3.0 * mt2 * t * c1.0
            + 3.0 * mt * t2 * c2.0
            + t2 * t * p3.0;
        let y = mt2 * mt * p0.1
            + 3.0 * mt2 * t * c1.1
            + 3.0 * mt * t2 * c2.1
            + t2 * t * p3.1;
        pts.push((x, y));
    }
}

/// Samples a straight line segment into evenly spaced points so traveling edge glow moves at uniform speed.
fn sample_line(pts: &mut Vec<(f32, f32)>, p0: (f32, f32), p1: (f32, f32), steps: usize) {
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        pts.push((p0.0 + (p1.0 - p0.0) * t, p0.1 + (p1.1 - p0.1) * t));
    }
}

/// Evaluates a cubic Bézier curve into smooth polyline segments.
#[allow(clippy::too_many_arguments)]
fn append_cubic(
    pb: &mut PathBuilder,
    ox: f32,
    oy: f32,
    p0: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    p3: (f32, f32),
    steps: usize,
) {
    let mut pts = Vec::with_capacity(steps);
    sample_cubic(&mut pts, p0, c1, c2, p3, steps);
    for (x, y) in pts {
        pb.line_to(point(px(ox + x), px(oy + y)));
    }
}

/// Returns the ordered closed perimeter points of the 8BitDo Ultimate 2 silhouette.
fn sample_controller_perimeter() -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(180);
    let start = (382.0, 78.0);
    pts.push(start);
    sample_line(&mut pts, start, (518.0, 78.0), 16);
    sample_cubic(&mut pts, (518.0, 78.0), (558.0, 78.0), (586.0, 88.0), (604.0, 116.0), 16);
    sample_cubic(&mut pts, (604.0, 116.0), (622.0, 148.0), (632.0, 206.0), (624.0, 262.0), 18);
    sample_cubic(&mut pts, (624.0, 262.0), (620.0, 292.0), (596.0, 308.0), (572.0, 300.0), 14);
    sample_cubic(&mut pts, (572.0, 300.0), (550.0, 292.0), (532.0, 252.0), (512.0, 238.0), 16);
    sample_line(&mut pts, (512.0, 238.0), (388.0, 238.0), 16);
    sample_cubic(&mut pts, (388.0, 238.0), (368.0, 252.0), (350.0, 292.0), (328.0, 300.0), 16);
    sample_cubic(&mut pts, (328.0, 300.0), (304.0, 308.0), (280.0, 292.0), (276.0, 262.0), 14);
    sample_cubic(&mut pts, (276.0, 262.0), (268.0, 206.0), (278.0, 148.0), (296.0, 116.0), 18);
    sample_cubic(&mut pts, (296.0, 116.0), (314.0, 88.0), (342.0, 78.0), start, 16);
    pts
}

fn build_controller_path_from_pts(
    ox: f32,
    oy: f32,
    pts: &[(f32, f32)],
    stroke_width: Option<f32>,
) -> Option<Path> {
    if pts.len() < 3 {
        return None;
    }
    let mut pb = match stroke_width {
        Some(w) => PathBuilder::stroke(px(w)),
        None => PathBuilder::fill(),
    };
    pb.move_to(point(px(ox + pts[0].0), px(oy + pts[0].1)));
    for &(x, y) in &pts[1..] {
        pb.line_to(point(px(ox + x), px(oy + y)));
    }
    pb.close();
    pb.build().ok()
}

/// Paints a soft breathing ambient underglow behind the controller chassis.
fn paint_controller_underglow(
    window: &mut Window,
    ox: f32,
    oy: f32,
    glow_phase: f32,
    glow_hex: u32,
) {
    let breath = 0.86 + 0.14 * (glow_phase * std::f32::consts::TAU).sin();
    for ring in (1..=6).rev() {
        let frac = ring as f32 / 6.0;
        let rx = 205.0 * frac;
        let ry = 128.0 * frac;
        let falloff = (1.0 - frac * 0.82).powf(2.0);
        let alpha = (24.0 * falloff * breath).round().clamp(1.0, 255.0) as u8;
        let mut pb = PathBuilder::fill();
        let segs = 36;
        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let pt = point(px(ox + CX + a.cos() * rx), px(oy + 190.0 + a.sin() * ry));
            if i == 0 {
                pb.move_to(pt);
            } else {
                pb.line_to(pt);
            }
        }
        pb.close();
        if let Ok(path) = pb.build() {
            window.paint_path(path, rgba_with_alpha(glow_hex, alpha));
        }
    }
}

/// Paints a continuous neon rim halo and two opposing animated linear glow streaks along the controller perimeter.
fn paint_controller_edge_glow(
    window: &mut Window,
    ox: f32,
    oy: f32,
    pts: &[(f32, f32)],
    glow_phase: f32,
    glow_hex: u32,
) {
    // 1. Continuous soft neon outer bloom along the full controller silhouette
    for &(w, alpha) in &[(9.5f32, 14u8), (5.2, 26u8), (2.6, 46u8)] {
        if let Some(p) = build_controller_path_from_pts(ox, oy, pts, Some(w)) {
            window.paint_path(p, rgba_with_alpha(glow_hex, alpha));
        }
    }

    // 3. Two opposing animated linear light streaks ("çizgisel parlama") gliding along the outline
    let n = pts.len();
    if n < 8 {
        return;
    }
    let streak_len = (n as f32 * 0.24).round() as usize;
    let streak_len = streak_len.clamp(8, n / 2);

    for head_offset in [0.0f32, 0.5f32] {
        let head_f = ((glow_phase + head_offset) % 1.0) * n as f32;
        let head_idx = head_f.floor() as usize % n;

        // Paint short overlapping segments from tail -> head with increasing intensity
        for step in 0..streak_len {
            let t = (step as f32 + 1.0) / streak_len as f32; // 0 = tail, 1 = bright leading edge
            // Smooth cubic ease-in for comet tail with a crisp bright tip
            let intensity = if t > 0.88 {
                let tip = (1.0 - t) / 0.12;
                0.78 + 0.22 * tip
            } else {
                (t / 0.88).powf(2.2)
            };

            let idx_a = (head_idx + n - streak_len + step) % n;
            let idx_b = (idx_a + 1) % n;
            let p_a = point(px(ox + pts[idx_a].0), px(oy + pts[idx_a].1));
            let p_b = point(px(ox + pts[idx_b].0), px(oy + pts[idx_b].1));

            // Outer bloom stroke
            let bloom_a = (56.0 * intensity).round().clamp(0.0, 255.0) as u8;
            if bloom_a >= 2 {
                let mut pb = PathBuilder::stroke(px(7.0));
                pb.move_to(p_a);
                pb.line_to(p_b);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgba_with_alpha(glow_hex, bloom_a));
                }
            }

            // Mid vibrant neon stroke
            let mid_a = (165.0 * intensity).round().clamp(0.0, 255.0) as u8;
            if mid_a >= 3 {
                let mut pb = PathBuilder::stroke(px(2.8));
                pb.move_to(p_a);
                pb.line_to(p_b);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgba_with_alpha(glow_hex, mid_a));
                }
            }

            // Razor-sharp white-cyan specular core
            let core_a = (220.0 * intensity * intensity).round().clamp(0.0, 255.0) as u8;
            if core_a >= 6 {
                let mut pb = PathBuilder::stroke(px(1.35));
                pb.move_to(p_a);
                pb.line_to(p_b);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgba_with_alpha(0xe6f8ff, core_a));
                }
            }
        }
    }
}

/// Separate upper trigger paddle (LT / RT) protruding above the bumper.
fn build_trigger_cap(ox: f32, oy: f32, left: bool, stroke_width: Option<f32>) -> Option<Path> {
    let mut pb = match stroke_width {
        Some(w) => PathBuilder::stroke(px(w)),
        None => PathBuilder::fill(),
    };
    if left {
        pb.move_to(point(px(ox + 314.0), px(oy + 62.0)));
        append_cubic(&mut pb, ox, oy, (314.0, 62.0), (320.0, 38.0), (338.0, 32.0), (366.0, 34.0), 12);
        append_cubic(&mut pb, ox, oy, (366.0, 34.0), (376.0, 36.0), (380.0, 46.0), (380.0, 56.0), 8);
        append_cubic(&mut pb, ox, oy, (380.0, 56.0), (352.0, 54.0), (330.0, 56.0), (314.0, 62.0), 10);
    } else {
        pb.move_to(point(px(ox + 586.0), px(oy + 62.0)));
        append_cubic(&mut pb, ox, oy, (586.0, 62.0), (580.0, 38.0), (562.0, 32.0), (534.0, 34.0), 12);
        append_cubic(&mut pb, ox, oy, (534.0, 34.0), (524.0, 36.0), (520.0, 46.0), (520.0, 56.0), 8);
        append_cubic(&mut pb, ox, oy, (520.0, 56.0), (548.0, 54.0), (570.0, 56.0), (586.0, 62.0), 10);
    }
    pb.close();
    pb.build().ok()
}

/// Separate shoulder bumper strip (LB / RB) seated directly against the controller body.
fn build_bumper_cap(ox: f32, oy: f32, left: bool, stroke_width: Option<f32>) -> Option<Path> {
    let mut pb = match stroke_width {
        Some(w) => PathBuilder::stroke(px(w)),
        None => PathBuilder::fill(),
    };
    if left {
        pb.move_to(point(px(ox + 298.0), px(oy + 96.0)));
        append_cubic(&mut pb, ox, oy, (298.0, 96.0), (308.0, 68.0), (344.0, 58.0), (384.0, 60.0), 12);
        pb.line_to(point(px(ox + 382.0), px(oy + 78.0)));
        append_cubic(&mut pb, ox, oy, (382.0, 78.0), (346.0, 78.0), (318.0, 84.0), (298.0, 96.0), 12);
    } else {
        pb.move_to(point(px(ox + 602.0), px(oy + 96.0)));
        append_cubic(&mut pb, ox, oy, (602.0, 96.0), (592.0, 68.0), (556.0, 58.0), (516.0, 60.0), 12);
        pb.line_to(point(px(ox + 518.0), px(oy + 78.0)));
        append_cubic(&mut pb, ox, oy, (518.0, 78.0), (554.0, 78.0), (582.0, 84.0), (602.0, 96.0), 12);
    }
    pb.close();
    pb.build().ok()
}

fn build_grip_seam(ox: f32, oy: f32, left: bool) -> Option<Path> {
    let mut pb = PathBuilder::stroke(px(1.0));
    if left {
        pb.move_to(point(px(ox + 298.0), px(oy + 162.0)));
        append_cubic(&mut pb, ox, oy, (298.0, 162.0), (290.0, 202.0), (294.0, 246.0), (308.0, 282.0), 12);
    } else {
        pb.move_to(point(px(ox + 602.0), px(oy + 162.0)));
        append_cubic(&mut pb, ox, oy, (602.0, 162.0), (610.0, 202.0), (606.0, 246.0), (592.0, 282.0), 12);
    }
    pb.build().ok()
}

fn paint_orthogonal_line(
    window: &mut Window,
    ox: f32,
    oy: f32,
    spec: &CalloutSpec,
    color: Rgba,
    stroke_w: f32,
) {
    let start_x = if spec.is_left { 142.0 } else { 758.0 };
    let mut pb = PathBuilder::stroke(px(stroke_w));
    pb.move_to(point(px(ox + start_x), px(oy + spec.pill_y)));
    match spec.route {
        RouteStyle::OverTop => {
            pb.line_to(point(px(ox + spec.target_x), px(oy + spec.pill_y)));
            pb.line_to(point(px(ox + spec.target_x), px(oy + spec.target_y)));
        }
        RouteStyle::Standard(mid_x) => {
            pb.line_to(point(px(ox + mid_x), px(oy + spec.pill_y)));
            pb.line_to(point(px(ox + mid_x), px(oy + spec.target_y)));
            pb.line_to(point(px(ox + spec.target_x), px(oy + spec.target_y)));
        }
        RouteStyle::UnderRoute(mid_x, via_y) => {
            pb.line_to(point(px(ox + mid_x), px(oy + spec.pill_y)));
            pb.line_to(point(px(ox + mid_x), px(oy + via_y)));
            pb.line_to(point(px(ox + spec.target_x), px(oy + via_y)));
            pb.line_to(point(px(ox + spec.target_x), px(oy + spec.target_y)));
        }
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Interactive label hitbox placed directly on the separate LT / RT / LB / RB shoulder pieces.
#[allow(clippy::too_many_arguments)]
fn shoulder_hitbox(
    id: &'static str,
    label: &'static str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    pressed: bool,
    selected: bool,
    btn_idx: usize,
    cx: &mut Context<UltimateApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w))
        .h(px(h))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_size(px(9.0))
        .font_family(mono_font())
        .font_weight(FontWeight::BOLD)
        .text_color(if pressed {
            bg_main()
        } else if selected {
            accent_blue()
        } else {
            text_secondary()
        })
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.toggle_selected_button(btn_idx, cx);
        }))
}

/// Slim padbench-style vertical live trigger actuation gauge flanking the controller shoulders.
#[allow(clippy::too_many_arguments)]
fn live_trigger_gauge(
    id: &'static str,
    label: &'static str,
    raw_val: u8,
    x: f32,
    y: f32,
    selected: bool,
    btn_idx: usize,
    cx: &mut Context<UltimateApp>,
) -> impl IntoElement {
    let pct = ((raw_val as u16 * 100) / 255) as u8;
    let active = pct > 3 || selected;
    let fill_h = (pct as f32 / 100.0) * 48.0;

    div()
        .id(id)
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(30.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(3.0))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.toggle_selected_button(btn_idx, cx);
        }))
        .child(
            div()
                .text_size(px(9.0))
                .font_family(mono_font())
                .text_color(if active { accent_blue() } else { text_muted() })
                .child(format!("{pct}%")),
        )
        .child(
            div()
                .w(px(10.0))
                .h(px(50.0))
                .rounded(px(2.0))
                .bg(bg_control())
                .border_1()
                .border_color(if active { accent_blue() } else { border_subtle() })
                .relative()
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .bottom(px(0.0))
                        .w_full()
                        .h(px(fill_h))
                        .bg(accent_blue()),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .top(px(24.0))
                        .w_full()
                        .h(px(1.0))
                        .bg(border_subtle()),
                ),
        )
        .child(
            div()
                .text_size(px(9.0))
                .font_family(mono_font())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if active { accent_blue() } else { text_secondary() })
                .child(label),
        )
}

fn callout_pill(
    spec: &CalloutSpec,
    mapped: u32,
    selected: bool,
    pressed: bool,
    cx: &mut Context<UltimateApp>,
) -> impl IntoElement {
    let val = short_keycode_label(mapped);
    let idx = spec.idx;
    let x = if spec.is_left { 0.0 } else { 758.0 };
    let y = spec.pill_y - 13.0;
    let active = pressed || selected;

    div()
        .id(("callout-pill", idx))
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(142.0))
        .h(px(26.0))
        .px(px(9.0))
        .rounded(px(3.0))
        .bg(if pressed {
            accent_blue()
        } else if selected {
            accent_blue_dim()
        } else {
            bg_control()
        })
        .border_1()
        .border_color(if active {
            accent_blue()
        } else {
            border_keycap()
        })
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .cursor_pointer()
        .hover(|s| s.border_color(accent_blue()))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.toggle_selected_button(idx, cx);
        }))
        .child(
            div()
                .text_size(px(11.0))
                .font_family(mono_font())
                .text_color(if pressed {
                    bg_main()
                } else if selected {
                    text_primary()
                } else {
                    text_muted()
                })
                .child(spec.phys),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .text_size(px(11.0))
                .font_family(mono_font())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if pressed {
                    bg_main()
                } else if selected {
                    accent_blue()
                } else {
                    text_primary()
                })
                .child(val)
                .children(selected.then(|| {
                    div()
                        .text_size(px(8.0))
                        .text_color(if pressed { bg_main() } else { accent_blue() })
                        .child("▾")
                })),
        )
}

#[allow(clippy::too_many_arguments)]
fn stick_hitbox(
    id: &'static str,
    cx_pos: f32,
    cy_pos: f32,
    raw_x: u8,
    raw_y: u8,
    clicked: bool,
    selected: bool,
    ring_color: u32,
    btn_idx: usize,
    cx: &mut Context<UltimateApp>,
) -> impl IntoElement {
    let ox = ((raw_x as f32 - 128.0) / 128.0).clamp(-1.0, 1.0) * 8.0;
    let oy = ((raw_y as f32 - 128.0) / 128.0).clamp(-1.0, 1.0) * 8.0;
    let r = 28.0f32;
    let halo_rgba = ((ring_color & 0x00FF_FFFF) << 8) | 0x22;
    let active = clicked || selected;

    div()
        .id(id)
        .absolute()
        .left(px(cx_pos - r - 3.0))
        .top(px(cy_pos - r - 3.0))
        .w(px((r + 3.0) * 2.0))
        .h(px((r + 3.0) * 2.0))
        .rounded_full()
        .bg(rgba(halo_rgba))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.toggle_selected_button(btn_idx, cx);
        }))
        .child(
            div()
                .w(px(r * 2.0))
                .h(px(r * 2.0))
                .rounded_full()
                .bg(bg_main())
                .border_2()
                .border_color(if active {
                    accent_blue()
                } else {
                    rgb_u32(ring_color)
                })
                .relative()
                .child(
                    div()
                        .absolute()
                        .left(px(10.0 + ox))
                        .top(px(10.0 + oy))
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded_full()
                        .bg(if clicked {
                            accent_blue()
                        } else if selected {
                            rgb(0x162b3d)
                        } else {
                            bg_control()
                        })
                        .border_1()
                        .border_color(if active {
                            accent_blue()
                        } else {
                            border_controller_bright()
                        }),
                ),
        )
}

#[allow(clippy::too_many_arguments)]
fn abxy_btn(
    id: &'static str,
    label: &'static str,
    cx_pos: f32,
    cy_pos: f32,
    pressed: bool,
    selected: bool,
    btn_idx: usize,
    cx: &mut Context<UltimateApp>,
) -> impl IntoElement {
    let r = 13.0f32;
    let active = pressed || selected;
    div()
        .id(id)
        .absolute()
        .left(px(cx_pos - r))
        .top(px(cy_pos - r))
        .w(px(r * 2.0))
        .h(px(r * 2.0))
        .rounded_full()
        .bg(if pressed {
            accent_blue()
        } else if selected {
            rgb(0x162b3d)
        } else {
            bg_control()
        })
        .border_1()
        .border_color(if active {
            accent_blue()
        } else {
            border_controller_bright()
        })
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_family(mono_font())
        .font_weight(FontWeight::BOLD)
        .text_color(if pressed {
            bg_main()
        } else if selected {
            accent_blue()
        } else {
            text_primary()
        })
        .cursor_pointer()
        .hover(|s| s.border_color(accent_blue()))
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.toggle_selected_button(btn_idx, cx);
        }))
}

pub fn render(app: &UltimateApp, cx: &mut Context<UltimateApp>) -> impl IntoElement {
    let slot = app.current_slot();
    let sel = app.selected_button;
    let side = app.controller_side;
    let callouts = match side {
        ControllerSide::Front => FRONT_CALLOUTS,
        ControllerSide::Back => BACK_CALLOUTS,
    };
    let live = app.live_state.clone().unwrap_or_default();
    let ring_color = slot.led_dynamic_color;
    let glow_hex = if (ring_color & 0x00FF_FFFF) == 0 {
        0x5ac8fa
    } else {
        ring_color & 0x00FF_FFFF
    };
    let glow_phase = app.glow_phase;
    let is_xinput = matches!(
        app.device_info.transport,
        Transport::Usb | Transport::Dongle24G
    );

    let leader_lines: Vec<(CalloutSpec, bool, bool)> = callouts
        .iter()
        .map(|&spec| {
            (
                spec,
                sel == Some(spec.idx),
                live.is_physical_idx_pressed(spec.idx),
            )
        })
        .collect();

    // Independent states for LT, LB, RT, RB!
    let lt_pressed = live.is_pressed("LT");
    let lt_selected = sel == Some(6);
    let lb_pressed = live.is_pressed("LB");
    let lb_selected = sel == Some(4);
    let rt_pressed = live.is_pressed("RT");
    let rt_selected = sel == Some(7);
    let rb_pressed = live.is_pressed("RB");
    let rb_selected = sel == Some(5);

    let stage_canvas = canvas(
        move |_bounds, _, _| (),
        move |bounds, (), window, _| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let body_pts = sample_controller_perimeter();

            // 0. Subtle tactical HUD corner brackets on the stage
            let bracket_color = rgba_with_alpha(glow_hex, 42);
            let b_len = 14.0f32;
            for &(cx_b, cy_b, dx, dy) in &[
                (4.0, 4.0, 1.0, 1.0),
                (STAGE_W - 4.0, 4.0, -1.0, 1.0),
                (4.0, STAGE_H - 4.0, 1.0, -1.0),
                (STAGE_W - 4.0, STAGE_H - 4.0, -1.0, -1.0),
            ] {
                let mut pb = PathBuilder::stroke(px(1.25));
                pb.move_to(point(px(ox + cx_b + dx * b_len), px(oy + cy_b)));
                pb.line_to(point(px(ox + cx_b), px(oy + cy_b)));
                pb.line_to(point(px(ox + cx_b), px(oy + cy_b + dy * b_len)));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, bracket_color);
                }
            }

            // 0B. Soft breathing ambient underglow radiating behind the controller
            paint_controller_underglow(window, ox, oy, glow_phase, glow_hex);

            // 1A. Distinct upper Triggers (LT / RT) with subtle neon edge rim
            for (is_left, pressed, selected) in [
                (true, lt_pressed, lt_selected),
                (false, rt_pressed, rt_selected),
            ] {
                let rim_alpha = if pressed || selected { 72u8 } else { 24u8 };
                if let Some(p) = build_trigger_cap(ox, oy, is_left, Some(4.0)) {
                    window.paint_path(p, rgba_with_alpha(glow_hex, rim_alpha));
                }
                if let Some(p) = build_trigger_cap(ox, oy, is_left, None) {
                    window.paint_path(
                        p,
                        if pressed {
                            accent_blue()
                        } else if selected {
                            rgb(0x162b3d)
                        } else {
                            bg_main()
                        },
                    );
                }
                if let Some(p) = build_trigger_cap(ox, oy, is_left, Some(1.3)) {
                    window.paint_path(
                        p,
                        if pressed || selected {
                            accent_blue()
                        } else {
                            border_controller_bright()
                        },
                    );
                }
            }

            // 1B. Distinct lower Bumpers (LB / RB) with subtle neon edge rim
            for (is_left, pressed, selected) in [
                (true, lb_pressed, lb_selected),
                (false, rb_pressed, rb_selected),
            ] {
                let rim_alpha = if pressed || selected { 80u8 } else { 28u8 };
                if let Some(p) = build_bumper_cap(ox, oy, is_left, Some(4.2)) {
                    window.paint_path(p, rgba_with_alpha(glow_hex, rim_alpha));
                }
                if let Some(p) = build_bumper_cap(ox, oy, is_left, None) {
                    window.paint_path(
                        p,
                        if pressed {
                            accent_blue()
                        } else if selected {
                            rgb(0x162b3d)
                        } else {
                            bg_control()
                        },
                    );
                }
                if let Some(p) = build_bumper_cap(ox, oy, is_left, Some(1.3)) {
                    window.paint_path(
                        p,
                        if pressed || selected {
                            accent_blue()
                        } else {
                            border_controller_bright()
                        },
                    );
                }
            }

            // 2. Smooth ergonomic 8BitDo Ultimate 2 wireframe body + ambient glow + animated linear edge shine
            if let Some(body_fill) = build_controller_path_from_pts(ox, oy, &body_pts, None) {
                window.paint_path(body_fill, bg_controller());
            }
            paint_controller_edge_glow(window, ox, oy, &body_pts, glow_phase, glow_hex);
            if let Some(body_stroke) = build_controller_path_from_pts(ox, oy, &body_pts, Some(1.35))
            {
                window.paint_path(body_stroke, rgba_with_alpha(0x88b4d8, 170));
            }

            // 3. Subtle CAD grip contour seams with faint glow accent
            if let Some(lc) = build_grip_seam(ox, oy, true) {
                window.paint_path(lc, rgba_with_alpha(glow_hex, 38));
            }
            if let Some(rc) = build_grip_seam(ox, oy, false) {
                window.paint_path(rc, rgba_with_alpha(glow_hex, 38));
            }

            // 4. Orthogonal 1px leader lines (inactive first, active on top)
            for (spec, is_sel, is_press) in &leader_lines {
                if !*is_sel && !*is_press {
                    paint_orthogonal_line(window, ox, oy, spec, line_leader(), 1.0);
                }
            }
            for (spec, is_sel, is_press) in &leader_lines {
                if *is_sel || *is_press {
                    paint_orthogonal_line(window, ox, oy, spec, rgba_with_alpha(glow_hex, 70), 4.0);
                    paint_orthogonal_line(window, ox, oy, spec, accent_blue(), 1.5);
                }
            }
        },
    )
    .absolute()
    .left(px(0.0))
    .top(px(0.0))
    .w(px(STAGE_W))
    .h(px(STAGE_H));

    let mut stage = div()
        .w(px(STAGE_W))
        .h(px(STAGE_H))
        .relative()
        .child(stage_canvas)
        // Separate interactive labels directly on LT, RT, LB, RB shoulder pieces
        .child(shoulder_hitbox(
            "svg-lt-cap",
            "LT",
            326.0,
            34.0,
            48.0,
            20.0,
            lt_pressed,
            lt_selected,
            6,
            cx,
        ))
        .child(shoulder_hitbox(
            "svg-rt-cap",
            "RT",
            526.0,
            34.0,
            48.0,
            20.0,
            rt_pressed,
            rt_selected,
            7,
            cx,
        ))
        .child(shoulder_hitbox(
            "svg-lb-cap",
            "LB",
            316.0,
            62.0,
            58.0,
            16.0,
            lb_pressed,
            lb_selected,
            4,
            cx,
        ))
        .child(shoulder_hitbox(
            "svg-rb-cap",
            "RB",
            526.0,
            62.0,
            58.0,
            16.0,
            rb_pressed,
            rb_selected,
            5,
            cx,
        ))
        // Slim vertical live trigger actuation gauges flanking outer shoulders
        .child(live_trigger_gauge(
            "stage-lt-gauge",
            "LT",
            live.lt,
            216.0,
            46.0,
            lt_selected,
            6,
            cx,
        ))
        .child(live_trigger_gauge(
            "stage-rt-gauge",
            "RT",
            live.rt,
            654.0,
            46.0,
            rt_selected,
            7,
            cx,
        ));

    // Side callout pills
    for spec in callouts {
        stage = stage.child(callout_pill(
            spec,
            slot.mappings[spec.idx],
            sel == Some(spec.idx),
            live.is_physical_idx_pressed(spec.idx),
            cx,
        ));
    }

    if side == ControllerSide::Front {
        let up_active = live.is_pressed("Up") || sel == Some(14);
        let dn_active = live.is_pressed("Down") || sel == Some(15);
        let lt_active = live.is_pressed("Left") || sel == Some(16);
        let rt_active = live.is_pressed("Right") || sel == Some(17);

        stage = stage
            // Left Stick (upper-left asymmetric)
            .child(stick_hitbox(
                "svg-ls",
                346.0,
                134.0,
                live.lx,
                live.ly,
                live.is_pressed("L3"),
                sel == Some(8),
                ring_color,
                8,
                cx,
            ))
            // Right Stick (lower-right asymmetric)
            .child(stick_hitbox(
                "svg-rs",
                506.0,
                206.0,
                live.rx,
                live.ry,
                live.is_pressed("R3"),
                sel == Some(9),
                ring_color,
                9,
                cx,
            ))
            // D-pad cross (centered at 390, 198)
            .child(
                div()
                    .absolute()
                    .left(px(358.0))
                    .top(px(166.0))
                    .w(px(64.0))
                    .h(px(64.0))
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .child(
                                div()
                                    .absolute()
                                    .left(px(22.0))
                                    .top(px(22.0))
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .bg(bg_control()),
                            )
                            .child(
                                div()
                                    .id("svg-up")
                                    .absolute()
                                    .left(px(22.0))
                                    .top(px(2.0))
                                    .w(px(20.0))
                                    .h(px(22.0))
                                    .rounded_t(px(2.0))
                                    .bg(if live.is_pressed("Up") {
                                        accent_blue()
                                    } else if sel == Some(14) {
                                        rgb(0x162b3d)
                                    } else {
                                        bg_control()
                                    })
                                    .border_t_1()
                                    .border_l_1()
                                    .border_r_1()
                                    .border_color(if up_active {
                                        accent_blue()
                                    } else {
                                        border_controller_bright()
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_selected_button(14, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("svg-down")
                                    .absolute()
                                    .left(px(22.0))
                                    .bottom(px(2.0))
                                    .w(px(20.0))
                                    .h(px(22.0))
                                    .rounded_b(px(2.0))
                                    .bg(if live.is_pressed("Down") {
                                        accent_blue()
                                    } else if sel == Some(15) {
                                        rgb(0x162b3d)
                                    } else {
                                        bg_control()
                                    })
                                    .border_b_1()
                                    .border_l_1()
                                    .border_r_1()
                                    .border_color(if dn_active {
                                        accent_blue()
                                    } else {
                                        border_controller_bright()
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_selected_button(15, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("svg-left")
                                    .absolute()
                                    .left(px(2.0))
                                    .top(px(22.0))
                                    .w(px(22.0))
                                    .h(px(20.0))
                                    .rounded_l(px(2.0))
                                    .bg(if live.is_pressed("Left") {
                                        accent_blue()
                                    } else if sel == Some(16) {
                                        rgb(0x162b3d)
                                    } else {
                                        bg_control()
                                    })
                                    .border_t_1()
                                    .border_b_1()
                                    .border_l_1()
                                    .border_color(if lt_active {
                                        accent_blue()
                                    } else {
                                        border_controller_bright()
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_selected_button(16, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("svg-right")
                                    .absolute()
                                    .right(px(2.0))
                                    .top(px(22.0))
                                    .w(px(22.0))
                                    .h(px(20.0))
                                    .rounded_r(px(2.0))
                                    .bg(if live.is_pressed("Right") {
                                        accent_blue()
                                    } else if sel == Some(17) {
                                        rgb(0x162b3d)
                                    } else {
                                        bg_control()
                                    })
                                    .border_t_1()
                                    .border_b_1()
                                    .border_r_1()
                                    .border_color(if rt_active {
                                        accent_blue()
                                    } else {
                                        border_controller_bright()
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_selected_button(17, cx);
                                    })),
                            ),
                    ),
            )
            // Center cluster: View / Home / Menu / Star
            .child(
                div()
                    .id("svg-view")
                    .absolute()
                    .left(px(405.0))
                    .top(px(102.0))
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded_full()
                    .bg(if live.is_pressed("Select") {
                        accent_blue()
                    } else if sel == Some(10) {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("Select") || sel == Some(10) {
                        accent_blue()
                    } else {
                        border_controller_bright()
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_selected_button(10, cx);
                    })),
            )
            .child(
                div()
                    .id("svg-home")
                    .absolute()
                    .left(px(CX - 15.0))
                    .top(px(96.0))
                    .w(px(30.0))
                    .h(px(30.0))
                    .rounded_full()
                    .bg(if live.is_pressed("Home") {
                        accent_blue()
                    } else if sel == Some(13) {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("Home") || sel == Some(13) {
                        accent_blue()
                    } else {
                        border_controller_bright()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .font_family(mono_font())
                    .font_weight(FontWeight::BOLD)
                    .text_color(if live.is_pressed("Home") {
                        bg_main()
                    } else if sel == Some(13) {
                        accent_blue()
                    } else {
                        text_secondary()
                    })
                    .cursor_pointer()
                    .child("H")
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_selected_button(13, cx);
                    })),
            )
            .child(
                div()
                    .id("svg-menu")
                    .absolute()
                    .left(px(477.0))
                    .top(px(102.0))
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded_full()
                    .bg(if live.is_pressed("Start") {
                        accent_blue()
                    } else if sel == Some(11) {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("Start") || sel == Some(11) {
                        accent_blue()
                    } else {
                        border_controller_bright()
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_selected_button(11, cx);
                    })),
            )
            .child(
                div()
                    .id("svg-star")
                    .absolute()
                    .left(px(CX - 9.0))
                    .top(px(138.0))
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded_full()
                    .bg(if live.is_pressed("Star") {
                        accent_blue()
                    } else if sel == Some(12) {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("Star") || sel == Some(12) {
                        accent_blue()
                    } else {
                        border_controller()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(9.0))
                    .font_family(mono_font())
                    .text_color(if live.is_pressed("Star") {
                        bg_main()
                    } else {
                        text_muted()
                    })
                    .cursor_pointer()
                    .child("*")
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_selected_button(12, cx);
                    })),
            )
            // ABXY Diamond (centered at 554, 130)
            .child(abxy_btn("svg-y", "Y", 554.0, 106.0, live.is_pressed("Y"), sel == Some(3), 3, cx))
            .child(abxy_btn("svg-b", "B", 582.0, 130.0, live.is_pressed("B"), sel == Some(1), 1, cx))
            .child(abxy_btn("svg-x", "X", 526.0, 130.0, live.is_pressed("X"), sel == Some(2), 2, cx))
            .child(abxy_btn("svg-a", "A", 554.0, 154.0, live.is_pressed("A"), sel == Some(0), 0, cx))
            // 3 onboard profile LED indicators
            .child(
                div()
                    .absolute()
                    .left(px(CX - 17.0))
                    .top(px(186.0))
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .children((0..3usize).map(|i| {
                        let on = i == app.config.cur_slot as usize;
                        div()
                            .w(px(6.0))
                            .h(px(3.0))
                            .rounded(px(1.0))
                            .bg(if on { accent_blue() } else { border_subtle() })
                    })),
            );
    } else {
        // Back wireframe: inner L4/R4 shoulders, PL/PR ergonomic paddles, mode switch
        stage = stage
            .child(
                div()
                    .id("svg-l4")
                    .absolute()
                    .left(px(336.0))
                    .top(px(102.0))
                    .w(px(56.0))
                    .h(px(24.0))
                    .rounded(px(3.0))
                    .bg(if live.is_pressed("P3") {
                        accent_blue()
                    } else if sel == Some(20) {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("P3") || sel == Some(20) {
                        accent_blue()
                    } else {
                        border_controller_bright()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_family(mono_font())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if live.is_pressed("P3") {
                        bg_main()
                    } else if sel == Some(20) {
                        accent_blue()
                    } else {
                        text_primary()
                    })
                    .cursor_pointer()
                    .child("L4")
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_selected_button(20, cx);
                    })),
            )
            .child(
                div()
                    .id("svg-r4")
                    .absolute()
                    .left(px(508.0))
                    .top(px(102.0))
                    .w(px(56.0))
                    .h(px(24.0))
                    .rounded(px(3.0))
                    .bg(if live.is_pressed("P4") {
                        accent_blue()
                    } else if sel == Some(21) {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("P4") || sel == Some(21) {
                        accent_blue()
                    } else {
                        border_controller_bright()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_family(mono_font())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if live.is_pressed("P4") {
                        bg_main()
                    } else if sel == Some(21) {
                        accent_blue()
                    } else {
                        text_primary()
                    })
                    .cursor_pointer()
                    .child("R4")
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_selected_button(21, cx);
                    })),
            )
            .child(
                div()
                    .id("svg-pl")
                    .absolute()
                    .left(px(332.0))
                    .top(px(168.0))
                    .w(px(40.0))
                    .h(px(84.0))
                    .rounded(px(3.0))
                    .bg(if live.is_pressed("P2") {
                        accent_blue()
                    } else if sel == Some(19) {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("P2") || sel == Some(19) {
                        accent_blue()
                    } else {
                        border_controller_bright()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_family(mono_font())
                    .font_weight(FontWeight::BOLD)
                    .text_color(if live.is_pressed("P2") {
                        bg_main()
                    } else if sel == Some(19) {
                        accent_blue()
                    } else {
                        text_primary()
                    })
                    .cursor_pointer()
                    .child("PL")
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_selected_button(19, cx);
                    })),
            )
            .child(
                div()
                    .id("svg-pr")
                    .absolute()
                    .left(px(528.0))
                    .top(px(168.0))
                    .w(px(40.0))
                    .h(px(84.0))
                    .rounded(px(3.0))
                    .bg(if live.is_pressed("P1") {
                        accent_blue()
                    } else if sel == Some(18) {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("P1") || sel == Some(18) {
                        accent_blue()
                    } else {
                        border_controller_bright()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_family(mono_font())
                    .font_weight(FontWeight::BOLD)
                    .text_color(if live.is_pressed("P1") {
                        bg_main()
                    } else if sel == Some(18) {
                        accent_blue()
                    } else {
                        text_primary()
                    })
                    .cursor_pointer()
                    .child("PR")
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_selected_button(18, cx);
                    })),
            )
            .child(
                div()
                    .absolute()
                    .left(px(CX - 36.0))
                    .top(px(150.0))
                    .w(px(72.0))
                    .h(px(22.0))
                    .rounded(px(3.0))
                    .bg(bg_main())
                    .border_1()
                    .border_color(border_subtle())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .font_family(mono_font())
                    .text_color(text_muted())
                    .child("BT | 2.4G"),
            );
    }

    let mut root = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .max_w(px(1060.0))
        .items_center()
        // Hero CAD Controller Stage + Front|Back toggle tucked directly underneath
        .child(
            div()
                .w_full()
                .relative()
                .overflow_hidden()
                .py(px(12.0))
                .px(px(16.0))
                .rounded(px(4.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(rgba(0x10192be0), 0.0),
                    linear_color_stop(rgba(0x0a101ce0), 1.0),
                ))
                .border_1()
                .border_color(rgba_with_alpha(glow_hex, 52))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                // Top glowing hairline accent bar
                .child(
                    div()
                        .absolute()
                        .top(px(0.0))
                        .left(px(0.0))
                        .w_full()
                        .h(px(1.5))
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(rgba_with_alpha(glow_hex, 12), 0.0),
                            linear_color_stop(rgba_with_alpha(glow_hex, 140), 0.5),
                        )),
                )
                .child(stage)
                .child(
                    div()
                        .w(px(STAGE_W))
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        // Left: tactical interactive status hint
                        .child(
                            div()
                                .w(px(230.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .w(px(6.0))
                                        .h(px(6.0))
                                        .rounded_full()
                                        .bg(if sel.is_some() {
                                            accent_blue()
                                        } else {
                                            rgba_with_alpha(glow_hex, 130)
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(if sel.is_some() {
                                            accent_blue()
                                        } else {
                                            text_muted()
                                        })
                                        .child(match sel {
                                            Some(idx) => format!(
                                                "EDITING: {}",
                                                PHYSICAL_BUTTONS
                                                    .get(idx)
                                                    .copied()
                                                    .unwrap_or("BUTTON")
                                                    .to_uppercase()
                                            ),
                                            None => "CLICK ANY BUTTON TO REMAP".to_string(),
                                        }),
                                ),
                        )
                        // Center: Front | Back toggle
                        .child(
                            div()
                                .h(px(24.0))
                                .rounded(px(3.0))
                                .bg(bg_control())
                                .border_1()
                                .border_color(border_subtle())
                                .flex()
                                .flex_row()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .id("side-front")
                                        .px(px(18.0))
                                        .h_full()
                                        .bg(if side == ControllerSide::Front {
                                            accent_blue_dim()
                                        } else {
                                            rgba(0x00000000)
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if side == ControllerSide::Front {
                                            accent_blue()
                                        } else {
                                            text_secondary()
                                        })
                                        .child("Front")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.controller_side = ControllerSide::Front;
                                            this.selected_button = None;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("side-back")
                                        .px(px(18.0))
                                        .h_full()
                                        .border_l_1()
                                        .border_color(border_subtle())
                                        .bg(if side == ControllerSide::Back {
                                            accent_blue_dim()
                                        } else {
                                            rgba(0x00000000)
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if side == ControllerSide::Back {
                                            accent_blue()
                                        } else {
                                            text_secondary()
                                        })
                                        .child("Back")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.controller_side = ControllerSide::Back;
                                            this.selected_button = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                        // Right: Reset All action
                        .child(
                            div()
                                .w(px(230.0))
                                .flex()
                                .flex_row()
                                .justify_end()
                                .child(
                                    div()
                                        .id("reset-all-map")
                                        .h(px(22.0))
                                        .px(px(10.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_keycap())
                                        .cursor_pointer()
                                        .hover(|s| {
                                            s.border_color(accent_blue())
                                                .text_color(text_primary())
                                        })
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child("RESET ALL")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.current_slot_mut().mappings =
                                                crate::protocol::default_mappings();
                                            this.apply_mapping_now(cx);
                                        })),
                                ),
                        ),
                ),
        );

    if side == ControllerSide::Back && is_xinput {
        root = root.child(
            div()
                .w_full()
                .px(px(12.0))
                .py(px(6.0))
                .rounded(px(3.0))
                .bg(bg_card())
                .border_1()
                .border_color(border_subtle())
                .text_size(px(11.0))
                .font_family(mono_font())
                .text_color(text_secondary())
                .child("XINPUT NOTE: L4/R4/PL/PR emit their assigned button (no independent paddle ID in XInput)."),
        );
    }

    // Contextual Floating HUD Dropdown/Popover — only appears when a button is selected
    if let Some(sel_idx) = sel {
        root = root.child(render_assignment_popover(
            app,
            sel_idx,
            slot.mappings[sel_idx],
            glow_hex,
            cx,
        ));
    }

    root
}

/// Categorized keycode groups (indices into `KEYCODE_TABLE`) for fast visual scanning inside the popover.
const KEYCODE_GROUPS: &[(&str, &[usize])] = &[
    ("FACE & SHOULDERS", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
    ("D-PAD & SYSTEM", &[15, 16, 17, 18, 11, 12, 13, 14, 24]),
    ("PADDLES & SPECIAL", &[19, 20, 21, 22, 23, 25, 26, 0]),
    ("STICK AXES", &[31, 32, 33, 34, 27, 28, 29, 30]),
];

fn render_assignment_popover(
    app: &UltimateApp,
    sel_idx: usize,
    current_code: u32,
    glow_hex: u32,
    cx: &mut Context<UltimateApp>,
) -> impl IntoElement {
    let sel_name = PHYSICAL_BUTTONS.get(sel_idx).copied().unwrap_or("Button");
    let default_code = crate::protocol::default_mappings()
        .get(sel_idx)
        .copied()
        .unwrap_or(0);
    let is_modified = current_code != default_code;

    div()
        .id("mapping-popover-wrap")
        .w_full()
        .max_w(px(900.0))
        .mt(px(-6.0))
        .flex()
        .flex_col()
        .items_center()
        // Glowing tactical connector stem + upward pointer linking the popover to the controller stage
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .w(px(1.5))
                        .h(px(8.0))
                        .bg(rgba_with_alpha(glow_hex, 150)),
                )
                .child(
                    div()
                        .px(px(8.0))
                        .h(px(14.0))
                        .rounded_t(px(3.0))
                        .bg(rgb(0x132238))
                        .border_t_1()
                        .border_l_1()
                        .border_r_1()
                        .border_color(rgba_with_alpha(glow_hex, 150))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(8.0))
                        .font_family(mono_font())
                        .text_color(accent_blue())
                        .child("▲"),
                ),
        )
        // Floating elevated HUD popover card
        .child(
            div()
                .id("mapping-popover-card")
                .w_full()
                .relative()
                .overflow_hidden()
                .p(px(14.0))
                .rounded(px(5.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(rgba(0x111d34f5), 0.0),
                    linear_color_stop(rgba(0x090f1df8), 1.0),
                ))
                .border_1()
                .border_color(rgba_with_alpha(glow_hex, 130))
                .flex()
                .flex_col()
                .gap(px(11.0))
                .on_click(cx.listener(|_, _, _, cx| {
                    cx.stop_propagation();
                }))
                // Top glowing hairline accent bar
                .child(
                    div()
                        .absolute()
                        .top(px(0.0))
                        .left(px(0.0))
                        .w_full()
                        .h(px(1.5))
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(rgba_with_alpha(glow_hex, 24), 0.0),
                            linear_color_stop(rgba_with_alpha(glow_hex, 210), 0.5),
                        )),
                )
                // Popover Header
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .pb(px(9.0))
                        .border_b_1()
                        .border_color(rgba_with_alpha(glow_hex, 45))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(2.0))
                                        .bg(accent_blue())
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(bg_main())
                                        .child(sel_name.to_uppercase()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .text_color(text_muted())
                                        .child("→"),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(2.0))
                                        .bg(accent_blue_dim())
                                        .border_1()
                                        .border_color(accent_blue())
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(accent_blue())
                                        .child(format_keycode(current_code)),
                                )
                                .children(is_modified.then(|| {
                                    div()
                                        .id("popover-reset-btn")
                                        .h(px(22.0))
                                        .px(px(8.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_keycap())
                                        .cursor_pointer()
                                        .hover(|s| {
                                            s.border_color(accent_amber())
                                                .text_color(accent_amber())
                                        })
                                        .flex()
                                        .items_center()
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child("DEFAULT")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.current_slot_mut().mappings[sel_idx] =
                                                default_code;
                                            this.apply_mapping_now(cx);
                                            if !this.combo_mode {
                                                this.selected_button = None;
                                                cx.notify();
                                            }
                                        }))
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                // Single | Combo toggle
                                .child(
                                    div()
                                        .h(px(22.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_subtle())
                                        .flex()
                                        .flex_row()
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .id("map-mode-single")
                                                .px(px(8.0))
                                                .h_full()
                                                .bg(if !app.combo_mode {
                                                    accent_blue_dim()
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .flex()
                                                .items_center()
                                                .cursor_pointer()
                                                .text_size(px(10.0))
                                                .font_family(mono_font())
                                                .text_color(if !app.combo_mode {
                                                    accent_blue()
                                                } else {
                                                    text_secondary()
                                                })
                                                .child("SINGLE")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.combo_mode = false;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("map-mode-combo")
                                                .px(px(8.0))
                                                .h_full()
                                                .border_l_1()
                                                .border_color(border_subtle())
                                                .bg(if app.combo_mode {
                                                    accent_blue_dim()
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .flex()
                                                .items_center()
                                                .cursor_pointer()
                                                .text_size(px(10.0))
                                                .font_family(mono_font())
                                                .text_color(if app.combo_mode {
                                                    accent_blue()
                                                } else {
                                                    text_secondary()
                                                })
                                                .child("COMBO")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.combo_mode = true;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                // Close / ESC pill
                                .child(
                                    div()
                                        .id("popover-close-btn")
                                        .h(px(22.0))
                                        .px(px(8.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_keycap())
                                        .cursor_pointer()
                                        .hover(|s| {
                                            s.border_color(accent_blue())
                                                .text_color(text_primary())
                                        })
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .text_size(px(10.0))
                                        .font_family(mono_font())
                                        .text_color(text_muted())
                                        .child("ESC ×")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.selected_button = None;
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                // Popover Body
                .child(if app.combo_mode {
                    let all_combo_mask: u32 =
                        COMBO_BITS.iter().fold(0u32, |acc, &(_, b)| acc | b);
                    let active_combo = current_code & all_combo_mask;
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_family(mono_font())
                                .text_color(text_muted())
                                .child("MULTI-BUTTON COMBO: toggle multiple outputs to fire simultaneously (e.g. LB+RB on a back paddle)."),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(4.0))
                                .children(COMBO_BITS.iter().enumerate().map(
                                    |(i, &(label, bit))| {
                                        let is_on = (active_combo & bit) != 0;
                                        div()
                                            .id(("combo-opt", i))
                                            .min_w(px(54.0))
                                            .h(px(26.0))
                                            .px(px(9.0))
                                            .rounded(px(2.0))
                                            .bg(if is_on { accent_blue() } else { bg_control() })
                                            .border_1()
                                            .border_color(if is_on {
                                                accent_blue()
                                            } else {
                                                border_keycap()
                                            })
                                            .cursor_pointer()
                                            .hover(|s| s.border_color(accent_blue()))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(11.0))
                                            .font_family(mono_font())
                                            .font_weight(if is_on {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(if is_on {
                                                bg_main()
                                            } else {
                                                text_primary()
                                            })
                                            .child(label)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                let cur = this.current_slot().mappings[sel_idx]
                                                    & all_combo_mask;
                                                this.current_slot_mut().mappings[sel_idx] =
                                                    cur ^ bit;
                                                this.apply_mapping_now(cx);
                                            }))
                                    },
                                ))
                                .child(
                                    div()
                                        .id("combo-clear-btn")
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(2.0))
                                        .bg(bg_control())
                                        .border_1()
                                        .border_color(border_keycap())
                                        .cursor_pointer()
                                        .hover(|s| s.border_color(accent_red()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .text_color(text_secondary())
                                        .child("CLEAR")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.current_slot_mut().mappings[sel_idx] = 0;
                                            this.apply_mapping_now(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("combo-done-btn")
                                        .h(px(26.0))
                                        .px(px(12.0))
                                        .rounded(px(2.0))
                                        .bg(accent_blue_dim())
                                        .border_1()
                                        .border_color(accent_blue())
                                        .cursor_pointer()
                                        .hover(|s| s.bg(accent_blue()).text_color(bg_main()))
                                        .flex()
                                        .items_center()
                                        .text_size(px(11.0))
                                        .font_family(mono_font())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(accent_blue())
                                        .child("DONE")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.selected_button = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .children(KEYCODE_GROUPS.iter().map(|&(group_title, indices)| {
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(micro_header(group_title))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(4.0))
                                        .children(indices.iter().filter_map(|&idx| {
                                            let &(label, code) = KEYCODE_TABLE.get(idx)?;
                                            let is_sel = current_code == code;
                                            Some(
                                                div()
                                                    .id(("key-opt", idx))
                                                    .min_w(px(50.0))
                                                    .h(px(25.0))
                                                    .px(px(9.0))
                                                    .rounded(px(2.0))
                                                    .bg(if is_sel {
                                                        accent_blue()
                                                    } else {
                                                        bg_control()
                                                    })
                                                    .border_1()
                                                    .border_color(if is_sel {
                                                        accent_blue()
                                                    } else {
                                                        border_keycap()
                                                    })
                                                    .cursor_pointer()
                                                    .hover(|s| s.border_color(accent_blue()))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_size(px(11.0))
                                                    .font_family(mono_font())
                                                    .font_weight(if is_sel {
                                                        FontWeight::BOLD
                                                    } else {
                                                        FontWeight::NORMAL
                                                    })
                                                    .text_color(if is_sel {
                                                        bg_main()
                                                    } else {
                                                        text_primary()
                                                    })
                                                    .child(label)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            cx.stop_propagation();
                                                            this.current_slot_mut().mappings
                                                                [sel_idx] = code;
                                                            this.apply_mapping_now(cx);
                                                            this.selected_button = None;
                                                            cx.notify();
                                                        },
                                                    )),
                                            )
                                        })),
                                )
                        }))
                        .into_any_element()
                }),
        )
}
