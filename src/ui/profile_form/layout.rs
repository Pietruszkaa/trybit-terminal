//! The profile popup's form body and footer: field rows, SSH rows, look overrides,
//! validation and the Save/Cancel buttons.
//!
//! The popup is a small form, not a list of full-width fields: short fields share a row,
//! sections have one heading, and every control has the width its content needs.

use egui::{Align, Layout};

use crate::config::{Profile, FONT_SIZE};
use crate::theme::Theme;
use crate::ui::controls::{button, choice, paint};
use crate::ui::material::roles::Roles;
use crate::ui::material::type_scale;
use crate::ui::strings;

use super::commit;
use super::credentials;
use super::widgets::{colour_picker, field, field_width, label};
use super::{Answer, Form, COL, WIDTH};

pub(super) fn body(
    ui: &mut egui::Ui,
    theme: &Theme,
    form: &mut Form,
    profiles: &[Profile],
    families: &[String],
    answer: &mut Option<Answer>,
) {
    let roles = Roles::of(theme);
    // Older command profiles are not edited as commands any more: they are offered as a
    // snippet, which is where a command belongs now.
    if form.legacy {
        ui.label(
            egui::RichText::new(strings::PROFILE_LEGACY_COMMAND)
                .font(type_scale::Style::BodySmall.font())
                .color(paint::colour(roles.on_surface_variant)),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(&form.command)
                .font(type_scale::Style::BodyMedium.font())
                .color(paint::colour(roles.on_surface)),
        );
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if button::Button::new(strings::PROFILE_CANCEL)
                .kind(button::Kind::Text)
                .show(ui, theme)
                .clicked()
            {
                *answer = Some(Answer::Cancel);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button::Button::new(strings::PROFILE_MIGRATE)
                    .show(ui, theme)
                    .clicked()
                {
                    *answer = Some(Answer::Migrate {
                        index: form.editing.unwrap_or(0),
                        snippet: Box::new(commit::migrate(form)),
                    });
                }
            });
        });
        return;
    }

    // Connection: the profile's name, then where the SSH session goes. Short fields share
    // a row so no box is longer than the text it holds.
    let focus = !form.focused;
    let name = 220.0;
    heading(ui, theme, strings::PROFILE_FORM_CONNECTION);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = COL;
        field_width(
            ui,
            theme,
            strings::PROFILE_FORM_NAME,
            &mut form.name,
            focus,
            name,
        );
        field_width(
            ui,
            theme,
            strings::PROFILE_FORM_HOST,
            &mut form.host,
            false,
            WIDTH - name - COL,
        );
    });
    form.focused = true;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = COL;
        field_width(
            ui,
            theme,
            strings::PROFILE_FORM_USER,
            &mut form.user,
            false,
            180.0,
        );
        field_width(
            ui,
            theme,
            strings::PROFILE_FORM_PORT,
            &mut form.port,
            false,
            96.0,
        );
    });
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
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
                .font(type_scale::Style::BodySmall.font())
                .color(paint::colour(roles.on_surface_variant)),
        );
    });
    ui.add_space(8.0);
    credentials::import(ui, theme, form);
    if let Some(hosts) = form.import_all.take() {
        *answer = Some(Answer::Import(commit::profiles_from_hosts(
            &hosts, profiles,
        )));
        return;
    }

    ui.add_space(8.0);
    heading(ui, theme, strings::PROFILE_FORM_CREDENTIALS);
    // A path is chosen, never typed: a typed one is a path with a typo that only shows at
    // connect time.
    credentials::key(ui, theme, form);
    credentials::password(ui, theme, form);

    ui.add_space(8.0);
    heading(ui, theme, strings::PROFILE_FORM_COLOUR);
    colour_picker(ui, theme, form);

    ui.add_space(8.0);
    heading(ui, theme, strings::PROFILE_FORM_LOOK);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = COL;
        look_theme(ui, theme, &mut form.theme, 160.0);
        look_font(ui, theme, &mut form.font_family, families, 236.0);
        look_size(ui, theme, &mut form.font_size, 120.0);
    });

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
        ui.colored_label(paint::colour(roles.error), word);
        ui.add_space(4.0);
    }
    if let Some(err) = &form.error {
        ui.colored_label(paint::colour(roles.error), err);
        ui.add_space(4.0);
    }
    ui.horizontal(|ui| {
        if button::Button::new(strings::PROFILE_CANCEL)
            .kind(button::Kind::Text)
            .show(ui, theme)
            .clicked()
        {
            *answer = Some(Answer::Cancel);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let save = if form.editing.is_some() {
                strings::PROFILE_SAVE
            } else {
                strings::PROFILE_CREATE
            };
            if button::Button::new(save)
                .enabled(ready)
                .show(ui, theme)
                .clicked()
            {
                match commit::commit(form, &named, port, size.flatten()) {
                    Ok(profile) => {
                        *answer = Some(Answer::Save {
                            editing: form.editing,
                            profile: Box::new(profile),
                        });
                    }
                    Err(message) => {
                        *answer = Some(Answer::Error(message.clone()));
                        form.error = Some(message);
                    }
                }
            }
        });
    });
}

/// One section's heading inside the popup.
fn heading(ui: &mut egui::Ui, theme: &Theme, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(type_scale::Style::LabelLarge.font())
            .color(paint::colour(Roles::of(theme).on_surface)),
    );
}

/// The look overrides as dropdowns, so no theme name or family is typed by hand. The
/// first entry of each list inherits the global setting.
fn look_theme(ui: &mut egui::Ui, theme: &Theme, current: &mut String, width: f32) {
    let names = Theme::names();
    let mut options = vec![strings::PROFILE_FORM_INHERIT];
    for name in &names {
        options.push(Theme::label(name));
    }
    let selected = if current.trim().is_empty() {
        0
    } else {
        names
            .iter()
            .position(|name| *name == current.as_str())
            .map_or(0, |index| index + 1)
    };
    let mut picked = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.set_width(width);
        ui.label(label(theme, strings::PROFILE_FORM_THEME));
        picked = choice::select(ui, theme, "profile-theme", width, &options, selected, true);
    });
    if let Some(index) = picked {
        match names.get(index.wrapping_sub(1)) {
            Some(name) if index > 0 => *current = (*name).to_string(),
            _ => current.clear(),
        }
    }
}

fn look_font(
    ui: &mut egui::Ui,
    theme: &Theme,
    current: &mut String,
    families: &[String],
    width: f32,
) {
    let mut options = vec![strings::PROFILE_FORM_INHERIT];
    options.extend(families.iter().map(String::as_str));
    let selected = if current.trim().is_empty() {
        0
    } else {
        families
            .iter()
            .position(|family| family == current)
            .map_or(0, |index| index + 1)
    };
    let mut picked = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.set_width(width);
        ui.label(label(theme, strings::PROFILE_FORM_FONT));
        picked = choice::select(ui, theme, "profile-font", width, &options, selected, true);
    });
    if let Some(index) = picked {
        match families.get(index.wrapping_sub(1)) {
            Some(family) if index > 0 => *current = family.clone(),
            _ => current.clear(),
        }
    }
}

fn look_size(ui: &mut egui::Ui, theme: &Theme, current: &mut String, width: f32) {
    let sizes: Vec<String> = (6..=48).map(|size| size.to_string()).collect();
    let mut options = vec![strings::PROFILE_FORM_INHERIT];
    options.extend(sizes.iter().map(String::as_str));
    let selected = if current.trim().is_empty() {
        0
    } else {
        sizes
            .iter()
            .position(|size| size == current.trim())
            .map_or(0, |index| index + 1)
    };
    let mut picked = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.set_width(width);
        ui.label(label(theme, strings::PROFILE_FORM_FONT_SIZE));
        picked = choice::select(ui, theme, "profile-size", width, &options, selected, true);
    });
    if let Some(index) = picked {
        match sizes.get(index.wrapping_sub(1)) {
            Some(size) if index > 0 => *current = size.clone(),
            _ => current.clear(),
        }
    }
}
