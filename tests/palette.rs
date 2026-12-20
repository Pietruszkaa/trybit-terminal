//! The command palette: the list it builds over every window action, and the keys and the
//! press that pick a row. No window is needed: an egui context runs its frames.

use egui::{pos2, vec2, Context, Event, Key, Modifiers, RawInput, Rect};
use trybit_terminal::config::Config;
use trybit_terminal::keys::Action as KeyAction;
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::palette::{self, Action};
use trybit_terminal::ui::title_bar::Tab;

fn config() -> Config {
    let mut config = Config::default();
    config.snippets.push(trybit_terminal::config::Snippet {
        name: "deploy".to_string(),
        text: "cargo deploy".to_string(),
        pins: Vec::new(),
        key: None,
    });
    config
}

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

fn key(key: Key) -> RawInput {
    raw(vec![Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }])
}

#[test]
fn every_window_action_is_in_the_list() {
    let mut config = config();
    config.profiles.push(trybit_terminal::config::Profile {
        name: "box".to_string(),
        command: String::new(),
        ssh: Some(trybit_terminal::config::Ssh {
            host: "box.example".to_string(),
            user: String::new(),
            port: 22,
            hops: Vec::new(),
            key: None,
            password: None,
        }),
        icon: String::new(),
        colour: None,
        look: Default::default(),
    });
    let entries = palette::entries(&config, &tabs());
    let actions: Vec<Action> = entries.iter().map(|entry| entry.action.clone()).collect();
    // Every chord the Keybinds group lists is in the palette, the palette's own chord aside.
    // The two split keys are the four sides below, since the menu offers all four sides.
    for action in KeyAction::ALL {
        if matches!(
            action,
            KeyAction::Palette | KeyAction::SplitHorizontal | KeyAction::SplitVertical
        ) {
            continue;
        }
        assert!(
            actions.contains(&Action::Key(action)),
            "{action:?} is missing from the palette"
        );
    }
    for side in [
        trybit_terminal::mux::Side::Right,
        trybit_terminal::mux::Side::Left,
        trybit_terminal::mux::Side::Up,
        trybit_terminal::mux::Side::Down,
    ] {
        assert!(
            actions.contains(&Action::Split(side)),
            "the split to {side:?} is missing from the palette"
        );
    }
    for wanted in [
        Action::NextTab,
        Action::PreviousTab,
        Action::SelectTab(0),
        Action::SelectTab(1),
        Action::CloseTab,
        Action::CopyPath,
        Action::ExportFile,
        Action::ResizeLeft,
        Action::ResizeRight,
        Action::ScrollBack,
        Action::ScrollForward,
        Action::ScrollBottom,
        Action::NewProfile,
        Action::OpenProfile(0),
        Action::EditProfile(0),
        Action::DeleteProfile(0),
        Action::NewSnippet,
        Action::RunSnippet(0),
    ] {
        assert!(
            actions.contains(&wanted),
            "{wanted:?} is missing from the palette"
        );
    }
    for name in Theme::names() {
        assert!(
            actions.contains(&Action::Theme(name.to_string())),
            "the theme {name} is missing from the palette"
        );
    }
    // No row runs the palette itself, and a row with a chord from the file shows it.
    assert!(
        !actions.contains(&Action::Key(KeyAction::Palette)),
        "the palette does not list itself"
    );
    let entry = entries
        .iter()
        .find(|entry| entry.action == Action::Key(KeyAction::NewTab))
        .expect("the new tab row");
    assert_eq!(entry.chord.as_deref(), Some("Ctrl+Shift+T"));
    assert_eq!(entry.label, "New tab");
    let tab = entries
        .iter()
        .find(|entry| entry.action == Action::SelectTab(1))
        .expect("the second tab's row");
    assert_eq!(tab.label, "Go to tab 2: box");
}

#[test]
fn typing_narrows_the_list_and_enter_runs_the_first_row() {
    let ctx = context();
    let mut state = palette::State::default();
    state.open();
    let config = config();
    let tabs = tabs();
    // Frame one asks for the keys; frame two types the query; frame three presses Enter.
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            assert_eq!(state.show(ctx, &Theme::default(), &config, &tabs), None);
        });
    }
    assert!(
        state.is_open(),
        "the palette stays out while it is searched"
    );
    let _ = ctx.run(raw(vec![Event::Text("new tab".to_string())]), |ctx| {
        assert_eq!(state.show(ctx, &Theme::default(), &config, &tabs), None);
    });
    let mut chosen = None;
    let _ = ctx.run(key(Key::Enter), |ctx| {
        chosen = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    assert_eq!(
        chosen,
        Some(Action::Key(KeyAction::NewTab)),
        "the first row that matches the query runs"
    );
    assert!(!state.is_open(), "and the palette closes behind it");
}

#[test]
fn the_arrows_move_the_selection() {
    let ctx = context();
    let mut state = palette::State::default();
    state.open();
    let config = config();
    let tabs = tabs();
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            let _ = state.show(ctx, &Theme::default(), &config, &tabs);
        });
    }
    let _ = ctx.run(raw(vec![Event::Text("focus pane".to_string())]), |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    let _ = ctx.run(key(Key::ArrowDown), |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    let mut chosen = None;
    let _ = ctx.run(key(Key::Enter), |ctx| {
        chosen = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    assert_eq!(
        chosen,
        Some(Action::Key(KeyAction::FocusRight)),
        "down moves from the left row to the right one"
    );
}

#[test]
fn clearing_the_search_grows_the_panel_back() {
    let ctx = context();
    let mut state = palette::State::default();
    state.open();
    let config = config();
    let tabs = tabs();
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            let _ = state.show(ctx, &Theme::default(), &config, &tabs);
        });
    }
    let full = state.rect().expect("the palette was drawn").height();
    let _ = ctx.run(raw(vec![Event::Text("zzzz".to_string())]), |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    let small = state.rect().expect("the palette was drawn").height();
    assert!(
        small < full,
        "a search with no match shrinks the panel: {small} is not below {full}"
    );
    // Four backspaces clear the query again.
    let backspace = Event::Key {
        key: Key::Backspace,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let _ = ctx.run(raw(vec![backspace; 4]), |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    let back = state.rect().expect("the palette was drawn").height();
    assert_eq!(back, full, "clearing the search grows the panel back");
}

#[test]
fn escape_closes_the_palette() {
    let ctx = context();
    let mut state = palette::State::default();
    state.open();
    let config = config();
    let tabs = tabs();
    let _ = ctx.run(raw(Vec::new()), |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    assert!(state.rect().is_some(), "the palette was drawn");
    let _ = ctx.run(key(Key::Escape), |ctx| {
        assert_eq!(state.show(ctx, &Theme::default(), &config, &tabs), None);
    });
    assert!(!state.is_open(), "Escape puts the palette away");
}

#[test]
fn a_query_that_matches_nothing_runs_nothing() {
    let ctx = context();
    let mut state = palette::State::default();
    state.open();
    let config = config();
    let tabs = tabs();
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            let _ = state.show(ctx, &Theme::default(), &config, &tabs);
        });
    }
    let _ = ctx.run(raw(vec![Event::Text("zzzz".to_string())]), |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    let mut chosen = None;
    let _ = ctx.run(key(Key::Enter), |ctx| {
        chosen = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    assert_eq!(chosen, None, "an empty list runs nothing");
    assert!(
        state.is_open(),
        "and the palette stays open to fix the query"
    );
}

#[test]
fn two_letters_open_a_profile_with_its_own_host_font_and_theme() {
    use trybit_terminal::config::{Profile, Ssh};
    use trybit_terminal::profile::Overrides;
    let mut config = config();
    config.profiles.push(Profile {
        name: "work".to_string(),
        command: String::new(),
        ssh: Some(Ssh {
            host: "work.example".to_string(),
            user: "me".to_string(),
            port: 22,
            hops: Vec::new(),
            key: None,
            password: None,
        }),
        icon: String::new(),
        colour: None,
        look: Overrides {
            theme: Some("light".to_string()),
            font_family: Some("DejaVu Sans Mono".to_string()),
            font_size: Some(16.0),
            ..Overrides::default()
        },
    });
    config.profiles.push(Profile {
        name: "home".to_string(),
        command: String::new(),
        ssh: Some(Ssh {
            host: "home.example".to_string(),
            user: "me".to_string(),
            port: 22,
            hops: Vec::new(),
            key: None,
            password: None,
        }),
        icon: String::new(),
        colour: None,
        look: Overrides {
            theme: Some("dark".to_string()),
            font_size: Some(12.0),
            ..Overrides::default()
        },
    });
    let ctx = context();
    let mut state = palette::State::default();
    state.open();
    let tabs = tabs();
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            let _ = state.show(ctx, &Theme::default(), &config, &tabs);
        });
    }
    // Two keys: `w` and `o`. The row for opening `work` comes first.
    let _ = ctx.run(raw(vec![Event::Text("wo".to_string())]), |ctx| {
        assert_eq!(state.show(ctx, &Theme::default(), &config, &tabs), None);
    });
    let mut chosen = None;
    let _ = ctx.run(key(Key::Enter), |ctx| {
        chosen = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    assert_eq!(chosen, Some(Action::OpenProfile(0)));
    assert!(!state.is_open());
}

#[test]
fn a_recent_profile_ranks_ahead_of_the_others() {
    use trybit_terminal::config::{Profile, Ssh};
    let mut config = Config::default();
    for name in ["work", "home"] {
        config.profiles.push(Profile {
            name: name.to_string(),
            command: String::new(),
            ssh: Some(Ssh {
                host: format!("{name}.example"),
                user: String::new(),
                port: 22,
                hops: Vec::new(),
                key: None,
                password: None,
            }),
            icon: String::new(),
            colour: None,
            look: Default::default(),
        });
    }
    config.recent_profiles = vec!["home".to_string()];
    let ctx = context();
    let mut state = palette::State::default();
    state.open();
    let tabs = tabs();
    for _ in 0..2 {
        let _ = ctx.run(raw(Vec::new()), |ctx| {
            let _ = state.show(ctx, &Theme::default(), &config, &tabs);
        });
    }
    let _ = ctx.run(raw(vec![Event::Text("open profile".to_string())]), |ctx| {
        let _ = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    let mut chosen = None;
    let _ = ctx.run(key(Key::Enter), |ctx| {
        chosen = state.show(ctx, &Theme::default(), &config, &tabs);
    });
    assert_eq!(
        chosen,
        Some(Action::OpenProfile(1)),
        "the recent home profile comes before the older work profile"
    );
}
