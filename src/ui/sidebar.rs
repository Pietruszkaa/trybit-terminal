//! The right sidebar: a slim rail of tiles, one per profile, and the two tiles that open
//! the settings and stand for the snippets.
//!
//! The rail is the only part that takes room from the grid. The names live beside it,
//! over the grid: folded, a name slides out of the rail on hover and its neighbours' names
//! with it, smaller the further they sit from the pointer; dynamic, the whole panel slides
//! out on hover; unfolded, the panel is always out and the grid gives it its width.
//!
//! The pointer is read over the whole column, not over a tile, so the names grow and shrink
//! as the hand moves down the rail. A hovered profile tile also grows a little and pushes
//! its neighbours away, so the tile under the hand is easy to see without an accent rim.
//!
//! No colour and no word lives here: the colours are the theme's tokens and the words are
//! the profiles' names.

use egui::{Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, Vec2};

use crate::colour::Colour;
use crate::config::SidebarMode;
use crate::theme::Theme;

use super::icons::Icon;

/// The width of the rail, in logical points: the tile and the room its growth needs.
pub const RAIL: f32 = 56.0;
/// The width of the whole panel when it is unfolded, and the room a drag may give it.
pub const WIDE: f32 = crate::config::SIDEBAR_WIDE;
pub const WIDE_MIN: f32 = crate::config::SIDEBAR_WIDE_MIN;
pub const WIDE_MAX: f32 = crate::config::SIDEBAR_WIDE_MAX;
/// The strip at the panel's edge that a drag takes hold of.
const GRIP: f32 = 6.0;
/// How far left of the rail the pointer still brings the names out.
const NEAR: f32 = 16.0;

/// The tile's side, and the room one row keeps to the next.
const TILE: f32 = 38.0;
const PITCH: f32 = 48.0;
/// The empty band above the first tile, and below the last.
const TOP: f32 = 10.0;
/// The space between a name and the rail.
const GAP: f32 = 8.0;
/// A name's size with the pointer on it, in points.
const LABEL: f32 = 13.0;
/// How far down the rail a neighbour's tile keeps its hover growth.
const FALLOFF: f32 = 70.0;
/// How far down the rail a neighbour's name stays readable. A larger number makes the
/// falloff slower, so more names are readable at once.
const NAME_FALLOFF: f32 = 160.0;
/// How far a hovered profile tile pushes its neighbours away, in points.
const PUSH: f32 = 5.0;

fn colour(colour: Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}

/// A colour at `share` of its strength: the one way this module fades a name in or out.
fn faded(colour: Colour, share: f32) -> Color32 {
    let a = (share.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgba_unmultiplied(colour.r, colour.g, colour.b, a)
}

/// What one frame of the rail asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// A press on a profile's tile: show its last tab, or open one. `new_tab` is true
    /// while Shift is held, which always opens another tab.
    Profile { index: usize, new_tab: bool },
    /// A press on the "+" under the profiles: the new profile popup opens.
    NewProfile,
    /// A right press on a profile's tile: its menu opens at this point.
    ProfileMenu { index: usize, at: Pos2 },
    /// A press on the snippets tile: its list opens at this point.
    Snippets { at: Pos2 },
    /// A press on the settings tile: the settings panel opens.
    Settings,
    /// A drag at the unfolded panel's edge left it this wide: the config keeps it.
    Width(f32),
}

/// One tile the rail draws.
pub struct Row<'a> {
    pub name: &'a str,
    pub icon: Icon,
    /// The tile's background, already resolved against the theme.
    pub colour: Colour,
}

/// One place in the column: a profile's tile, or one of the tiles the rail keeps itself.
#[derive(Clone, Copy)]
enum Slot<'a> {
    Row(&'a Row<'a>),
    Plus,
    Snippet,
    Settings,
}

/// How the column holds itself, and how far each name is out of the rail.
#[derive(Debug, Clone, PartialEq)]
pub struct Sidebar {
    mode: SidebarMode,
    /// One eased weight per place in the column: 0 keeps the name in the rail, 1 shows it
    /// at full size.
    weights: Vec<f32>,
    /// One eased hover weight per profile: 0 is the resting tile, 1 is the enlarged one.
    pulse: Vec<f32>,
    /// How far the dynamic panel is out of the rail, 0 to 1.
    slide: f32,
    /// The unfolded panel's width, which a drag at its edge changes.
    wide: f32,
    /// Where the names were drawn on the last frame: the pointer on one of them keeps it
    /// out, even though the name reaches further left than the band that brings it out.
    names: Vec<Rect>,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            mode: SidebarMode::default(),
            weights: Vec::new(),
            pulse: Vec::new(),
            slide: 0.0,
            wide: WIDE,
            names: Vec::new(),
        }
    }
}

impl Sidebar {
    /// A rail in the mode the config names, as wide as the config says.
    pub fn with_mode(mode: SidebarMode, wide: f32) -> Self {
        Self {
            mode,
            wide: wide.clamp(WIDE_MIN, WIDE_MAX),
            ..Self::default()
        }
    }

    pub fn mode(&self) -> SidebarMode {
        self.mode
    }

    /// Sets the unfolded panel's width, as a drag or the settings panel does.
    pub fn set_wide(&mut self, wide: f32) {
        self.wide = wide.clamp(WIDE_MIN, WIDE_MAX);
    }

    /// Puts the rail in `mode`, as the settings panel asks.
    pub fn set_mode(&mut self, mode: SidebarMode) {
        self.mode = mode;
    }

    /// The width the column takes from the grid, in logical points. Only the rail is
    /// part of the frame: a floating name draws over the grid.
    pub fn width(&self) -> f32 {
        match self.mode {
            SidebarMode::Unfolded => self.wide,
            SidebarMode::Folded | SidebarMode::Dynamic => RAIL,
        }
    }

    /// Walks the ring the toggle key walks and answers the new mode.
    pub fn cycle(&mut self) -> SidebarMode {
        self.mode = self.mode.next();
        self.mode
    }

    /// Draws the rail for one frame and answers what a press asked for, if anything.
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme, rows: &[Row<'_>]) -> Option<Event> {
        let ui_theme = &theme.ui;
        let frame = egui::Frame::NONE.fill(colour(ui_theme.surface));
        let mut asked = None;
        // The profiles, then the "+", then the snippets and the settings at the foot.
        let mut slots: Vec<Slot<'_>> = rows.iter().map(Slot::Row).collect();
        slots.push(Slot::Plus);
        slots.push(Slot::Snippet);
        slots.push(Slot::Settings);
        let profiles = rows.len();
        egui::SidePanel::right("sidebar")
            .exact_width(self.width())
            .resizable(false)
            .frame(frame)
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let painter = ui.painter().clone();
                // Names and the dynamic panel are drawn past the rail, over the grid. The
                // panel's own painter clips everything to the rail, so they go on a layer
                // of their own: above the rail and the grid, below the popups, which are
                // all drawn in `Order::Foreground`.
                let over = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Middle,
                    egui::Id::new("sidebar-names"),
                ));
                // The inside edge: the column and the grid are both the window's, so one
                // line is what tells them apart.
                painter.vline(
                    full.left() + 0.5,
                    full.y_range(),
                    Stroke::new(1.0_f32, colour(ui_theme.border)),
                );
                let rail = Rect::from_min_max(
                    Pos2::new(full.right() - RAIL, full.top()),
                    full.right_bottom(),
                );

                // The unfolded panel's edge is a grip: a drag there makes it wider or
                // narrower, and the grid follows on the next frame.
                if self.mode == SidebarMode::Unfolded {
                    let grip = Rect::from_min_max(
                        Pos2::new(full.left(), full.top()),
                        Pos2::new(full.left() + GRIP, full.bottom()),
                    );
                    let response = ui.interact(grip, egui::Id::new("sidebar-grip"), Sense::drag());
                    if response.hovered() || response.dragged() {
                        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                    if response.dragged() {
                        // The panel is anchored at the window's right edge, so a hand that
                        // moves left makes it wider.
                        self.wide = (self.wide - response.drag_delta().x).clamp(WIDE_MIN, WIDE_MAX);
                        ctx.request_repaint();
                    }
                    // The width is written once the hand lets go, not on every frame of
                    // the drag: the file is not rewritten sixty times a second.
                    if response.drag_stopped() {
                        asked = Some(Event::Width(self.wide));
                    }
                }

                let cursor = ctx.input(|input| input.pointer.hover_pos());
                // The names come out of the rail, so the pointer has to be near it: the
                // rail, a short band beside it, and the names themselves while they are
                // out, so a hand that moves onto a name keeps it there.
                let near = Rect::from_min_max(
                    Pos2::new(rail.left() - NEAR, full.top()),
                    full.right_bottom(),
                );
                let hot = cursor.is_some_and(|at| {
                    near.contains(at) || self.names.iter().any(|rect| rect.contains(at))
                });
                let shift = ctx.input(|input| input.modifiers.shift);
                let dt = ctx.input(|input| input.stable_dt).clamp(0.0, 0.05);
                // A quick ease: the name and the tile follow the pointer smoothly, and
                // still settle in a few frames.
                let rate = 1.0 - (-dt * 14.0).exp();

                self.weights.resize(slots.len(), 0.0);
                let mut moving = false;
                for (index, weight) in self.weights.iter_mut().enumerate() {
                    let target = match (self.mode, hot) {
                        (SidebarMode::Unfolded, _) => 1.0,
                        (SidebarMode::Dynamic, true) => 1.0,
                        (SidebarMode::Dynamic, false) => 0.0,
                        (SidebarMode::Folded, true) => {
                            let at = cursor.map_or(0.0, |at| at.y);
                            let away = at - centre(full, index, profiles);
                            (-1.5 * (away / NAME_FALLOFF).powi(2)).exp()
                        }
                        (SidebarMode::Folded, false) => 0.0,
                    };
                    *weight += (target - *weight) * rate;
                    if (*weight - target).abs() < 0.001 {
                        *weight = target;
                    } else {
                        moving = true;
                    }
                }

                let target = match (self.mode, hot) {
                    (SidebarMode::Unfolded, _) => 1.0,
                    (SidebarMode::Dynamic, true) => 1.0,
                    _ => 0.0,
                };
                self.slide += (target - self.slide) * rate;
                if (self.slide - target).abs() < 0.002 {
                    self.slide = target;
                } else {
                    moving = true;
                }

                // The profile tiles grow and push their neighbours away under the pointer.
                self.pulse.resize(profiles, 0.0);
                let pointer_y = cursor.map(|at| at.y);
                for (index, pulse) in self.pulse.iter_mut().enumerate() {
                    let target = match (hot, pointer_y) {
                        (true, Some(at)) => {
                            let away = at - centre(full, index, profiles);
                            (-1.5 * (away / FALLOFF).powi(2)).exp()
                        }
                        _ => 0.0,
                    };
                    *pulse += (target - *pulse) * rate;
                    if (*pulse - target).abs() < 0.001 {
                        *pulse = target;
                    } else {
                        moving = true;
                    }
                }
                if moving {
                    ctx.request_repaint();
                }

                // The dynamic panel: the rail's own fill carried out over the grid, with
                // the border that marks where it ends.
                if self.mode == SidebarMode::Dynamic && self.slide > 0.001 {
                    let out = (WIDE - RAIL) * self.slide;
                    let panel = Rect::from_min_max(
                        Pos2::new(full.right() - RAIL - out, full.top()),
                        full.right_bottom(),
                    );
                    over.rect_filled(
                        panel,
                        CornerRadius {
                            nw: 10,
                            sw: 10,
                            ne: 0,
                            se: 0,
                        },
                        faded(ui_theme.surface, self.slide),
                    );
                    over.vline(
                        panel.left() + 0.5,
                        panel.y_range(),
                        Stroke::new(1.0_f32, faded(ui_theme.border, self.slide)),
                    );
                }

                let mut shown = Vec::new();
                for (index, slot) in slots.iter().enumerate() {
                    let weight = self.weights[index];
                    let base = centre(full, index, profiles);
                    let emphasis = if index < profiles {
                        self.pulse[index]
                    } else {
                        0.0
                    };
                    // A hovered profile tile pushes its profile neighbours away from it.
                    let mut push = 0.0;
                    if index < profiles {
                        for (other, pulse) in self.pulse.iter().enumerate() {
                            if other == index {
                                continue;
                            }
                            let from = centre(full, other, profiles);
                            let distance = (base - from).abs();
                            let pull = *pulse * (-1.5 * (distance / (FALLOFF * 1.2)).powi(2)).exp();
                            push += (base - from).signum() * PUSH * pull;
                        }
                    }
                    let middle = base + push;
                    let side = TILE + 6.0 * emphasis;
                    let tile = Rect::from_center_size(
                        Pos2::new(rail.center().x, middle),
                        Vec2::splat(side),
                    );
                    // How far the name is out of the rail. Only the dynamic panel carries
                    // the names with it; folded and unfolded names sit beside the rail.
                    let out = if self.mode == SidebarMode::Dynamic {
                        self.slide
                    } else {
                        1.0
                    };
                    // The three rail tiles keep no popup name: their icons speak for them.
                    let name = match slot {
                        Slot::Row(row) => Some(row.name),
                        Slot::Plus | Slot::Snippet | Slot::Settings => None,
                    };
                    let label =
                        name.and_then(|name| label(ctx, theme, name, middle, weight, out, rail));
                    let target = label.as_ref().map_or(tile, |label| tile.union(label.rect));
                    let response = ui.interact(
                        target,
                        egui::Id::new(("sidebar-row", index)),
                        Sense::click(),
                    );
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if response.clicked() {
                        asked = match slot {
                            Slot::Row(_) => Some(Event::Profile {
                                index,
                                new_tab: shift,
                            }),
                            Slot::Plus => Some(Event::NewProfile),
                            Slot::Snippet => Some(Event::Snippets {
                                at: tile.left_center(),
                            }),
                            Slot::Settings => Some(Event::Settings),
                        };
                    }
                    // A right press on a profile offers to change it or to take it away.
                    if response.secondary_clicked() && index < profiles {
                        let at = response
                            .interact_pointer_pos()
                            .unwrap_or_else(|| tile.left_center());
                        asked = Some(Event::ProfileMenu { index, at });
                    }

                    let (fill, glyph, tint) = match slot {
                        Slot::Row(row) => (row.colour, row.icon, ink(row.colour)),
                        Slot::Plus => (
                            ui_theme.surface,
                            Icon::Plus,
                            if response.hovered() {
                                colour(ui_theme.text)
                            } else {
                                colour(ui_theme.text_muted)
                            },
                        ),
                        Slot::Snippet => (
                            ui_theme.surface_2,
                            Icon::Terminal,
                            if response.hovered() {
                                colour(ui_theme.text)
                            } else {
                                colour(ui_theme.text_muted)
                            },
                        ),
                        Slot::Settings => (
                            ui_theme.surface_2,
                            Icon::Settings,
                            if response.hovered() {
                                colour(ui_theme.text)
                            } else {
                                colour(ui_theme.text_muted)
                            },
                        ),
                    };
                    let radius = if response.hovered() || emphasis > 0.01 {
                        12
                    } else {
                        10
                    };
                    // The tiles go on the same layer as the dynamic panel, after it, so
                    // the panel that slides out never covers them.
                    over.rect_filled(tile, CornerRadius::same(radius), colour(fill));
                    over.extend(glyph.shapes(tile.shrink(side * 0.24), tint));
                    if let Some(label) = &label {
                        paint_label(&over, theme, label, weight);
                        shown.push(label.rect);
                    }
                }
                self.names = shown;
            });
        asked
    }
}

/// One drawn name: its pill, the word's shape, and the room the word keeps inside.
struct Label {
    rect: Rect,
    galley: std::sync::Arc<egui::Galley>,
    pad: Vec2,
}

/// Where a name sits with the pointer at that row, or `None` while it is still in the
/// rail. The name's height and its place follow its size, so the column grows and shrinks
/// around the row the pointer is on.
fn label(
    ctx: &egui::Context,
    theme: &Theme,
    name: &str,
    middle: f32,
    weight: f32,
    slide: f32,
    rail: Rect,
) -> Option<Label> {
    if weight < 0.003 {
        return None;
    }
    // The name grows a little as it fades in, so it slides out of the rail instead of
    // appearing at once.
    let size = LABEL * (0.78 + 0.22 * weight);
    let font = egui::FontId::proportional(size);
    let pad = Vec2::new(8.0, 4.0) * (0.85 + 0.15 * weight);
    let room = rail.left() - GAP - ctx.screen_rect().left() - 8.0 - 2.0 * pad.x;
    if room <= 0.0 {
        return None;
    }
    let galley =
        ctx.fonts(|fonts| fonts.layout(name.to_owned(), font, faded(theme.ui.text, weight), room));
    let size = galley.size() + 2.0 * pad;
    // The name comes out of the rail: it starts behind it and ends a gap away.
    let right = rail.left() - GAP - (1.0 - slide.clamp(0.0, 1.0)) * 24.0;
    Some(Label {
        rect: Rect::from_min_size(Pos2::new(right - size.x, middle - size.y / 2.0), size),
        galley,
        pad,
    })
}

/// Draws one name: its pill, its edge and its word.
fn paint_label(painter: &egui::Painter, theme: &Theme, label: &Label, weight: f32) {
    let radius = CornerRadius::same((label.rect.height() / 2.0).min(12.0) as u8);
    painter.rect_filled(label.rect, radius, faded(theme.ui.surface_2, 0.92 * weight));
    painter.rect_stroke(
        label.rect,
        radius,
        Stroke::new(1.0_f32, faded(theme.ui.border, 0.7 * weight)),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        label.rect.min + label.pad,
        label.galley.clone(),
        faded(theme.ui.text, weight),
    );
}

/// The middle of place `index`, in the column's own points. The profiles run down from the
/// top; the "+", the snippets and the settings sit at the foot of the rail.
fn centre(full: Rect, index: usize, profiles: usize) -> f32 {
    if index < profiles {
        return full.top() + TOP + index as f32 * PITCH + TILE / 2.0;
    }
    let above = (profiles + 2 - index) as f32;
    full.bottom() - TOP - TILE / 2.0 - above * PITCH
}

/// The colour a tile's icon is drawn in: dark ink on a light tile, light ink on a dark
/// one. It is the theme's own rule, so the popup's preview and the tile it becomes cannot
/// pick two different inks for the same colour.
fn ink(background: Colour) -> Color32 {
    colour(crate::theme::ink(background))
}
