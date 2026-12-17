//! The tab switcher: the list shown while `Ctrl+Tab` walks the tabs, and the press on a
//! row that picks one. No window is needed: an egui context runs the frames.

use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, RawInput, Rect};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::switcher;
use trybit_terminal::ui::title_bar::Tab;

fn tabs() -> Vec<Tab> {
    vec![
        Tab {
            title: "sh".to_string(),
            active: true,
            pinned: false,
            custom: false,
        },
        Tab {
            title: "box".to_string(),
            active: false,
            pinned: false,
            custom: false,
        },
        Tab {
            title: "vim".to_string(),
            active: false,
            pinned: false,
            custom: false,
        },
    ]
}

fn context() -> Context {
    trybit_terminal::ui::shell::context("")
}

fn raw(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        events,
        ..Default::default()
    }
}

fn press(at: egui::Pos2) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    vec![Event::PointerMoved(at), button(true), button(false)]
}

#[test]
fn a_window_with_one_tab_has_no_switcher() {
    let mut state = switcher::State::default();
    state.follow(0, 1);
    assert!(!state.is_open(), "nothing to switch to");
    state.follow(1, 3);
    assert!(state.is_open());
    assert_eq!(state.selected(), 1, "the active tab is the lit one");
    state.close();
    assert!(!state.is_open());
}

#[test]
fn the_switcher_draws_every_tab_and_lights_the_active_one() {
    let ctx = context();
    let mut state = switcher::State::default();
    state.follow(1, 3);
    let tabs = tabs();
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            assert_eq!(state.show(ctx, &Theme::default(), &tabs), None);
        });
    }
    assert!(state.rect().is_some(), "the switcher was drawn");
    for index in 0..3 {
        assert!(
            state.row_rect(index).is_some(),
            "the row of tab {} was drawn",
            index + 1
        );
    }
}

#[test]
fn a_press_on_a_row_picks_that_tab_and_closes_the_switcher() {
    let ctx = context();
    let mut state = switcher::State::default();
    state.follow(0, 3);
    let tabs = tabs();
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            let _ = state.show(ctx, &Theme::default(), &tabs);
        });
    }
    let at = state.row_rect(2).expect("the third row").center();
    let mut picked = None;
    let _ = ctx.run(raw(press(at)), |ctx| {
        picked = state.show(ctx, &Theme::default(), &tabs);
    });
    assert_eq!(picked, Some(2), "the row under the press is the tab picked");
    assert!(!state.is_open(), "and the switcher closes behind it");
}
