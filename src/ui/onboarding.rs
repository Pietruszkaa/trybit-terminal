//! The first-run walkthrough: a short set of pages about profiles, snippets, themes and
//! key chords.
//!
//! It is shown once while `ui.onboarding` is true. Skip, Finish or Escape closes it and
//! answers that it is done, so the app can write `ui.onboarding = false`. With the key
//! false the walkthrough never opens.

use egui::{Align2, Color32, Key, Modifiers, Rect, Stroke, Vec2};

use crate::theme::Theme;

use super::strings;

const WIDTH: f32 = 460.0;
const PAD: f32 = 18.0;

/// One page's title and body.
struct Page {
    title: &'static str,
    body: &'static str,
}

const PAGES: [Page; 4] = [
    Page {
        title: strings::ONBOARDING_PROFILES_TITLE,
        body: strings::ONBOARDING_PROFILES_TEXT,
    },
    Page {
        title: strings::ONBOARDING_SNIPPETS_TITLE,
        body: strings::ONBOARDING_SNIPPETS_TEXT,
    },
    Page {
        title: strings::ONBOARDING_THEMES_TITLE,
        body: strings::ONBOARDING_THEMES_TEXT,
    },
    Page {
        title: strings::ONBOARDING_KEYS_TITLE,
        body: strings::ONBOARDING_KEYS_TEXT,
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
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme) -> bool {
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
        let mut done = false;
        let mut back = false;
        let mut next = false;
        let mut skip = false;
        let area = egui::Area::new(egui::Id::new("onboarding"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO);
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
                ui.add_space(18.0);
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
