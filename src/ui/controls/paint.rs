//! Painting helpers shared by every control: colours, state layers, the pointer cursor and
//! the focus ring.

use egui::{Color32, CornerRadius, CursorIcon, Painter, Rect, Response, Sense, Stroke, StrokeKind};

use crate::colour::Colour;
use crate::theme::Theme;
use crate::ui::material::roles::{Roles, State};

use super::state::Look;

/// The width of the focus ring, in points.
pub const FOCUS_WIDTH: f32 = 2.0;
/// The gap between a control and its focus ring, in points.
pub const FOCUS_OFFSET: f32 = 2.0;

/// A theme colour as egui's colour type.
pub fn colour(colour: Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}

/// A theme colour with an alpha of 0 to 1.
fn clear(colour: Colour, alpha: f32) -> Color32 {
    let alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(colour.r, colour.g, colour.b, alpha)
}

/// The sense of a control: a click when enabled, a hover only when disabled.
pub fn sense(enabled: bool) -> Sense {
    if enabled {
        Sense::click()
    } else {
        Sense::hover()
    }
}

/// The point hand cursor on an enabled control under the pointer.
pub fn hand(response: Response, enabled: bool) -> Response {
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Draws the state's layer in the content colour over whatever is already under `rect`.
pub fn layer(painter: &Painter, rect: Rect, radius: CornerRadius, content: Colour, state: State) {
    if state != State::Enabled {
        painter.rect_filled(rect, radius, clear(content, state.alpha()));
    }
}

/// Paints a control's surface: a filled container, or a state layer over what is below.
pub fn surface(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    fill: Option<Colour>,
    content: Colour,
    look: Look,
) {
    match fill {
        Some(fill) => {
            painter.rect_filled(rect, radius, colour(fill));
        }
        None => layer(painter, rect, radius, content, look.state),
    }
}

/// Draws the focus ring outside the control's shape, in the theme's primary colour.
pub fn focus_ring(painter: &Painter, rect: Rect, radius: CornerRadius, theme: &Theme) {
    let ring = rect.expand(FOCUS_OFFSET);
    let ring_radius = CornerRadius::same(radius.nw.saturating_add(FOCUS_OFFSET as u8));
    painter.rect_stroke(
        ring,
        ring_radius,
        Stroke::new(FOCUS_WIDTH, colour(Roles::of(theme).primary)),
        StrokeKind::Outside,
    );
}
