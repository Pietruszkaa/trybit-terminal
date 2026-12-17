//! The settings panel and the profile popup: one frame of each, drawn in a real egui
//! context, so the layout runs even though no window is open.

use egui::{pos2, vec2, Context, Event, Pos2, RawInput, Rect};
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
/// wider than the command form. Every form has the same frame width.
#[test]
fn the_profile_popup_width_does_not_change_with_the_ssh_form() {
    let mut command = profile_form::State::default();
    command.open_new();
    let (command_left, command_right) = popup_width(&mut command, &[]);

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
        (ssh_right - ssh_left - (command_right - command_left)).abs() < 1.0,
        "command form spans {command_left}..{command_right}, SSH form spans {ssh_left}..{ssh_right}"
    );
    assert!(
        (ssh_left - command_left).abs() < 1.0 && (ssh_right - command_right).abs() < 1.0,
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
