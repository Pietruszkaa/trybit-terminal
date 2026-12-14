//! The settings panel and the profile popup: one frame of each, drawn in a real egui
//! context, so the layout runs even though no window is open.

use egui::{pos2, vec2, Context, RawInput, Rect};
use trybit_terminal::config::{Config, Profile};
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
            change = state.show(ctx, &Theme::default(), &config, &[]);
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
            state.show(ctx, &Theme::default(), &config, &[]);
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
            answer = state.show(ctx, &Theme::default(), &[]);
        });
        assert!(answer.is_none(), "nothing typed, nothing saved");
    }
    let profile = Profile {
        name: "build".to_string(),
        command: "cargo watch".to_string(),
        ssh: None,
        icon: "git-branch".to_string(),
        colour: None,
    };
    state.open_edit(0, &profile);
    let _ = ctx.run(input(), |ctx| {
        state.show(ctx, &Theme::default(), &[]);
    });
    assert!(state.is_open(), "an edit opens the same popup");
    state.close();
    assert!(!state.is_open());
}
