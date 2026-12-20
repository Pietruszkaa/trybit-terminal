//! Credential rows of the profile popup: identity file chooser, password with the
//! pending Forget state, and the `~/.ssh/config` host import.

use std::path::{Path, PathBuf};

use egui::{Align, Align2, Layout, Margin, Sense, Stroke, Vec2};

use crate::ssh_config;
use crate::theme::Theme;
use crate::ui::controls::row::{ink, paint_row};
use crate::ui::controls::{button, field as text, paint};
use crate::ui::material::roles::Roles;
use crate::ui::material::{shape, type_scale};
use crate::ui::strings;

use super::widgets::label;
use super::{Form, FIELD, WIDTH};

impl Form {
    /// Marks the saved entry for removal on Save. The keyring entry stays in place until
    /// then, so Cancel can keep both the entry and the profile reference.
    pub(super) fn forget(&mut self) {
        self.forgotten = self.credential.take();
        self.password.clear();
        self.error = None;
    }

    /// The password row's hint, matching the real keyring state: saved, pending removal,
    /// or empty.
    pub(super) fn password_hint(&self) -> &'static str {
        if self.credential.is_some() {
            strings::PROFILE_FORM_PASSWORD_SAVED
        } else if self.forgotten.is_some() {
            strings::PROFILE_FORM_PASSWORD_PENDING
        } else {
            strings::PROFILE_FORM_PASSWORD_HINT
        }
    }

    /// The note under the password row: the live entry, or the entry waiting for Save to
    /// remove it.
    pub(super) fn password_note(&self) -> Option<(&'static str, &str)> {
        if let Some(entry) = self.credential.as_deref() {
            Some((strings::PROFILE_FORM_CREDENTIALS, entry))
        } else {
            self.forgotten
                .as_deref()
                .map(|entry| (strings::PROFILE_FORM_CREDENTIALS_PENDING, entry))
        }
    }
}

/// The identity file: the path it holds in a box like a field, a press to choose one,
/// and a press to clear it.
pub(super) fn key(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let roles = Roles::of(theme);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(label(theme, strings::PROFILE_FORM_KEY));
        ui.horizontal(|ui| {
            let empty = form.key.trim().is_empty();
            let boxed = WIDTH - 236.0;
            egui::Frame::NONE
                .fill(paint::colour(roles.surface_container))
                .stroke(Stroke::new(1.0_f32, paint::colour(roles.outline)))
                .corner_radius(shape::radius(shape::SMALL))
                .inner_margin(Margin::symmetric(8, 0))
                .show(ui, |ui| {
                    ui.set_width(boxed - 16.0);
                    ui.set_height(FIELD);
                    ui.centered_and_justified(|ui| {
                        let word = if empty {
                            strings::PROFILE_FORM_KEY_HINT.to_string()
                        } else {
                            form.key.clone()
                        };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(word)
                                    .font(type_scale::Style::BodyMedium.font())
                                    .color(paint::colour(if empty {
                                        roles.on_surface_variant
                                    } else {
                                        roles.on_surface
                                    })),
                            )
                            .truncate(),
                        );
                    });
                });
            if button::Button::new(strings::PROFILE_PICK_FILE)
                .kind(button::Kind::Outlined)
                .show(ui, theme)
                .clicked()
            {
                form.browse = form
                    .browse
                    .take()
                    .or_else(|| Some(ssh_config::key_directory()));
            }
            if !empty
                && button::Button::new(strings::PROFILE_KEY_CLEAR)
                    .kind(button::Kind::Text)
                    .show(ui, theme)
                    .clicked()
            {
                form.key.clear();
            }
        });
    });
    if let Some(dir) = form.browse.clone() {
        browser(ui, theme, form, dir);
    }
}

/// The password field for an SSH profile. The typed value is masked, saved only in the
/// system keyring on Save, and never put in the profile or the config file.
pub(super) fn password(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let roles = Roles::of(theme);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(label(theme, strings::PROFILE_FORM_PASSWORD));
        let hint = form.password_hint();
        ui.horizontal(|ui| {
            text::password_field(
                ui,
                theme,
                WIDTH - 110.0,
                FIELD,
                &mut form.password,
                hint,
                true,
            );
            if form.credential.is_some()
                && button::Button::new(strings::PROFILE_FORM_FORGET)
                    .kind(button::Kind::Text)
                    .show(ui, theme)
                    .clicked()
            {
                form.forget();
            }
        });
        if let Some((caption, entry)) = form.password_note() {
            ui.label(
                egui::RichText::new(format!("{caption}: {entry}"))
                    .font(type_scale::Style::BodySmall.font())
                    .color(paint::colour(roles.on_surface_variant)),
            );
        }
    });
}

/// The files of one directory, for the identity file: a folder opens, a file is taken.
fn browser(ui: &mut egui::Ui, theme: &Theme, form: &mut Form, dir: PathBuf) {
    let roles = Roles::of(theme);
    let current = form.key.clone();
    let mut open = None;
    let mut picked = None;
    let mut up = None;
    let mut stop = false;
    egui::Frame::NONE
        .fill(paint::colour(roles.surface_container))
        .stroke(Stroke::new(1.0_f32, paint::colour(roles.outline)))
        .corner_radius(shape::radius(shape::SMALL))
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            // The frame's inner margin takes 6 points on each side: keep the list inside
            // the box instead of pushing past the popup's edge.
            ui.set_width(WIDTH - 12.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tilde(&dir))
                        .font(type_scale::Style::BodySmall.font())
                        .color(paint::colour(roles.on_surface_variant)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button::Button::new(strings::PROFILE_CANCEL)
                        .kind(button::Kind::Text)
                        .show(ui, theme)
                        .clicked()
                    {
                        stop = true;
                    }
                    if button::Button::new(strings::PROFILE_FOLDER_UP)
                        .kind(button::Kind::Text)
                        .show(ui, theme)
                        .clicked()
                    {
                        up = dir.parent().map(Path::to_path_buf);
                    }
                });
            });
            egui::ScrollArea::vertical()
                .max_height(150.0)
                .show(ui, |ui| {
                    for (path, name, is_dir) in entries(&dir) {
                        let chosen = !is_dir && path.to_string_lossy() == current;
                        if choice_row(ui, theme, &name, chosen) {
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

/// One row of a list of choices: a hover fill, a selected fill, and a click answer.
fn choice_row(ui: &mut egui::Ui, theme: &Theme, word: &str, chosen: bool) -> bool {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    let response = paint::hand(response, true);
    if response.hovered() || chosen {
        paint_row(ui.painter(), theme, rect, chosen, response.hovered());
    }
    let tint = ink(theme, chosen);
    ui.painter().text(
        rect.left_center() + Vec2::new(8.0, 0.0),
        Align2::LEFT_CENTER,
        word,
        type_scale::Style::BodyMedium.font(),
        paint::colour(tint),
    );
    response.clicked()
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
pub(super) fn import(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let shown = form.hosts.is_some();
    let word = if shown {
        strings::PROFILE_IMPORT_HIDE
    } else {
        strings::PROFILE_IMPORT_SSH
    };
    if button::Button::new(word)
        .kind(button::Kind::Outlined)
        .show(ui, theme)
        .clicked()
    {
        form.hosts = if shown {
            None
        } else {
            Some(ssh_config::hosts())
        };
    }
    if !form.hosts.as_ref().is_some_and(|hosts| !hosts.is_empty()) {
        if let Some(hosts) = &form.hosts {
            if hosts.is_empty() {
                ui.colored_label(
                    paint::colour(Roles::of(theme).on_surface_variant),
                    strings::PROFILE_IMPORT_NONE,
                );
            }
        }
        return;
    }
    let Some(hosts) = &form.hosts else {
        return;
    };
    if button::Button::new(strings::PROFILE_IMPORT_ALL)
        .show(ui, theme)
        .clicked()
    {
        form.import_all = Some(hosts.clone());
        return;
    }
    let mut picked = None;
    let roles = Roles::of(theme);
    egui::Frame::NONE
        .fill(paint::colour(roles.surface_container))
        .stroke(Stroke::new(1.0_f32, paint::colour(roles.outline)))
        .corner_radius(shape::radius(shape::SMALL))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.set_width(WIDTH - 8.0);
            egui::ScrollArea::vertical()
                .max_height(140.0)
                .show(ui, |ui| {
                    for host in hosts {
                        let label = if host.host == host.name {
                            host.name.clone()
                        } else {
                            format!("{} ({})", host.name, host.host)
                        };
                        if choice_row(ui, theme, &label, false) {
                            picked = Some(host.clone());
                        }
                    }
                });
        });
    if let Some(host) = picked {
        if form.name.trim().is_empty() {
            form.name = host.name;
        }
        form.host = host.host;
        form.user = host.user;
        form.port = host.port.to_string();
        form.hops = host.hops.join(", ");
        form.key = host.key.unwrap_or_default();
        form.hosts = None;
    }
}
