//! The terminal's menu: its width follows its words, so it never looks like an empty
//! frame. No window is needed: an egui context runs one frame of the menu.

use egui::{pos2, vec2, Context, Event, FontId, Pos2, RawInput, Rect};
use trybit_terminal::config::Profile;
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::context_menu::{self, Menu};
use trybit_terminal::ui::strings;

fn context() -> Context {
    trybit_terminal::ui::shell::context("")
}

/// Runs one frame of the menu at the left of an 800 by 600 screen and answers what it
/// drew.
fn draw(ctx: &Context, profiles: &[Profile]) -> Rect {
    let mut state = context_menu::State::default();
    state.open(pos2(10.0, 10.0));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        let _ = state.show(
            ctx,
            &Theme::default(),
            &Menu {
                can_copy: true,
                profiles,
            },
        );
    });
    state.rect().expect("the menu was drawn")
}

/// Runs two frames of the menu with the pointer over `at`, and answers whether egui holds
/// the pointer there. The shell hands a mouse press to egui while the pointer is over an
/// area, so a press the menu covers never reaches the terminal.
fn menu_hovered(ctx: &Context, at: Pos2) -> bool {
    let mut state = context_menu::State::default();
    state.open(pos2(10.0, 10.0));
    for _ in 0..2 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
            events: vec![Event::PointerMoved(at)],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            let _ = state.show(
                ctx,
                &Theme::default(),
                &Menu {
                    can_copy: true,
                    profiles: &[],
                },
            );
        });
    }
    ctx.wants_pointer_input()
}

/// The menu's frame is a place egui holds, not empty space: a press on its own margin is
/// the menu's and does not reach the grid. Only a press outside the menu is the
/// terminal's.
#[test]
fn the_menu_holds_the_pointer_on_its_own_frame() {
    let rect = draw(&context(), &[]);
    let ctx = context();
    assert!(
        menu_hovered(&ctx, rect.min + vec2(2.0, 2.0)),
        "the frame's margin holds the pointer"
    );
    let ctx = context();
    assert!(
        !menu_hovered(&ctx, rect.right_bottom() + vec2(40.0, 40.0)),
        "the grid outside the menu is the terminal's"
    );
}

#[test]
fn the_menu_is_as_wide_as_its_widest_word() {
    let ctx = context();
    let rect = draw(&ctx, &[]);
    let widest = [
        strings::MENU_COPY,
        strings::MENU_PASTE,
        strings::MENU_COPY_PATH,
        strings::MENU_EXPORT,
        strings::MENU_NEW_TERMINAL,
        strings::MENU_NEW_PROFILE,
        strings::MENU_CLOSE_TERMINAL,
    ]
    .iter()
    .map(|word| {
        ctx.fonts(|fonts| {
            fonts
                .layout_no_wrap(
                    (*word).to_string(),
                    FontId::proportional(13.0),
                    egui::Color32::WHITE,
                )
                .size()
                .x
        })
    })
    .fold(0.0_f32, f32::max);
    assert!(
        rect.width() > widest,
        "the widest word fits: {} for {widest}",
        rect.width()
    );
    assert!(
        rect.width() < widest + 40.0,
        "the menu is no wider than its words: {} for {widest}",
        rect.width()
    );
}
