//! The tab strip: its width, scrolling, held width and the new-tab button.

use egui::{Align2, CornerRadius, Pos2, Rect, Vec2};

use crate::theme::Theme;
use crate::ui::controls::{button, paint, Look};
use crate::ui::material::{shape, type_scale};
use crate::ui::strings;

use super::{Action, Bar, Tab, HEIGHT, HOLD};

/// Between two tabs.
pub(super) const TAB_GAP: f32 = 4.0;
/// How far the tab's fill is inset from the top of the bar.
pub(super) const INSET: f32 = 5.0;
/// A tab has a small round corner on its top two corners and square corners at the
/// bottom, where it stands on the bar's floor.
pub(super) const TAB_CORNERS: CornerRadius = CornerRadius {
    nw: shape::SMALL,
    ne: shape::SMALL,
    sw: 0,
    se: 0,
};
/// The widest a tab gets, and the narrowest before the strip scrolls instead.
const TAB_MAX: f32 = 180.0;
const TAB_MIN: f32 = 90.0;
/// Between the tab strip and the window buttons.
const BEFORE_BUTTON: f32 = 6.0;
/// The new-tab button: a square tab of its own beside the last tab.
const BUTTON: f32 = HEIGHT - INSET;

/// The room the tabs live in, and where the pointer was this frame.
pub(super) struct Placement {
    pub(super) pointer: Option<Pos2>,
    pub(super) right_at: Option<Pos2>,
    pub(super) full: Rect,
    pub(super) controls: Rect,
    pub(super) left: f32,
    pub(super) show_settings: bool,
}

/// The strip's geometry for one frame, shared with the tab drawing.
pub(super) struct Strip {
    pub(super) full: Rect,
    pub(super) strip: Rect,
    pub(super) tab_area: Rect,
    pub(super) controls: Rect,
    pub(super) width: f32,
    pub(super) base_left: f32,
    pub(super) pitch: f32,
    pub(super) pointer: Option<Pos2>,
    pub(super) right_at: Option<Pos2>,
}

/// Draws the strip and the new-tab button for one frame, and answers what a press on
/// the button did.
pub(super) fn show(
    ui: &egui::Ui,
    theme: &Theme,
    tabs: &[Tab],
    bar: &mut Bar,
    at: Placement,
) -> (Strip, Option<Action>) {
    let full = at.full;
    let controls = at.controls;
    let x = at.left;
    let mut action = None;

    // The strip: every tab the same width, which shrinks as the tabs multiply,
    // down to `TAB_MIN`, and then the strip scrolls under the pointer's wheel.
    let right_limit = if at.show_settings {
        controls.left() - super::CONTROL - BEFORE_BUTTON
    } else {
        controls.left() - BEFORE_BUTTON
    };
    let strip = Rect::from_min_max(
        egui::pos2(x, full.top()),
        egui::pos2(right_limit.max(x), full.bottom()),
    );
    // The tabs live in the strip's left part, and the new-tab button keeps the
    // slot at its right end: a tab never runs under the button, however many
    // there are.
    let tabs_width = (strip.width() - BUTTON - TAB_GAP).max(0.0);
    let tab_area = Rect::from_min_max(
        strip.min,
        egui::pos2(strip.left() + tabs_width, strip.bottom()),
    );
    let count = tabs.len() as f32;
    // A tab that has just closed leaves the width alone for `HOLD`. The tabs close
    // ranks at once, so the next tab comes under the hand, and the room that is
    // left stays free at the strip's end until the hand stops.
    if bar.width_hold.is_some_and(|(_, at)| at.elapsed() >= HOLD) {
        bar.width_hold = None;
    }
    let fit = if count > 0.0 {
        let fits = (tabs_width - TAB_GAP * (count - 1.0)) / count;
        fits.clamp(TAB_MIN, TAB_MAX)
    } else {
        TAB_MAX
    };
    // A held width larger than the room the tabs have is no use: the tabs must fit.
    let width = bar.width_hold.map_or(fit, |(held, _)| held.min(fit));
    let total = width * count + TAB_GAP * (count - 1.0).max(0.0);
    let over = (total - tabs_width).max(0.0);
    bar.scroll = bar.scroll.clamp(0.0, over);
    // The wheel scrolls the strip while the pointer is over it.
    bar.wheel = 0.0;
    if ui.rect_contains_pointer(tab_area) {
        let wheel = ui.input(|input| input.raw_scroll_delta.y);
        bar.wheel = wheel;
        if wheel != 0.0 {
            // A wheel down moves the strip towards the later tabs.
            bar.scroll = (bar.scroll - wheel).clamp(0.0, over);
        }
    }
    // A new active tab is brought into view. The wheel then has its way: the
    // strip stays where it was pushed, as a browser's does.
    if let Some(index) = tabs.iter().position(|tab| tab.active) {
        if bar.active != Some(index) {
            let left = index as f32 * (width + TAB_GAP);
            let right = left + width;
            if left < bar.scroll {
                bar.scroll = left;
            } else if right > bar.scroll + tabs_width {
                bar.scroll = right - tabs_width;
            }
            bar.scroll = bar.scroll.clamp(0.0, over);
        }
        bar.active = Some(index);
    }
    bar.strip = strip;
    bar.tab_width = width;
    bar.scroll_max = over;

    // The new-tab button follows the last tab, as a browser's does: at the strip's
    // left end while there is no tab, and never past the strip's own edge.
    let plus_left = if count > 0.0 {
        (tab_area.left() + total - bar.scroll + TAB_GAP).min(strip.right() - BUTTON)
    } else {
        strip.left()
    };
    // The button is a small tab of its own: it stands on the bar's floor like a
    // tab, only narrower, so it reads as the next tab and not as a loose glyph.
    let plus = Rect::from_min_size(
        egui::pos2(plus_left, full.top() + INSET),
        Vec2::new(BUTTON, HEIGHT - INSET),
    );

    // The new-tab button is drawn before the tabs, so a dragged tab stays in front
    // of it when the hand carries the tab up to the window buttons.
    let response = paint::hand(
        ui.interact(plus, ui.id().with("new-tab"), paint::sense(true)),
        true,
    );
    let look = Look::of(&response, true);
    let (fill, content) = button::icon_colours(theme, false, false, look);
    let radius = TAB_CORNERS;
    let painter = ui.painter();
    paint::surface(painter, plus, radius, fill, content, look);
    painter.text(
        plus.center(),
        Align2::CENTER_CENTER,
        strings::NEW_TAB.to_string(),
        type_scale::Style::TitleLarge.font(),
        paint::colour(content),
    );
    if response.has_focus() {
        paint::focus_ring(painter, plus, radius, theme);
    }
    bar.hits.push((plus, Action::NewTab));
    if response.clicked() {
        action = Some(Action::NewTab);
    }

    let base_left = tab_area.left() - bar.scroll;
    let pitch = width + TAB_GAP;
    let strip = Strip {
        full,
        strip,
        tab_area,
        controls,
        width,
        base_left,
        pitch,
        pointer: at.pointer,
        right_at: at.right_at,
    };
    (strip, action)
}
