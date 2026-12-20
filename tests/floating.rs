//! Every floating layer draws on the shared popup frame: a surface above the shell with
//! an elevation shadow behind it. No window is needed: one egui frame per layer.

use egui::{pos2, vec2, Context, RawInput, Rect};

use trybit_terminal::theme::Theme;
use trybit_terminal::ui::context_menu::{self, Menu};
use trybit_terminal::ui::controls::paint;
use trybit_terminal::ui::material::elev::Level;
use trybit_terminal::ui::material::roles::Roles;
use trybit_terminal::ui::title_bar::Tab;
use trybit_terminal::ui::{
    palette, profile_form, profile_menu, session_notice, snippet_form, snippet_list,
    snippet_palette, switcher, tab_menu,
};

fn context() -> Context {
    trybit_terminal::ui::shell::context("")
}

fn input(time: f64) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        time: Some(time),
        ..Default::default()
    }
}

/// Every shape of the output, with the shapes inside a `Shape::Vec` opened out in order.
fn flatten(shape: &egui::epaint::Shape, out: &mut Vec<egui::epaint::Shape>) {
    match shape {
        egui::epaint::Shape::Vec(shapes) => {
            for shape in shapes {
                flatten(shape, out);
            }
        }
        egui::epaint::Shape::Callback(_) => {}
        other => out.push(other.clone()),
    }
}

/// Checks that a popup's frame has a soft shadow in front of the shell and after its
/// surface: the first blurred rectangle comes before a filled surface rectangle.
fn assert_raised(output: &egui::FullOutput, name: &str) {
    let theme = Theme::default();
    let surface = paint::colour(Roles::of(&theme).surface_container_high);
    let mut shapes = Vec::new();
    for clipped in &output.shapes {
        flatten(&clipped.shape, &mut shapes);
    }
    let shadow = shapes.iter().position(|shape| match shape {
        egui::epaint::Shape::Rect(rect) => rect.blur_width > 0.0,
        _ => false,
    });
    let Some(shadow) = shadow else {
        panic!("{name}: the popup has an elevation shadow");
    };
    let (blur, shadow_rect) = match &shapes[shadow] {
        egui::epaint::Shape::Rect(rect) => (rect.blur_width, rect.rect),
        _ => unreachable!(),
    };
    assert!(
        blur >= Level::One.blur() && blur <= Level::Three.blur(),
        "{name}: the shadow comes from an elevation level, not a literal: {blur}"
    );
    let raised = shapes[shadow + 1..].iter().any(|shape| match shape {
        egui::epaint::Shape::Rect(rect) => {
            rect.fill == surface && rect.rect.width() <= shadow_rect.width() + 1.0
        }
        _ => false,
    });
    assert!(raised, "{name}: the surface sits over its shadow");
}

/// Runs a few frames and answers the last: the first sets up the fonts egui needs, and
/// the time step lets the popup's fade-in reach full opacity.
fn frame(ctx: &Context, mut run: impl FnMut(&egui::Context)) -> egui::FullOutput {
    let _ = ctx.run(input(0.0), &mut run);
    let _ = ctx.run(input(1.0), &mut run);
    ctx.run(input(2.0), run)
}

#[test]
fn every_floating_layer_draws_a_raised_popup_frame() {
    let tabs = vec![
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
    ];
    let config = trybit_terminal::config::Config::default();
    let theme = Theme::default();
    let rows = [snippet_list::Row {
        index: 0,
        name: "status",
        text: "git status",
    }];

    let ctx = context();
    let mut menu = context_menu::State::default();
    menu.open(pos2(40.0, 40.0));
    let out = frame(&ctx, |ctx| {
        let _ = menu.show(
            ctx,
            &theme,
            &Menu {
                can_copy: true,
                profiles: &[],
            },
        );
    });
    assert_raised(&out, "terminal menu");

    let ctx = context();
    let mut menu = profile_menu::State::default();
    menu.open(0, pos2(800.0, 40.0));
    assert_raised(
        &frame(&ctx, |ctx| {
            let _ = menu.show(ctx, &theme);
        }),
        "profile menu",
    );

    let ctx = context();
    let mut menu = tab_menu::State::default();
    menu.open_menu(0, pos2(120.0, 20.0));
    assert_raised(
        &frame(&ctx, |ctx| {
            let _ = menu.show(ctx, &theme, &tabs);
        }),
        "tab menu",
    );

    let ctx = context();
    let mut list = switcher::State::default();
    list.follow(0, tabs.len());
    assert_raised(
        &frame(&ctx, |ctx| {
            let _ = list.show(ctx, &theme, &tabs);
        }),
        "switcher",
    );

    let ctx = context();
    let mut palette = palette::State::default();
    palette.open();
    assert_raised(
        &frame(&ctx, |ctx| {
            let _ = palette.show(ctx, &theme, &config, &tabs);
        }),
        "palette",
    );

    let ctx = context();
    let mut list = snippet_list::State::default();
    list.open(pos2(900.0, 500.0));
    assert_raised(
        &frame(&ctx, |ctx| {
            let _ = list.show(ctx, &theme, &[], &rows, None);
        }),
        "snippet list",
    );

    let ctx = context();
    let mut palette = snippet_palette::State::default();
    palette.open();
    assert_raised(
        &frame(&ctx, |ctx| {
            let _ = palette.show(ctx, &theme, &rows);
        }),
        "snippet palette",
    );

    let ctx = context();
    let mut form = profile_form::State::default();
    form.open_new();
    assert_raised(
        &frame(&ctx, |ctx| {
            let _ = form.show(ctx, &theme, &config.profiles, &[]);
        }),
        "profile form",
    );

    let ctx = context();
    let mut form = snippet_form::State::default();
    form.open_new();
    assert_raised(
        &frame(&ctx, |ctx| {
            let _ = form.show(ctx, &theme, &config.profiles, &config.snippets);
        }),
        "snippet form",
    );

    let ctx = context();
    let mut notice = session_notice::State::default();
    notice.open("bad key");
    assert_raised(
        &frame(&ctx, |ctx| {
            let _ = notice.show(ctx, &theme);
        }),
        "session notice",
    );
}
