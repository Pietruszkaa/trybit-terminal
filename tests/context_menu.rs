//! The terminal's menu: its width follows its words, so it never looks like an empty
//! frame. No window is needed: an egui context runs one frame of the menu.

use egui::{pos2, vec2, Context, Event, Pos2, RawInput, Rect};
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
        strings::MENU_SPLIT,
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
                    trybit_terminal::ui::material::type_scale::Style::BodyMedium.font(),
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

/// Runs one frame of the menu at the left of an 800 by 600 screen with `events`, and
/// answers the words it drew with their rectangles and the choice it answered.
fn step(
    ctx: &Context,
    state: &mut context_menu::State,
    events: Vec<Event>,
) -> (Vec<(String, Rect)>, Option<context_menu::Item>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
        events,
        ..Default::default()
    };
    let mut item = None;
    let output = ctx.run(input, |ctx| {
        item = state.show(
            ctx,
            &Theme::default(),
            &Menu {
                can_copy: true,
                profiles: &[],
            },
        );
    });
    let words = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => Some((
                text.galley.text().to_string(),
                Rect::from_min_size(text.pos, text.galley.size()),
            )),
            _ => None,
        })
        .collect();
    (words, item)
}

fn press(at: Pos2, down: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: down,
            modifiers: egui::Modifiers::default(),
        },
    ]
}

/// A press on Split opens its four sides, and a press on one of them answers the split
/// on that side. The menu closes behind the answer.
#[test]
fn the_menu_offers_a_split_on_each_side() {
    use trybit_terminal::mux::Side;
    let ctx = context();
    let mut state = context_menu::State::default();
    state.open(pos2(10.0, 10.0));
    // The first frames lay the menu out, so its words are where the press will be read.
    for _ in 0..2 {
        step(&ctx, &mut state, Vec::new());
    }
    let (words, _) = step(&ctx, &mut state, Vec::new());
    let split = words
        .iter()
        .find(|(word, _)| word.starts_with(strings::MENU_SPLIT))
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| panic!("the menu has a Split row: {words:?}"));
    step(&ctx, &mut state, vec![Event::PointerMoved(split)]);
    step(&ctx, &mut state, press(split, true));
    let (words, _) = step(&ctx, &mut state, press(split, false));
    let (words, _) = if words
        .iter()
        .any(|(word, _)| word == strings::MENU_SPLIT_LEFT)
    {
        (words, None)
    } else {
        step(&ctx, &mut state, Vec::new())
    };
    let mut sides = Vec::new();
    for (word, side) in [
        (strings::MENU_SPLIT_RIGHT, Side::Right),
        (strings::MENU_SPLIT_LEFT, Side::Left),
        (strings::MENU_SPLIT_UP, Side::Up),
        (strings::MENU_SPLIT_DOWN, Side::Down),
    ] {
        let at = words
            .iter()
            .find(|(text, _)| text == word)
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| panic!("the Split row offers {word}: {words:?}"));
        sides.push((word, side, at));
    }
    let (_, side, at) = *sides
        .iter()
        .find(|(word, _, _)| *word == strings::MENU_SPLIT_LEFT)
        .expect("left is one of the sides");
    step(&ctx, &mut state, vec![Event::PointerMoved(at)]);
    step(&ctx, &mut state, press(at, true));
    let (_, item) = step(&ctx, &mut state, press(at, false));
    assert_eq!(
        item,
        Some(context_menu::Item::Split(side)),
        "a press on Left splits to the left"
    );
    assert!(!state.is_open(), "the menu closes behind the answer");
}
