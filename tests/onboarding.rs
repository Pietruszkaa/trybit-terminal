//! The first-run walkthrough: it draws its pages and closes when dismissed.

use egui::{pos2, vec2, Context, Event, Key, Modifiers, RawInput, Rect};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::onboarding;
use trybit_terminal::ui::strings;

fn context() -> Context {
    trybit_terminal::ui::shell::context("")
}

fn input(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        events,
        ..Default::default()
    }
}

#[test]
fn the_walkthrough_draws_its_first_page_and_closes_on_escape() {
    let ctx = context();
    let theme = Theme::default();
    let mut state = onboarding::State::default();
    assert!(!state.is_open());
    state.open();
    assert!(state.is_open());
    let mut words = Vec::new();
    for _ in 0..2 {
        let output = ctx.run(input(Vec::new()), |ctx| {
            let _ = state.show(ctx, &theme, &onboarding::Targets::default());
        });
        words.clear();
        for clipped in &output.shapes {
            if let egui::epaint::Shape::Text(text) = &clipped.shape {
                words.push(text.galley.text().to_string());
            }
        }
    }
    assert!(
        words
            .iter()
            .any(|word| word == strings::ONBOARDING_PROFILES_TITLE),
        "the first page is profiles: {words:?}"
    );
    assert!(
        words.iter().any(|word| word == strings::ONBOARDING_TITLE),
        "the walkthrough title is drawn: {words:?}"
    );
    let mut done = false;
    for _ in 0..2 {
        let escape = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let _ = ctx.run(input(vec![escape]), |ctx| {
            done |= state.show(ctx, &theme, &onboarding::Targets::default());
        });
    }
    assert!(done, "Escape dismisses the walkthrough and reports it");
    assert!(!state.is_open());
}

/// A target on the right side puts the card to its left, with a dot on the target.
#[test]
fn the_walkthrough_card_sits_beside_its_target_and_points_at_it() {
    let ctx = context();
    let theme = Theme::default();
    let mut state = onboarding::State::default();
    state.open();
    let target = Rect::from_min_max(pos2(884.0, 300.0), pos2(932.0, 348.0));
    let targets = onboarding::Targets {
        profile: Some(target),
        ..Default::default()
    };
    let mut dot = None;
    for _ in 0..2 {
        let output = ctx.run(input(Vec::new()), |ctx| {
            let _ = state.show(ctx, &theme, &targets);
        });
        dot = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Circle(circle) => Some(circle.center),
                _ => None,
            });
    }
    let card = state.rect().expect("the card was drawn");
    assert!(
        card.right() < target.left(),
        "the card {card:?} sits left of the target {target:?}"
    );
    assert!(
        dot.is_some_and(|at| (at - target.center()).length() < 0.5),
        "the pointer dot sits on the target: {dot:?}"
    );

    // Without a target there is no dot.
    let ctx = context();
    let mut state = onboarding::State::default();
    state.open();
    let mut dot = None;
    for _ in 0..2 {
        let output = ctx.run(input(Vec::new()), |ctx| {
            let _ = state.show(ctx, &theme, &onboarding::Targets::default());
        });
        dot = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Circle(circle) => Some(circle.center),
                _ => None,
            });
    }
    assert!(dot.is_none(), "no target, no pointer dot");
}
