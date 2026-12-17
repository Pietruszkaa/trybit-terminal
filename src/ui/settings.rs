//! The settings panel: every choice the config file holds, in groups, with the groups on
//! the left.
//!
//! The panel is the full height of the space between the tab bar and the bottom of the
//! window, and it slides in from beyond the window's right edge, over the sidebar. It
//! changes nothing itself. It draws the config as it is and answers one [`Change`]; the
//! app puts the change into its config, redraws what the change touches, and writes the
//! file. So the panel, the window and the file always say the same thing.
//!
//! The elements are deliberately large: a setting is a row with a name and a control,
//! not a compact table. A free value, such as the export directory, is not here: it is a
//! line in the file.

use egui::{Align, Color32, Layout, Pos2, Rect, RichText, Stroke, Vec2};

use crate::config::{
    Config, CursorStyle, Status, StatusStyle, FONT_SIZE, FONT_WEIGHT, LANGUAGES, LINK_KEYS, MARGIN,
    SCROLLBACK,
};
use crate::keys::Action;
use crate::theme::Theme;

use super::strings;
use super::title_bar;

/// How wide the panel is, in logical points. Wide enough for the longest theme label
/// and the longest family name, so nothing is pushed over the panel's own edge.
const WIDTH: f32 = 740.0;
/// The left column of groups.
const CATEGORY: f32 = 180.0;
/// The gap the panel keeps from its edges.
const PAD: f32 = 20.0;
/// One row's height, and the gap under it.
const ROW: f32 = 28.0;
const ROW_GAP: f32 = 12.0;
/// The width a row's name keeps.
const NAME: f32 = 170.0;
/// The width a row's control keeps.
const CONTROL: f32 = 300.0;

/// One setting the panel changed.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// The name of another theme.
    Theme(String),
    /// The family of the grid's face, as an installed font names it.
    FontFamily(String),
    /// The family of bold text, or empty for the font's own bold cut.
    BoldFamily(String),
    FontSize(f32),
    FontWeight(u16),
    BoldWeight(u16),
    Scrollback(usize),
    /// The directory "Export to file" writes to; empty means beside the program.
    ExportDir(String),
    /// Opens the system directory chooser for the export directory.
    ExportDirChoose,
    /// Returns the export directory to the program's own directory.
    ExportDirClear,
    /// How the terminal draws its cursor.
    CursorStyle(CursorStyle),
    /// Whether the cursor blinks.
    CursorBlink(bool),
    /// The modifier a click must hold to open a link; empty needs no key.
    LinkKey(String),
    /// The mounts the status bar measures, as the file names them.
    DiskMounts(Vec<String>),
    /// Whether the slim sidebar rail is shown.
    Sidebar(bool),
    /// The interface language code.
    Language(String),
    /// The empty border the grid keeps from every edge of the window.
    Margin(u32),
    StatusBar(bool),
    /// Whether the logo is drawn at the start of the tab bar.
    Logo(bool),
    /// Whether a profile tab closes when its session ends by itself.
    CloseProfileTabs(bool),
    /// Whether the first-run walkthrough opens on the next start.
    Onboarding(bool),
    /// Opens the walkthrough now, without changing the config.
    OnboardingAgain,
    /// Whether tabs and sessions are saved and restored between runs.
    RestoreSession(bool),
    /// The five switches of the status bar, as they now stand.
    Status(Status),
    /// Whether the band draws a percentage or a bar for each share.
    StatusStyle(StatusStyle),
    /// Takes the snippet at `index` out of the config.
    SnippetDropped(usize),
    /// Opens the snippet popup on a snippet that does not exist yet.
    SnippetNew,
    /// Opens the snippet popup on the snippet at `index`.
    SnippetEdit(usize),
}

/// The groups the panel shows on its left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Look,
    Terminal,
    Interface,
    Status,
    Keys,
    Snippets,
}

impl Page {
    const ALL: [Page; 6] = [
        Page::Look,
        Page::Terminal,
        Page::Interface,
        Page::Status,
        Page::Keys,
        Page::Snippets,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Look => strings::SETTINGS_APPEARANCE,
            Page::Terminal => strings::SETTINGS_TERMINAL,
            Page::Interface => strings::SETTINGS_WINDOW,
            Page::Status => strings::SETTINGS_STATUS_SECTION,
            Page::Keys => strings::SETTINGS_KEYS,
            Page::Snippets => strings::SETTINGS_SNIPPETS,
        }
    }
}

/// Whether the panel is out, how far it has slid, and which group is open.
pub struct State {
    open: bool,
    /// 0 is beyond the window's right edge, 1 is its place inside the window.
    slide: f32,
    page: Page,
    /// The action whose row was pressed, and which waits for the next key to be its chord.
    listening: Option<Action>,
    /// Why the last chord was refused. It stays until the next row press or chord.
    refused: Option<String>,
    /// The disk mounts as they are being typed, before they are committed.
    disk_mounts: Option<String>,
    /// A numeric setting's draft while its field has the keys.
    numbers: std::collections::HashMap<&'static str, String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            slide: 0.0,
            page: Page::default(),
            listening: None,
            refused: None,
            disk_mounts: None,
            numbers: std::collections::HashMap::new(),
        }
    }
}

impl State {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
        // A panel that opens shows the config as it is, not a draft left behind.
        self.disk_mounts = None;
        self.numbers.clear();
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.listening = None;
    }

    /// The action the panel waits for a chord for, if it is listening.
    pub fn listening(&self) -> Option<Action> {
        self.listening
    }

    /// Stops listening. `why` is the word about a chord another action already answers.
    pub fn stop_listening(&mut self, why: Option<String>) {
        self.listening = None;
        self.refused = why;
    }

    /// True while the panel's surface is over `at`, in logical points: a press there belongs
    /// to the panel, not to the grid it is drawn across. The panel hugs the window's right
    /// edge, and the slide lets a press through only once it is out of the window.
    pub fn covers(&self, at: Pos2, screen: Rect) -> bool {
        self.slide > 0.001 && at.x >= screen.right() - self.slide * WIDTH
    }

    /// Draws the panel while it is out and answers the one setting it changed, if any.
    /// `families` is every font family the machine has, for the font chooser.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        config: &Config,
        families: &[String],
    ) -> Option<Change> {
        let screen = ctx.screen_rect();
        // The band starts under the tab bar and ends at the window's floor: the sidebar's
        // own edge, which the status bar no longer crosses. The tab bar is always shown.
        let top = screen.top() + title_bar::HEIGHT;
        let size = Vec2::new(WIDTH, (screen.bottom() - top).max(1.0));
        // A press anywhere else in the window puts the panel away, as Escape does. A
        // press on the settings tile is not here: the sidebar read it first, and it
        // already turned the panel off.
        if self.open {
            let here =
                Rect::from_min_size(Pos2::new(screen.right() - self.slide * WIDTH, top), size);
            let pressed = ctx.input(|input| input.pointer.any_pressed());
            let away = ctx
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|pos| !here.contains(pos));
            if pressed && away {
                // A panel that goes away stops listening too: no key is given to an
                // action the panel no longer shows.
                self.close();
            }
        }
        let target = if self.open { 1.0 } else { 0.0 };
        let dt = ctx.input(|input| input.stable_dt).clamp(0.0, 0.05);
        let rate = 1.0 - (-dt * 16.0).exp();
        self.slide += (target - self.slide) * rate;
        if (self.slide - target).abs() < 0.004 {
            self.slide = target;
        } else {
            ctx.request_repaint();
        }
        if self.slide <= 0.001 {
            return None;
        }

        let rect = Rect::from_min_size(Pos2::new(screen.right() - self.slide * WIDTH, top), size);

        let mut change = None;
        let mut close = false;
        let mut page = self.page;
        let mut pick = None;
        let names = Theme::names();
        let mut listening = self.listening;
        let mut refused = self.refused.clone();

        egui::Area::new(egui::Id::new("settings-panel"))
            .order(egui::Order::Foreground)
            // The panel must be free to sit beyond the window's edge while it slides,
            // or egui pulls the area back inside and the contents leave the background.
            .constrain_to(Rect::EVERYTHING)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(size);
                ui.set_max_size(size);
                // One origin for the background and the contents: the area's own. A rect
                // taken from the screen can sit a frame behind it while the panel moves.
                let panel = Rect::from_min_size(ui.min_rect().min, size);
                let painter = ui.painter();
                // The panel covers the window's own edge, so it fills its whole rect
                // and marks the edge it slid in from.
                painter.rect_filled(panel, egui::CornerRadius::ZERO, colour(theme.ui.surface));
                painter.vline(
                    panel.left() + 0.5,
                    panel.y_range(),
                    Stroke::new(1.0_f32, colour(theme.ui.border)),
                );
                painter.hline(
                    panel.x_range(),
                    panel.top() + title_bar::HEIGHT - 0.5,
                    Stroke::new(1.0_f32, colour(theme.ui.border)),
                );

                // The header: the panel's own name and the way out.
                ui.allocate_ui_with_layout(
                    Vec2::new(WIDTH, title_bar::HEIGHT),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add_space(PAD);
                        ui.label(
                            RichText::new(strings::SETTINGS_TITLE)
                                .size(19.0)
                                .strong()
                                .color(colour(theme.ui.text)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(PAD);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(strings::SETTINGS_CLOSE)
                                            .size(14.0)
                                            .color(colour(theme.ui.text_muted)),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                                )
                                .clicked()
                            {
                                close = true;
                            }
                        });
                    },
                );

                // The body: the groups on the left, the chosen group on the right.
                let body = Vec2::new(WIDTH, size.y - title_bar::HEIGHT);
                ui.allocate_ui_with_layout(body, Layout::left_to_right(Align::Min), |ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(CATEGORY, body.y),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.add_space(14.0);
                            ui.spacing_mut().item_spacing = Vec2::new(0.0, 6.0);
                            for each in Page::ALL {
                                if group(ui, theme, each == page, each.label()) {
                                    pick = Some(each);
                                }
                            }
                        },
                    );
                    ui.painter().vline(
                        panel.left() + CATEGORY,
                        panel.y_range(),
                        Stroke::new(1.0_f32, colour(theme.ui.border)),
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(WIDTH - CATEGORY, body.y),
                        Layout::top_down(Align::Min),
                        |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(body.y)
                                .show(ui, |ui| {
                                    ui.add_space(16.0);
                                    egui::Frame::NONE
                                        .inner_margin(egui::Margin {
                                            left: 22,
                                            right: 22,
                                            top: 0,
                                            bottom: 16,
                                        })
                                        .show(ui, |ui| {
                                            ui.set_width(WIDTH - CATEGORY - 44.0);
                                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                                            match page {
                                                Page::Look => look(
                                                    ui,
                                                    theme,
                                                    config,
                                                    families,
                                                    &names,
                                                    &mut change,
                                                    &mut self.numbers,
                                                ),
                                                Page::Terminal => terminal(
                                                    ui,
                                                    theme,
                                                    config,
                                                    &mut change,
                                                    &mut self.numbers,
                                                ),
                                                Page::Interface => interface(
                                                    ui,
                                                    theme,
                                                    config,
                                                    &mut change,
                                                    &mut self.numbers,
                                                ),
                                                Page::Status => status(
                                                    ui,
                                                    theme,
                                                    config,
                                                    &mut change,
                                                    &mut self.disk_mounts,
                                                ),
                                                Page::Keys => keys(
                                                    ui,
                                                    theme,
                                                    config,
                                                    &mut listening,
                                                    &mut refused,
                                                ),
                                                Page::Snippets => {
                                                    snippets(ui, theme, config, &mut change)
                                                }
                                            }
                                        });
                                });
                        },
                    );
                });
            });

        if let Some(next) = pick {
            page = next;
        }
        self.page = page;
        self.listening = listening;
        self.refused = refused;
        if close {
            self.open = false;
        }
        change
    }
}

/// One group's name in the left column. A press chooses it.
fn group(ui: &mut egui::Ui, theme: &Theme, selected: bool, label: &str) -> bool {
    let fill = if selected {
        colour(theme.ui.surface_2)
    } else {
        Color32::TRANSPARENT
    };
    let text = if selected {
        colour(theme.ui.text)
    } else {
        colour(theme.ui.text_muted)
    };
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        let width = CATEGORY - 20.0;
        let response = ui.add_sized(
            Vec2::new(width, 38.0),
            egui::Button::new(RichText::new(label).size(15.0).color(text))
                .fill(fill)
                .stroke(Stroke::NONE),
        );
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        response.clicked()
    })
    .inner
}

/// The header of a group: its name, then a line under it.
fn heading(ui: &mut egui::Ui, theme: &Theme, title: &str) {
    ui.label(
        RichText::new(title)
            .size(17.0)
            .strong()
            .color(colour(theme.ui.text)),
    );
    ui.add_space(6.0);
    let (line, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(
        line.x_range(),
        line.top() + 0.5,
        Stroke::new(1.0_f32, colour(theme.ui.border)),
    );
    ui.add_space(12.0);
}

/// One row: a name on the left, its control on the right.
fn row(ui: &mut egui::Ui, theme: &Theme, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized(
            Vec2::new(NAME, ROW),
            egui::Label::new(
                RichText::new(label)
                    .size(14.0)
                    .color(colour(theme.ui.text_muted)),
            ),
        );
        add(ui);
    });
    ui.add_space(ROW_GAP);
}

/// One text field whose value is committed when it loses the keys. The panel shows the
/// config as it is, so the text is a draft until then: `commit` answers the change to
/// make, or `None` when the text is not a value the config takes.
#[allow(clippy::too_many_arguments)]
fn text_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    hint: &str,
    draft: &mut Option<String>,
    shown: &str,
    commit: impl FnOnce(&str) -> Option<Change>,
    change: &mut Option<Change>,
) {
    row(ui, theme, label, |ui| {
        let text = draft.get_or_insert_with(|| shown.to_string());
        let response = ui.add_sized(
            Vec2::new(CONTROL, ROW),
            egui::TextEdit::singleline(text).hint_text(hint),
        );
        if response.lost_focus() {
            let typed = draft.take().unwrap_or_default();
            let typed = typed.trim();
            if typed != shown {
                if let Some(value) = commit(typed) {
                    *change = Some(value);
                }
            }
        }
    });
}

/// A value between two buttons. Answers which button was pressed.
fn stepped(ui: &mut egui::Ui, theme: &Theme, value: &str) -> (bool, bool) {
    let mut back = false;
    let mut forward = false;
    ui.horizontal(|ui| {
        back = ui
            .add_sized(
                Vec2::new(30.0, 28.0),
                egui::Button::new(
                    RichText::new(strings::SETTINGS_BACK).color(colour(theme.ui.text)),
                ),
            )
            .clicked();
        ui.allocate_ui_with_layout(
            Vec2::new(74.0, 28.0),
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| {
                ui.label(RichText::new(value).size(14.0).color(colour(theme.ui.text)));
            },
        );
        forward = ui
            .add_sized(
                Vec2::new(30.0, 28.0),
                egui::Button::new(
                    RichText::new(strings::SETTINGS_FORWARD).color(colour(theme.ui.text)),
                ),
            )
            .clicked();
    });
    (back, forward)
}

/// One numeric setting: a step-back button, a slider, a step-forward button and a field
/// that takes a typed value. Every one of them commits the same number, clamped to the
/// setting's range. The text stays a draft until it loses the keys, so a half-typed value
/// never reaches the config.
#[allow(clippy::too_many_arguments)]
fn number_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    label_text: &str,
    numbers: &mut std::collections::HashMap<&'static str, String>,
    id: &'static str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    change: &mut Option<Change>,
    make: impl Fn(f64) -> Change + Copy,
) {
    let low = *range.start();
    let high = *range.end();
    row(ui, theme, label_text, |ui| {
        let snapped = |next: f64| ((next / step).round() * step).clamp(low, high);
        // The arrow buttons and the slider all answer one pending value for this frame.
        // The field shows that value at once instead of the old config value, and no
        // draft is written: a draft belongs only to the field while it is being edited.
        let mut pending = None;
        if ui
            .add_sized(
                Vec2::new(26.0, ROW),
                egui::Button::new(
                    RichText::new(strings::SETTINGS_BACK).color(colour(theme.ui.text)),
                ),
            )
            .clicked()
        {
            pending = Some(snapped(value - step));
        }
        let mut shown = pending.unwrap_or(value);
        let slider = ui.add_sized(
            Vec2::new(128.0, ROW),
            egui::Slider::new(&mut shown, low..=high)
                .show_value(false)
                .step_by(step),
        );
        if slider.changed() {
            pending = Some(snapped(shown));
        }
        if ui
            .add_sized(
                Vec2::new(26.0, ROW),
                egui::Button::new(
                    RichText::new(strings::SETTINGS_FORWARD).color(colour(theme.ui.text)),
                ),
            )
            .clicked()
        {
            pending = Some(snapped(value + step));
        }
        let display = pending.unwrap_or(value);
        let current = format!("{display:.0}");
        // The draft exists only while the field is being edited. Without a draft the field
        // reads the current value every frame, so an arrow or slider change is visible in
        // it at once.
        let mut text = numbers.remove(id).unwrap_or_else(|| current.clone());
        let response = ui.add_sized(Vec2::new(56.0, ROW), egui::TextEdit::singleline(&mut text));
        if pending.is_some() {
            numbers.remove(id);
            *change = Some(make(display));
        } else {
            let enter =
                response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if response.lost_focus() || enter {
                numbers.remove(id);
                let typed = text.trim().parse::<f64>().ok();
                if let Some(typed) = typed {
                    if (low..=high).contains(&typed) && (typed - value).abs() > f64::EPSILON {
                        *change = Some(make(snapped(typed)));
                    }
                }
            } else if response.changed() || response.has_focus() {
                // Keep the draft while the field has focus, even on an idle frame.
                numbers.insert(id, text.clone());
            }
        }
    });
}

/// One switch. Answers its new state when it was pressed.
fn toggle(ui: &mut egui::Ui, on: bool) -> Option<bool> {
    let mut value = on;
    let response = ui.add_sized(
        Vec2::new(ROW, ROW),
        egui::Checkbox::without_text(&mut value),
    );
    response.changed().then_some(value)
}

/// The look: the theme, the face, its size and its two weights.
fn look(
    ui: &mut egui::Ui,
    theme: &Theme,
    config: &Config,
    families: &[String],
    names: &[&str],
    change: &mut Option<Change>,
    numbers: &mut std::collections::HashMap<&'static str, String>,
) {
    heading(ui, theme, strings::SETTINGS_APPEARANCE);
    row(ui, theme, strings::SETTINGS_THEME, |ui| {
        // The theme's lead colour, so the choice is visible before it is applied.
        let (swatch, _) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::hover());
        ui.painter().rect_filled(
            swatch,
            egui::CornerRadius::same(9),
            colour(config.theme.ui.chev),
        );
        ui.painter().rect_stroke(
            swatch,
            egui::CornerRadius::same(9),
            Stroke::new(1.0_f32, colour(theme.ui.border)),
            egui::StrokeKind::Inside,
        );
        ui.add_space(4.0);
        egui::ComboBox::from_id_salt("settings-theme")
            .width(CONTROL)
            .selected_text(RichText::new(Theme::label(&config.theme_name)).size(14.0))
            .show_ui(ui, |ui| {
                for name in names {
                    if ui
                        .selectable_label(*name == config.theme_name.as_str(), Theme::label(name))
                        .clicked()
                    {
                        *change = Some(Change::Theme((*name).to_string()));
                    }
                }
            });
    });
    row(ui, theme, strings::SETTINGS_FONT, |ui| {
        egui::ComboBox::from_id_salt("settings-font")
            .width(CONTROL)
            .selected_text(RichText::new(face_name(&config.font_family)).size(14.0))
            .show_ui(ui, |ui| {
                let mut seen = false;
                for family in families {
                    let chosen = *family == config.font_family;
                    seen |= chosen;
                    if ui.selectable_label(chosen, family).clicked() {
                        *change = Some(Change::FontFamily(family.clone()));
                    }
                }
                if !seen && ui.selectable_label(true, &config.font_family).clicked() {
                    *change = Some(Change::FontFamily(config.font_family.clone()));
                }
            });
    });
    row(ui, theme, strings::SETTINGS_BOLD_FONT, |ui| {
        egui::ComboBox::from_id_salt("settings-bold-font")
            .width(CONTROL)
            .selected_text(RichText::new(bold_face_name(&config.font_bold_family)).size(14.0))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(
                        config.font_bold_family.is_empty(),
                        strings::SETTINGS_BOLD_FONT_SAME,
                    )
                    .clicked()
                {
                    *change = Some(Change::BoldFamily(String::new()));
                }
                for family in families {
                    let chosen = *family == config.font_bold_family;
                    if ui.selectable_label(chosen, family).clicked() {
                        *change = Some(Change::BoldFamily(family.clone()));
                    }
                }
            });
    });
    number_row(
        ui,
        theme,
        strings::SETTINGS_FONT_SIZE,
        numbers,
        "font-size",
        f64::from(config.font_size),
        f64::from(*FONT_SIZE.start())..=f64::from(*FONT_SIZE.end()),
        1.0,
        change,
        |value| Change::FontSize(value as f32),
    );
    number_row(
        ui,
        theme,
        strings::SETTINGS_FONT_WEIGHT,
        numbers,
        "font-weight",
        f64::from(config.font_weight),
        f64::from(*FONT_WEIGHT.start())..=f64::from(*FONT_WEIGHT.end()),
        100.0,
        change,
        |value| Change::FontWeight(value as u16),
    );
    number_row(
        ui,
        theme,
        strings::SETTINGS_BOLD_WEIGHT,
        numbers,
        "bold-weight",
        f64::from(config.font_bold_weight),
        f64::from(*FONT_WEIGHT.start())..=f64::from(*FONT_WEIGHT.end()),
        100.0,
        change,
        |value| Change::BoldWeight(value as u16),
    );
}

/// The terminal: how much it keeps above the screen, and where an export goes.
fn terminal(
    ui: &mut egui::Ui,
    theme: &Theme,
    config: &Config,
    change: &mut Option<Change>,
    numbers: &mut std::collections::HashMap<&'static str, String>,
) {
    heading(ui, theme, strings::SETTINGS_TERMINAL);
    number_row(
        ui,
        theme,
        strings::SETTINGS_SCROLLBACK,
        numbers,
        "scrollback",
        config.scrollback as f64,
        0.0..=*SCROLLBACK.end() as f64,
        500.0,
        change,
        |value| Change::Scrollback(value.round() as usize),
    );
    row(ui, theme, strings::SETTINGS_CURSOR_SHAPE, |ui| {
        let (back, forward) = stepped(ui, theme, config.cursor_style.name());
        if back {
            *change = Some(Change::CursorStyle(config.cursor_style.previous()));
        }
        if forward {
            *change = Some(Change::CursorStyle(config.cursor_style.next()));
        }
    });
    row(ui, theme, strings::SETTINGS_CURSOR_BLINK, |ui| {
        if let Some(on) = toggle(ui, config.cursor_blink) {
            *change = Some(Change::CursorBlink(on));
        }
    });
    row(ui, theme, strings::SETTINGS_LINK_KEY, |ui| {
        let word = if config.link_key.is_empty() {
            strings::SETTINGS_LINK_NONE
        } else {
            config.link_key.as_str()
        };
        let (back, forward) = stepped(ui, theme, word);
        if back || forward {
            let at = LINK_KEYS
                .iter()
                .position(|key| *key == config.link_key.as_str())
                .unwrap_or(0);
            let next = if forward {
                (at + 1) % LINK_KEYS.len()
            } else {
                (at + LINK_KEYS.len() - 1) % LINK_KEYS.len()
            };
            *change = Some(Change::LinkKey(LINK_KEYS[next].to_string()));
        }
    });
    row(ui, theme, strings::SETTINGS_EXPORT_DIR, |ui| {
        let shown = if config.export_dir.trim().is_empty() {
            strings::SETTINGS_EXPORT_HINT
        } else {
            config.export_dir.as_str()
        };
        ui.add_sized(
            Vec2::new(160.0, ROW),
            egui::Label::new(
                RichText::new(shown)
                    .size(12.0)
                    .color(colour(theme.ui.text_muted)),
            )
            .truncate(),
        );
        if ui.button(strings::SETTINGS_EXPORT_CHOOSE).clicked() {
            *change = Some(Change::ExportDirChoose);
        }
        if !config.export_dir.trim().is_empty()
            && ui.button(strings::SETTINGS_EXPORT_CLEAR).clicked()
        {
            *change = Some(Change::ExportDirClear);
        }
    });
}

/// The user interface: the sidebar, the logo, the language and the status bar.
fn interface(
    ui: &mut egui::Ui,
    theme: &Theme,
    config: &Config,
    change: &mut Option<Change>,
    numbers: &mut std::collections::HashMap<&'static str, String>,
) {
    heading(ui, theme, strings::SETTINGS_WINDOW);
    row(ui, theme, strings::SETTINGS_SIDEBAR, |ui| {
        if let Some(on) = toggle(ui, config.sidebar) {
            *change = Some(Change::Sidebar(on));
        }
    });
    number_row(
        ui,
        theme,
        strings::SETTINGS_MARGIN,
        numbers,
        "margin",
        f64::from(config.margin),
        f64::from(*MARGIN.start())..=f64::from(*MARGIN.end()),
        1.0,
        change,
        |value| Change::Margin(value.round() as u32),
    );
    row(ui, theme, strings::SETTINGS_LOGO, |ui| {
        if let Some(on) = toggle(ui, config.logo) {
            *change = Some(Change::Logo(on));
        }
    });
    row(ui, theme, strings::SETTINGS_ONBOARDING, |ui| {
        if let Some(on) = toggle(ui, config.onboarding) {
            *change = Some(Change::Onboarding(on));
        }
        ui.add_space(6.0);
        if ui.button(strings::SETTINGS_ONBOARDING_AGAIN).clicked() {
            *change = Some(Change::OnboardingAgain);
        }
    });
    row(ui, theme, strings::SETTINGS_LANGUAGE, |ui| {
        // English is the only language today; the selector reads the same list the
        // config validates against, so a new translation only adds its code there.
        egui::ComboBox::from_id_salt("settings-language")
            .width(160.0)
            .selected_text(RichText::new(strings::LANGUAGE_ENGLISH).size(14.0))
            .show_ui(ui, |ui| {
                for code in LANGUAGES {
                    if ui
                        .selectable_label(code == config.language, strings::LANGUAGE_ENGLISH)
                        .clicked()
                    {
                        *change = Some(Change::Language(code.to_string()));
                    }
                }
            });
    });
    row(ui, theme, strings::SETTINGS_STATUS_BAR, |ui| {
        if let Some(on) = toggle(ui, config.status_bar) {
            *change = Some(Change::StatusBar(on));
        }
    });
    row(ui, theme, strings::SETTINGS_CLOSE_PROFILE_TABS, |ui| {
        if let Some(on) = toggle(ui, config.close_profile_tabs) {
            *change = Some(Change::CloseProfileTabs(on));
        }
    });
    row(ui, theme, strings::SETTINGS_RESTORE_SESSION, |ui| {
        if let Some(on) = toggle(ui, config.restore_session) {
            *change = Some(Change::RestoreSession(on));
        }
    });
}

/// The status bar: its style, one switch per number it shows, and the mounts it measures.
fn status(
    ui: &mut egui::Ui,
    theme: &Theme,
    config: &Config,
    change: &mut Option<Change>,
    disk_mounts: &mut Option<String>,
) {
    heading(ui, theme, strings::SETTINGS_STATUS_SECTION);
    row(ui, theme, strings::SETTINGS_STATUS_STYLE, |ui| {
        for (style, label) in [
            (StatusStyle::Percent, strings::SETTINGS_STATUS_PERCENT),
            (StatusStyle::Bars, strings::SETTINGS_STATUS_BARS),
        ] {
            if ui
                .selectable_label(config.status_style == style, label)
                .clicked()
            {
                *change = Some(Change::StatusStyle(style));
            }
        }
    });
    heading(ui, theme, strings::SETTINGS_STATUS_SHOWS);
    let status = config.status;
    // One switch per number, written out so the row it belongs to is plain.
    row(ui, theme, strings::SETTINGS_CPU, |ui| {
        if let Some(on) = toggle(ui, status.cpu) {
            *change = Some(Change::Status(Status { cpu: on, ..status }));
        }
    });
    row(ui, theme, strings::SETTINGS_MEMORY, |ui| {
        if let Some(on) = toggle(ui, status.memory) {
            *change = Some(Change::Status(Status {
                memory: on,
                ..status
            }));
        }
    });
    row(ui, theme, strings::SETTINGS_DISK, |ui| {
        if let Some(on) = toggle(ui, status.disk) {
            *change = Some(Change::Status(Status { disk: on, ..status }));
        }
    });
    text_row(
        ui,
        theme,
        strings::SETTINGS_DISK_MOUNTS,
        strings::SETTINGS_DISK_MOUNTS_HINT,
        disk_mounts,
        &config.disk_mounts.join(", "),
        |text| {
            let mounts: Vec<String> = text
                .split(',')
                .map(str::trim)
                .filter(|mount| !mount.is_empty())
                .map(str::to_string)
                .collect();
            // A mount is a path from the root, as the file's own check says.
            mounts
                .iter()
                .all(|mount| mount.starts_with('/'))
                .then_some(Change::DiskMounts(mounts))
        },
        change,
    );
    row(ui, theme, strings::SETTINGS_NETWORK, |ui| {
        if let Some(on) = toggle(ui, status.network) {
            *change = Some(Change::Status(Status {
                network: on,
                ..status
            }));
        }
    });
    row(ui, theme, strings::SETTINGS_PROGRESS, |ui| {
        if let Some(on) = toggle(ui, status.progress) {
            *change = Some(Change::Status(Status {
                progress: on,
                ..status
            }));
        }
    });
}

/// The keys: one row per action, with the chord that runs it. A press on a row starts
/// listening; the app catches the next key and names it to the action, or says which
/// action already answers it.
fn keys(
    ui: &mut egui::Ui,
    theme: &Theme,
    config: &Config,
    listening: &mut Option<Action>,
    refused: &mut Option<String>,
) {
    heading(ui, theme, strings::SETTINGS_KEYS);
    for action in Action::ALL {
        let waiting = *listening == Some(action);
        row(ui, theme, action.label(), |ui| {
            let word = if waiting {
                strings::SETTINGS_KEYS_PRESS.to_string()
            } else {
                config.keys.chord(action).to_string()
            };
            let button =
                egui::Button::new(RichText::new(word).size(14.0).color(colour(theme.ui.text)))
                    .min_size(Vec2::new(170.0, ROW));
            if ui.add(button).clicked() {
                *listening = Some(action);
                *refused = None;
            }
        });
    }
    if let Some(why) = refused {
        ui.label(
            RichText::new(why.as_str())
                .size(12.0)
                .color(colour(theme.ui.danger)),
        );
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new(strings::SETTINGS_KEYS_NOTE)
            .size(12.0)
            .color(colour(theme.ui.text_muted)),
    );
}

/// Every snippet: its name, the text it types, the chord that runs it, and the two
/// buttons that change or take it away. `+ New snippet` opens the same popup the sidebar's
/// list opens, so a snippet is made and changed in one place.
fn snippets(ui: &mut egui::Ui, theme: &Theme, config: &Config, change: &mut Option<Change>) {
    heading(ui, theme, strings::SETTINGS_SNIPPETS);
    if config.snippets.is_empty() {
        ui.colored_label(colour(theme.ui.text_muted), strings::SNIPPETS_NONE);
        ui.add_space(8.0);
    }
    for (index, snippet) in config.snippets.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized(
                Vec2::new(120.0, ROW),
                egui::Label::new(
                    RichText::new(&snippet.name)
                        .size(14.0)
                        .color(colour(theme.ui.text)),
                ),
            );
            ui.add_sized(
                Vec2::new(150.0, ROW),
                egui::Label::new(
                    RichText::new(one_line(&snippet.text))
                        .size(12.0)
                        .color(colour(theme.ui.text_muted)),
                )
                .truncate(),
            );
            let key = snippet.key.as_deref().unwrap_or(strings::SNIPPET_NO_KEY);
            ui.add_sized(
                Vec2::new(96.0, ROW),
                egui::Label::new(
                    RichText::new(key)
                        .size(12.0)
                        .color(colour(theme.ui.text_muted)),
                ),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(strings::SNIPPET_DELETE).clicked() {
                    *change = Some(Change::SnippetDropped(index));
                }
                if ui.button(strings::SNIPPETS_EDIT).clicked() {
                    *change = Some(Change::SnippetEdit(index));
                }
            });
        });
        ui.add_space(4.0);
    }
    ui.add_space(8.0);
    if ui.button(strings::SNIPPETS_NEW).clicked() {
        *change = Some(Change::SnippetNew);
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new(strings::SNIPPETS_NOTE)
            .size(12.0)
            .color(colour(theme.ui.text_muted)),
    );
}

/// A snippet's text on one line, short enough for a row: the panel shows a memory of the
/// command, not the command.
fn one_line(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() > 48 {
        joined.chars().take(47).collect::<String>() + strings::SETTINGS_CUT
    } else {
        joined
    }
}

/// The bold family as the panel shows it: empty is the font's own bold cut.
fn bold_face_name(family: &str) -> String {
    if family.trim().is_empty() {
        strings::SETTINGS_BOLD_FONT_SAME.to_string()
    } else {
        family.to_string()
    }
}

/// The font family as the panel shows it: the bundled face keeps its own name, and an
/// empty name is the default.
fn face_name(family: &str) -> String {
    if family.trim().is_empty() {
        crate::font::BUNDLED_FAMILY.to_string()
    } else {
        family.to_string()
    }
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
