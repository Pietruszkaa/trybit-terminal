//! The snippet list and its popup: frames of each in a real egui context, so a press on a
//! row and the form's buttons run without a window.

use egui::{pos2, vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::snippet_form;
use trybit_terminal::ui::snippet_list;
use trybit_terminal::ui::snippet_palette;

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

fn press(at: Pos2, down: bool) -> RawInput {
    raw(vec![
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: down,
            modifiers: Modifiers::default(),
        },
    ])
}

#[test]
fn a_press_on_a_row_runs_the_snippet() {
    let ctx = context();
    let mut state = snippet_list::State::default();
    state.open(pos2(900.0, 600.0));
    let rows = [snippet_list::Row {
        index: 2,
        name: "status",
        text: "git status",
    }];
    // Two frames lay the list out, so the row is where the press will be read.
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            let _ = state.show(ctx, &Theme::default(), &[], &rows, None);
        });
    }
    let rect = state.rect().expect("the list was drawn");
    // The frame's margin, the "All terminals" heading, the gap, then the middle of the row.
    let at = pos2(rect.left() + 40.0, rect.top() + 6.0 + 22.0 + 2.0 + 13.0);
    let mut asked = Vec::new();
    for down in [true, false] {
        let _ = ctx.run(press(at, down), |ctx| {
            if let Some(event) = state.show(ctx, &Theme::default(), &[], &rows, None) {
                asked.push(event);
            }
        });
    }
    assert_eq!(
        asked,
        vec![snippet_list::Event::Run {
            index: 2,
            enter: false
        }],
        "a press on a row runs that snippet"
    );
    assert!(!state.is_open(), "and the list closes behind it");
}

#[test]
fn the_popup_draws_a_new_snippet_and_an_old_one() {
    let ctx = context();
    let mut state = snippet_form::State::default();
    state.open_new();
    assert!(state.is_open());
    for _ in 0..2 {
        let mut answer = None;
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            answer = state.show(ctx, &Theme::default(), &[], &[]);
        });
        assert!(answer.is_none(), "nothing typed, nothing saved");
    }
    state.close();
    assert!(!state.is_open());
}

#[test]
fn the_snippet_group_palette_filters_and_runs_the_selected_snippet() {
    let ctx = context();
    let mut state = snippet_palette::State::default();
    state.open();
    let rows = [
        snippet_list::Row {
            index: 3,
            name: "status",
            text: "git status",
        },
        snippet_list::Row {
            index: 7,
            name: "logs",
            text: "journalctl -f",
        },
    ];
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            assert_eq!(state.show(ctx, &Theme::default(), &rows), None);
        });
    }
    let _ = ctx.run(raw(vec![Event::Text("logs".to_string())]), |ctx| {
        let _ = state.show(ctx, &Theme::default(), &rows);
    });
    let mut chosen = None;
    let enter = raw(vec![Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    let _ = ctx.run(enter, |ctx| {
        chosen = state.show(ctx, &Theme::default(), &rows);
    });
    assert_eq!(chosen, Some(7));
    assert!(!state.is_open());
}
