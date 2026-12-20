//! The settings panel and the profile popup: one frame of each, drawn in a real egui
//! context, so the layout runs even though no window is open.

use egui::{pos2, vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use trybit_terminal::config::{Config, Profile, Ssh};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::profile_form;
use trybit_terminal::ui::settings;

fn context() -> Context {
    trybit_terminal::ui::shell::context("")
}

fn input() -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        ..Default::default()
    }
}

#[test]
fn the_settings_panel_draws_its_rows() {
    let ctx = context();
    let mut state = settings::State::default();
    assert!(!state.is_open());
    state.open();
    let config = Config::default();
    // The first frame lays the panel out; the second reads it back. Neither is a press, so
    // neither answers a change.
    for _ in 0..2 {
        let mut change = None;
        let _ = ctx.run(input(), |ctx| {
            change = state.show(ctx, &Theme::default(), &config, &[], Rect::NOTHING);
        });
        assert!(change.is_none(), "no press, no change");
    }
    state.close();
    assert!(!state.is_open());
}

#[test]
fn the_open_panel_covers_the_grid_it_is_drawn_across() {
    let ctx = context();
    let mut state = settings::State::default();
    let config = Config::default();
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0));
    assert!(
        !state.covers(pos2(950.0, 300.0), screen),
        "a shut panel covers nothing"
    );
    state.open();
    for _ in 0..2 {
        let _ = ctx.run(input(), |ctx| {
            state.show(ctx, &Theme::default(), &config, &[], Rect::NOTHING);
        });
    }
    assert!(
        state.covers(pos2(950.0, 300.0), screen),
        "the panel's width at the right edge is the panel's"
    );
    assert!(
        !state.covers(pos2(100.0, 300.0), screen),
        "the grid on the left is still the terminal's"
    );
}

#[test]
fn the_profile_popup_draws_a_new_profile_and_an_old_one() {
    let ctx = context();
    let mut state = profile_form::State::default();
    state.open_new();
    assert!(state.is_open());
    for _ in 0..2 {
        let mut answer = None;
        let _ = ctx.run(input(), |ctx| {
            answer = state.show(ctx, &Theme::default(), &[], &[]);
        });
        assert!(answer.is_none(), "nothing typed, nothing saved");
    }
    let profile = Profile {
        name: "build".to_string(),
        command: "cargo watch".to_string(),
        ssh: None,
        icon: "git-branch".to_string(),
        colour: None,
        look: Default::default(),
    };
    state.open_edit(0, &profile);
    let _ = ctx.run(input(), |ctx| {
        state.show(ctx, &Theme::default(), &[], &[]);
    });
    assert!(state.is_open(), "an edit opens the same popup");
    state.close();
    assert!(!state.is_open());
}

/// The horizontal extent of everything the popup drew, after two layout frames.
fn popup_width(state: &mut profile_form::State, profiles: &[Profile]) -> (f32, f32) {
    let ctx = context();
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    for _ in 0..2 {
        let output = ctx.run(input(), |ctx| {
            let _ = state.show(ctx, &Theme::default(), profiles, &[]);
        });
        left = f32::INFINITY;
        right = f32::NEG_INFINITY;
        for clipped in &output.shapes {
            let rect = clipped.shape.visual_bounding_rect();
            if rect.is_finite() && rect.is_positive() {
                left = left.min(rect.min.x);
                right = right.max(rect.max.x);
            }
        }
    }
    (left, right)
}

/// The SSH form used to draw its User field at full width beside Port, making the popup
/// wider than the new profile form. Every form has the same frame width.
#[test]
fn the_profile_popup_width_does_not_change_with_the_ssh_form() {
    let mut fresh = profile_form::State::default();
    fresh.open_new();
    let (fresh_left, fresh_right) = popup_width(&mut fresh, &[]);

    let profile = Profile {
        name: "box".to_string(),
        command: String::new(),
        ssh: Some(Ssh {
            host: "127.0.0.1".to_string(),
            user: "lester".to_string(),
            port: 22,
            hops: Vec::new(),
            key: None,
            password: None,
        }),
        icon: String::new(),
        colour: None,
        look: Default::default(),
    };
    let mut ssh = profile_form::State::default();
    ssh.open_edit(0, &profile);
    let (ssh_left, ssh_right) = popup_width(&mut ssh, &[profile]);

    assert!(
        (ssh_right - ssh_left - (fresh_right - fresh_left)).abs() < 1.0,
        "new form spans {fresh_left}..{fresh_right}, SSH form spans {ssh_left}..{ssh_right}"
    );
    assert!(
        (ssh_left - fresh_left).abs() < 1.0 && (ssh_right - fresh_right).abs() < 1.0,
        "both forms are centred on the same edges"
    );
}

/// Runs two frames of a new popup with the pointer over `at`, and answers whether egui
/// holds the pointer there. The shell hands a mouse press to egui while the pointer is over
/// an area, so a press the popup covers never reaches the terminal.
fn popup_hovered(ctx: &Context, at: Pos2) -> bool {
    let mut state = profile_form::State::default();
    state.open_new();
    for _ in 0..2 {
        let hover = RawInput {
            events: vec![Event::PointerMoved(at)],
            ..input()
        };
        let _ = ctx.run(hover, |ctx| {
            let _ = state.show(ctx, &Theme::default(), &[], &[]);
        });
    }
    ctx.wants_pointer_input()
}

/// The popup's frame is a place egui holds, so a press on it is the popup's and does not
/// reach the grid under it.
#[test]
fn the_popup_holds_the_pointer_on_its_own_frame() {
    // The popup is 540 wide with 20 of frame on each side, centred in a 960 wide window:
    // its left frame starts near 190, and the middle of the window is inside its height.
    let ctx = context();
    assert!(
        popup_hovered(&ctx, pos2(195.0, 320.0)),
        "the frame's padding holds the pointer"
    );
    let ctx = context();
    assert!(
        !popup_hovered(&ctx, pos2(20.0, 20.0)),
        "the grid at the window's corner is the terminal's"
    );
}

/// Runs one frame of the settings panel and answers the change and every word it drew
/// with the rectangle that word occupied.
fn draw_panel(
    ctx: &Context,
    state: &mut settings::State,
    config: &Config,
    events: Vec<Event>,
) -> (Option<settings::Change>, Vec<(String, Rect)>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        events,
        ..Default::default()
    };
    let mut change = None;
    let output = ctx.run(input, |ctx| {
        change = state.show(ctx, &Theme::default(), config, &[], Rect::NOTHING);
    });
    let words = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => Some((
                text.galley.text().to_string(),
                clipped.shape.visual_bounding_rect(),
            )),
            _ => None,
        })
        .collect();
    (change, words)
}

/// The middle of the drawn word `word`, or panic with what was drawn.
fn word_center(words: &[(String, Rect)], word: &str) -> Pos2 {
    words
        .iter()
        .find(|(text, _)| text == word)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| panic!("no word {word:?}: {words:?}"))
}

/// The back and forward buttons on the same row as the field word `value`.
fn row_arrows(words: &[(String, Rect)], value: &str) -> (Pos2, Pos2) {
    let y = word_center(words, value).y;
    let near = |word: &str| {
        words
            .iter()
            .filter(|(text, _)| text == word)
            .map(|(_, rect)| rect.center())
            .find(|at| (at.y - y).abs() < 10.0)
            .unwrap_or_else(|| panic!("no {word:?} on the row of {value:?}: {words:?}"))
    };
    (
        near(trybit_terminal::ui::strings::SETTINGS_BACK),
        near(trybit_terminal::ui::strings::SETTINGS_FORWARD),
    )
}

fn press(at: Pos2, down: bool) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        events: vec![
            Event::PointerMoved(at),
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: down,
                modifiers: Modifiers::default(),
            },
        ],
        ..Default::default()
    }
}

fn click_panel(
    ctx: &Context,
    state: &mut settings::State,
    config: &Config,
    at: Pos2,
) -> Option<settings::Change> {
    let mut change = None;
    for down in [true, false] {
        let input = press(at, down);
        let mut got = None;
        let _ = ctx.run(input, |ctx| {
            got = state.show(ctx, &Theme::default(), config, &[], Rect::NOTHING);
        });
        if got.is_some() {
            change = got;
        }
    }
    change
}

/// The numeric row keeps a draft only while its field is being edited. An arrow or the
/// slider must show the new value in the field on the next frame, never the old draft.
#[test]
fn a_numeric_row_commits_from_arrows_slider_and_typed_text() {
    let ctx = context();
    let mut state = settings::State::default();
    state.open();
    let mut config = Config::default();
    for _ in 0..20 {
        let _ = draw_panel(&ctx, &mut state, &config, Vec::new());
    }
    let (_, words) = draw_panel(&ctx, &mut state, &config, Vec::new());
    assert_eq!(config.font_size, 14.0);
    let (back, forward) = row_arrows(&words, "14");

    // Arrow: one step back gives 13, and the field shows 13 on the next frame.
    let change = click_panel(&ctx, &mut state, &config, back);
    let next = match change {
        Some(settings::Change::FontSize(size)) => size,
        other => panic!("the back arrow committed {other:?}"),
    };
    assert_eq!(next, 13.0);
    config.font_size = next;
    let (_, words) = draw_panel(&ctx, &mut state, &config, Vec::new());
    assert!(
        words.iter().any(|(text, _)| text == "13"),
        "the field shows the new value after an arrow: {words:?}"
    );
    assert!(
        !words.iter().any(|(text, _)| text == "14"),
        "the old value is gone after an arrow: {words:?}"
    );

    // Slider: a press between the two arrows moves the slider to another in-range value.
    let at = pos2((back.x + forward.x) / 2.0, back.y);
    let change = click_panel(&ctx, &mut state, &config, at);
    let next = match change {
        Some(settings::Change::FontSize(size)) => size,
        other => panic!("the slider committed {other:?}"),
    };
    assert!(
        (6.0..=48.0).contains(&next) && next != 13.0,
        "the slider moved the size: {next}"
    );
    config.font_size = next;
    let (_, words) = draw_panel(&ctx, &mut state, &config, Vec::new());
    let shown = format!("{next:.0}");
    assert!(
        words.iter().any(|(text, _)| text == &shown),
        "the field shows {shown} after the slider: {words:?}"
    );

    // Typed: press the field, select its text, type 20 and press Enter.
    let field = word_center(&words, &shown);
    for down in [true, false] {
        let input = press(field, down);
        let _ = ctx.run(input, |ctx| {
            let _ = state.show(ctx, &Theme::default(), &config, &[], Rect::NOTHING);
        });
    }
    let select_all = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        events: vec![Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL,
        }],
        ..Default::default()
    };
    let _ = ctx.run(select_all, |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &[], Rect::NOTHING);
    });
    let type_text = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        events: vec![Event::Text("20".to_string())],
        ..Default::default()
    };
    let _ = ctx.run(type_text, |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &[], Rect::NOTHING);
    });
    // A pause frame with no input must not drop the draft while the field has focus.
    let pause = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        ..Default::default()
    };
    let mut after_pause = None;
    let _ = ctx.run(pause, |ctx| {
        after_pause = state.show(ctx, &Theme::default(), &config, &[], Rect::NOTHING);
    });
    assert_eq!(after_pause, None, "a pause frame commits nothing");
    let (_, words) = draw_panel(&ctx, &mut state, &config, Vec::new());
    assert!(
        words.iter().any(|(text, _)| text == "20"),
        "the field keeps the draft after a pause: {words:?}"
    );
    let enter = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        events: vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    };
    let mut typed = None;
    let _ = ctx.run(enter, |ctx| {
        typed = state.show(ctx, &Theme::default(), &config, &[], Rect::NOTHING);
    });
    assert_eq!(
        typed,
        Some(settings::Change::FontSize(20.0)),
        "typed text commits on Enter"
    );
    config.font_size = 20.0;
    let (_, words) = draw_panel(&ctx, &mut state, &config, Vec::new());
    assert!(
        words.iter().any(|(text, _)| text == "20"),
        "the field shows the typed value: {words:?}"
    );
}

/// The group names and row labels follow the design table.
#[test]
fn settings_groups_and_rows_use_clear_words() {
    use trybit_terminal::ui::strings;
    assert_eq!(strings::SETTINGS_APPEARANCE, "Appearance");
    assert_eq!(strings::SETTINGS_WINDOW, "Window");
    assert_eq!(strings::SETTINGS_STATUS_SECTION, "Status bar");
    assert_eq!(strings::SETTINGS_FONT, "Terminal font");
    assert_eq!(strings::SETTINGS_KEYS, "Keybinds");
    assert_eq!(strings::SETTINGS_FONT_WEIGHT, "Normal text weight");
    assert_eq!(strings::SETTINGS_BOLD_WEIGHT, "Bold text weight");
    assert_eq!(strings::SETTINGS_SCROLLBACK, "Scrollback lines");
    assert_eq!(strings::SETTINGS_CURSOR_BLINK, "Blinking cursor");
    assert_eq!(strings::SETTINGS_EXPORT_DIR, "Export folder");
    assert_eq!(strings::SETTINGS_EXPORT_HINT, "Default: beside the program");
    assert_eq!(strings::SETTINGS_EXPORT_CLEAR, "Reset");
    assert_eq!(strings::SETTINGS_MARGIN, "Space around the terminal");
    assert_eq!(strings::SETTINGS_ONBOARDING_AGAIN, "Open walkthrough");
    assert_eq!(strings::SETTINGS_STATUS_BAR, "Show status bar");
    assert_eq!(
        strings::SETTINGS_CLOSE_PROFILE_TABS,
        "Close profile tab when it ends"
    );
    assert_eq!(strings::SETTINGS_STATUS_STYLE, "Numbers shown as");
    assert_eq!(strings::SETTINGS_STATUS_SHOWS, "Items to show");
    assert_eq!(strings::SETTINGS_DISK_MOUNTS, "Mount points");
    assert_eq!(strings::SETTINGS_DISK_MOUNTS_HINT, "Separate with commas");
    assert_eq!(strings::SETTINGS_SEARCH_HINT, "Search settings");
    assert_eq!(strings::SETTINGS_SEARCH_NONE, "No setting matches.");
}

/// Types `text` into the search field at the top of the left column and answers the
/// words drawn on the last frame.
fn type_search(
    ctx: &Context,
    state: &mut settings::State,
    config: &Config,
    text: &str,
) -> Vec<(String, Rect)> {
    // The panel is 740 wide on a 960 window, so its left edge is at 220; the field sits
    // 8 pt in and 12 pt below the 38 pt header, with a 38 pt header above it.
    let at = pos2(310.0, 104.0);
    for down in [true, false] {
        draw_panel(
            ctx,
            state,
            config,
            vec![
                Event::PointerMoved(at),
                Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed: down,
                    modifiers: Modifiers::default(),
                },
            ],
        );
    }
    let _ = draw_panel(
        ctx,
        state,
        config,
        vec![Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL,
        }],
    );
    let _ = draw_panel(ctx, state, config, vec![Event::Text(text.to_string())]);
    draw_panel(ctx, state, config, Vec::new()).1
}

#[test]
fn the_search_filters_rows_by_label_and_group_and_runs_them() {
    let ctx = context();
    let mut state = settings::State::default();
    state.open();
    let config = Config::default();
    for _ in 0..20 {
        let _ = draw_panel(&ctx, &mut state, &config, Vec::new());
    }

    let words = type_search(&ctx, &mut state, &config, "mount");
    assert!(
        words.iter().any(|(text, _)| text == "Mount points"),
        "a row label match is shown: {words:?}"
    );
    assert!(
        words.iter().any(|(text, _)| text == "Status bar"),
        "the group heading of the match is shown: {words:?}"
    );
    assert!(
        !words.iter().any(|(text, _)| text == "Theme"),
        "other groups are filtered out: {words:?}"
    );

    // A press on a matching row opens its group and clears the search.
    let at = word_center(&words, "Mount points");
    let change = click_panel(&ctx, &mut state, &config, at);
    assert!(change.is_none(), "a search result only opens its group");
    let (_, words) = draw_panel(&ctx, &mut state, &config, Vec::new());
    assert!(
        words.iter().any(|(text, _)| text == "Numbers shown as"),
        "the Status bar group is open: {words:?}"
    );
    assert!(
        words.iter().any(|(text, _)| text == "Search settings"),
        "the search field is empty again: {words:?}"
    );

    // A group name matches every row of that group, in any case.
    let words = type_search(&ctx, &mut state, &config, "WINDOW");
    assert!(
        words
            .iter()
            .any(|(text, _)| text == "Space around the terminal")
            && words.iter().any(|(text, _)| text == "Show status bar"),
        "the Window group name matches its rows: {words:?}"
    );

    let words = type_search(&ctx, &mut state, &config, "zzzz");
    assert!(
        words.iter().any(|(text, _)| text == "No setting matches."),
        "no match says so: {words:?}"
    );
}

#[test]
fn escape_clears_the_search_before_it_closes_the_panel() {
    let ctx = context();
    let mut state = settings::State::default();
    state.open();
    let config = Config::default();
    for _ in 0..20 {
        let _ = draw_panel(&ctx, &mut state, &config, Vec::new());
    }
    let words = type_search(&ctx, &mut state, &config, "zzzz");
    assert!(
        words.iter().any(|(text, _)| text == "No setting matches."),
        "the search is active: {words:?}"
    );
    let escape = || RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        events: vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    };
    let mut change = None;
    let output = ctx.run(escape(), |ctx| {
        change = state.show(ctx, &Theme::default(), &config, &[], Rect::NOTHING);
    });
    assert!(change.is_none());
    assert!(state.is_open(), "the first Escape only clears the search");
    let words: Vec<String> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => Some(text.galley.text().to_string()),
            _ => None,
        })
        .collect();
    assert!(
        words.iter().any(|word| word == "Theme"),
        "the selected group is back after the search is cleared: {words:?}"
    );
    let _ = ctx.run(escape(), |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &[], Rect::NOTHING);
    });
    assert!(!state.is_open(), "the second Escape closes the panel");
}

/// The title-bar Settings button is the panel's own toggle, so a press on it must not
/// close the panel as an outside press before the button's click arrives.
#[test]
fn a_press_on_the_settings_toggle_button_is_not_an_outside_press() {
    let ctx = context();
    let mut state = settings::State::default();
    state.open();
    let config = Config::default();
    let toggle = Rect::from_min_size(pos2(800.0, 0.0), vec2(34.0, 38.0));
    let input = press(toggle.center(), true);
    let _ = ctx.run(input, |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &[], toggle);
    });
    assert!(
        state.is_open(),
        "a press on the toggle button keeps the panel open for the button's own toggle"
    );
    let input = press(pos2(100.0, 100.0), true);
    let _ = ctx.run(input, |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &[], toggle);
    });
    assert!(!state.is_open(), "a press elsewhere puts the panel away");
}
