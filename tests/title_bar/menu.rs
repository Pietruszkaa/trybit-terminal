//! The bar's own right-press menu and the tab menu.

use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
use trybit_terminal::ui::title_bar::{show, Action, Bar, HEIGHT};

use super::{context, frame_with, right_press, run, tabs, theme};

#[test]
fn a_right_press_on_the_bar_opens_the_menu_and_a_press_outside_closes_it() {
    let ctx = context();
    let mut bar = Bar::default();
    // Right of the tabs, where the bar is nothing but bar.
    let at = pos2(560.0, HEIGHT / 2.0);
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let events = vec![Event::PointerMoved(at), click(true), click(false)];
    run(&ctx, &tabs(), events, 800.0, &mut bar);
    assert!(bar.menu.is_some(), "the bar opens its menu");
    run(&ctx, &tabs(), vec![], 800.0, &mut bar);
    let rect = bar.menu_rect.expect("the menu is drawn on the next frame");
    let widest = ["New tab", "Minimize", "Maximize", "Close"]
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
        "the menu has room for its words: {} for {widest}",
        rect.width()
    );
    assert!(
        rect.width() < widest + 40.0,
        "the menu is no wider than its words: {} for {widest}",
        rect.width()
    );
    assert!(rect.bottom() > HEIGHT, "it hangs below the bar");
    // A primary press right of the menu, and clear of the window buttons, closes it.
    let away = pos2(680.0, HEIGHT / 2.0);
    let press = |pressed| Event::PointerButton {
        pos: away,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let events = vec![Event::PointerMoved(away), press(true), press(false)];
    run(&ctx, &tabs(), events, 800.0, &mut bar);
    assert!(bar.menu.is_none(), "a press outside the menu closes it");
}

#[test]
fn a_right_press_on_a_tab_does_not_open_the_bar_menu() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    let at = first.bar.tabs[0].rect.center();
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let events = vec![Event::PointerMoved(at), click(true), click(false)];
    let frame = frame_with(&ctx, &tabs(), events, 800.0);
    assert!(frame.bar.menu.is_none(), "a tab is not the bar");
}

#[test]
fn a_desktop_with_a_window_menu_is_asked_for_it() {
    let ctx = context();
    let mut bar = Bar {
        system_menu: true,
        ..Bar::default()
    };
    let at = pos2(560.0, HEIGHT / 2.0);
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let events = vec![Event::PointerMoved(at), click(true), click(false)];
    let action = run(&ctx, &tabs(), events, 800.0, &mut bar);
    assert_eq!(
        action,
        Some(Action::ShowMenu {
            x: 560,
            y: (HEIGHT / 2.0) as i32
        }),
        "the press goes to the desktop's own menu"
    );
    assert!(bar.menu.is_none(), "and no menu of ours is drawn");
}

#[test]
fn the_tab_menu_pins_duplicates_and_renames() {
    let ctx = context();
    let tabs = tabs();
    let mut bar = Bar::default();
    let click = |ctx: &Context, tabs: &[super::Tab], bar: &mut Bar, at: Pos2| -> Option<Action> {
        run(ctx, tabs, vec![Event::PointerMoved(at)], 800.0, bar);
        let down = Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::default(),
        };
        run(ctx, tabs, vec![down], 800.0, bar);
        let up = Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        };
        run(ctx, tabs, vec![up], 800.0, bar)
    };
    let confirm = |ctx: &Context, tabs: &[super::Tab], bar: &mut Bar, row: usize, want: Action| {
        let at = bar.tab_menu.row_rects()[row].center();
        let got = click(ctx, tabs, bar, at);
        assert_eq!(got, Some(want));
    };
    run(&ctx, &tabs, vec![], 800.0, &mut bar);
    let at = bar.tabs[0].rect.center();
    run(&ctx, &tabs, right_press(at), 800.0, &mut bar);
    assert_eq!(bar.tab_menu.row_rects().len(), 3);
    // Duplicate is the third row.
    confirm(&ctx, &tabs, &mut bar, 2, Action::DuplicateTab(0));

    run(&ctx, &tabs, vec![], 800.0, &mut bar);
    run(&ctx, &tabs, right_press(at), 800.0, &mut bar);
    confirm(
        &ctx,
        &tabs,
        &mut bar,
        1,
        Action::PinTab {
            index: 0,
            pinned: true,
        },
    );

    run(&ctx, &tabs, vec![], 800.0, &mut bar);
    run(&ctx, &tabs, right_press(at), 800.0, &mut bar);
    let rename_row = bar.tab_menu.row_rects()[0].center();
    let opened = click(&ctx, &tabs, &mut bar, rename_row);
    assert_eq!(opened, None, "Rename opens the field and waits for a name");
    assert!(bar.renaming(), "the rename field has the keys");
    let typed = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
        events: vec![
            Event::Text("deploy".to_string()),
            Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ],
        ..Default::default()
    };
    let mut action = None;
    let _ = ctx.run(typed, |ctx| {
        action = show(
            ctx,
            &theme(),
            &tabs,
            &mut bar,
            true,
            false,
            trybit_terminal::config::SidebarSide::Right,
        );
    });
    assert_eq!(
        action,
        Some(Action::RenameTab {
            index: 0,
            name: Some("deploy".to_string())
        })
    );
    assert!(!bar.renaming());
}
