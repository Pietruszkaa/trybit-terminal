//! Credential rows of the profile popup: identity file chooser, password with the
//! pending Forget state, and the `~/.ssh/config` host import.

use std::path::{Path, PathBuf};

use egui::{Align, Layout, Vec2};

use crate::ssh_config;
use crate::theme::Theme;
use crate::ui::strings;

use super::widgets::{colour, label};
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

/// The identity file: the path it holds, a press to choose one, and a press to clear it.
pub(super) fn key(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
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

/// The password field for an SSH profile. The typed value is masked, saved only in the
/// system keyring on Save, and never put in the profile or the config file.
pub(super) fn password(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    ui.label(label(theme, strings::PROFILE_FORM_PASSWORD));
    let hint = form.password_hint();
    ui.horizontal(|ui| {
        ui.add_sized(
            Vec2::new(WIDTH - 110.0, FIELD),
            egui::TextEdit::singleline(&mut form.password)
                .password(true)
                .hint_text(hint),
        );
        if form.credential.is_some()
            && ui
                .add_sized(
                    Vec2::new(90.0, FIELD),
                    egui::Button::new(strings::PROFILE_FORM_FORGET),
                )
                .clicked()
        {
            form.forget();
        }
    });
    if let Some((caption, entry)) = form.password_note() {
        ui.label(
            egui::RichText::new(format!("{caption}: {entry}"))
                .size(12.0)
                .color(colour(theme.ui.text_muted)),
        );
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
pub(super) fn import(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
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
    if ui.button(strings::PROFILE_IMPORT_ALL).clicked() {
        form.import_all = Some(hosts.clone());
        return;
    }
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
        form.key = host.key.unwrap_or_default();
        form.hosts = None;
    }
}
