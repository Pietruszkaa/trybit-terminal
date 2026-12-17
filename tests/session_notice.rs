//! The startup notice for a broken session file: it shows the error and answers Delete
//! or Keep from its two buttons.

use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::session_notice::{Choice, State};

fn context() -> Context {
    trybit_terminal::ui::shell::context("")
}

fn run(ctx: &Context, state: &mut State, events: Vec<Event>) -> Option<Choice> {
    let mut picked = None;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        picked = state.show(ctx, &Theme::default());
    });
    picked
}

fn centre(state: &State, wanted: Choice) -> Pos2 {
    state
        .hits()
        .iter()
        .find(|(_, choice)| *choice == wanted)
        .map(|(rect, _)| rect.center())
        .unwrap_or_else(|| panic!("no button for {wanted:?}"))
}

fn click(ctx: &Context, state: &mut State, at: Pos2) -> Option<Choice> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    run(
        ctx,
        state,
        vec![Event::PointerMoved(at), button(true), button(false)],
    )
}

#[test]
fn the_notice_names_the_error_and_answers_delete_or_keep() {
    let ctx = context();
    let mut state = State::default();
    state.open("/tmp/trybit/session.toml: cannot read the session: bad key");
    assert!(state.is_open());
    assert_eq!(run(&ctx, &mut state, vec![]), None);
    assert!(
        ctx.has_requested_repaint(),
        "the centered notice asks for a second layout frame"
    );
    assert_eq!(run(&ctx, &mut state, vec![]), None);
    let rect = state.rect().expect("the notice is drawn");
    assert!(
        rect.width() >= 400.0,
        "wide enough for the message: {rect:?}"
    );
    assert!(rect.contains(centre(&state, Choice::Delete)));
    assert!(rect.contains(centre(&state, Choice::Keep)));
    assert_eq!(state.hits().len(), 2);

    let at = centre(&state, Choice::Delete);
    assert_eq!(click(&ctx, &mut state, at), Some(Choice::Delete));
    assert!(!state.is_open(), "the notice closes after Delete");

    state.open("another broken session");
    assert!(state.is_open());
    for _ in 0..2 {
        assert_eq!(run(&ctx, &mut state, vec![]), None);
    }
    let at = centre(&state, Choice::Keep);
    assert_eq!(click(&ctx, &mut state, at), Some(Choice::Keep));
    assert!(!state.is_open(), "the notice closes after Keep");
}
