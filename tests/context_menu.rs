//! The terminal's menu: its width follows its words, so it never looks like an empty
//! frame. No window is needed: an egui context runs one frame of the menu.

use egui::{pos2, vec2, Context, FontId, RawInput, Rect};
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
