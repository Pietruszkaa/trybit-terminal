//! The first-run walkthrough: a short set of pages about the parts of the window, with
//! the keys that work there. Each page points at the part it talks about.
//!
//! It is shown once while `ui.onboarding` is true. Skip, Finish or Escape closes it and
//! answers that it is done, so the app can write `ui.onboarding = false`. With the key
//! false the walkthrough never opens. `Show again` in Settings opens it at any time.

use egui::{Color32, Key, Modifiers, Pos2, Rect, Stroke};

use crate::theme::Theme;

use super::strings;

const WIDTH: f32 = 460.0;
const PAD: f32 = 18.0;
/// The room the card keeps from the window's edges.
const EDGE: f32 = 16.0;
/// The gap between the card and the part it points at.
const GAP: f32 = 22.0;
/// The height the card needs at most, to place it beside its target.
const CARD_HEIGHT: f32 = 300.0;

/// The part of the window a page points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Profile,
    Tabs,
    Snippets,
    Settings,
    Terminal,
}

/// Where the parts of the window were drawn on the last frame, in logical points.
#[derive(Default, Clone, Copy)]
pub struct Targets {
    pub profile: Option<Rect>,
    pub tabs: Option<Rect>,
    pub snippets: Option<Rect>,
    pub settings: Option<Rect>,
    pub terminal: Option<Rect>,
}

impl Targets {
    fn rect(&self, target: Target) -> Option<Rect> {
        match target {
            Target::Profile => self.profile,
            Target::Tabs => self.tabs,
            Target::Snippets => self.snippets,
            Target::Settings => self.settings,
            Target::Terminal => self.terminal,
        }
    }
}

/// One page: its title, its body, the part it points at, and the keys it lists.
struct Page {
    title: &'static str,
    body: &'static str,
    target: Target,
    keys: &'static [(&'static str, &'static str)],
}

const PAGES: [Page; 5] = [
    Page {
        title: strings::ONBOARDING_PROFILES_TITLE,
        body: strings::ONBOARDING_PROFILES_TEXT,
        target: Target::Profile,
        keys: &[(
            strings::ONBOARDING_CHORD_NEW_TAB,
            strings::ONBOARDING_KEY_NEW_TAB,
        )],
    },
    Page {
        title: strings::ONBOARDING_TABS_TITLE,
        body: strings::ONBOARDING_TABS_TEXT,
        target: Target::Tabs,
        keys: &[
            (
                strings::ONBOARDING_CHORD_SPLIT_SIDE,
                strings::ONBOARDING_KEY_SPLIT_SIDE,
            ),
            (
                strings::ONBOARDING_CHORD_SPLIT_STACKED,
                strings::ONBOARDING_KEY_SPLIT_STACKED,
            ),
            (
                strings::ONBOARDING_CHORD_FOCUS,
                strings::ONBOARDING_KEY_FOCUS,
            ),
            (
                strings::ONBOARDING_CHORD_CLOSE_PANE,
                strings::ONBOARDING_KEY_CLOSE_PANE,
            ),
        ],
    },
    Page {
        title: strings::ONBOARDING_SNIPPETS_TITLE,
        body: strings::ONBOARDING_SNIPPETS_TEXT,
        target: Target::Snippets,
        keys: &[(
            strings::ONBOARDING_CHORD_SNIPPETS,
            strings::ONBOARDING_KEY_SNIPPETS,
        )],
    },
    Page {
        title: strings::ONBOARDING_SETTINGS_TITLE,
        body: strings::ONBOARDING_SETTINGS_TEXT,
        target: Target::Settings,
        keys: &[
            (
                strings::ONBOARDING_CHORD_SETTINGS,
                strings::ONBOARDING_KEY_SETTINGS,
            ),
            (
                strings::ONBOARDING_CHORD_PALETTE,
                strings::ONBOARDING_KEY_PALETTE,
            ),
        ],
    },
    Page {
        title: strings::ONBOARDING_TERMINAL_TITLE,
        body: strings::ONBOARDING_TERMINAL_TEXT,
        target: Target::Terminal,
        keys: &[
            (strings::ONBOARDING_CHORD_COPY, strings::ONBOARDING_KEY_COPY),
            (
                strings::ONBOARDING_CHORD_PASTE,
                strings::ONBOARDING_KEY_PASTE,
            ),
            (
                strings::ONBOARDING_CHORD_NEXT_TAB,
                strings::ONBOARDING_KEY_NEXT_TAB,
            ),
        ],
    },
];

/// Whether the walkthrough is out and which page it shows.
#[derive(Default)]
pub struct State {
    open: bool,
    step: usize,
    rect: Option<Rect>,
}

impl State {
    /// Opens the walkthrough at its first page.
    pub fn open(&mut self) {
        self.open = true;
        self.step = 0;
        self.rect = None;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
        self.step = 0;
        self.rect = None;
    }

    /// Where the walkthrough was drawn on the last frame, while it is open.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// Draws the walkthrough while it is open. Answers true when the walkthrough was
    /// dismissed this frame, so the app can record `ui.onboarding = false`.
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme, targets: &Targets) -> bool {
        if !self.open {
            return false;
        }
        let escape = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        if escape {
            self.close();
            return true;
        }
        let last = PAGES.len() - 1;
        self.step = self.step.min(last);
        let page = &PAGES[self.step];
        let target = targets.rect(page.target);
        let screen = ctx.screen_rect();
        // The card sits beside the part it points at, on the other side of the window.
        // Without a target it sits in the middle.
        let card_w = WIDTH;
        let card_pos = match target {
            Some(target) if target.center().x > screen.center().x => Pos2::new(
                (target.left() - GAP - card_w).max(screen.left() + EDGE),
                (target.center().y - CARD_HEIGHT / 2.0).clamp(
                    screen.top() + EDGE,
                    (screen.bottom() - CARD_HEIGHT - EDGE).max(screen.top() + EDGE),
                ),
            ),
            Some(target) if target.center().y < screen.top() + 60.0 => Pos2::new(
                (screen.center().x - card_w / 2.0).max(screen.left() + EDGE),
                target.bottom() + GAP,
            ),
            Some(target) => Pos2::new(
                (screen.center().x - card_w / 2.0).max(screen.left() + EDGE),
                (target.bottom() + GAP)
                    .min(screen.bottom() - CARD_HEIGHT - EDGE)
                    .max(screen.top() + EDGE),
            ),
            None => Pos2::new(
                screen.center().x - card_w / 2.0,
                screen.center().y - CARD_HEIGHT / 2.0,
            ),
        };
        if let Some(target) = target {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("onboarding-highlight"),
            ));
            let lit = target.expand(5.0);
            painter.rect_filled(
                lit,
                egui::CornerRadius::same(10),
                Color32::from_rgba_unmultiplied(
                    theme.ui.accent.r,
                    theme.ui.accent.g,
                    theme.ui.accent.b,
                    28,
                ),
            );
            painter.rect_stroke(
                lit,
                egui::CornerRadius::same(10),
                Stroke::new(2.0_f32, colour(theme.ui.accent)),
                egui::StrokeKind::Inside,
            );
        }
        let mut done = false;
        let mut back = false;
        let mut next = false;
        let mut skip = false;
        let area = egui::Area::new(egui::Id::new("onboarding"))
            .order(egui::Order::Foreground)
            .fixed_pos(card_pos);
        let inner = area.show(ctx, |ui| {
            let frame = egui::Frame::popup(&ctx.style())
                .inner_margin(egui::Margin::same(PAD as i8))
                .fill(colour(theme.ui.surface_2))
                .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
            frame.show(ui, |ui| {
                ui.set_width(WIDTH - 2.0 * PAD);
                ui.label(
                    egui::RichText::new(strings::ONBOARDING_TITLE)
                        .size(12.0)
                        .color(colour(theme.ui.text_muted)),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(page.title)
                        .size(20.0)
                        .strong()
                        .color(colour(theme.ui.text)),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(page.body)
                            .size(13.0)
                            .color(colour(theme.ui.text)),
                    )
                    .wrap(),
                );
                if !page.keys.is_empty() {
                    ui.add_space(12.0);
                    for (chord, what) in page.keys {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(*chord)
                                    .size(12.0)
                                    .strong()
                                    .color(colour(theme.ui.accent)),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(*what)
                                    .size(12.0)
                                    .color(colour(theme.ui.text_muted)),
                            );
                        });
                    }
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if self.step > 0 && ui.button(strings::ONBOARDING_BACK).clicked() {
                        back = true;
                    }
                    if ui.button(strings::ONBOARDING_SKIP).clicked() {
                        skip = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let word = if self.step == last {
                            strings::ONBOARDING_FINISH
                        } else {
                            strings::ONBOARDING_NEXT
                        };
                        if ui.button(word).clicked() {
                            next = true;
                        }
                    });
                });
            });
        });
        self.rect = Some(inner.response.rect);
        if let Some(target) = target {
            // A line from the card to the part it points at.
            let card = inner.response.rect;
            let from = if card.left() > target.right() {
                Pos2::new(card.left(), card.center().y)
            } else if card.right() < target.left() {
                Pos2::new(card.right(), card.center().y)
            } else if card.top() > target.bottom() {
                Pos2::new(card.center().x, card.top())
            } else {
                Pos2::new(card.center().x, card.bottom())
            };
            let to = target.center();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("onboarding-pointer"),
            ));
            painter.line_segment([from, to], Stroke::new(1.5_f32, colour(theme.ui.accent)));
            painter.circle_filled(to, 3.5, colour(theme.ui.accent));
        }
        if skip {
            done = true;
        } else if back {
            self.step -= 1;
            ctx.request_repaint();
        } else if next {
            if self.step == last {
                done = true;
            } else {
                self.step += 1;
                ctx.request_repaint();
            }
        }
        if done {
            self.close();
            ctx.request_repaint();
            return true;
        }
        false
    }
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
