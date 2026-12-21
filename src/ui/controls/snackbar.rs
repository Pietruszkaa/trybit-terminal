//! The snackbar: one short message at the bottom center, and the queue rules for it.
//!
//! The model keeps the kind of the message, so an error stays longer, and replaces the
//! old message when a new one comes. Painting uses the inverse surface role and the
//! second elevation.

use egui::{Align2, Context, Vec2};

use crate::theme::Theme;
use crate::ui::material::roles::Roles;
use crate::ui::material::{space, type_scale};

use super::frame;
use super::paint;

/// How long an information message stays, in seconds.
pub const INFO_SECONDS: f32 = 4.0;
/// How long an error message stays, in seconds.
pub const ERROR_SECONDS: f32 = 6.0;
/// The widest a snackbar gets, in points.
pub const MAX_WIDTH: f32 = 480.0;
/// The most characters one message shows before it is cut in the middle.
const MAX_CHARS: usize = 100;

/// The kind of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Info,
    Error,
}

impl Kind {
    /// How long a message of this kind stays, in seconds.
    pub const fn seconds(self) -> f32 {
        match self {
            Kind::Info => INFO_SECONDS,
            Kind::Error => ERROR_SECONDS,
        }
    }
}

/// One message: its words and its kind.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Message {
    pub text: String,
    pub kind: Kind,
}

impl Message {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: Kind::Info,
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: Kind::Error,
        }
    }
}

/// What one posted message waits for.
#[derive(Debug)]
struct Shown {
    message: Message,
    until: f32,
}

/// The one snackbar of a window: the newest message and when it goes away.
#[derive(Debug, Default)]
pub struct Snackbar {
    shown: Option<Shown>,
}

impl Snackbar {
    /// Posts a message at `now` (in seconds from egui's clock). It replaces the old one.
    pub fn post(&mut self, message: Message, now: f32) {
        let until = now + message.kind.seconds();
        self.shown = Some(Shown { message, until });
    }

    /// The message to show at `now`, or `None` once its time is up.
    pub fn current(&self, now: f32) -> Option<&Message> {
        self.shown
            .as_ref()
            .filter(|shown| now < shown.until)
            .map(|shown| &shown.message)
    }

    /// True while a message is on screen at `now`.
    pub fn is_visible(&self, now: f32) -> bool {
        self.current(now).is_some()
    }

    /// How long the message stays after `now`, in seconds, or `None` when it is gone.
    pub fn remaining(&self, now: f32) -> Option<f32> {
        self.shown
            .as_ref()
            .filter(|shown| now < shown.until)
            .map(|shown| shown.until - now)
    }

    /// Removes the message at once.
    pub fn clear(&mut self) {
        self.shown = None;
    }
}

/// Cuts long text in the middle with `strings::SETTINGS_CUT`, keeping both ends.
pub fn cut_path(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let head = keep.div_ceil(2);
    let tail = keep - head;
    let start: String = text.chars().take(head).collect();
    let end: String = text
        .chars()
        .skip(count.saturating_sub(tail))
        .take(tail)
        .collect();
    format!("{start}{}{end}", crate::ui::strings::SETTINGS_CUT)
}

/// Draws the snackbar for one message at the bottom center, `above` points off the floor.
pub fn show(ctx: &Context, theme: &Theme, message: &Message, above: f32) {
    let roles = Roles::of(theme);
    let style = type_scale::Style::LabelLarge;
    let text = cut_path(&message.text, MAX_CHARS);
    let frame = frame::snackbar(theme);
    let area = egui::Area::new(egui::Id::new("snackbar"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -above));
    area.show(ctx, |ui| {
        frame.show(ui, |ui| {
            ui.set_max_width(MAX_WIDTH);
            ui.horizontal(|ui| {
                if message.kind == Kind::Error {
                    let (mark, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(mark.center(), 4.0, paint::colour(roles.error));
                    ui.add_space(space::SM);
                }
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&text)
                            .font(style.font())
                            .color(paint::colour(roles.inverse_on_surface)),
                    )
                    .wrap(),
                );
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::material::elev::Level;
    use crate::ui::material::shape;

    #[test]
    fn an_info_message_stays_four_seconds_and_an_error_six() {
        let mut snackbar = Snackbar::default();
        assert!(!snackbar.is_visible(0.0));
        snackbar.post(Message::info("Exported"), 10.0);
        assert!(snackbar.is_visible(13.99));
        assert!((snackbar.remaining(13.0).expect("still visible") - 1.0).abs() < 1e-4);
        assert!(!snackbar.is_visible(14.0));
        assert!(snackbar.remaining(14.0).is_none());
        snackbar.post(Message::error("Export failed"), 20.0);
        assert!(snackbar.is_visible(25.99));
        assert!(!snackbar.is_visible(26.0));
        assert_eq!(Kind::Info.seconds(), INFO_SECONDS);
        assert_eq!(Kind::Error.seconds(), ERROR_SECONDS);
    }

    #[test]
    fn a_new_message_replaces_the_old_one_and_clear_removes_it() {
        let mut snackbar = Snackbar::default();
        snackbar.post(Message::info("One"), 1.0);
        snackbar.post(Message::info("Two"), 2.0);
        assert_eq!(snackbar.current(2.5).map(|m| m.text.as_str()), Some("Two"));
        assert!(snackbar.is_visible(5.9));
        assert!(!snackbar.is_visible(6.0));
        snackbar.clear();
        assert!(!snackbar.is_visible(2.5));
    }

    #[test]
    fn a_long_text_is_cut_in_the_middle_and_a_short_one_is_not() {
        assert_eq!(cut_path("/tmp/a.log", 20), "/tmp/a.log");
        let cut = cut_path("/very/long/directory/name/export.log", 20);
        assert_eq!(cut.chars().count(), 20);
        assert!(cut.starts_with("/very/lo"));
        assert!(cut.ends_with(".log"));
        assert!(cut.contains(crate::ui::strings::SETTINGS_CUT));
    }

    #[test]
    fn the_snackbar_uses_the_inverse_surface_and_the_second_elevation() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        let frame = frame::snackbar(&theme);
        assert_eq!(frame.fill, paint::colour(roles.inverse_surface));
        assert_eq!(
            frame.shadow,
            Level::Two
                .shadow(&theme)
                .expect("the second level has a shadow")
        );
        assert_eq!(frame.corner_radius, shape::radius(shape::SMALL));
    }
}
