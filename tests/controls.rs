//! The shared controls: one frame of each in a real egui context, with a pointer over it
//! and no window open. The pure colour tests live beside each control.

use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::controls::button::{Button, IconButton, Kind as ButtonKind};
use trybit_terminal::ui::controls::choice::{Segmented, Switch};
use trybit_terminal::ui::controls::frame;
use trybit_terminal::ui::controls::paint;
use trybit_terminal::ui::controls::row::{self, NavItem};
use trybit_terminal::ui::controls::snackbar::{self, Message};
use trybit_terminal::ui::controls::state::Look;
use trybit_terminal::ui::controls::{select, text_field, Slider};
use trybit_terminal::ui::icons::Icon;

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

fn button_event(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// One frame of a CentralPanel closure.
fn panel(
    ctx: &Context,
    events: Vec<Event>,
    mut run: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    ctx.run(raw(events), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| run(ui));
    })
}

#[test]
fn a_button_hovers_clicks_and_draws_its_focus_ring() {
    let ctx = context();
    let theme = Theme::default();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        panel(&ctx, Vec::new(), |ui| {
            rect = Button::new("Save").show(ui, &theme).rect;
        });
    }
    let at = rect.center();

    let mut hovered = false;
    panel(&ctx, vec![Event::PointerMoved(at)], |ui| {
        hovered = Button::new("Save").show(ui, &theme).hovered();
    });
    assert!(hovered, "the pointer is over the button");

    let mut clicked = false;
    for down in [true, false] {
        panel(&ctx, vec![button_event(at, down)], |ui| {
            clicked |= Button::new("Save").show(ui, &theme).clicked();
        });
    }
    assert!(clicked, "a press and release clicks the button");

    // The focus is requested after the button painted its frame, so the ring shows on the
    // next frame, as it does for a widget that takes focus from the keyboard.
    panel(&ctx, Vec::new(), |ui| {
        Button::new("Save").show(ui, &theme).request_focus();
    });
    let mut focused = false;
    let output = panel(&ctx, Vec::new(), |ui| {
        focused = Button::new("Save").show(ui, &theme).has_focus();
    });
    assert!(focused, "the button took the focus");
    let ring = output.shapes.iter().any(|clipped| match &clipped.shape {
        egui::epaint::Shape::Rect(shape) => (shape.stroke.width - paint::FOCUS_WIDTH).abs() < 0.01,
        _ => false,
    });
    assert!(ring, "a focused button draws its focus ring");
}

#[test]
fn a_disabled_button_neither_hovers_nor_clicks() {
    let ctx = context();
    let theme = Theme::default();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        panel(&ctx, Vec::new(), |ui| {
            rect = Button::new("Delete")
                .kind(ButtonKind::Danger)
                .enabled(false)
                .show(ui, &theme)
                .rect;
        });
    }
    let at = rect.center();
    let mut resting = false;
    let mut clicked = false;
    panel(&ctx, vec![Event::PointerMoved(at)], |ui| {
        let response = Button::new("Delete")
            .kind(ButtonKind::Danger)
            .enabled(false)
            .show(ui, &theme);
        // egui still reports the pointer over the rect, but the control ignores it.
        let look = Look::of(&response, false);
        resting =
            look.disabled && look.state == trybit_terminal::ui::material::roles::State::Enabled;
        clicked |= response.clicked();
    });
    for down in [true, false] {
        panel(&ctx, vec![button_event(at, down)], |ui| {
            clicked |= Button::new("Delete")
                .enabled(false)
                .show(ui, &theme)
                .clicked();
        });
    }
    assert!(resting, "a disabled button stays in the resting state");
    assert!(!clicked, "a disabled button does not answer a click");
}

#[test]
fn an_icon_button_clicks_the_icon_under_the_pointer() {
    let ctx = context();
    let theme = Theme::default();
    let mut rects = [Rect::NOTHING; 2];
    for _ in 0..2 {
        panel(&ctx, Vec::new(), |ui| {
            ui.horizontal(|ui| {
                rects[0] = IconButton::new(Icon::Settings).show(ui, &theme).rect;
                rects[1] = IconButton::new(Icon::Close).danger().show(ui, &theme).rect;
            });
        });
    }
    assert_eq!(rects[0].width(), 28.0);
    assert_eq!(rects[1].width(), 28.0);
    let mut clicked = [false; 2];
    for down in [true, false] {
        panel(&ctx, vec![button_event(rects[1].center(), down)], |ui| {
            ui.horizontal(|ui| {
                clicked[0] |= IconButton::new(Icon::Settings).show(ui, &theme).clicked();
                clicked[1] |= IconButton::new(Icon::Close)
                    .danger()
                    .show(ui, &theme)
                    .clicked();
            });
        });
    }
    assert!(clicked[1], "the cross under the press is clicked");
    assert!(!clicked[0], "the other button is not");
}

#[test]
fn a_switch_clicks_at_its_own_rect_and_keeps_its_24_pt_height() {
    let ctx = context();
    let theme = Theme::default();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        panel(&ctx, Vec::new(), |ui| {
            rect = Switch::new(false).show(ui, &theme).rect;
        });
    }
    assert_eq!(rect.size(), vec2(40.0, 24.0));
    let mut clicked = false;
    for down in [true, false] {
        panel(&ctx, vec![button_event(rect.center(), down)], |ui| {
            clicked |= Switch::new(false).show(ui, &theme).clicked();
        });
    }
    assert!(clicked, "the switch answers a press on its track");
}

#[test]
fn a_segmented_row_answers_the_option_under_the_pointer() {
    let ctx = context();
    let theme = Theme::default();
    let options = ["Percents", "Bars"];
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        panel(&ctx, Vec::new(), |ui| {
            let (response, _) = Segmented::new(&options, 0).show(ui, &theme);
            rect = response.rect;
        });
    }
    assert!(rect.width() > 20.0, "the row is laid out");
    let mut chosen = None;
    for down in [true, false] {
        panel(
            &ctx,
            vec![button_event(
                pos2(rect.right() - 10.0, rect.center().y),
                down,
            )],
            |ui| {
                let (_, picked) = Segmented::new(&options, 0).show(ui, &theme);
                if picked.is_some() {
                    chosen = picked;
                }
            },
        );
    }
    assert_eq!(chosen, Some(1), "a press on Bars picks the second option");
    let mut none = None;
    panel(
        &ctx,
        vec![Event::PointerMoved(pos2(
            rect.left() + 10.0,
            rect.center().y,
        ))],
        |ui| {
            let (_, picked) = Segmented::new(&options, 0).show(ui, &theme);
            none = picked;
        },
    );
    assert_eq!(none, None, "a hover picks nothing");
}

#[test]
fn the_select_menu_draws_its_selected_word() {
    let ctx = context();
    let theme = Theme::default();
    let mut words = Vec::new();
    for _ in 0..2 {
        let output = panel(&ctx, Vec::new(), |ui| {
            let picked = select(
                ui,
                &theme,
                "test-select",
                160.0,
                &["Dark", "Light"],
                0,
                true,
            );
            assert_eq!(picked, None, "no click, no pick");
        });
        words.clear();
        for clipped in &output.shapes {
            if let egui::epaint::Shape::Text(text) = &clipped.shape {
                words.push(text.galley.text().to_string());
            }
        }
    }
    assert!(
        words.iter().any(|word| word == "Dark"),
        "the selected option is drawn: {words:?}"
    );
}

#[test]
fn a_text_field_takes_focus_and_draws_its_ring() {
    let ctx = context();
    let theme = Theme::default();
    let mut text = String::new();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        panel(&ctx, Vec::new(), |ui| {
            rect = text_field(ui, &theme, 200.0, 32.0, &mut text, "Name", true).rect;
        });
    }
    for down in [true, false] {
        panel(&ctx, vec![button_event(rect.center(), down)], |ui| {
            text_field(ui, &theme, 200.0, 32.0, &mut text, "Name", true);
        });
    }
    let mut focused = false;
    let output = panel(&ctx, Vec::new(), |ui| {
        focused = text_field(ui, &theme, 200.0, 32.0, &mut text, "Name", true).has_focus();
    });
    assert!(focused, "a click gives the field the keys");
    let ring = output.shapes.iter().any(|clipped| match &clipped.shape {
        egui::epaint::Shape::Rect(shape) => (shape.stroke.width - paint::FOCUS_WIDTH).abs() < 0.01,
        _ => false,
    });
    assert!(ring, "a focused field draws its focus ring");
}

#[test]
fn a_disabled_text_field_does_not_take_the_keys() {
    let ctx = context();
    let theme = Theme::default();
    let mut text = String::from("fixed");
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        panel(&ctx, Vec::new(), |ui| {
            rect = text_field(ui, &theme, 200.0, 32.0, &mut text, "Name", false).rect;
        });
    }
    for down in [true, false] {
        panel(&ctx, vec![button_event(rect.center(), down)], |ui| {
            text_field(ui, &theme, 200.0, 32.0, &mut text, "Name", false);
        });
    }
    let mut focused = false;
    panel(&ctx, Vec::new(), |ui| {
        focused = text_field(ui, &theme, 200.0, 32.0, &mut text, "Name", false).has_focus();
    });
    assert!(!focused, "a disabled field never takes the keys");
}

#[test]
fn a_slider_moves_to_the_press() {
    let ctx = context();
    let theme = Theme::default();
    let mut value = 0.0_f64;
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        panel(&ctx, Vec::new(), |ui| {
            rect = Slider::new(&mut value, 0.0..=100.0)
                .step(1.0)
                .size(160.0, 32.0)
                .show(ui, &theme)
                .rect;
        });
    }
    let at = pos2(rect.left() + rect.width() * 0.8, rect.center().y);
    for down in [true, false] {
        panel(&ctx, vec![button_event(at, down)], |ui| {
            Slider::new(&mut value, 0.0..=100.0)
                .step(1.0)
                .size(160.0, 32.0)
                .show(ui, &theme);
        });
    }
    assert!(
        value > 60.0,
        "a press near the right end moves the value there: {value}"
    );
}

#[test]
fn a_nav_item_selects_and_clicks_the_row_under_the_pointer() {
    let ctx = context();
    let theme = Theme::default();
    let mut rects = [Rect::NOTHING; 2];
    for _ in 0..2 {
        panel(&ctx, Vec::new(), |ui| {
            ui.vertical(|ui| {
                rects[0] = NavItem::new(Icon::Terminal, "Terminal")
                    .selected(true)
                    .show(ui, &theme)
                    .rect;
                rects[1] = NavItem::new(Icon::Settings, "Settings")
                    .show(ui, &theme)
                    .rect;
            });
        });
    }
    assert_eq!(rects[0].height(), 36.0);
    assert!(rects[0].width() > 0.0);
    let mut clicked = [false; 2];
    for down in [true, false] {
        panel(&ctx, vec![button_event(rects[1].center(), down)], |ui| {
            ui.vertical(|ui| {
                clicked[0] |= NavItem::new(Icon::Terminal, "Terminal")
                    .selected(true)
                    .show(ui, &theme)
                    .clicked();
                clicked[1] |= NavItem::new(Icon::Settings, "Settings")
                    .show(ui, &theme)
                    .clicked();
            });
        });
    }
    assert!(clicked[1], "the Settings row is clicked");
    assert!(!clicked[0], "the Terminal row is not");
}

#[test]
fn a_chip_keeps_its_22_pt_height_and_a_row_paints_its_fill() {
    let ctx = context();
    let theme = Theme::default();
    let mut height = 0.0;
    let mut fill = None;
    let output = panel(&ctx, Vec::new(), |ui| {
        height = row::chip(ui, &theme, "Ctrl+Shift+T").rect.height();
        let (rect, _) = ui.allocate_exact_size(vec2(200.0, 24.0), egui::Sense::hover());
        row::paint_row(ui.painter(), &theme, rect, false, true);
        fill = row::colours(&theme, false, true);
        row::paint_tile(
            ui.painter(),
            &theme,
            rect,
            None,
            Icon::Terminal,
            Look::ENABLED,
        );
    });
    assert_eq!(height, 22.0);
    let expected = paint::colour(fill.expect("a hovered row has a fill"));
    let painted = output.shapes.iter().any(|clipped| match &clipped.shape {
        egui::epaint::Shape::Rect(shape) => shape.fill == expected,
        _ => false,
    });
    assert!(painted, "the hovered row is drawn in its fill colour");
}

#[test]
fn the_snackbar_draws_its_words_in_the_inverse_ink() {
    let ctx = context();
    let theme = Theme::default();
    let message = Message::info("Exported to /tmp/grid.txt");
    let _ = ctx.run(raw(Vec::new()), |ctx| {
        snackbar::show(ctx, &theme, &message, 38.0);
    });
    let output = ctx.run(raw(Vec::new()), |ctx| {
        snackbar::show(ctx, &theme, &message, 38.0);
    });
    let mut words = String::new();
    for clipped in &output.shapes {
        if let egui::epaint::Shape::Text(text) = &clipped.shape {
            words.push_str(text.galley.text());
            words.push(' ');
        }
    }
    let roles = trybit_terminal::ui::material::roles::Roles::of(&theme);
    assert!(
        words.contains("Exported"),
        "the snackbar message is drawn: {words:?}"
    );
    assert_eq!(
        frame::snackbar(&theme).fill,
        paint::colour(roles.inverse_surface)
    );
}

#[test]
fn a_long_snackbar_text_is_cut_in_the_middle() {
    let ctx = context();
    let theme = Theme::default();
    let path = "/very/long/directory/name/with/many/more/parts/that/keep/going/and/going/until/we/reach/export.log";
    let message = Message::info(format!(
        "{} {path}",
        trybit_terminal::ui::strings::EXPORT_WROTE
    ));
    let mut output = None;
    for _ in 0..2 {
        output = Some(ctx.run(raw(Vec::new()), |ctx| {
            snackbar::show(ctx, &theme, &message, 38.0);
        }));
    }
    let output = output.expect("two frames");
    let mut words = String::new();
    for clipped in &output.shapes {
        if let egui::epaint::Shape::Text(text) = &clipped.shape {
            words.push_str(text.galley.text());
        }
    }
    let shown = words.trim();
    assert!(shown.starts_with(trybit_terminal::ui::strings::EXPORT_WROTE));
    assert!(shown.ends_with("export.log"));
    assert!(shown.contains(trybit_terminal::ui::strings::SETTINGS_CUT));
    assert!(shown.chars().count() <= 100);
}
