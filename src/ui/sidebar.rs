//! The sidebar: one slim rail of tiles, one per profile, and the tiles that open
//! the settings and stand for the snippets. The rail sits on the right edge, or on the
//! left edge when `ui.sidebar_side = "left"`.
//!
//! The rail is the only part that takes room from the grid. The names live beside it,
//! over the grid: a name slides out of the rail on hover and its neighbours' names with
//! it, smaller the further they sit from the pointer. Names hide when the pointer rests
//! still for 1500 ms or when a key reaches the terminal; pointer movement brings them
//! back. The rail keeps its width, and `ui.sidebar = false` hides it.
//!
//! The pointer is read over the whole column, not over a tile, so the names grow and shrink
//! as the hand moves down the rail. A hovered profile tile also grows a little and pushes
//! its neighbours away, so the tile under the hand is easy to see without an accent rim.
//!
//! No colour and no word lives here: the colours come from the Material roles and the words
//! are the profiles' names.

use std::hash::{Hash, Hasher};
use std::time::Duration;

use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};

use crate::colour::Colour;
use crate::config::SidebarSide;
use crate::theme::Theme;

use super::controls::row::paint_tile;
use super::controls::{paint, Look};
use super::corners;
use super::icons::Icon;
use super::material::roles::Roles;
use super::material::{shape, type_scale};

/// The width of the rail, in logical points: the tile and the room its growth needs.
pub const RAIL: f32 = 56.0;
/// How far beside the rail the pointer still brings the names out.
const NEAR: f32 = 16.0;
/// How long the pointer can rest still before the names hide.
const HIDE_DELAY: Duration = Duration::from_millis(1500);

/// The tile's side, and the room one row keeps to the next.
const TILE: f32 = 38.0;
const PITCH: f32 = 48.0;
/// The empty band above the first tile, and below the last.
const TOP: f32 = 10.0;
/// The space between a name and the rail.
const GAP: f32 = 8.0;
/// How far down the rail a neighbour's tile keeps its hover growth.
const FALLOFF: f32 = 70.0;
/// How far down the rail a neighbour's name stays readable. A larger number makes the
/// falloff slower, so more names are readable at once.
const NAME_FALLOFF: f32 = 160.0;
/// How far a hovered profile tile pushes its neighbours away, in points.
const PUSH: f32 = 5.0;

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
    visible: bool,
    side: SidebarSide,
    /// One eased weight per place in the column: 0 keeps the name in the rail, 1 shows it
    /// at full size.
    weights: Vec<f32>,
    /// One eased hover weight per profile: 0 is the resting tile, 1 is the enlarged one.
    pulse: Vec<f32>,
    /// Where the names were drawn on the last frame: the pointer on one of them keeps it
    /// out, even though the name reaches further out than the band that brings it out.
    names: Vec<Rect>,
    /// Where the pointer was last seen, and when it last moved, on egui's input clock.
    last_pointer: Option<Pos2>,
    last_move: Option<f64>,
    /// True while a still pointer or typing keeps the names in the rail.
    hidden: bool,
    /// Where the first profile tile (or the + tile when there are no profiles), the
    /// snippets tile and the settings tile were drawn on the last frame, so the
    /// walkthrough can point at them.
    profile_tile: Option<Rect>,
    snippets_tile: Rect,
    settings_tile: Rect,
    /// The rail's own rectangle, so the walkthrough can make the rail live.
    rail: Rect,
}

/// Where the rail's parts were drawn on the last frame, in logical points.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Targets {
    pub rail: Option<Rect>,
    pub profile: Option<Rect>,
    pub snippets: Option<Rect>,
    pub settings: Option<Rect>,
}

fn hash_rect<H: Hasher>(state: &mut H, rect: Rect) {
    rect.min.x.to_bits().hash(state);
    rect.min.y.to_bits().hash(state);
    rect.max.x.to_bits().hash(state);
    rect.max.y.to_bits().hash(state);
}

fn hash_optional_rect<H: Hasher>(state: &mut H, rect: Option<Rect>) {
    match rect {
        Some(rect) => {
            true.hash(state);
            hash_rect(state, rect);
        }
        None => false.hash(state),
    }
}

fn hash_floats<H: Hasher>(state: &mut H, values: &[f32]) {
    values.len().hash(state);
    for value in values {
        value.to_bits().hash(state);
    }
}

impl Hash for Sidebar {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.visible.hash(state);
        self.side.hash(state);
        hash_floats(state, &self.weights);
        hash_floats(state, &self.pulse);
        self.names.len().hash(state);
        for rect in &self.names {
            hash_rect(state, *rect);
        }
        match self.last_pointer {
            Some(pointer) => {
                true.hash(state);
                pointer.x.to_bits().hash(state);
                pointer.y.to_bits().hash(state);
            }
            None => false.hash(state),
        }
        match self.last_move {
            Some(at) => {
                true.hash(state);
                at.to_bits().hash(state);
            }
            None => false.hash(state),
        }
        self.hidden.hash(state);
        hash_optional_rect(state, self.profile_tile);
        hash_rect(state, self.snippets_tile);
        hash_rect(state, self.settings_tile);
        hash_rect(state, self.rail);
    }
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            visible: true,
            side: SidebarSide::default(),
            weights: Vec::new(),
            pulse: Vec::new(),
            names: Vec::new(),
            last_pointer: None,
            last_move: None,
            hidden: false,
            profile_tile: None,
            snippets_tile: Rect::NOTHING,
            settings_tile: Rect::NOTHING,
            rail: Rect::NOTHING,
        }
    }
}

impl Sidebar {
    /// A rail shown or hidden as the config says.
    pub fn with_visible(visible: bool) -> Self {
        Self {
            visible,
            ..Self::default()
        }
    }

    /// A rail on the given edge.
    pub fn with_side(side: SidebarSide) -> Self {
        Self {
            side,
            ..Self::default()
        }
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Moves the rail to the given edge at once. No slide runs between the edges.
    pub fn set_side(&mut self, side: SidebarSide) {
        if self.side != side {
            self.side = side;
            self.names.clear();
        }
    }

    /// Shows the rail when it is hidden and hides it when it is shown. Answers the new
    /// state.
    pub fn toggle(&mut self) -> bool {
        self.visible = !self.visible;
        self.names.clear();
        self.visible
    }

    /// The width the column takes from the grid, in logical points. Only the rail is
    /// part of the frame: a floating name draws over the grid.
    pub fn width(&self) -> f32 {
        if self.visible {
            RAIL
        } else {
            0.0
        }
    }

    /// Where the rail's parts were drawn on the last frame. A hidden rail has none.
    pub fn targets(&self) -> Targets {
        if !self.visible {
            return Targets::default();
        }
        Targets {
            rail: Some(self.rail).filter(|rect| rect.is_positive()),
            profile: self.profile_tile,
            snippets: Some(self.snippets_tile).filter(|rect| rect.is_positive()),
            settings: Some(self.settings_tile).filter(|rect| rect.is_positive()),
        }
    }

    /// Draws the rail for one frame and answers what a press asked for, if anything.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        rows: &[Row<'_>],
        status: bool,
    ) -> Option<Event> {
        if !self.visible {
            self.profile_tile = None;
            self.snippets_tile = Rect::NOTHING;
            self.settings_tile = Rect::NOTHING;
            self.rail = Rect::NOTHING;
            return None;
        }
        let roles = Roles::of(theme);
        let frame = egui::Frame::NONE.fill(paint::colour(roles.bar));
        let side = self.side;
        let mut asked = None;
        // The profiles, then the "+", then the snippets and the settings at the foot.
        let mut slots: Vec<Slot<'_>> = rows.iter().map(Slot::Row).collect();
        slots.push(Slot::Plus);
        slots.push(Slot::Snippet);
        slots.push(Slot::Settings);
        let profiles = rows.len();
        let panel = match side {
            SidebarSide::Right => egui::SidePanel::right("sidebar"),
            SidebarSide::Left => egui::SidePanel::left("sidebar"),
        };
        panel
            .exact_width(self.width())
            .resizable(false)
            .show_separator_line(false)
            .frame(frame)
            .show(ctx, |ui| {
                let full = ui.max_rect();
                self.rail = full;
                let painter = ui.painter().clone();
                // Names are drawn past the rail, over the grid. The panel's own painter
                // clips everything to the rail, so they go on a layer of their own: above
                // the rail and the grid, below the popups.
                let over = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Middle,
                    egui::Id::new("sidebar-names"),
                ));
                // Beside the status bar, a short line down the rail's inner edge marks
                // the border between the two bands. The rest of the rail's inner edge has
                // no line: the rail and the grid are told apart by their fill and the
                // fillets.
                let edge_x = match side {
                    SidebarSide::Right => full.left() + 0.5,
                    SidebarSide::Left => full.right() - 0.5,
                };
                if let Some((from, to)) = corners::rail_status_seam(full, status) {
                    painter.vline(
                        edge_x,
                        egui::Rangef::new(from, to),
                        Stroke::new(1.0_f32, paint::colour(roles.outline)),
                    );
                }
                let rail = match side {
                    SidebarSide::Right => Rect::from_min_max(
                        Pos2::new(full.right() - RAIL, full.top()),
                        full.right_bottom(),
                    ),
                    SidebarSide::Left => Rect::from_min_max(
                        full.left_top(),
                        Pos2::new(full.left() + RAIL, full.bottom()),
                    ),
                };

                // The names wait on the pointer's movement and on egui's own clock: a
                // still pointer lets them go after `HIDE_DELAY`, and a key for the
                // terminal puts them away at once. A key typed in a field keeps them.
                let now = ctx.input(|input| input.time);
                let moved = ctx.input(|input| {
                    input.events.iter().rev().find_map(|event| match event {
                        egui::Event::PointerMoved(pos) => Some(*pos),
                        _ => None,
                    })
                });
                if let Some(pos) = moved {
                    let far = match self.last_pointer {
                        Some(last) => last.distance(pos) >= 1.0,
                        None => true,
                    };
                    if far {
                        self.last_pointer = Some(pos);
                        self.last_move = Some(now);
                        self.hidden = false;
                    }
                }
                let typing = ctx.wants_keyboard_input();
                let key = ctx.input(|input| {
                    input
                        .events
                        .iter()
                        .any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))
                });
                if key && !typing {
                    self.hidden = true;
                    self.weights.fill(0.0);
                }

                let cursor = ctx.input(|input| input.pointer.hover_pos());
                // The names come out of the rail, so the pointer has to be near it: the
                // rail, a short band beside it, and the names themselves while they are
                // out, so a hand that moves onto a name keeps it there.
                let near_band = match side {
                    SidebarSide::Right => Rect::from_min_max(
                        Pos2::new(rail.left() - NEAR, full.top()),
                        full.right_bottom(),
                    ),
                    SidebarSide::Left => Rect::from_min_max(
                        full.left_top(),
                        Pos2::new(rail.right() + NEAR, full.bottom()),
                    ),
                };
                let near = cursor.is_some_and(|at| {
                    near_band.contains(at) || self.names.iter().any(|rect| rect.contains(at))
                });
                if !self.hidden && near {
                    if let Some(last) = self.last_move {
                        let idle = now - last;
                        let delay = HIDE_DELAY.as_secs_f64();
                        if idle >= delay {
                            self.hidden = true;
                        } else {
                            ctx.request_repaint_after(Duration::from_secs_f64(delay - idle));
                        }
                    }
                }
                // The tiles follow the pointer even while the names hide; only the names
                // go away.
                let hot = near && !self.hidden;
                let shift = ctx.input(|input| input.modifiers.shift);
                let dt = ctx.input(|input| input.stable_dt).clamp(0.0, 0.05);
                // A quick ease: the name and the tile follow the pointer smoothly, and
                // still settle in a few frames.
                let rate = 1.0 - (-dt * 14.0).exp();

                self.weights.resize(slots.len(), 0.0);
                let mut moving = false;
                for (index, weight) in self.weights.iter_mut().enumerate() {
                    let target = if hot {
                        let at = cursor.map_or(0.0, |at| at.y);
                        let away = at - centre(full, index, profiles);
                        (-1.5 * (away / NAME_FALLOFF).powi(2)).exp()
                    } else {
                        0.0
                    };
                    *weight += (target - *weight) * rate;
                    if (*weight - target).abs() < 0.001 {
                        *weight = target;
                    } else {
                        moving = true;
                    }
                }

                // The profile tiles grow and push their neighbours away under the pointer.
                self.pulse.resize(profiles, 0.0);
                let pointer_y = cursor.map(|at| at.y);
                for (index, pulse) in self.pulse.iter_mut().enumerate() {
                    let target = match (near, pointer_y) {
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

                let mut shown = Vec::new();
                self.profile_tile = None;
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
                    let side_len = TILE + 6.0 * emphasis;
                    let tile = Rect::from_center_size(
                        Pos2::new(rail.center().x, middle),
                        Vec2::splat(side_len),
                    );
                    // The three rail tiles keep no popup name: their icons speak for them.
                    let name = match slot {
                        Slot::Row(row) => Some(row.name),
                        Slot::Plus | Slot::Snippet | Slot::Settings => None,
                    };
                    let label =
                        name.and_then(|name| label(ctx, theme, name, middle, weight, rail, side));
                    let target = label.as_ref().map_or(tile, |label| tile.union(label.rect));
                    let response = paint::hand(
                        ui.interact(
                            target,
                            egui::Id::new(("sidebar-row", index)),
                            Sense::click(),
                        ),
                        true,
                    );
                    match slot {
                        Slot::Row(_) | Slot::Plus if self.profile_tile.is_none() => {
                            self.profile_tile = Some(tile)
                        }
                        Slot::Row(_) | Slot::Plus => {}
                        Slot::Snippet => self.snippets_tile = tile,
                        Slot::Settings => self.settings_tile = tile,
                    }
                    if response.clicked() {
                        asked = match slot {
                            Slot::Row(_) => Some(Event::Profile {
                                index,
                                new_tab: shift,
                            }),
                            Slot::Plus => Some(Event::NewProfile),
                            Slot::Snippet => Some(Event::Snippets {
                                at: edge_point(tile, side),
                            }),
                            Slot::Settings => Some(Event::Settings),
                        };
                    }
                    // A right press on a profile offers to change it or to take it away.
                    if response.secondary_clicked() && index < profiles {
                        let at = response
                            .interact_pointer_pos()
                            .unwrap_or_else(|| edge_point(tile, side));
                        asked = Some(Event::ProfileMenu { index, at });
                    }

                    let look = Look::of(&response, true);
                    let (background, glyph) = match slot {
                        Slot::Row(row) => (Some(row.colour), row.icon),
                        Slot::Plus => (None, Icon::Plus),
                        Slot::Snippet => (None, Icon::Terminal),
                        Slot::Settings => (None, Icon::Settings),
                    };
                    paint_tile(&over, theme, tile, background, glyph, look);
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

/// The point on a tile's inner edge where its popup opens, over the grid.
fn edge_point(tile: Rect, side: SidebarSide) -> Pos2 {
    match side {
        SidebarSide::Right => tile.left_center(),
        SidebarSide::Left => tile.right_center(),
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
    rail: Rect,
    side: SidebarSide,
) -> Option<Label> {
    if weight < 0.003 {
        return None;
    }
    // The name grows a little as it fades in, so it slides out of the rail instead of
    // appearing at once.
    let size = type_scale::Style::BodyMedium.size() * (0.78 + 0.22 * weight);
    let font = egui::FontId::proportional(size);
    let pad = Vec2::new(8.0, 4.0) * (0.85 + 0.15 * weight);
    let screen = ctx.screen_rect();
    let room = match side {
        SidebarSide::Right => rail.left() - GAP - screen.left() - 8.0 - 2.0 * pad.x,
        SidebarSide::Left => screen.right() - rail.right() - GAP - 8.0 - 2.0 * pad.x,
    };
    if room <= 0.0 {
        return None;
    }
    let galley =
        ctx.fonts(|fonts| fonts.layout(name.to_owned(), font, faded(theme.ui.text, weight), room));
    let size = galley.size() + 2.0 * pad;
    // The name comes out of the rail and ends a gap away.
    let rect = match side {
        SidebarSide::Right => Rect::from_min_size(
            Pos2::new(rail.left() - GAP - size.x, middle - size.y / 2.0),
            size,
        ),
        SidebarSide::Left => {
            Rect::from_min_size(Pos2::new(rail.right() + GAP, middle - size.y / 2.0), size)
        }
    };
    Some(Label { rect, galley, pad })
}

/// Draws one name: its pill, its edge and its word.
fn paint_label(painter: &egui::Painter, theme: &Theme, label: &Label, weight: f32) {
    let roles = Roles::of(theme);
    let radius = shape::pill(label.rect.height());
    painter.rect_filled(
        label.rect,
        radius,
        faded(roles.surface_container_high, 0.92 * weight),
    );
    painter.rect_stroke(
        label.rect,
        radius,
        Stroke::new(1.0_f32, faded(roles.outline, 0.7 * weight)),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        label.rect.min + label.pad,
        label.galley.clone(),
        faded(roles.on_surface, weight),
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
