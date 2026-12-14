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

use std::path::{Path, PathBuf};

use egui::{Align, Align2, Color32, CornerRadius, Layout, Sense, Stroke, Vec2};

use crate::colour::Colour;
use crate::config::{Profile, Ssh};
use crate::ssh_config;
use crate::theme::Theme;

use super::icons::Icon;
use super::strings;

/// How wide the popup is, in logical points.
const WIDTH: f32 = 620.0;
/// The height of one field, and the gap under it.
const FIELD: f32 = 32.0;
const GAP: f32 = 8.0;
/// The side of one icon in the picker.
const ICON_TILE: f32 = 36.0;
/// How many icons the picker draws in one row.
const ICON_COLUMNS: usize = 8;

/// What the popup answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// The profile as typed; `editing` is the place it takes, or `None` for a new one.
    Save {
        editing: Option<usize>,
        profile: Profile,
    },
    /// The popup is gone and nothing changed.
    Cancel,
}

/// How the profile starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A program and its arguments.
    Custom,
    /// The system `ssh`, with a host and the hops it goes through.
    Ssh,
}

/// One popup: the values as typed, and the profile it changes.
struct Form {
    editing: Option<usize>,
    kind: Kind,
    name: String,
    command: String,
    host: String,
    user: String,
    port: String,
    hops: String,
    /// The identity file passed to `ssh` with `-i`.
    key: String,
    icon: String,
    colour: Option<Colour>,
    /// The directory the file chooser shows, while it is open.
    browse: Option<PathBuf>,
    /// The first field takes the keys once, so a new profile is typed at once.
    focused: bool,
    choose_icon: bool,
    /// The hosts read from `~/.ssh/config`, shown while the import list is open.
    hosts: Option<Vec<ssh_config::Host>>,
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
            kind: Kind::Custom,
            name: String::new(),
            command: String::new(),
            host: String::new(),
            user: String::new(),
            port: "22".to_string(),
            hops: String::new(),
            key: String::new(),
            icon: String::new(),
            colour: None,
            browse: None,
            focused: false,
            choose_icon: false,
            hosts: None,
        });
    }

    /// Opens the popup on the profile at `index`, with its values in the fields.
    pub fn open_edit(&mut self, index: usize, profile: &Profile) {
        let ssh = profile.ssh.clone();
        self.form = Some(Form {
            editing: Some(index),
            kind: if ssh.is_some() {
                Kind::Ssh
            } else {
                Kind::Custom
            },
            name: profile.name.clone(),
            command: profile.command.clone(),
            host: ssh.as_ref().map(|ssh| ssh.host.clone()).unwrap_or_default(),
            user: ssh.as_ref().map(|ssh| ssh.user.clone()).unwrap_or_default(),
            port: ssh
                .as_ref()
                .map(|ssh| ssh.port.to_string())
                .unwrap_or_else(|| "22".to_string()),
            hops: ssh
                .as_ref()
                .map(|ssh| ssh.hops.join(", "))
                .unwrap_or_default(),
            key: ssh
                .as_ref()
                .and_then(|ssh| ssh.key.clone())
                .unwrap_or_default(),
            icon: profile.icon.clone(),
            colour: profile.colour,
            browse: None,
            focused: false,
            choose_icon: false,
            hosts: None,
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
    /// its profile.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        profiles: &[Profile],
    ) -> Option<Answer> {
        let form = self.form.as_mut()?;
        let mut answer = None;
        egui::Area::new(egui::Id::new("profile-form"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let frame = egui::Frame::popup(&ctx.style())
                    .inner_margin(egui::Margin::same(20))
                    .fill(colour(theme.ui.surface_2))
                    .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
                frame.show(ui, |ui| {
                    ui.set_width(WIDTH);
                    ui.visuals_mut().override_text_color = Some(colour(theme.ui.text));
                    // Bigger elements throughout: every row is a field's height.
                    ui.spacing_mut().interact_size.y = 28.0;
                    ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                    let title = if form.editing.is_some() {
                        strings::PROFILE_EDIT
                    } else {
                        strings::PROFILE_NEW
                    };
                    ui.label(egui::RichText::new(title).size(20.0).strong());
                    ui.add_space(6.0);
                    // The icon's preview stays above the body: the list under it scrolls,
                    // the picture of what is chosen does not.
                    preview(ui, theme, form);
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .max_height((ctx.screen_rect().height() - 140.0).max(160.0))
                        .show(ui, |ui| {
                            // The icon list sits at the top of the body, under the preview.
                            if form.choose_icon {
                                icons(ui, theme, form);
                                ui.add_space(6.0);
                            }
                            // The type decides which fields are drawn.
                            ui.horizontal(|ui| {
                                ui.label(label(theme, strings::PROFILE_FORM_TYPE));
                                let mut kind = form.kind;
                                ui.selectable_value(
                                    &mut kind,
                                    Kind::Custom,
                                    strings::PROFILE_TYPE_CUSTOM,
                                );
                                ui.selectable_value(
                                    &mut kind,
                                    Kind::Ssh,
                                    strings::PROFILE_TYPE_SSH,
                                );
                                form.kind = kind;
                            });
                            ui.add_space(2.0);
                            let focus = !form.focused;
                            field(ui, theme, strings::PROFILE_FORM_NAME, &mut form.name, focus);
                            form.focused = true;

                            match form.kind {
                                Kind::Custom => field(
                                    ui,
                                    theme,
                                    strings::PROFILE_FORM_COMMAND,
                                    &mut form.command,
                                    false,
                                ),
                                Kind::Ssh => {
                                    field(
                                        ui,
                                        theme,
                                        strings::PROFILE_FORM_HOST,
                                        &mut form.host,
                                        false,
                                    );
                                    ui.horizontal(|ui| {
                                        // The user and the port share one row: they are
                                        // short, and the popup is a form, not a list.
                                        let port = 90.0;
                                        ui.vertical(|ui| {
                                            ui.set_width((WIDTH - port - GAP) / 2.0);
                                            field(
                                                ui,
                                                theme,
                                                strings::PROFILE_FORM_USER,
                                                &mut form.user,
                                                false,
                                            );
                                        });
                                        ui.vertical(|ui| {
                                            ui.set_width(port);
                                            ui.label(label(theme, strings::PROFILE_FORM_PORT));
                                            ui.add_sized(
                                                Vec2::new(port, FIELD),
                                                egui::TextEdit::singleline(&mut form.port)
                                                    .hint_text("22"),
                                            );
                                            ui.add_space(GAP);
                                        });
                                    });
                                    field(
                                        ui,
                                        theme,
                                        strings::PROFILE_FORM_HOPS,
                                        &mut form.hops,
                                        false,
                                    );
                                    let names: Vec<&str> = profiles
                                        .iter()
                                        .filter(|profile| profile.ssh.is_some())
                                        .map(|profile| profile.name.as_str())
                                        .collect();
                                    let hint = if names.is_empty() {
                                        strings::PROFILE_FORM_HOPS_HINT.to_string()
                                    } else {
                                        format!(
                                            "{} {}",
                                            strings::PROFILE_FORM_HOPS_HINT,
                                            names.join(", ")
                                        )
                                    };
                                    ui.label(
                                        egui::RichText::new(hint)
                                            .size(12.0)
                                            .color(colour(theme.ui.text_muted)),
                                    );
                                    ui.add_space(6.0);
                                    import(ui, theme, form);

                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new(strings::PROFILE_FORM_CREDENTIALS)
                                            .size(15.0)
                                            .strong(),
                                    );
                                    // A path is chosen, never typed: a typed one is a
                                    // path with a typo that only shows at connect time.
                                    key(ui, theme, form);
                                }
                            }

                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new(strings::PROFILE_FORM_COLOUR)
                                    .size(15.0)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            channels(ui, theme, form);

                            ui.add_space(10.0);
                            let named = form.name.trim();
                            // A name is the profile's id, so two profiles cannot share one.
                            let taken = profiles.iter().enumerate().any(|(index, profile)| {
                                profile.name == named && Some(index) != form.editing
                            });
                            let port = form.port.trim().parse::<u16>().ok();
                            let ready = match form.kind {
                                Kind::Custom => {
                                    !named.is_empty() && !taken && !form.command.trim().is_empty()
                                }
                                Kind::Ssh => {
                                    !named.is_empty()
                                        && !taken
                                        && !form.host.trim().is_empty()
                                        && port.is_some()
                                        && port != Some(0)
                                }
                            };
                            if !ready {
                                let word = if taken {
                                    strings::PROFILE_NAME_TAKEN
                                } else {
                                    match form.kind {
                                        Kind::Ssh if form.host.trim().is_empty() => {
                                            strings::PROFILE_NO_HOST
                                        }
                                        Kind::Ssh if port == Some(0) || port.is_none() => {
                                            strings::PROFILE_BAD_PORT
                                        }
                                        _ => strings::PROFILE_NO_NAME,
                                    }
                                };
                                ui.colored_label(colour(theme.ui.danger), word);
                                ui.add_space(4.0);
                            }
                            ui.horizontal(|ui| {
                                if ui.button(strings::PROFILE_CANCEL).clicked() {
                                    answer = Some(Answer::Cancel);
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let save = if form.editing.is_some() {
                                            strings::PROFILE_SAVE
                                        } else {
                                            strings::PROFILE_CREATE
                                        };
                                        if ui.add_enabled(ready, egui::Button::new(save)).clicked()
                                        {
                                            let ssh = match form.kind {
                                                Kind::Ssh => Some(Ssh {
                                                    host: form.host.trim().to_string(),
                                                    user: form.user.trim().to_string(),
                                                    port: port.unwrap_or(22),
                                                    hops: form
                                                        .hops
                                                        .split(',')
                                                        .map(str::trim)
                                                        .filter(|hop| !hop.is_empty())
                                                        .map(str::to_string)
                                                        .collect(),
                                                    key: match form.key.trim() {
                                                        "" => None,
                                                        key => Some(key.to_string()),
                                                    },
                                                }),
                                                Kind::Custom => None,
                                            };
                                            answer = Some(Answer::Save {
                                                editing: form.editing,
                                                profile: Profile {
                                                    name: named.to_string(),
                                                    command: if ssh.is_some() {
                                                        String::new()
                                                    } else {
                                                        form.command.trim().to_string()
                                                    },
                                                    ssh,
                                                    icon: form.icon.trim().to_string(),
                                                    colour: form.colour,
                                                },
                                            });
                                        }
                                    },
                                );
                            });
                        });
                });
            });
        if answer.is_some() {
            self.form = None;
        }
        answer
    }
}

/// A field's name, in the size the rest of the popup uses.
fn label(theme: &Theme, text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .size(13.0)
        .color(colour(theme.ui.text_muted))
}

/// One labelled text field with a gap under it.
fn field(ui: &mut egui::Ui, theme: &Theme, label_text: &str, value: &mut String, focus: bool) {
    ui.label(label(theme, label_text));
    let response = ui.add_sized(
        Vec2::new(WIDTH, FIELD),
        egui::TextEdit::singleline(value).hint_text(label_text),
    );
    if focus {
        response.request_focus();
    }
    ui.add_space(4.0);
}

/// The curated icon grid. A press takes that icon and folds the grid away.
fn icons(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let mut chosen = None;
    egui::Grid::new("profile-icons")
        .num_columns(ICON_COLUMNS)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            for (index, icon) in Icon::CURATED.iter().enumerate() {
                let selected = form.icon == icon.name();
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::splat(ICON_TILE), Sense::click());
                let fill = if response.hovered() || selected {
                    theme.ui.surface
                } else {
                    theme.ui.bg
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(8), colour(fill));
                let tint = if selected {
                    theme.ui.accent
                } else {
                    theme.ui.text
                };
                ui.painter()
                    .extend(icon.shapes(rect.shrink(8.0), colour(tint)));
                if response.clicked() {
                    chosen = Some(icon.name().to_string());
                }
                if (index + 1) % ICON_COLUMNS == 0 {
                    ui.end_row();
                }
            }
        });
    if let Some(name) = chosen {
        form.icon = name;
        form.choose_icon = false;
    }
}

/// The chosen icon on the chosen colour, above the body: it stays in view while everything
/// under it scrolls, and it is the tile the profile will draw.
fn preview(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let icon = Icon::named(&form.icon).unwrap_or(Icon::FALLBACK);
    // A tile with no colour of its own takes the sidebar's default, `ui.surface_2`.
    let background = form.colour.unwrap_or(theme.ui.surface_2);
    let ink = match form.colour {
        Some(chosen) => colour(crate::theme::ink(chosen)),
        None => colour(theme.ui.text),
    };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), colour(background));
        // The edge keeps a tile the colour of the popup from vanishing into it.
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, colour(theme.ui.border)),
            egui::StrokeKind::Inside,
        );
        ui.painter().extend(icon.shapes(rect.shrink(9.0), ink));
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.add_space(2.0);
            ui.label(label(theme, strings::PROFILE_FORM_ICON));
            ui.label(
                egui::RichText::new(if form.icon.is_empty() {
                    icon.name().to_string()
                } else {
                    form.icon.clone()
                })
                .size(14.0),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let word = if form.choose_icon {
                strings::PROFILE_HIDE_ICONS
            } else {
                strings::PROFILE_CHOOSE_ICON
            };
            if ui
                .add_sized(Vec2::new(160.0, 30.0), egui::Button::new(word))
                .clicked()
            {
                form.choose_icon = !form.choose_icon;
            }
        });
    });
}

/// The tile colour: three sliders, one per channel, 0 to 255, and the colour they make.
fn channels(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let start = form.colour.unwrap_or(theme.ui.accent);
    let (mut r, mut g, mut b) = (start.r, start.g, start.b);
    let mut touched = false;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(FIELD), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), colour(start));
    });
    for (word, value) in [
        (strings::PROFILE_CHANNEL_RED, &mut r),
        (strings::PROFILE_CHANNEL_GREEN, &mut g),
        (strings::PROFILE_CHANNEL_BLUE, &mut b),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized(Vec2::new(18.0, FIELD), egui::Label::new(label(theme, word)));
            touched |= ui
                .add_sized(
                    Vec2::new(WIDTH - 40.0, FIELD),
                    egui::Slider::new(value, 0..=255).show_value(true),
                )
                .changed();
        });
    }
    if touched {
        form.colour = Some(Colour { r, g, b });
    }
}

/// The identity file: the path it holds, a press to choose one, and a press to clear it.
fn key(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    ui.label(label(theme, strings::PROFILE_FORM_KEY));
    ui.horizontal(|ui| {
        let empty = form.key.trim().is_empty();
        ui.add_sized(
            Vec2::new(WIDTH - 240.0, FIELD),
            egui::Label::new(
                egui::RichText::new(if empty {
                    strings::PROFILE_FORM_KEY_HINT.to_string()
                } else {
                    form.key.clone()
                })
                .size(13.0)
                .color(if empty {
                    colour(theme.ui.text_muted)
                } else {
                    colour(theme.ui.text)
                }),
            ),
        );
        if ui
            .add_sized(
                Vec2::new(130.0, FIELD),
                egui::Button::new(strings::PROFILE_PICK_FILE),
            )
            .clicked()
        {
            form.browse = form
                .browse
                .take()
                .or_else(|| Some(ssh_config::key_directory()));
        }
        if !empty
            && ui
                .add_sized(
                    Vec2::new(80.0, FIELD),
                    egui::Button::new(strings::PROFILE_KEY_CLEAR),
                )
                .clicked()
        {
            form.key.clear();
        }
    });
    if let Some(dir) = form.browse.clone() {
        browser(ui, theme, form, dir);
    }
    ui.add_space(4.0);
}

/// The files of one directory, for the identity file: a folder opens, a file is taken.
fn browser(ui: &mut egui::Ui, theme: &Theme, form: &mut Form, dir: PathBuf) {
    let current = form.key.clone();
    let mut open = None;
    let mut picked = None;
    let mut up = None;
    let mut stop = false;
    egui::Frame::NONE
        .fill(colour(theme.ui.surface))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(WIDTH);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tilde(&dir))
                        .size(12.0)
                        .color(colour(theme.ui.text_muted)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(strings::PROFILE_CANCEL).clicked() {
                        stop = true;
                    }
                    if ui.button(strings::PROFILE_FOLDER_UP).clicked() {
                        up = dir.parent().map(Path::to_path_buf);
                    }
                });
            });
            egui::ScrollArea::vertical()
                .max_height(150.0)
                .show(ui, |ui| {
                    for (path, name, is_dir) in entries(&dir) {
                        let chosen = !is_dir && path.to_string_lossy() == current;
                        if ui.selectable_label(chosen, name).clicked() {
                            if is_dir {
                                open = Some(path);
                            } else {
                                picked = Some(path);
                            }
                        }
                    }
                });
        });
    if stop {
        form.browse = None;
    } else if let Some(path) = picked {
        form.key = tilde(&path);
        form.browse = None;
    } else if let Some(next) = up.or(open) {
        form.browse = Some(next);
    }
}

/// One directory's entries: folders first, then files, each by name.
fn entries(dir: &Path) -> Vec<(PathBuf, String, bool)> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<(PathBuf, String, bool)> = read
        .filter_map(Result::ok)
        .map(|entry| {
            let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
            let name = entry.file_name().to_string_lossy().to_string();
            let name = if is_dir { format!("{name}/") } else { name };
            (entry.path(), name, is_dir)
        })
        .collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
    out
}

/// A path as the popup shows it: the home directory is `~`.
fn tilde(path: &Path) -> String {
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        if let Ok(rest) = path.strip_prefix(&home) {
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

/// The import list from `~/.ssh/config`: a press fills the host fields, and a second
/// press folds the list away again.
fn import(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let shown = form.hosts.is_some();
    let word = if shown {
        strings::PROFILE_IMPORT_HIDE
    } else {
        strings::PROFILE_IMPORT_SSH
    };
    if ui.button(word).clicked() {
        form.hosts = if shown {
            None
        } else {
            Some(ssh_config::hosts())
        };
    }
    if !form.hosts.as_ref().is_some_and(|hosts| !hosts.is_empty()) {
        if let Some(hosts) = &form.hosts {
            if hosts.is_empty() {
                ui.colored_label(colour(theme.ui.text_muted), strings::PROFILE_IMPORT_NONE);
            }
        }
        return;
    }
    let Some(hosts) = &form.hosts else {
        return;
    };
    let mut picked = None;
    egui::ScrollArea::vertical()
        .max_height(140.0)
        .show(ui, |ui| {
            for host in hosts {
                let label = if host.host == host.name {
                    host.name.clone()
                } else {
                    format!("{} ({})", host.name, host.host)
                };
                if ui.selectable_label(false, label).clicked() {
                    picked = Some(host.clone());
                }
            }
        });
    if let Some(host) = picked {
        if form.name.trim().is_empty() {
            form.name = host.name;
        }
        form.host = host.host;
        form.user = host.user;
        form.port = host.port.to_string();
        form.hops = host.hops.join(", ");
        form.hosts = None;
    }
}

fn colour(colour: Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
