//! The corners where the shell bands meet: a concave fillet joins the rail to the title
//! bar and to the status bar on the rail's inner edge. The fillet is filled with the
//! band's bar fill, so the rail turns into the bar with a curve. The long border lines
//! between the bands and the grid are gone; a short line marks only where two bands
//! touch: across the rail's width under the title bar, and down the rail's inner edge
//! beside the status bar.

use egui::{Color32, Painter, Pos2, Rect, Shape, Vec2};
use std::f32::consts::{FRAC_PI_2, PI};

use crate::config::SidebarSide;
use crate::theme::Theme;

use super::controls::paint;
use super::material::roles::Roles;
use super::material::shape;
use super::sidebar::RAIL;
use super::status_bar::HEIGHT as STATUS;
use super::title_bar::HEIGHT as TITLE;

/// The fillet radius: the small shape token.
const RADIUS: f32 = shape::SMALL as f32;
/// How many segments draw one arc.
const STEPS: usize = 16;
/// How far the seam line stops short of each end of the rail's width.
const SEAM_INSET: f32 = shape::SMALL as f32;
/// How far the seam line stops short of each end of the status bar's height.
const STATUS_SEAM_INSET: f32 = shape::EXTRA_SMALL as f32;

/// Fills one fillet: the fan from `corner` to the arc of radius `RADIUS` around `centre`
/// that runs from angle `from` to `to`, in radians on egui's y-down screen.
fn fill(painter: &Painter, corner: Pos2, centre: Pos2, from: f32, to: f32, colour: Color32) {
    // Every triangle is convex, and together they fill the square between the bands and
    // the curve.
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(corner, colour);
    for index in 0..=STEPS {
        let step = index as f32 / STEPS as f32;
        mesh.colored_vertex(
            centre + Vec2::angled(from + (to - from) * step) * RADIUS,
            colour,
        );
    }
    for index in 0..STEPS as u32 {
        mesh.add_triangle(0, 1 + index, 2 + index);
    }
    painter.add(Shape::mesh(mesh));
}

/// The horizontal seam across the rail's width under the title bar, where the title bar
/// touches the rail. `full` is the title bar's rectangle; the answer is the line's x span.
pub fn title_seam(full: Rect, side: SidebarSide) -> (f32, f32) {
    match side {
        SidebarSide::Right => (full.right() - RAIL + SEAM_INSET, full.right() - SEAM_INSET),
        SidebarSide::Left => (full.left() + SEAM_INSET, full.left() + RAIL - SEAM_INSET),
    }
}

/// The vertical seam down the rail's inner edge beside the status bar, where the rail
/// touches the status bar. `full` is the rail's rectangle; `None` while the band is hidden.
pub fn rail_status_seam(full: Rect, status: bool) -> Option<(f32, f32)> {
    status.then(|| {
        (
            full.bottom() - STATUS + STATUS_SEAM_INSET,
            full.bottom() - STATUS_SEAM_INSET,
        )
    })
}

/// Draws the fillets for one frame over the bands. It paints on the background layer after
/// the panels, so the fills cover the grid's corner and the rail turns into the bars.
pub fn paint(ctx: &egui::Context, theme: &Theme, side: SidebarSide, rail: bool, status: bool) {
    if !rail {
        return;
    }
    let screen = ctx.screen_rect();
    let roles = Roles::of(theme);
    let colour = paint::colour(roles.bar);
    let painter = ctx.layer_painter(egui::LayerId::background());
    // The vertical border line of the rail, and the way from the grid towards the rail
    // across it: rightwards when the rail is on the right, leftwards when it is on the left.
    let (v, across) = match side {
        SidebarSide::Right => (screen.right() - RAIL + 0.5, 1.0),
        SidebarSide::Left => (screen.left() + RAIL - 0.5, -1.0),
    };
    let h = screen.top() + TITLE - 0.5;
    let top = if across > 0.0 { 0.0 } else { -PI };
    fill(
        &painter,
        Pos2::new(v, h),
        Pos2::new(v - across * RADIUS, h + RADIUS),
        -FRAC_PI_2,
        top,
        colour,
    );
    if status {
        let s = screen.bottom() - STATUS + 0.5;
        let (from, to) = if across > 0.0 {
            (0.0, FRAC_PI_2)
        } else {
            (FRAC_PI_2, PI)
        };
        fill(
            &painter,
            Pos2::new(v, s),
            Pos2::new(v - across * RADIUS, s - RADIUS),
            from,
            to,
            colour,
        );
    }
}
