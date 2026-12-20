//! The walkthrough runner: data-driven steps, live regions, card buttons, marks and
//! the built-in demo seed.

use egui::epaint::Shape;
use egui::{pos2, vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use trybit_terminal::config::{self, Config};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::material::roles::{self, Roles};
use trybit_terminal::ui::snippet_form;
use trybit_terminal::ui::strings;
use trybit_terminal::ui::walkthrough::demo::Demo;
use trybit_terminal::ui::walkthrough::model::{Done, Live, Seed, Step, Tag, Topic, TOPICS};
use trybit_terminal::ui::walkthrough::{model, Answer, State, Targets};

fn context() -> Context {
    trybit_terminal::ui::shell::context("")
}

fn raw(events: Vec<Event>, modifiers: Modifiers, time: &mut f64, size: (f32, f32)) -> RawInput {
    *time += 0.05;
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1))),
        events,
        modifiers,
        time: Some(*time),
        ..Default::default()
    }
}

type Words = Vec<(String, Rect)>;
type Rects = Vec<(Rect, egui::Color32)>;

fn flatten(shape: &Shape, words: &mut Words, rects: &mut Rects) {
    match shape {
        Shape::Text(text) => {
            words.push((text.galley.text().to_string(), shape.visual_bounding_rect()))
        }
        Shape::Rect(rect) => rects.push((rect.rect, rect.fill)),
        Shape::Vec(shapes) => {
            for shape in shapes {
                flatten(shape, words, rects);
            }
        }
        _ => {}
    }
}

fn targets(size: (f32, f32)) -> Targets {
    let (w, h) = size;
    let rail_w = 56.0;
    let bar_h = 38.0;
    Targets {
        bar: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, bar_h))),
        rail: Some(Rect::from_min_size(
            pos2(w - rail_w, bar_h),
            vec2(rail_w, h - bar_h),
        )),
        terminal: Some(Rect::from_min_size(
            pos2(0.0, bar_h),
            vec2(w - rail_w, h - bar_h),
        )),
        snippets_tile: Some(Rect::from_min_size(
            pos2(w - rail_w + 8.0, h - 120.0),
            vec2(40.0, 40.0),
        )),
        snippet_list: Some(Rect::from_min_size(
            pos2(w - 330.0, h - 340.0),
            vec2(260.0, 240.0),
        )),
        snippet_form: Some(Rect::from_min_size(pos2(220.0, 100.0), vec2(520.0, 420.0))),
        snippet_palette: Some(Rect::from_min_size(pos2(200.0, 72.0), vec2(560.0, 300.0))),
        settings_tile: Some(Rect::from_min_size(
            pos2(w - rail_w + 8.0, h - 70.0),
            vec2(40.0, 40.0),
        )),
        settings_panel: Some(Rect::from_min_size(
            pos2(w - 740.0, bar_h),
            vec2(740.0, h - bar_h),
        )),
        popups: vec![Rect::from_min_size(
            pos2(w - 360.0, 200.0),
            vec2(200.0, 120.0),
        )],
    }
}

fn draw(
    ctx: &Context,
    state: &mut State,
    targets: &Targets,
    time: &mut f64,
    size: (f32, f32),
) -> (Words, Rects, Option<Answer>) {
    let mut answer = None;
    let output = ctx.run(raw(Vec::new(), Modifiers::NONE, time, size), |ctx| {
        answer = state.show(ctx, &Theme::default(), targets);
    });
    let mut words = Vec::new();
    let mut rects = Vec::new();
    for clipped in &output.shapes {
        flatten(&clipped.shape, &mut words, &mut rects);
    }
    (words, rects, answer)
}

fn press(
    ctx: &Context,
    state: &mut State,
    targets: &Targets,
    time: &mut f64,
    size: (f32, f32),
    at: Pos2,
) -> Option<Answer> {
    let mut answer = None;
    for down in [true, false] {
        let event = Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: down,
            modifiers: Modifiers::NONE,
        };
        let _ = ctx.run(
            raw(
                vec![Event::PointerMoved(at), event],
                Modifiers::NONE,
                time,
                size,
            ),
            |ctx| {
                answer = state.show(ctx, &Theme::default(), targets);
            },
        );
    }
    answer
}

fn has(words: &Words, word: &str) -> bool {
    words.iter().any(|(text, _)| text == word)
}

fn word_center(words: &Words, word: &str) -> Pos2 {
    words
        .iter()
        .find(|(text, _)| text == word)
        .map(|(_, rect)| rect.center())
        .unwrap_or_else(|| panic!("no word {word:?}"))
}

fn settle(
    ctx: &Context,
    state: &mut State,
    targets: &Targets,
    time: &mut f64,
    size: (f32, f32),
) -> (Words, Rects) {
    let mut words = Vec::new();
    let mut rects = Vec::new();
    for _ in 0..2 {
        (words, rects, _) = draw(ctx, state, targets, time, size);
    }
    (words, rects)
}

const SIZE: (f32, f32) = (960.0, 640.0);

#[test]
fn the_card_is_560_wide_over_a_scrim_and_shows_progress_note_and_keys() {
    let ctx = context();
    let mut state = State::default();
    state.open();
    let mut time = 0.0;
    let targets = targets(SIZE);
    let (words, rects) = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    let card = state.rect().expect("the card was drawn");
    assert!((card.width() - 560.0).abs() < 1.5, "card width: {card:?}");
    let palette = Roles::of(&Theme::default());
    let scrim = egui::Color32::from_rgba_unmultiplied(
        palette.scrim.r,
        palette.scrim.g,
        palette.scrim.b,
        (roles::SCRIM_ALPHA * 255.0).round() as u8,
    );
    assert!(
        rects.iter().any(|(_, fill)| *fill == scrim),
        "the scrim is drawn outside the live regions and card"
    );
    assert!(has(&words, strings::ONBOARDING_DEMO_NOTE));
    assert!(has(&words, strings::ONBOARDING_TITLE));
    assert!(has(&words, strings::ONBOARDING_PROFILES_TITLE));
    assert!(has(
        &words,
        &strings::onboarding_step_of(0, model::step_count(TOPICS))
    ));
    assert!(
        has(&words, strings::POPUP_CLOSE),
        "a close button on the card"
    );
    assert!(has(&words, strings::ONBOARDING_NEXT));
    assert!(!has(&words, strings::ONBOARDING_DONE));

    // The keys fold under their line and open on a press.
    assert!(!has(&words, strings::ONBOARDING_CHORD_NEW_TAB));
    let keys = word_center(&words, strings::ONBOARDING_KEYS);
    press(&ctx, &mut state, &targets, &mut time, SIZE, keys);
    let (words, _) = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    assert!(has(&words, strings::ONBOARDING_CHORD_NEW_TAB));
}

#[test]
fn escape_and_a_scrim_press_do_not_close_the_walkthrough() {
    let ctx = context();
    let mut state = State::default();
    state.open();
    let mut time = 0.0;
    let targets = targets(SIZE);
    let _ = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    let card = state.rect().expect("card");
    let live = state.live_regions();
    assert!(!live.is_empty(), "the first step has a live rail");
    assert!(
        live.iter().all(|rect| !card.intersects(*rect)),
        "the card does not overlap a live region"
    );
    let scrim = pos2(4.0, 600.0);
    assert!(!state.allows_input(scrim));
    assert!(state.allows_input(live[0].center()));

    let escape = Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let mut answer = None;
    for _ in 0..2 {
        let _ = ctx.run(
            raw(vec![escape.clone()], Modifiers::NONE, &mut time, SIZE),
            |ctx| {
                answer = state.show(ctx, &Theme::default(), &targets);
            },
        );
    }
    assert!(answer.is_none());
    assert!(state.is_open(), "Escape does not close the walkthrough");

    let mut answer = None;
    for down in [true, false] {
        let event = Event::PointerButton {
            pos: scrim,
            button: PointerButton::Primary,
            pressed: down,
            modifiers: Modifiers::NONE,
        };
        let _ = ctx.run(
            raw(
                vec![Event::PointerMoved(scrim), event],
                Modifiers::NONE,
                &mut time,
                SIZE,
            ),
            |ctx| {
                answer = state.show(ctx, &Theme::default(), &targets);
            },
        );
    }
    assert!(answer.is_none());
    assert!(state.is_open(), "a scrim press does nothing");
}

#[test]
fn every_step_closes_with_the_close_button_and_the_last_with_finish() {
    let ctx = context();
    let mut time = 0.0;
    let targets = targets(SIZE);
    let total = model::step_count(TOPICS);
    assert_eq!(total, 10);
    for index in 0..total {
        let mut state = State::default();
        state.open();
        state.go_to(index);
        let (words, _) = settle(&ctx, &mut state, &targets, &mut time, SIZE);
        assert!(has(&words, strings::POPUP_CLOSE), "step {index} has ×");
        let at = word_center(&words, strings::POPUP_CLOSE);
        let answer = press(&ctx, &mut state, &targets, &mut time, SIZE, at);
        assert_eq!(answer, Some(Answer::Closed), "step {index}");
        assert!(!state.is_open(), "step {index} closed");
    }
    let mut state = State::default();
    state.open();
    state.go_to(total - 1);
    let (words, _) = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    assert!(!has(&words, strings::ONBOARDING_NEXT));
    let finish = word_center(&words, strings::ONBOARDING_FINISH);
    let answer = press(&ctx, &mut state, &targets, &mut time, SIZE, finish);
    assert_eq!(answer, Some(Answer::Closed));
}

#[test]
fn next_is_always_enabled_and_marks_stay_when_going_back() {
    let ctx = context();
    let mut state = State::default();
    state.open();
    let mut time = 0.0;
    let targets = targets(SIZE);
    let _ = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    state.note(Tag::ProfileOpened);
    let (words, _) = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    assert!(has(&words, strings::ONBOARDING_DONE));
    let next = word_center(&words, strings::ONBOARDING_NEXT);
    press(&ctx, &mut state, &targets, &mut time, SIZE, next);
    let (words, _) = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    assert_eq!(state.step(), 1);
    assert!(has(&words, strings::ONBOARDING_STEP_NEW_PROFILE_TITLE));
    let back = word_center(&words, strings::ONBOARDING_BACK);
    press(&ctx, &mut state, &targets, &mut time, SIZE, back);
    let (words, _) = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    assert_eq!(state.step(), 0);
    assert!(has(&words, strings::ONBOARDING_DONE), "the mark stayed");
}

#[test]
fn every_step_has_live_regions_that_take_input_and_the_card_keeps_off_them() {
    let ctx = context();
    let mut time = 0.0;
    let big = (1600.0, 1000.0);
    let mut targets = targets(big);
    // Put the form left of the settings panel and list so the large test window has room.
    targets.snippet_form = Some(Rect::from_min_size(pos2(220.0, 120.0), vec2(520.0, 420.0)));
    let total = model::step_count(TOPICS);
    for index in 0..total {
        let mut state = State::default();
        state.open();
        state.go_to(index);
        let _ = settle(&ctx, &mut state, &targets, &mut time, big);
        let card = state.rect().expect("card");
        let live = state.live_regions();
        assert!(!live.is_empty(), "step {index} has a live region");
        for rect in live {
            assert!(
                !card.intersects(*rect),
                "step {index}: card {card:?} covers {rect:?}"
            );
            assert!(
                state.allows_input(rect.center()),
                "step {index}: live takes input"
            );
        }
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(big.0, big.1));
        let scrim = (0..20)
            .flat_map(|row| {
                (0..20).map(move |col| {
                    pos2(
                        screen.left() + 4.0 + col as f32 * (screen.width() - 8.0) / 19.0,
                        screen.top() + 4.0 + row as f32 * (screen.height() - 8.0) / 19.0,
                    )
                })
            })
            .find(|at| !state.allows_input(*at))
            .expect("a scrim point exists");
        assert!(!state.allows_input(scrim));
    }
}

#[test]
fn the_card_stays_inside_the_default_window_on_every_step() {
    let ctx = context();
    let mut time = 0.0;
    let targets = targets(SIZE);
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(SIZE.0, SIZE.1));
    for index in 0..model::step_count(TOPICS) {
        let mut state = State::default();
        state.open();
        state.go_to(index);
        let _ = settle(&ctx, &mut state, &targets, &mut time, SIZE);
        let card = state.rect().expect("card");
        assert!(
            screen.contains_rect(card),
            "step {index}: card {card:?} is inside {screen:?}"
        );
        assert!(
            card.bottom() + 28.0 <= screen.bottom(),
            "step {index}: the note under {card:?} is inside the window"
        );
        for rect in state.live_regions() {
            assert!(
                !card.intersects(*rect),
                "step {index}: card covers live {rect:?}"
            );
        }
    }
}

#[test]
fn the_four_snippets_steps_reach_done() {
    // Topics: Profiles 2, Tabs 2, then Snippets 4.
    let start = TOPICS
        .iter()
        .take_while(|topic| topic.name != strings::ONBOARDING_SNIPPETS_TITLE)
        .map(|topic| topic.steps.len())
        .sum::<usize>();
    let mut state = State::default();
    state.open();
    state.go_to(start);
    for (offset, tags) in [
        (0usize, &[Tag::SnippetsOpened][..]),
        (1, &[Tag::SnippetRun][..]),
        (2, &[Tag::SnippetSaved][..]),
        (
            3,
            &[Tag::SnippetPaletteOpened, Tag::SettingsSnippetsOpened][..],
        ),
    ] {
        assert_eq!(state.step(), start + offset);
        assert!(!state.is_done(), "step {offset} starts without a mark");
        for (at, tag) in tags.iter().enumerate() {
            state.note(*tag);
            if offset == 3 && at == 0 {
                assert!(!state.is_done(), "the find step needs both actions");
            }
        }
        assert!(state.is_done(), "step {offset} reaches Done");
        if offset < 3 {
            state.go_to(start + offset + 1);
        }
    }
}

#[test]
fn the_demo_config_covers_every_snippet_option_and_makes_no_user_change() {
    let mut user = Config {
        theme_name: "light".to_string(),
        language: "en".to_string(),
        margin: 7,
        ..Config::default()
    };
    user.profiles.clear();
    user.snippets.clear();
    let demo = Demo::build(&user).expect("the demo builds");
    assert_eq!(user.profiles.len(), 0, "the user config is untouched");
    assert_eq!(user.snippets.len(), 0, "the user config is untouched");
    assert_eq!(demo.config.theme_name, user.theme_name);
    assert_eq!(demo.config.margin, user.margin);
    assert_eq!(demo.config.language, user.language);
    assert!(demo.config.status_bar);
    assert_eq!(demo.config.profiles.len(), 3);
    assert!(demo
        .config
        .profiles
        .iter()
        .all(|profile| profile.ssh.is_none()));
    assert!(demo.dir().join("start.sh").is_file());
    assert_eq!(demo.config.snippets.len(), 4);
    let snippets = &demo.config.snippets;
    assert!(snippets
        .iter()
        .any(|s| s.pins.is_empty() && s.key.is_some()));
    assert!(snippets
        .iter()
        .any(|s| !s.pins.is_empty() && s.key.is_some()));
    assert!(snippets
        .iter()
        .any(|s| s.pins.is_empty() && s.key.is_none()));
    let pinned: Vec<_> = snippets.iter().filter(|s| !s.pins.is_empty()).collect();
    assert!(pinned.iter().any(|s| s.key.is_none()));
    for snippet in snippets {
        if let Some(key) = &snippet.key {
            assert!(
                demo.config.keys.action(key).is_none(),
                "demo snippet key {key} is not a window chord"
            );
        }
        assert!(snippet.text.starts_with("echo "));
    }
    // The demo script prints enough lines for the scrollback step.
    let script = std::fs::read_to_string(demo.dir().join("start.sh")).expect("script");
    assert!(script.contains("sample line"));
    assert!(script.contains(strings::ONBOARDING_DEMO_TERMINAL_TITLE));
    assert!(script.contains(strings::ONBOARDING_DEMO_TERMINAL_HINT));
    let dir = demo.dir().to_path_buf();
    drop(demo);
    assert!(!dir.exists(), "the demo script folder is removed at close");
}

#[test]
fn the_snippet_form_rules_show_in_the_demo() {
    let user = Config::default();
    let demo = Demo::build(&user).expect("demo");
    let snippets = &demo.config.snippets;
    assert_eq!(
        snippet_form::form_issue(snippets, None, "status", "echo hi", None, &[]),
        Some(strings::SNIPPET_NAME_TAKEN)
    );
    assert_eq!(
        snippet_form::form_issue(snippets, None, "fresh", "   ", None, &[]),
        Some(strings::SNIPPET_NO_TEXT)
    );
    // A key another snippet holds with overlapping pins is refused.
    assert_eq!(
        snippet_form::form_issue(
            snippets,
            None,
            "fresh",
            "echo hi",
            Some(strings::ONBOARDING_DEMO_KEY_GLOBAL),
            &[],
        ),
        Some(strings::SNIPPET_KEY_TAKEN)
    );
    assert!(snippet_form::form_issue(
        snippets,
        None,
        "fresh",
        "echo hi",
        Some(strings::ONBOARDING_DEMO_KEY_GLOBAL),
        &[strings::ONBOARDING_DEMO_BOX.to_string()],
    )
    .is_some());
    // The same key is allowed when the pin lists do not overlap.
    assert_eq!(
        snippet_form::form_issue(
            snippets,
            None,
            "fresh",
            "echo hi",
            Some(strings::ONBOARDING_DEMO_KEY_PINNED),
            &[strings::ONBOARDING_DEMO_BOX.to_string()],
        ),
        None
    );
    // A key the window answers is refused with that action's name.
    let why = config::snippet_key_conflict(&demo.config.keys, snippets, None, &[], "Ctrl+Shift+T")
        .expect("a window chord is refused");
    assert!(
        why.contains(strings::KEYS_NEW_TAB),
        "the refusal names the action: {why}"
    );
    // A key with non-overlapping pins is free even when another snippet holds it.
    assert!(config::snippet_key_conflict(
        &demo.config.keys,
        snippets,
        None,
        &[strings::ONBOARDING_DEMO_BOX.to_string()],
        strings::ONBOARDING_DEMO_KEY_PINNED,
    )
    .is_none());
    assert!(config::snippet_key_conflict(
        &demo.config.keys,
        snippets,
        None,
        &[strings::ONBOARDING_DEMO_SHELL.to_string()],
        strings::ONBOARDING_DEMO_KEY_PINNED,
    )
    .is_some());
}

#[test]
fn a_new_topic_added_to_the_list_needs_no_runner_change() {
    static EXTRA: [Topic; 1] = [Topic {
        name: "Extra",
        steps: &[Step {
            title: "A test step",
            body: "A card the runner already knows how to draw.",
            live: &[Live::Bar],
            done: Done::Any(&[Tag::TabOpened]),
            seed: Seed::None,
        }],
        keys: &[],
    }];
    let ctx = context();
    let mut state = State::with_topics(&EXTRA);
    state.open();
    let mut time = 0.0;
    let targets = targets(SIZE);
    let (words, _) = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    assert!(has(&words, "A test step"));
    assert!(has(&words, "Extra"));
    assert!(!state.live_regions().is_empty());
    state.note(Tag::TabOpened);
    let (words, _) = settle(&ctx, &mut state, &targets, &mut time, SIZE);
    assert!(has(&words, strings::ONBOARDING_DONE));
    assert!(has(&words, strings::ONBOARDING_FINISH));
}
