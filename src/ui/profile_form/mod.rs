//! The popup that makes a profile and the one that changes it.
//!
//! A profile is either a custom command or an SSH host. It also keeps a name, one of the
//! curated Lucide icons and a tile colour. The popup lives in the shell; the app writes
//! the answer into the config and into the file.
//!
//! The name is the profile's id: an SSH profile's hops may name another profile instead
//! of spelling out a host, so the popup offers the names it knows and refuses a name that
//! another profile already has.
//!
//! A text field needs the keyboard, so the shell hands egui its keys while this popup is
//! open, and the terminal gets them back when it closes.

mod commit;
mod credentials;
mod layout;
mod widgets;

use std::path::PathBuf;

use egui::{Align2, Stroke, Vec2};

use crate::colour::Colour;
use crate::config::{Profile, Snippet};
use crate::profile::Overrides;
use crate::secrets;
use crate::ssh_config;
use crate::theme::Theme;

use super::strings;

/// How wide the popup is, in logical points.
const WIDTH: f32 = 540.0;
/// The height of one field, and the gap under it.
const FIELD: f32 = 32.0;
const GAP: f32 = 8.0;

/// What the popup answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// The profile as typed; `editing` is the place it takes, or `None` for a new one.
    Save {
        editing: Option<usize>,
        profile: Box<Profile>,
    },
    /// The popup is gone and nothing changed.
    Cancel,
    /// An older command profile becomes a snippet, and the profile is removed.
    Migrate { index: usize, snippet: Box<Snippet> },
    /// Every host from the SSH config import list becomes a profile.
    Import(Vec<Profile>),
}

/// One popup: the values as typed, and the profile it changes.
struct Form {
    editing: Option<usize>,
    /// True when the profile being edited is an older command profile.
    legacy: bool,
    name: String,
    command: String,
    host: String,
    user: String,
    port: String,
    hops: String,
    /// The identity file passed to `ssh` with `-i`.
    key: String,
    /// The password as typed. It goes straight to the keyring and is never saved in the
    /// config or written to a log.
    password: String,
    /// The keyring entry name the profile references, when one is saved.
    credential: Option<String>,
    /// The entry name cleared by Forget; Save removes it from the keyring. Cancel keeps it.
    forgotten: Option<String>,
    theme: String,
    font_family: String,
    font_size: String,
    /// Overrides the popup does not edit, kept from the profile being changed.
    base_look: Overrides,
    /// Why the last save or keyring action did not work, without any secret in it.
    error: Option<String>,
    icon: String,
    colour: Option<Colour>,
    /// The directory the file chooser shows, while it is open.
    browse: Option<PathBuf>,
    /// The first field takes the keys once, so a new profile is typed at once.
    focused: bool,
    choose_icon: bool,
    /// The hosts read from `~/.ssh/config`, shown while the import list is open.
    hosts: Option<Vec<ssh_config::Host>>,
    /// The hosts the Import all button chose, waiting for the popup to answer.
    import_all: Option<Vec<ssh_config::Host>>,
}

/// Whether the popup is open, and what it holds.
#[derive(Default)]
pub struct State {
    form: Option<Form>,
}

impl State {
    /// Opens the popup for a profile that does not exist yet.
    pub fn open_new(&mut self) {
        self.form = Some(Form {
            editing: None,
            legacy: false,
            name: String::new(),
            command: String::new(),
            host: String::new(),
            user: String::new(),
            port: "22".to_string(),
            hops: String::new(),
            key: String::new(),
            password: String::new(),
            credential: None,
            forgotten: None,
            theme: String::new(),
            font_family: String::new(),
            font_size: String::new(),
            base_look: Overrides::default(),
            error: None,
            icon: String::new(),
            colour: None,
            browse: None,
            focused: false,
            choose_icon: false,
            hosts: None,
            import_all: None,
        });
    }

    /// Opens the popup on the profile at `index`, with its values in the fields.
    pub fn open_edit(&mut self, index: usize, profile: &Profile) {
        let ssh = profile.ssh.as_ref();
        self.form = Some(Form {
            editing: Some(index),
            legacy: ssh.is_none(),
            name: profile.name.clone(),
            command: profile.command.clone(),
            host: ssh.map(|ssh| ssh.host.clone()).unwrap_or_default(),
            user: ssh.map(|ssh| ssh.user.clone()).unwrap_or_default(),
            port: ssh
                .map(|ssh| ssh.port.to_string())
                .unwrap_or_else(|| "22".to_string()),
            hops: ssh.map(|ssh| ssh.hops.join(", ")).unwrap_or_default(),
            key: ssh.and_then(|ssh| ssh.key.clone()).unwrap_or_default(),
            password: String::new(),
            credential: ssh
                .and_then(|ssh| ssh.password.as_deref())
                .filter(|entry| secrets::exists(entry))
                .map(str::to_string),
            forgotten: None,
            theme: profile.look.theme.clone().unwrap_or_default(),
            font_family: profile.look.font_family.clone().unwrap_or_default(),
            font_size: profile
                .look
                .font_size
                .map(|size| format!("{size}"))
                .unwrap_or_default(),
            base_look: profile.look.clone(),
            error: None,
            icon: profile.icon.clone(),
            colour: profile.colour,
            browse: None,
            focused: false,
            choose_icon: false,
            hosts: None,
            import_all: None,
        });
    }

    pub fn is_open(&self) -> bool {
        self.form.is_some()
    }

    pub fn close(&mut self) {
        self.form = None;
    }

    /// Draws the popup while it is open and answers what it was told, if anything.
    /// `profiles` is the list the names must be unique against, and where a hop finds
    /// its profile. `families` is every installed font family for the look dropdown.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        profiles: &[Profile],
        families: &[String],
    ) -> Option<Answer> {
        let form = self.form.as_mut()?;
        let mut answer = None;
        egui::Area::new(egui::Id::new("profile-form"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let frame = egui::Frame::popup(&ctx.style())
                    .inner_margin(egui::Margin::same(20))
                    .fill(widgets::colour(theme.ui.surface_2))
                    .stroke(Stroke::new(1.0_f32, widgets::colour(theme.ui.border)));
                frame.show(ui, |ui| {
                    ui.set_width(WIDTH);
                    ui.visuals_mut().override_text_color = Some(widgets::colour(theme.ui.text));
                    // Bigger elements throughout: every row is a field's height.
                    ui.spacing_mut().interact_size.y = 28.0;
                    ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                    let title = if form.editing.is_some() {
                        strings::PROFILE_EDIT
                    } else {
                        strings::PROFILE_NEW
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(title).size(20.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let close = egui::Button::new(
                                egui::RichText::new(strings::POPUP_CLOSE)
                                    .size(18.0)
                                    .color(widgets::colour(theme.ui.text_muted)),
                            )
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(Stroke::NONE);
                            if ui.add(close).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    // The icon's preview stays above the body: the list under it scrolls,
                    // the picture of what is chosen does not.
                    widgets::preview(ui, theme, form);
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .max_height((ctx.screen_rect().height() - 115.0).max(220.0))
                        .show(ui, |ui| {
                            // The icon list sits at the top of the body, under the preview.
                            if form.choose_icon {
                                widgets::icons(ui, theme, form);
                                ui.add_space(6.0);
                            }
                            layout::body(ui, theme, form, profiles, families, &mut answer);
                        });
                });
            });
        if answer.is_some() {
            self.form = None;
        }
        answer
    }
}
