//! The profile popup's form body and footer: field rows, SSH rows, look overrides,
//! validation and the Save/Cancel buttons.

use egui::{Align, Layout, Vec2};

use crate::config::{Profile, FONT_SIZE};
use crate::theme::Theme;
use crate::ui::strings;

use super::commit;
use super::credentials;
use super::widgets::{colour, colour_picker, field, field_width, label};
use super::{Answer, Form, FIELD, GAP, WIDTH};

pub(super) fn body(
    ui: &mut egui::Ui,
    theme: &Theme,
    form: &mut Form,
    profiles: &[Profile],
    families: &[String],
    answer: &mut Option<Answer>,
) {
    // Older command profiles are not edited as commands any more: they are offered as a
    // snippet, which is where a command belongs now.
    if form.legacy {
        ui.label(
            egui::RichText::new(strings::PROFILE_LEGACY_COMMAND)
                .size(13.0)
                .color(colour(theme.ui.text_muted)),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(&form.command)
                .size(13.0)
                .color(colour(theme.ui.text)),
        );
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button(strings::PROFILE_CANCEL).clicked() {
                *answer = Some(Answer::Cancel);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(strings::PROFILE_MIGRATE).clicked() {
                    *answer = Some(Answer::Migrate {
                        index: form.editing.unwrap_or(0),
                        snippet: Box::new(commit::migrate(form)),
                    });
                }
            });
        });
        return;
    }

    let focus = !form.focused;
    field(ui, theme, strings::PROFILE_FORM_NAME, &mut form.name, focus);
    form.focused = true;

    field(ui, theme, strings::PROFILE_FORM_HOST, &mut form.host, false);
    ui.horizontal(|ui| {
        // The user and the port share one row: they are short, and the popup is a form,
        // not a list.
        let port = 90.0;
        let user = WIDTH - port - GAP;
        ui.vertical(|ui| {
            ui.set_width(user);
            field_width(
                ui,
                theme,
                strings::PROFILE_FORM_USER,
                &mut form.user,
                false,
                user,
            );
        });
        ui.vertical(|ui| {
            ui.set_width(port);
            ui.label(label(theme, strings::PROFILE_FORM_PORT));
            ui.add_sized(
                Vec2::new(port, FIELD),
                egui::TextEdit::singleline(&mut form.port).hint_text("22"),
            );
            ui.add_space(GAP);
        });
    });
    field(ui, theme, strings::PROFILE_FORM_HOPS, &mut form.hops, false);
    let names: Vec<&str> = profiles
        .iter()
        .filter(|profile| profile.ssh.is_some())
        .map(|profile| profile.name.as_str())
        .collect();
    let hint = if names.is_empty() {
        strings::PROFILE_FORM_HOPS_HINT.to_string()
    } else {
        format!("{} {}", strings::PROFILE_FORM_HOPS_HINT, names.join(", "))
    };
    ui.label(
        egui::RichText::new(hint)
            .size(12.0)
            .color(colour(theme.ui.text_muted)),
    );
    ui.add_space(6.0);
    credentials::import(ui, theme, form);
    if let Some(hosts) = form.import_all.take() {
        *answer = Some(Answer::Import(commit::profiles_from_hosts(
            &hosts, profiles,
        )));
        return;
    }

    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(strings::PROFILE_FORM_CREDENTIALS)
            .size(15.0)
            .strong(),
    );
    // A path is chosen, never typed: a typed one is a path with a typo that only shows at
    // connect time.
    credentials::key(ui, theme, form);
    credentials::password(ui, theme, form);

    ui.add_space(10.0);
    ui.label(
        egui::RichText::new(strings::PROFILE_FORM_COLOUR)
            .size(15.0)
            .strong(),
    );
    ui.add_space(4.0);
    colour_picker(ui, theme, form);

    ui.add_space(10.0);
    ui.label(
        egui::RichText::new(strings::PROFILE_FORM_LOOK)
            .size(15.0)
            .strong(),
    );
    look_theme(ui, theme, &mut form.theme);
    look_font(ui, theme, &mut form.font_family, families);
    look_size(ui, theme, &mut form.font_size);

    ui.add_space(10.0);
    let named = form.name.trim().to_string();
    // A name is the profile's id, so two profiles cannot share one.
    let taken = profiles
        .iter()
        .enumerate()
        .any(|(index, profile)| profile.name == named && Some(index) != form.editing);
    let port = form.port.trim().parse::<u16>().ok();
    let size_text = form.font_size.trim();
    let size = if size_text.is_empty() {
        Some(None)
    } else {
        size_text
            .parse::<f32>()
            .ok()
            .filter(|size| FONT_SIZE.contains(size))
            .map(Some)
    };
    let ready = !named.is_empty()
        && !taken
        && !form.host.trim().is_empty()
        && port.is_some()
        && port != Some(0)
        && size.is_some();
    if !ready {
        let word = if taken {
            strings::PROFILE_NAME_TAKEN
        } else if form.host.trim().is_empty() {
            strings::PROFILE_NO_HOST
        } else if port == Some(0) || port.is_none() {
            strings::PROFILE_BAD_PORT
        } else if size.is_none() {
            strings::PROFILE_BAD_FONT_SIZE
        } else {
            strings::PROFILE_NO_NAME
        };
        ui.colored_label(colour(theme.ui.danger), word);
        ui.add_space(4.0);
    }
    if let Some(err) = &form.error {
        ui.colored_label(colour(theme.ui.danger), err);
        ui.add_space(4.0);
    }
    ui.horizontal(|ui| {
        if ui.button(strings::PROFILE_CANCEL).clicked() {
            *answer = Some(Answer::Cancel);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let save = if form.editing.is_some() {
                strings::PROFILE_SAVE
            } else {
                strings::PROFILE_CREATE
            };
            if ui.add_enabled(ready, egui::Button::new(save)).clicked() {
                match commit::commit(form, &named, port, size.flatten()) {
                    Ok(profile) => {
                        *answer = Some(Answer::Save {
                            editing: form.editing,
                            profile: Box::new(profile),
                        });
                    }
                    Err(message) => form.error = Some(message),
                }
            }
        });
    });
}

/// The look overrides as dropdowns, so no theme name or family is typed by hand. The
/// first entry of each list inherits the global setting.
fn look_theme(ui: &mut egui::Ui, theme: &Theme, current: &mut String) {
    ui.label(label(theme, strings::PROFILE_FORM_THEME));
    let selected = if current.trim().is_empty() {
        strings::PROFILE_FORM_INHERIT.to_string()
    } else {
        Theme::label(current).to_string()
    };
    egui::ComboBox::from_id_salt("profile-theme")
        .width(WIDTH)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.trim().is_empty(), strings::PROFILE_FORM_INHERIT)
                .clicked()
            {
                current.clear();
            }
            let names = Theme::names();
            for name in &names {
                if ui
                    .selectable_label(current.as_str() == *name, Theme::label(name))
                    .clicked()
                {
                    *current = (*name).to_string();
                }
            }
            if !current.trim().is_empty() && !names.contains(&current.as_str()) {
                let _ = ui.selectable_label(true, current.as_str());
            }
        });
    ui.add_space(GAP);
}

fn look_font(ui: &mut egui::Ui, theme: &Theme, current: &mut String, families: &[String]) {
    ui.label(label(theme, strings::PROFILE_FORM_FONT));
    let selected = if current.trim().is_empty() {
        strings::PROFILE_FORM_INHERIT.to_string()
    } else {
        current.clone()
    };
    egui::ComboBox::from_id_salt("profile-font")
        .width(WIDTH)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.trim().is_empty(), strings::PROFILE_FORM_INHERIT)
                .clicked()
            {
                current.clear();
            }
            let mut seen = false;
            for family in families {
                let chosen = current.as_str() == family.as_str();
                seen |= chosen;
                if ui.selectable_label(chosen, family).clicked() {
                    *current = family.clone();
                }
            }
            if !current.trim().is_empty() && !seen {
                let _ = ui.selectable_label(true, current.as_str());
            }
        });
    ui.add_space(GAP);
}

fn look_size(ui: &mut egui::Ui, theme: &Theme, current: &mut String) {
    ui.label(label(theme, strings::PROFILE_FORM_FONT_SIZE));
    let selected = if current.trim().is_empty() {
        strings::PROFILE_FORM_INHERIT.to_string()
    } else {
        current.clone()
    };
    egui::ComboBox::from_id_salt("profile-size")
        .width(WIDTH)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.trim().is_empty(), strings::PROFILE_FORM_INHERIT)
                .clicked()
            {
                current.clear();
            }
            let mut seen = false;
            for size in 6..=48 {
                let text = size.to_string();
                let chosen = current.trim() == text;
                seen |= chosen;
                if ui.selectable_label(chosen, &text).clicked() {
                    *current = text;
                }
            }
            if !current.trim().is_empty() && !seen {
                let _ = ui.selectable_label(true, current.as_str());
            }
        });
    ui.add_space(GAP);
}
