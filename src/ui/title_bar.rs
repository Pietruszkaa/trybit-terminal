//! The title bar: the logo dots, the tabs with their close button, and the new-tab
//! button.
//!
//! The bar is the window's own title bar, not the desktop's, as `docs/ui-brief.md` asks.
//! It is drawn with egui (ADR 0008) so it can hover: a widget answers the pointer, and
//! the same answer decides the colour it paints.
//!
//! No colour and no word lives here: the colours come from the theme tokens, the words
//! from `strings`.

use egui::{Align2, Color32, CornerRadius, CursorIcon, FontId, Rect, Sense, Stroke, Vec2};

use crate::colour::Colour;
use crate::theme::Theme;

use super::icons::Icon;
use super::strings;
use super::tab_menu;

/// The bar's height in logical points.
pub const HEIGHT: f32 = 38.0;

/// Left and right edge of the bar.
const PADDING: f32 = 10.0;
/// Left of a tab's label.
const TAB_PAD: f32 = 10.0;
/// Between two tabs.
const TAB_GAP: f32 = 4.0;
/// The widest a tab gets, and the narrowest before the strip scrolls instead.
const TAB_MAX: f32 = 180.0;
const TAB_MIN: f32 = 90.0;
/// Room for the close button on the active tab.
const CLOSE: f32 = 26.0;
/// The side of the pin icon before a pinned tab's title, and the gap around it.
const PIN_ICON: f32 = 12.0;
const PIN_GAP: f32 = 4.0;
/// Between the tab strip and the window buttons.
const BEFORE_BUTTON: f32 = 6.0;
/// The new-tab button: a square tab of its own beside the last tab.
const BUTTON: f32 = HEIGHT - INSET;
/// The width of one window button at the right end of the bar.
pub const CONTROL: f32 = 34.0;
/// The box the window button's icon is drawn in.
const CONTROL_ICON: f32 = 16.0;
/// How far a tab's cross sits from the tab's right edge: it is centered in the corner of
/// the tab, not pinned to its edge.
const CROSS_INSET: f32 = 5.0;
/// Room beside a word in the menu a right press on the bar opens.
const MENU_PAD: f32 = 10.0;
/// How long the tabs keep their width after one of them closed. They close ranks at once,
/// so the next tab is under the hand; only their width waits, so a hand closing several
/// finds the same cross where it left it.
const HOLD: std::time::Duration = std::time::Duration::from_millis(600);
/// How far the tab's fill is inset from the top of the bar. A tab stands on the bar's
/// floor, so its two lower corners are square.
const INSET: f32 = 5.0;
const RADIUS: u8 = 6;
/// A tab is rounded at its two upper corners and square where it meets the bar's floor.
const TAB_CORNERS: CornerRadius = CornerRadius {
    nw: RADIUS,
    ne: RADIUS,
    sw: 0,
    se: 0,
};
/// The radius of one dot of the logo, in points. The chevron is two and a half dots tall
/// on each side, so the whole logo stands 27 points high in a 38 point bar.
const DOT: f32 = 2.6;
/// The logo's own proportions come from `logo/trybit-dark.svg`: a 120x80 box, a
/// chevron from 17 to 46 across and 15 to 65 down with a stroke of 12, and three dots of
/// radius 6 at 63, 80 and 97 across. This is the one scale that fits them together, with
/// the dots at `DOT`.
const LOGO: f32 = DOT / 6.0;
const CHEVRON_STROKE: f32 = 12.0 * LOGO;
const AFTER_LOGO: f32 = 12.0;
const FONT_SIZE: f32 = 13.0;

/// What a click on the bar means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Show this tab.
    FocusTab(usize),
    /// Close this tab and its panes.
    CloseTab(usize),
    /// Move a tab to its new place after a drag.
    ReorderTab { from: usize, to: usize },
    /// Pin or unpin a tab from its menu.
    PinTab { index: usize, pinned: bool },
    /// Copy a tab and its split layout from its menu.
    DuplicateTab(usize),
    /// Give a tab a custom name, or clear it back to the default name.
    RenameTab { index: usize, name: Option<String> },
    /// Add a tab.
    NewTab,
    /// A press on the bar itself: the window follows the pointer, because it has no frame
    /// of its own to drag.
    MoveWindow,
    /// The window goes to the task bar.
    Minimize,
    /// The window fills the screen, or gives the screen back.
    Maximize,
    /// The window closes.
    CloseWindow,
    /// A right press on the bar, at this point of it: the desktop's own window menu, with
    /// the desktop's own actions. It is asked for rather than copied, so a resize or a
    /// move arrives with every other action the desktop knows.
    ShowMenu { x: i32, y: i32 },
}

/// One tab as the bar shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    /// The tab's title; an empty one shows `strings::FALLBACK_TITLE`.
    pub title: String,
    pub active: bool,
    /// True while the tab is pinned to the front.
    pub pinned: bool,
    /// True when `title` is a custom name rather than the profile or host default.
    pub custom: bool,
}

/// One tab as the last frame drew it.
#[derive(Debug, Clone)]
pub struct Drawn {
    pub rect: Rect,
    pub label: String,
    pub fill: Color32,
    pub text: Color32,
    pub hovered: bool,
    pub active: bool,
    pub pinned: bool,
    /// Where the pin icon was drawn before the title, when the tab is pinned.
    pub pin: Option<Rect>,
    /// False when the label had no room for the close button, or the tab is pinned.
    pub closable: bool,
}

/// What the last frame drew and where, so a test can aim a click at it. The frame
/// keeps it, and the click of the next frame lands on it.
pub struct Bar {
    pub hits: Vec<(Rect, Action)>,
    pub tabs: Vec<Drawn>,
    /// Where the logo was drawn, so a test can check the tabs clear it.
    pub logo: Rect,
    /// The band the tabs live in, and the width each one was drawn at.
    pub strip: Rect,
    pub tab_width: f32,
    /// How far the strip can scroll, and how far it has: both 0 while the tabs fit.
    pub scroll_max: f32,
    pub scroll: f32,
    /// What the wheel said over the strip this frame, after the pointer's share.
    pub wheel: f32,
    /// The tab that was active on the frame before, so a change can bring it into view.
    pub active: Option<usize>,
    /// Where the menu is, while it is open, and the room it took when it was drawn.
    pub menu: Option<egui::Pos2>,
    pub menu_rect: Option<Rect>,
    /// The desktop shows a window menu of its own, so a right press is handed to it. A
    /// desktop without one gets the menu drawn here.
    pub system_menu: bool,
    /// The width the tabs had when one of them closed, and when: the width holds until
    /// `HOLD` is up, the places do not.
    pub width_hold: Option<(f32, std::time::Instant)>,
    /// The tab being dragged, while a drag is under way, and where it would land.
    pub drag: Option<usize>,
    pub drop_at: Option<usize>,
    /// How far from the dragged tab's left edge the pointer took hold, in points.
    pub drag_grab: f32,
    /// The tab's menu and rename popup, both opened from the bar.
    pub tab_menu: tab_menu::State,
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            hits: Vec::new(),
            tabs: Vec::new(),
            logo: Rect::NOTHING,
            strip: Rect::NOTHING,
            tab_width: 0.0,
            scroll_max: 0.0,
            scroll: 0.0,
            wheel: 0.0,
            active: None,
            menu: None,
            menu_rect: None,
            system_menu: false,
            width_hold: None,
            drag: None,
            drop_at: None,
            drag_grab: 0.0,
            tab_menu: tab_menu::State::default(),
        }
    }
}

impl Bar {
    /// Remembers that a tab closed: the rest keep the width they have for a moment, so a
    /// hand that is closing several is not moved off the cross it aimed at.
    pub fn note_closed(&mut self) {
        self.width_hold = Some((self.tab_width, std::time::Instant::now()));
    }

    /// Closes the bar's own menu. Escape does this from the window, which is the only
    /// place the key reaches now that the keyboard is the terminal's.
    pub fn close_menu(&mut self) {
        self.menu = None;
        self.menu_rect = None;
        self.tab_menu.close();
        self.drag = None;
        self.drop_at = None;
        self.drag_grab = 0.0;
    }

    /// True while the bar's own menu or a tab's menu or rename field is open.
    pub fn menu_open(&self) -> bool {
        self.menu.is_some() || self.tab_menu.is_open()
    }

    /// True while a tab name is being typed, so the shell keeps the keyboard.
    pub fn renaming(&self) -> bool {
        self.tab_menu.renaming()
    }

    /// The action a click at `pos` means, in the layout of the last frame.
    pub fn hit(&self, pos: egui::Pos2) -> Option<Action> {
        self.hits
            .iter()
            .find(|(rect, _)| rect.contains(pos))
            .map(|(_, action)| action.clone())
    }
}

fn colour(colour: Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}

/// The slot a dragged tab would take from the centre of its floating rect.
/// A tab stays inside its pinned or unpinned group, whichever it belongs to.
fn target_slot(
    center_x: f32,
    from: usize,
    tabs: &[Tab],
    base_left: f32,
    width: f32,
    pitch: f32,
) -> usize {
    if tabs.is_empty() || pitch <= 0.0 || from >= tabs.len() {
        return from.min(tabs.len().saturating_sub(1));
    }
    let raw = ((center_x - (base_left + width / 2.0)) / pitch).round();
    let raw = raw.clamp(0.0, (tabs.len() - 1) as f32) as usize;
    let pinned = tabs.iter().take_while(|tab| tab.pinned).count();
    let (low, high) = if tabs[from].pinned {
        (0, pinned.saturating_sub(1))
    } else {
        (pinned, tabs.len() - 1)
    };
    raw.clamp(low, high)
}

/// Draws the bar for one frame and answers what a click did, if one landed.
pub fn show(
    ctx: &egui::Context,
    theme: &Theme,
    tabs: &[Tab],
    bar: &mut Bar,
    logo: bool,
) -> Option<Action> {
    bar.hits.clear();
    bar.tabs.clear();
    let ui_theme = &theme.ui;
    let mut action = None;
    let pointer = ctx.input(|input| input.pointer.interact_pos());
    // The press is read from the events, not from the pointer's state: a press and its
    // release can arrive in the same frame, and then the pointer is no longer down.
    let right_press = ctx.input(|input| {
        input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::PointerButton {
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    ..
                }
            )
        })
    });
    let right_at = right_press.then_some(pointer).flatten();

    let frame = egui::Frame::NONE.fill(colour(ui_theme.surface));
    egui::TopBottomPanel::top("title-bar")
        .exact_height(HEIGHT)
        .frame(frame)
        .show(ctx, |ui| {
            let font = FontId::proportional(FONT_SIZE);
            let full = ui.max_rect();
            let middle = full.center().y;
            let mut x = full.left() + PADDING;

            // One line under the bar, so it reads as its own band. It goes first: a tab
            // stands on the bar's floor and covers the line where it is.
            ui.painter().hline(
                full.x_range(),
                full.bottom() - 0.5,
                Stroke::new(1.0_f32, colour(ui_theme.border)),
            );

            // The logo: a chevron in `chev`, then three dots in `led1` to `led3`, at the
            // proportions of the brand's own drawing. With the logo hidden the tabs take
            // its place.
            if logo {
                let chevron = x + CHEVRON_STROKE / 2.0;
                let half = 25.0 * LOGO;
                let wide = 29.0 * LOGO;
                // Two thick segments and a circle at each end and at the point: the drawing
                // has round caps and a round join, and this layer's stroke has neither.
                let ink = colour(ui_theme.chev);
                let tip = egui::pos2(chevron, middle - half);
                let elbow = egui::pos2(chevron + wide, middle);
                let foot = egui::pos2(chevron, middle + half);
                for (from, to) in [(tip, elbow), (elbow, foot)] {
                    ui.painter()
                        .line_segment([from, to], Stroke::new(CHEVRON_STROKE, ink));
                }
                for at in [tip, elbow, foot] {
                    ui.painter().circle_filled(at, CHEVRON_STROKE / 2.0, ink);
                }
                for (index, led) in [ui_theme.led1, ui_theme.led2, ui_theme.led3]
                    .into_iter()
                    .enumerate()
                {
                    let at = chevron + (63.0 - 17.0 + 17.0 * index as f32) * LOGO;
                    ui.painter()
                        .circle_filled(egui::pos2(at, middle), DOT, colour(led));
                }
                let logo = egui::Rect::from_min_max(
                    egui::pos2(x, middle - half - CHEVRON_STROKE / 2.0),
                    egui::pos2(
                        chevron + (103.0 - 17.0) * LOGO + CHEVRON_STROKE / 2.0,
                        middle + half + CHEVRON_STROKE / 2.0,
                    ),
                );
                bar.logo = logo;
                x = logo.right() + AFTER_LOGO;
            } else {
                bar.logo = Rect::NOTHING;
            }

            // The window buttons own the right end of the bar: three of them, flush with
            // its edge, the way a title bar's are.
            let controls = Rect::from_min_max(
                egui::pos2(full.right() - 3.0 * CONTROL, full.top()),
                egui::pos2(full.right(), full.bottom()),
            );
            // The strip: every tab the same width, which shrinks as the tabs multiply,
            // down to `TAB_MIN`, and then the strip scrolls under the pointer's wheel.
            let strip = Rect::from_min_max(
                egui::pos2(x, full.top()),
                egui::pos2((controls.left() - BEFORE_BUTTON).max(x), full.bottom()),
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

            // A drag carries the tab with the pointer. The strip's edges hold it in: the
            // logo or the window border on the left, the window buttons on the right.
            let base_left = tab_area.left() - bar.scroll;
            let pitch = width + TAB_GAP;
            let mut dragging = bar.drag;
            if let Some(from) = dragging {
                if from >= tabs.len() {
                    bar.drag = None;
                    bar.drop_at = None;
                    dragging = None;
                }
            }
            // The dragged tab floats at the pointer. Once its centre passes into another
            // slot, that slot becomes the target and the tabs between move one place out
            // of the way.
            let target = if let Some(from) = dragging {
                let (to, left) = if let Some(pos) = pointer {
                    let min_left = strip.left();
                    let max_left = (controls.left() - width).max(min_left);
                    let left = (pos.x - bar.drag_grab).clamp(min_left, max_left);
                    let to = target_slot(left + width / 2.0, from, tabs, base_left, width, pitch);
                    (to, left)
                } else {
                    let to = bar.drop_at.unwrap_or(from).min(tabs.len() - 1);
                    let left = base_left + to as f32 * pitch;
                    (to, left)
                };
                bar.drop_at = Some(to);
                Some((from, to, left))
            } else {
                bar.drop_at = None;
                None
            };
            let drag_clip = Rect::from_min_max(
                egui::pos2(strip.left(), full.top()),
                egui::pos2(controls.left(), full.bottom()),
            );

            // The new-tab button, drawn before the tabs, so a dragged tab stays in front
            // of it when the hand carries the tab up to the window buttons.
            let response = ui
                .interact(plus, ui.id().with("new-tab"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.hovered() {
                ui.painter()
                    .rect_filled(plus, TAB_CORNERS, colour(ui_theme.surface_2));
            }
            ui.painter().text(
                plus.center(),
                Align2::CENTER_CENTER,
                strings::NEW_TAB.to_string(),
                FontId::proportional(FONT_SIZE + 9.0),
                if response.hovered() {
                    colour(ui_theme.text)
                } else {
                    colour(ui_theme.text_muted)
                },
            );
            bar.hits.push((plus, Action::NewTab));
            if response.clicked() {
                action = Some(Action::NewTab);
            }

            let mut open_tab_menu = None;
            let mut drag_stopped = false;
            let mut drawn: Vec<Option<Drawn>> = (0..tabs.len()).map(|_| None).collect();
            // The dragged tab is drawn last, over the tabs that moved out of its way.
            let order = (0..tabs.len())
                .filter(|&index| Some(index) != dragging)
                .chain(dragging.filter(|&index| index < tabs.len()));
            for index in order {
                let tab = &tabs[index];
                let title = if tab.title.is_empty() {
                    strings::FALLBACK_TITLE
                } else {
                    &tab.title
                };
                let number = format!("{}{}", index + 1, strings::TAB_NUMBER);
                let name = format!("{number}{title}");
                let is_dragged = Some(index) == dragging;
                let rect = if let Some((_, _, left)) = target.filter(|(from, _, _)| *from == index)
                {
                    Rect::from_min_size(
                        egui::pos2(left, full.top() + INSET),
                        Vec2::new(width, HEIGHT - INSET),
                    )
                } else {
                    let slot = match target {
                        Some((from, to, _)) if from < to && index > from && index <= to => {
                            index - 1
                        }
                        Some((from, to, _)) if from > to && index >= to && index < from => {
                            index + 1
                        }
                        _ => index,
                    };
                    let left = base_left + slot as f32 * pitch;
                    Rect::from_min_size(
                        egui::pos2(left, full.top() + INSET),
                        Vec2::new(width, HEIGHT - INSET),
                    )
                };
                if !is_dragged && !rect.intersects(tab_area) {
                    continue;
                }
                let painter =
                    ui.painter()
                        .with_clip_rect(if is_dragged { drag_clip } else { tab_area });
                let hovered = is_dragged || (dragging.is_none() && ui.rect_contains_pointer(rect));
                // The cross belongs to the tab under the pointer, and to the active one:
                // a tab the pointer is not on keeps its whole width for its name. A
                // pinned tab never shows a cross. The label makes room for the cross
                // only when there is room for both.
                let closable =
                    !tab.pinned && (hovered || tab.active) && width >= TAB_PAD * 2.0 + CLOSE;
                // The cross owns its corner: the tab's own press area stops before it, so
                // a press on the cross closes the tab at once instead of choosing the tab
                // and needing a second press.
                let press = if closable {
                    Rect::from_min_max(
                        rect.min,
                        egui::pos2(rect.right() - (CLOSE + CROSS_INSET), rect.bottom()),
                    )
                } else {
                    rect
                };
                let response = ui
                    .interact(press, ui.id().with(("tab", index)), Sense::click_and_drag())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if bar.drag.is_none() && (response.drag_started() || response.dragged()) {
                    bar.drag = Some(index);
                    bar.drop_at = Some(index);
                    bar.drag_grab = pointer
                        .map(|pos| (pos.x - rect.left()).clamp(0.0, width))
                        .unwrap_or(width / 2.0);
                    ctx.request_repaint();
                }
                if response.drag_stopped() {
                    drag_stopped = true;
                }
                if right_at.is_some_and(|pos| rect.contains(pos)) {
                    open_tab_menu = right_at.map(|pos| (index, pos));
                }
                let (fill, text) = if tab.active {
                    (colour(ui_theme.accent), colour(ui_theme.accent_contrast))
                } else if hovered {
                    (colour(ui_theme.surface_2), colour(ui_theme.text))
                } else {
                    (Color32::TRANSPARENT, colour(ui_theme.text_muted))
                };
                if fill != Color32::TRANSPARENT {
                    painter.rect_filled(rect, TAB_CORNERS, fill);
                }
                if is_dragged {
                    painter.rect_stroke(
                        rect,
                        TAB_CORNERS,
                        Stroke::new(1.0_f32, colour(ui_theme.border)),
                        egui::StrokeKind::Inside,
                    );
                }
                // The text may be longer than a narrow tab: it is cut at the tab's edge.
                let text_rect = Rect::from_min_max(
                    egui::pos2(rect.left() + TAB_PAD, rect.top()),
                    egui::pos2(
                        rect.right()
                            - if closable {
                                CLOSE + CROSS_INSET
                            } else {
                                TAB_PAD
                            },
                        rect.bottom(),
                    ),
                );
                // The number and colon stand at the start; a pinned tab puts its pin
                // icon after them, then the title.
                let number_width = ctx.fonts(|fonts| {
                    fonts
                        .layout_no_wrap(number.clone(), font.clone(), text)
                        .size()
                        .x
                });
                let clipped = painter.with_clip_rect(text_rect);
                clipped.text(
                    egui::pos2(text_rect.left(), rect.center().y),
                    Align2::LEFT_CENTER,
                    &number,
                    font.clone(),
                    text,
                );
                let mut title_x = text_rect.left() + number_width;
                let mut pin_rect = None;
                if tab.pinned {
                    let pin = Rect::from_center_size(
                        egui::pos2(title_x + PIN_GAP + PIN_ICON / 2.0, rect.center().y),
                        Vec2::splat(PIN_ICON),
                    );
                    for shape in Icon::Pin.shapes(pin, text) {
                        clipped.add(shape);
                    }
                    pin_rect = Some(pin);
                    title_x = pin.right() + PIN_GAP;
                }
                if title_x < text_rect.right() {
                    clipped
                        .with_clip_rect(Rect::from_min_max(
                            egui::pos2(title_x, text_rect.top()),
                            text_rect.max,
                        ))
                        .text(
                            egui::pos2(title_x, rect.center().y),
                            Align2::LEFT_CENTER,
                            title,
                            font.clone(),
                            text,
                        );
                }
                if closable {
                    let cross = Rect::from_center_size(
                        egui::pos2(rect.right() - CROSS_INSET - CLOSE / 2.0, rect.center().y),
                        Vec2::splat(CLOSE),
                    );
                    let close = ui
                        .interact(cross, ui.id().with(("close", index)), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    // The cross turns red under the pointer, in the danger token.
                    if close.hovered() {
                        painter.rect_filled(
                            cross.shrink(1.0),
                            CornerRadius::same(RADIUS - 1),
                            colour(ui_theme.danger),
                        );
                    }
                    painter.text(
                        cross.center(),
                        Align2::CENTER_CENTER,
                        strings::CLOSE_TAB.to_string(),
                        FontId::proportional(FONT_SIZE + 3.0),
                        if close.hovered() {
                            colour(ui_theme.accent_contrast)
                        } else {
                            text
                        },
                    );
                    bar.hits.push((cross, Action::CloseTab(index)));
                    if close.clicked() {
                        action = Some(Action::CloseTab(index));
                    }
                }
                drawn[index] = Some(Drawn {
                    rect,
                    label: name,
                    fill,
                    text,
                    hovered,
                    active: tab.active,
                    pinned: tab.pinned,
                    pin: pin_rect,
                    closable,
                });
                bar.hits.push((press, Action::FocusTab(index)));
                if response.clicked() && action.is_none() {
                    action = Some(Action::FocusTab(index));
                }
            }
            bar.tabs.extend(drawn.into_iter().flatten());

            if let Some((index, pos)) = open_tab_menu {
                bar.tab_menu.open_menu(index, pos);
                bar.menu = None;
                bar.menu_rect = None;
                ctx.request_repaint();
            }
            if let Some(from) = bar.drag {
                let released = drag_stopped || !ui.input(|input| input.pointer.primary_down());
                if released {
                    let to = if let Some(pos) = pointer {
                        let min_left = strip.left();
                        let max_left = (controls.left() - width).max(min_left);
                        let left = (pos.x - bar.drag_grab).clamp(min_left, max_left);
                        target_slot(left + width / 2.0, from, tabs, base_left, width, pitch)
                    } else {
                        bar.drop_at.unwrap_or(from)
                    };
                    if to != from && action.is_none() {
                        action = Some(Action::ReorderTab { from, to });
                    }
                    bar.drag = None;
                    bar.drop_at = None;
                }
            }

            // The window buttons: a line, a square and a cross, at the bar's right end.
            // The close one turns red under the pointer, as a tab's cross does.
            let buttons = [
                (Icon::Minimize, Action::Minimize, false),
                (Icon::Maximize, Action::Maximize, false),
                (Icon::Close, Action::CloseWindow, true),
            ];
            for (index, (icon, wanted, danger)) in buttons.into_iter().enumerate() {
                let rect = Rect::from_min_max(
                    egui::pos2(controls.left() + index as f32 * CONTROL, controls.top()),
                    egui::pos2(
                        controls.left() + (index as f32 + 1.0) * CONTROL,
                        controls.bottom(),
                    ),
                );
                let response = ui
                    .interact(rect, ui.id().with(("window", index)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let hovered = response.hovered();
                if hovered {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::ZERO,
                        colour(if danger {
                            ui_theme.danger
                        } else {
                            ui_theme.surface_2
                        }),
                    );
                }
                let tint = if hovered && danger {
                    colour(ui_theme.accent_contrast)
                } else {
                    colour(ui_theme.text_muted)
                };
                let boxed = Rect::from_center_size(rect.center(), Vec2::splat(CONTROL_ICON));
                for shape in icon.shapes(boxed, tint) {
                    ui.painter().add(shape);
                }
                bar.hits.push((rect, wanted.clone()));
                if response.clicked() {
                    action = Some(wanted);
                }
            }

            // A press anywhere on the bar that is not on a tab or a button moves the
            // window, the way a title bar's does: the press goes to the desktop at once,
            // so the window follows the hand with no threshold and no delay. It is asked
            // last, so every widget above has already said whether the press was its.
            if ui.input(|input| input.pointer.primary_pressed()) {
                if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) {
                    if full.contains(pos) && bar.hit(pos).is_none() {
                        action = Some(Action::MoveWindow);
                    }
                }
            }
        });

    // A held width is let go on its own, so the frame that lets it go needs no input.
    if let Some((_, at)) = bar.width_hold {
        ctx.request_repaint_after(HOLD.saturating_sub(at.elapsed()));
    }

    // The menu: a right press on the bar itself opens it, as a title bar's does. It is
    // drawn last, in front of everything, and the press that opened it never closes it.
    let mut just_opened = false;
    // The menu is as wide as its widest word, so it never looks like an empty frame.
    let menu_words = [
        strings::MENU_NEW_TAB,
        strings::MENU_MINIMIZE,
        strings::MENU_MAXIMIZE,
        strings::MENU_CLOSE,
    ];
    let menu_font = FontId::proportional(FONT_SIZE);
    let menu_width = menu_words
        .iter()
        .map(|word| {
            ctx.fonts(|fonts| {
                fonts
                    .layout_no_wrap((*word).to_string(), menu_font.clone(), Color32::WHITE)
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max)
        + 2.0 * MENU_PAD;
    if right_press {
        if let Some(pos) = pointer {
            // A right press on a tab or a button belongs to that widget, not to the bar.
            if pos.y <= HEIGHT && bar.hit(pos).is_none() {
                if bar.system_menu {
                    if action.is_none() {
                        action = Some(Action::ShowMenu {
                            x: pos.x.round() as i32,
                            y: pos.y.round() as i32,
                        });
                    }
                } else {
                    // The menu is kept inside the window, however near its right edge it
                    // opens.
                    let room = ctx.screen_rect().right() - menu_width - 4.0;
                    bar.menu = Some(egui::pos2(pos.x.min(room).max(0.0), pos.y));
                    bar.tab_menu.close();
                    just_opened = true;
                }
            }
        }
    }
    let mut from_menu = None;
    if let Some(at) = bar.menu {
        let area = egui::Area::new(egui::Id::new("title-bar-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at);
        let inner = area.show(ctx, |ui| {
            let frame = egui::Frame::popup(&ctx.style())
                .fill(colour(theme.ui.surface_2))
                .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
            frame.show(ui, |ui| {
                ui.set_width(menu_width);
                for (word, wanted) in [
                    (strings::MENU_NEW_TAB, Action::NewTab),
                    (strings::MENU_MINIMIZE, Action::Minimize),
                    (strings::MENU_MAXIMIZE, Action::Maximize),
                    (strings::MENU_CLOSE, Action::CloseWindow),
                ] {
                    if ui.button(word).clicked() {
                        from_menu = Some(wanted);
                    }
                }
            });
        });
        let rect = inner.response.rect;
        bar.menu_rect = Some(rect);
        let outside = pointer.is_some_and(|pos| !rect.contains(pos));
        let left_press = ctx.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::PointerButton {
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        ..
                    }
                )
            })
        });
        let dismissed = !just_opened && left_press && outside;
        if from_menu.is_some() || dismissed {
            bar.menu = None;
            bar.menu_rect = None;
        }
    }

    if let Some(choice) = bar.tab_menu.show(ctx, theme, tabs) {
        action = Some(match choice {
            tab_menu::Choice::Rename { index, name } => Action::RenameTab { index, name },
            tab_menu::Choice::Pin { index, pinned } => Action::PinTab { index, pinned },
            tab_menu::Choice::Duplicate(index) => Action::DuplicateTab(index),
        });
    }

    from_menu.or(action)
}
