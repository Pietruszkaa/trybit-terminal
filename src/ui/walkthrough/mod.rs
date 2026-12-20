//! Walkthrough mode: the real window runs the built-in demo config while a guide card
//! points at live parts of the window.
//!
//! The runner manages the step index, the card, the scrim, the live regions and the
//! `Done` marks. It knows nothing about what a step is for: topics and steps come from
//! [`model`], and the app owns the snapshot and the demo session.

pub mod demo;
pub mod model;

use std::collections::BTreeSet;

use egui::{Align, Color32, Pos2, Rect, RichText, Stroke, Vec2};

use crate::theme::Theme;

use super::controls::row::chip;
use super::controls::{button, frame, paint};
use super::material::roles::{self, Roles};
use super::material::{shape, space, type_scale};
use super::strings;
use model::{Done, Live, Step, Tag, Topic, TOPICS};

const WIDTH: f32 = 560.0;
const PAD: f32 = space::LG;
/// The room the card keeps from the window's edges.
const EDGE: f32 = 16.0;
/// The gap between the card and the live regions.
const GAP: f32 = 22.0;
/// The height the card needs at most, before its real size is known.
const CARD_HEIGHT: f32 = 440.0;
/// The room the note under the card takes.
const NOTE_HEIGHT: f32 = 28.0;
/// The tint of the highlight fill over a live region.
const HIGHLIGHT_ALPHA: u8 = 28;

/// What a frame of the walkthrough asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The close button or `Finish` closed the walkthrough.
    Closed,
}

/// Where every live-capable part of the window was drawn on the last frame, in logical
/// points. The app fills this from the shell's recorded rectangles each frame.
#[derive(Debug, Clone, Default)]
pub struct Targets {
    pub bar: Option<Rect>,
    pub rail: Option<Rect>,
    pub terminal: Option<Rect>,
    pub snippets_tile: Option<Rect>,
    pub snippet_list: Option<Rect>,
    pub snippet_form: Option<Rect>,
    pub snippet_palette: Option<Rect>,
    pub settings_tile: Option<Rect>,
    pub settings_panel: Option<Rect>,
    pub popups: Vec<Rect>,
}

impl Targets {
    /// The rectangles of one live region on the last frame.
    pub fn resolve(&self, live: Live) -> Vec<Rect> {
        let mut out = Vec::new();
        let mut add = |rect: Option<Rect>| {
            if let Some(rect) = rect.filter(|rect| rect.is_positive()) {
                if !out.contains(&rect) {
                    out.push(rect);
                }
            }
        };
        match live {
            Live::Bar => add(self.bar),
            Live::Rail => add(self.rail),
            Live::Terminal => add(self.terminal),
            Live::Snippets => {
                add(self.snippets_tile);
                add(self.snippet_list);
                add(self.snippet_form);
            }
            Live::Settings => {
                add(self.settings_tile);
                add(self.settings_panel);
            }
            Live::Palette => add(self.snippet_palette),
            Live::Popup => {
                for rect in &self.popups {
                    add(Some(*rect));
                }
            }
        }
        out
    }
}

/// Whether the walkthrough is out, which step it shows, what was tried and where it was
/// drawn on the last frame.
pub struct State {
    topics: &'static [Topic],
    open: bool,
    step: usize,
    seen: BTreeSet<Tag>,
    keys_open: bool,
    rect: Option<Rect>,
    size: Option<Vec2>,
    /// The live region pieces that take input, with the card's area cut out of them.
    live: Vec<Rect>,
}

impl Default for State {
    fn default() -> Self {
        Self::with_topics(TOPICS)
    }
}

impl State {
    /// A runner over another topic list, so a test can add a step without changing the
    /// runner. The normal walkthrough uses [`TOPICS`].
    pub fn with_topics(topics: &'static [Topic]) -> Self {
        Self {
            topics,
            open: false,
            step: 0,
            seen: BTreeSet::new(),
            keys_open: false,
            rect: None,
            size: None,
            live: Vec::new(),
        }
    }

    /// Opens the walkthrough at its first step, with fresh marks.
    pub fn open(&mut self) {
        self.open = true;
        self.step = 0;
        self.seen.clear();
        self.keys_open = false;
        self.rect = None;
        self.size = None;
        self.live.clear();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
        self.step = 0;
        self.keys_open = false;
        self.rect = None;
        self.size = None;
        self.live.clear();
    }

    /// Where the card was drawn on the last frame, while it is open.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// The flat step index the walkthrough is on.
    pub fn step(&self) -> usize {
        self.step
    }

    /// The number of steps over all topics.
    pub fn step_count(&self) -> usize {
        model::step_count(self.topics)
    }

    /// The topic and step the walkthrough shows now.
    pub fn current(&self) -> Option<(&'static Topic, &'static Step)> {
        model::step_at(self.topics, self.step)
    }

    /// The effective live regions: pieces of the step's live parts that do not sit under
    /// the card. A press on the scrim is outside all of them.
    pub fn live_regions(&self) -> &[Rect] {
        &self.live
    }

    /// True when a point is inside a live region or the card. A press outside this is a
    /// scrim press and does nothing.
    pub fn allows_input(&self, at: Pos2) -> bool {
        self.rect.is_some_and(|rect| rect.contains(at))
            || self.live.iter().any(|rect| rect.contains(at))
    }

    /// True when the current step names `live`.
    pub fn step_has(&self, live: Live) -> bool {
        self.current()
            .is_some_and(|(_, step)| step.live.contains(&live))
    }

    /// Records a try action the app or shell saw. Marks count only while the walkthrough
    /// is out.
    pub fn note(&mut self, tag: Tag) {
        if self.open {
            self.seen.insert(tag);
        }
    }

    /// Whether the step at `index` shows its `Done` mark.
    pub fn is_step_done(&self, index: usize) -> bool {
        let Some((_, step)) = model::step_at(self.topics, index) else {
            return false;
        };
        match step.done {
            Done::Never => false,
            Done::Any(tags) => tags.iter().any(|tag| self.seen.contains(tag)),
            Done::All(tags) => tags.iter().all(|tag| self.seen.contains(tag)),
        }
    }

    /// Whether the current step shows its `Done` mark.
    pub fn is_done(&self) -> bool {
        self.is_step_done(self.step)
    }

    /// Changes the step without leaving the topic list. Used by tests.
    pub fn go_to(&mut self, step: usize) {
        if step < self.step_count() {
            self.step = step;
            self.keys_open = false;
        }
    }

    /// Draws the walkthrough while it is open. Answers `Closed` when the close button or
    /// `Finish` closed it this frame.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        targets: &Targets,
    ) -> Option<Answer> {
        if !self.open {
            return None;
        }
        let total = self.step_count();
        if total == 0 {
            self.close();
            return Some(Answer::Closed);
        }
        self.step = self.step.min(total - 1);
        let Some((topic, step)) = model::step_at(self.topics, self.step) else {
            self.close();
            return Some(Answer::Closed);
        };
        let screen = ctx.screen_rect();
        let mut live = Vec::new();
        for region in step.live {
            live.extend(targets.resolve(*region));
        }
        let done = self.is_step_done(self.step);
        let estimate = self
            .size
            .map(|size| size.y + NOTE_HEIGHT)
            .unwrap_or(CARD_HEIGHT + NOTE_HEIGHT);
        let pos = place(screen, &live, WIDTH, estimate);

        // The highlight frames each live region in the accent, like the old target outline.
        let roles = Roles::of(theme);
        for rect in &live {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new((
                    "walkthrough-highlight",
                    rect.min.x as i32,
                    rect.min.y as i32,
                )),
            ));
            let lit = rect.expand(5.0);
            painter.rect_filled(
                lit,
                shape::radius(shape::MEDIUM),
                Color32::from_rgba_unmultiplied(
                    roles.primary.r,
                    roles.primary.g,
                    roles.primary.b,
                    HIGHLIGHT_ALPHA,
                ),
            );
            painter.rect_stroke(
                lit,
                shape::radius(shape::MEDIUM),
                Stroke::new(2.0_f32, paint::colour(roles.primary)),
                egui::StrokeKind::Inside,
            );
        }

        let last = self.step + 1 >= total;
        let mut close = false;
        let mut back = false;
        let mut forward = false;
        let mut keys_open = self.keys_open;
        let area = egui::Area::new(egui::Id::new("walkthrough"))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .fixed_pos(pos);
        let inner = area.show(ctx, |ui| {
            frame::onboarding(theme).show(ui, |ui| {
                ui.set_width(WIDTH - 2.0 * PAD - 2.0);
                ui.spacing_mut().item_spacing = Vec2::new(space::SM, space::SM / 2.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(strings::ONBOARDING_TITLE)
                            .font(type_scale::Style::BodySmall.font())
                            .color(paint::colour(roles.on_surface_variant)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if button::Button::new(strings::POPUP_CLOSE)
                            .kind(button::Kind::Text)
                            .show(ui, theme)
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
                ui.label(
                    RichText::new(topic.name)
                        .font(type_scale::Style::LabelLarge.font())
                        .color(paint::colour(roles.primary)),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(step.title)
                        .font(type_scale::Style::HeadlineSmall.font())
                        .color(paint::colour(roles.on_surface)),
                );
                ui.add_space(space::SM);
                ui.add(
                    egui::Label::new(
                        RichText::new(step.body)
                            .font(type_scale::Style::BodyLarge.font())
                            .color(paint::colour(roles.on_surface)),
                    )
                    .wrap(),
                );
                ui.add_space(space::MD);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(strings::onboarding_step_of(self.step, total))
                            .font(type_scale::Style::BodySmall.font())
                            .color(paint::colour(roles.on_surface_variant)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if done {
                            ui.label(
                                RichText::new(strings::ONBOARDING_DONE)
                                    .font(type_scale::Style::LabelLarge.font())
                                    .color(paint::colour(roles.success)),
                            );
                        }
                    });
                });
                if !topic.keys.is_empty() {
                    if button::Button::new(strings::ONBOARDING_KEYS)
                        .kind(button::Kind::Text)
                        .show(ui, theme)
                        .clicked()
                    {
                        keys_open = !keys_open;
                    }
                    if keys_open {
                        for (chord, what) in topic.keys {
                            ui.horizontal(|ui| {
                                chip(ui, theme, chord);
                                ui.label(
                                    RichText::new(*what)
                                        .font(type_scale::Style::BodySmall.font())
                                        .color(paint::colour(roles.on_surface_variant)),
                                );
                            });
                        }
                    }
                }
                ui.add_space(space::MD);
                ui.horizontal(|ui| {
                    if self.step > 0
                        && button::Button::new(strings::ONBOARDING_BACK)
                            .kind(button::Kind::Text)
                            .show(ui, theme)
                            .clicked()
                    {
                        back = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let word = if last {
                            strings::ONBOARDING_FINISH
                        } else {
                            strings::ONBOARDING_NEXT
                        };
                        if button::Button::new(word).show(ui, theme).clicked() {
                            forward = true;
                        }
                    });
                });
            });
        });
        self.keys_open = keys_open;
        let card_rect = inner.response.rect;
        self.rect = Some(card_rect);
        self.size = Some(card_rect.size());

        // The note sits under the card. It is drawn over the scrim, so a small window
        // still says what the mode does.
        let note_pos = Pos2::new(card_rect.left(), card_rect.bottom() + 8.0);
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("walkthrough-note"),
        ))
        .text(
            note_pos,
            egui::Align2::LEFT_TOP,
            strings::ONBOARDING_DEMO_NOTE,
            type_scale::Style::BodySmall.font(),
            paint::colour(roles.on_surface_variant),
        );

        // The live regions stay clickable; the card covers them, so it cuts them out.
        let mut effective = Vec::new();
        for rect in &live {
            effective.extend(subtract(*rect, card_rect.expand(0.5)));
        }
        self.live = effective;

        // The scrim covers the window outside the live regions and the card. A press on
        // it reaches no widget behind and closes neither the walkthrough nor a popup.
        let mut holes = live.clone();
        holes.push(card_rect);
        let mut blocked = vec![screen];
        for hole in holes {
            let mut next = Vec::new();
            for rect in blocked {
                next.extend(subtract(rect, hole));
            }
            blocked = next;
        }
        let scrim = scrim_colour(theme);
        // The scrim is paint only: the shell and the app stop a press on it before egui
        // or the grid sees it, so live widgets stay reachable on their own layers.
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("walkthrough-scrim"),
        ));
        for rect in &blocked {
            painter.rect_filled(*rect, egui::CornerRadius::ZERO, scrim);
        }

        // A line from the card to the nearest live region it does not cover.
        if let Some(target) = live
            .iter()
            .filter(|rect| !card_rect.contains(rect.center()))
            .min_by(|a, b| {
                let da = (a.center() - card_rect.center()).length_sq();
                let db = (b.center() - card_rect.center()).length_sq();
                da.total_cmp(&db)
            })
        {
            let card = card_rect;
            let from = if card.left() > target.right() {
                Pos2::new(card.left(), card.center().y)
            } else if card.right() < target.left() {
                Pos2::new(card.right(), card.center().y)
            } else if card.top() > target.bottom() {
                Pos2::new(card.center().x, card.top())
            } else if card.bottom() < target.top() {
                Pos2::new(card.center().x, card.bottom())
            } else {
                Pos2::new(card.center().x, card.center().y)
            };
            let to = target.center();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("walkthrough-pointer"),
            ));
            painter.line_segment(
                [from, to],
                Stroke::new(1.5_f32, paint::colour(roles.primary)),
            );
            painter.circle_filled(to, 3.5, paint::colour(roles.primary));
        }

        if close || (forward && last) {
            self.close();
            ctx.request_repaint();
            return Some(Answer::Closed);
        }
        if back && self.step > 0 {
            self.step -= 1;
            self.keys_open = false;
            self.size = None;
            ctx.request_repaint();
        } else if forward {
            self.step = (self.step + 1).min(total - 1);
            self.keys_open = false;
            self.size = None;
            ctx.request_repaint();
        }
        None
    }
}

fn scrim_colour(theme: &Theme) -> Color32 {
    let roles = Roles::of(theme);
    let alpha = (roles::SCRIM_ALPHA * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(roles.scrim.r, roles.scrim.g, roles.scrim.b, alpha)
}

/// The part of `rect` that is outside `hole`, as zero to four non-overlapping rectangles.
fn subtract(rect: Rect, hole: Rect) -> Vec<Rect> {
    let both = rect.intersect(hole);
    if !both.is_positive() {
        return vec![rect];
    }
    let mut out = Vec::new();
    // Above the hole.
    if both.top() > rect.top() {
        out.push(Rect::from_min_max(
            rect.min,
            Pos2::new(rect.right(), both.top()),
        ));
    }
    // Below the hole.
    if both.bottom() < rect.bottom() {
        out.push(Rect::from_min_max(
            Pos2::new(rect.left(), both.bottom()),
            rect.max,
        ));
    }
    // Left of the hole, in the hole's rows.
    if both.left() > rect.left() {
        out.push(Rect::from_min_max(
            Pos2::new(rect.left(), both.top()),
            Pos2::new(both.left(), both.bottom()),
        ));
    }
    // Right of the hole, in the hole's rows.
    if both.right() < rect.right() {
        out.push(Rect::from_min_max(
            Pos2::new(both.right(), both.top()),
            Pos2::new(rect.right(), both.bottom()),
        ));
    }
    out.into_iter().filter(|rect| rect.is_positive()).collect()
}

/// Places the card beside the live regions when there is room, else above or below
/// them, and otherwise where it covers the least of them. The card always stays inside
/// the window's edge.
fn place(screen: Rect, live: &[Rect], width: f32, height: f32) -> Pos2 {
    let left = screen.left() + EDGE;
    let top = screen.top() + EDGE;
    let right = (screen.right() - EDGE - width).max(left);
    let bottom = (screen.bottom() - EDGE - height).max(top);
    let centre_x = (screen.center().x - width / 2.0).clamp(left, right);
    let centre_y = (screen.center().y - height / 2.0).clamp(top, bottom);
    let union = live
        .iter()
        .copied()
        .reduce(|a, b| a.union(b))
        .unwrap_or(screen);
    let candidates = [
        (union.left() - GAP - width, union.center().y - height / 2.0),
        (union.right() + GAP, union.center().y - height / 2.0),
        (union.center().x - width / 2.0, union.top() - GAP - height),
        (union.center().x - width / 2.0, union.bottom() + GAP),
        (centre_x, top),
        (centre_x, bottom),
        (centre_x, centre_y),
    ];
    let mut best = (f32::INFINITY, Pos2::new(centre_x, centre_y));
    for (x, y) in candidates {
        let pos = Pos2::new(x.clamp(left, right), y.clamp(top, bottom));
        let rect = Rect::from_min_size(pos, Vec2::new(width, height));
        let overlap: f32 = live
            .iter()
            .map(|live| {
                let both = rect.intersect(*live);
                if both.is_positive() {
                    both.width() * both.height()
                } else {
                    0.0
                }
            })
            .sum();
        if overlap < best.0 {
            best = (overlap, pos);
        }
    }
    best.1
}
