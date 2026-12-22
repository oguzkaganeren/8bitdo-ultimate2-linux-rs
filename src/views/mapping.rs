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
        pb.line_to(point(px(ox + x), px(oy + y)));
    }
}

fn build_controller_silhouette(ox: f32, oy: f32, is_fill: bool) -> Option<Path> {
    let mut pb = if is_fill {
        PathBuilder::fill()
    } else {
        PathBuilder::stroke(px(1.4))
    };

    // Ergonomic 8BitDo Ultimate 2 silhouette centered at x = 450, body top at y = 78
    let start = (382.0, 78.0);
    pb.move_to(point(px(ox + start.0), px(oy + start.1)));
    pb.line_to(point(px(ox + 518.0), px(oy + 78.0)));
    append_cubic(&mut pb, ox, oy, (518.0, 78.0), (558.0, 78.0), (586.0, 88.0), (604.0, 116.0), 16);
    append_cubic(&mut pb, ox, oy, (604.0, 116.0), (622.0, 148.0), (632.0, 206.0), (624.0, 262.0), 16);
    append_cubic(&mut pb, ox, oy, (624.0, 262.0), (620.0, 292.0), (596.0, 308.0), (572.0, 300.0), 14);
    append_cubic(&mut pb, ox, oy, (572.0, 300.0), (550.0, 292.0), (532.0, 252.0), (512.0, 238.0), 16);
    pb.line_to(point(px(ox + 388.0), px(oy + 238.0)));
    append_cubic(&mut pb, ox, oy, (388.0, 238.0), (368.0, 252.0), (350.0, 292.0), (328.0, 300.0), 16);
    append_cubic(&mut pb, ox, oy, (328.0, 300.0), (304.0, 308.0), (280.0, 292.0), (276.0, 262.0), 14);
    append_cubic(&mut pb, ox, oy, (276.0, 262.0), (268.0, 206.0), (278.0, 148.0), (296.0, 116.0), 16);
    append_cubic(&mut pb, ox, oy, (296.0, 116.0), (314.0, 88.0), (342.0, 78.0), start, 16);
    pb.close();
    pb.build().ok()
}

/// Separate upper trigger paddle (LT / RT) protruding above the bumper.
fn build_trigger_cap(ox: f32, oy: f32, left: bool, is_fill: bool) -> Option<Path> {
    let mut pb = if is_fill {
        PathBuilder::fill()
    } else {
        PathBuilder::stroke(px(1.25))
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
fn build_bumper_cap(ox: f32, oy: f32, left: bool, is_fill: bool) -> Option<Path> {
    let mut pb = if is_fill {
        PathBuilder::fill()
    } else {
        PathBuilder::stroke(px(1.25))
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
            this.selected_button = btn_idx;
            cx.notify();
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
            this.selected_button = btn_idx;
            cx.notify();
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
            this.selected_button = idx;
            cx.notify();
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
                .child(val),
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
            this.selected_button = btn_idx;
            cx.notify();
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
            this.selected_button = btn_idx;
            cx.notify();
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
    let current_code = slot.mappings[sel];
    let sel_name = PHYSICAL_BUTTONS.get(sel).copied().unwrap_or("Button");
    let is_xinput = matches!(
        app.device_info.transport,
        Transport::Usb | Transport::Dongle24G
    );

    let leader_lines: Vec<(CalloutSpec, bool, bool)> = callouts
        .iter()
        .map(|&spec| {
            (
                spec,
                sel == spec.idx,
                live.is_physical_idx_pressed(spec.idx),
            )
        })
        .collect();

    // Independent states for LT, LB, RT, RB!
    let lt_pressed = live.is_pressed("LT");
    let lt_selected = sel == 6;
    let lb_pressed = live.is_pressed("LB");
    let lb_selected = sel == 4;
    let rt_pressed = live.is_pressed("RT");
    let rt_selected = sel == 7;
    let rb_pressed = live.is_pressed("RB");
    let rb_selected = sel == 5;

    let stage_canvas = canvas(
        move |_bounds, _, _| (),
        move |bounds, (), window, _| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);

            // 1A. Distinct upper Triggers (LT / RT)
            for (is_left, pressed, selected) in [
                (true, lt_pressed, lt_selected),
                (false, rt_pressed, rt_selected),
            ] {
                if let Some(p) = build_trigger_cap(ox, oy, is_left, true) {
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
                if let Some(p) = build_trigger_cap(ox, oy, is_left, false) {
                    window.paint_path(
                        p,
                        if pressed || selected {
                            accent_blue()
                        } else {
                            border_controller()
                        },
                    );
                }
            }

            // 1B. Distinct lower Bumpers (LB / RB)
            for (is_left, pressed, selected) in [
                (true, lb_pressed, lb_selected),
                (false, rb_pressed, rb_selected),
            ] {
                if let Some(p) = build_bumper_cap(ox, oy, is_left, true) {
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
                if let Some(p) = build_bumper_cap(ox, oy, is_left, false) {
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

            // 2. Smooth ergonomic 8BitDo Ultimate 2 wireframe body
            if let Some(body_fill) = build_controller_silhouette(ox, oy, true) {
                window.paint_path(body_fill, bg_controller());
            }
            if let Some(body_stroke) = build_controller_silhouette(ox, oy, false) {
                window.paint_path(body_stroke, border_controller_bright());
            }

            // 3. Subtle CAD grip contour seams
            if let Some(lc) = build_grip_seam(ox, oy, true) {
                window.paint_path(lc, border_subtle());
            }
            if let Some(rc) = build_grip_seam(ox, oy, false) {
                window.paint_path(rc, border_subtle());
            }

            // 4. Orthogonal 1px leader lines (inactive first, active on top)
            for (spec, is_sel, is_press) in &leader_lines {
                if !*is_sel && !*is_press {
                    paint_orthogonal_line(window, ox, oy, spec, line_leader(), 1.0);
                }
            }
            for (spec, is_sel, is_press) in &leader_lines {
                if *is_sel || *is_press {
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
            sel == spec.idx,
            live.is_physical_idx_pressed(spec.idx),
            cx,
        ));
    }

    if side == ControllerSide::Front {
        let up_active = live.is_pressed("Up") || sel == 14;
        let dn_active = live.is_pressed("Down") || sel == 15;
        let lt_active = live.is_pressed("Left") || sel == 16;
        let rt_active = live.is_pressed("Right") || sel == 17;

        stage = stage
            // Left Stick (upper-left asymmetric)
            .child(stick_hitbox(
                "svg-ls",
                346.0,
                134.0,
                live.lx,
                live.ly,
                live.is_pressed("L3"),
                sel == 8,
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
                sel == 9,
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
                                    } else if sel == 14 {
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
                                        this.selected_button = 14;
                                        cx.notify();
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
                                    } else if sel == 15 {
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
                                        this.selected_button = 15;
                                        cx.notify();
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
                                    } else if sel == 16 {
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
                                        this.selected_button = 16;
                                        cx.notify();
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
                                    } else if sel == 17 {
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
                                        this.selected_button = 17;
                                        cx.notify();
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
                    } else if sel == 10 {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("Select") || sel == 10 {
                        accent_blue()
                    } else {
                        border_controller_bright()
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_button = 10;
                        cx.notify();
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
                    } else if sel == 13 {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("Home") || sel == 13 {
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
                    } else if sel == 13 {
                        accent_blue()
                    } else {
                        text_secondary()
                    })
                    .cursor_pointer()
                    .child("H")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_button = 13;
                        cx.notify();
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
                    } else if sel == 11 {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("Start") || sel == 11 {
                        accent_blue()
                    } else {
                        border_controller_bright()
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_button = 11;
                        cx.notify();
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
                    } else if sel == 12 {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("Star") || sel == 12 {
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
                        this.selected_button = 12;
                        cx.notify();
                    })),
            )
            // ABXY Diamond (centered at 554, 130)
            .child(abxy_btn("svg-y", "Y", 554.0, 106.0, live.is_pressed("Y"), sel == 3, 3, cx))
            .child(abxy_btn("svg-b", "B", 582.0, 130.0, live.is_pressed("B"), sel == 1, 1, cx))
            .child(abxy_btn("svg-x", "X", 526.0, 130.0, live.is_pressed("X"), sel == 2, 2, cx))
            .child(abxy_btn("svg-a", "A", 554.0, 154.0, live.is_pressed("A"), sel == 0, 0, cx))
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
                    } else if sel == 20 {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("P3") || sel == 20 {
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
                    } else if sel == 20 {
                        accent_blue()
                    } else {
                        text_primary()
                    })
                    .cursor_pointer()
                    .child("L4")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_button = 20;
                        cx.notify();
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
                    } else if sel == 21 {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("P4") || sel == 21 {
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
                    } else if sel == 21 {
                        accent_blue()
                    } else {
                        text_primary()
                    })
                    .cursor_pointer()
                    .child("R4")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_button = 21;
                        cx.notify();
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
                    } else if sel == 19 {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("P2") || sel == 19 {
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
                    } else if sel == 19 {
                        accent_blue()
                    } else {
                        text_primary()
                    })
                    .cursor_pointer()
                    .child("PL")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_button = 19;
                        cx.notify();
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
                    } else if sel == 18 {
                        rgb(0x162b3d)
                    } else {
                        bg_control()
                    })
                    .border_1()
                    .border_color(if live.is_pressed("P1") || sel == 18 {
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
                    } else if sel == 18 {
                        accent_blue()
                    } else {
                        text_primary()
                    })
                    .cursor_pointer()
                    .child("PR")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_button = 18;
                        cx.notify();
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
                .py(px(12.0))
                .px(px(16.0))
                .rounded(px(4.0))
                .bg(bg_card())
                .border_1()
                .border_color(border_subtle())
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .child(stage)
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
                                    this.controller_side = ControllerSide::Front;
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
                                    this.controller_side = ControllerSide::Back;
                                    cx.notify();
                                })),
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

    // Bottom Contextual Panel: padbench-style flat keycap matrix
    root.child(
        div()
            .w_full()
            .p(px(14.0))
            .rounded(px(4.0))
            .bg(bg_card())
            .border_1()
            .border_color(border_subtle())
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .pb(px(8.0))
                    .border_b_1()
                    .border_color(border_subtle())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(micro_header(format!(
                                "ASSIGN OUTPUT FOR: {}",
                                sel_name.to_uppercase()
                            )))
                            .child(
                                div()
                                    .px(px(7.0))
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
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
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
                                                this.combo_mode = true;
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .id("reset-all-map")
                                    .h(px(22.0))
                                    .px(px(9.0))
                                    .rounded(px(2.0))
                                    .bg(bg_control())
                                    .border_1()
                                    .border_color(border_keycap())
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.border_color(accent_blue()).text_color(text_primary())
                                    })
                                    .flex()
                                    .items_center()
                                    .text_size(px(10.0))
                                    .font_family(mono_font())
                                    .text_color(text_secondary())
                                    .child("RESET ALL")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.current_slot_mut().mappings =
                                            crate::protocol::default_mappings();
                                        this.apply_mapping_now(cx);
                                    })),
                            ),
                    ),
            )
            .child(if app.combo_mode {
                let all_combo_mask: u32 = COMBO_BITS.iter().fold(0u32, |acc, &(_, b)| acc | b);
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
                            .children(COMBO_BITS.iter().enumerate().map(|(i, &(label, bit))| {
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
                                    .text_color(if is_on { bg_main() } else { text_primary() })
                                    .child(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let btn = this.selected_button;
                                        let cur = this.current_slot().mappings[btn] & all_combo_mask;
                                        this.current_slot_mut().mappings[btn] = cur ^ bit;
                                        this.apply_mapping_now(cx);
                                    }))
                            }))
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
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let btn = this.selected_button;
                                        this.current_slot_mut().mappings[btn] = 0;
                                        this.apply_mapping_now(cx);
                                    })),
                            ),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(4.0))
                    .children(KEYCODE_TABLE.iter().enumerate().map(|(i, &(label, code))| {
                        let is_sel = current_code == code;
                        div()
                            .id(("key-opt", i))
                            .min_w(px(50.0))
                            .h(px(26.0))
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
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let btn = this.selected_button;
                                this.current_slot_mut().mappings[btn] = code;
                                this.apply_mapping_now(cx);
                            }))
                    }))
                    .into_any_element()
            }),
    )
}
