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
