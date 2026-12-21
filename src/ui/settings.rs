//! The settings panel: every choice the config file holds, in groups, with the groups on
//! the left.
//!
//! The panel is the full height of the space between the tab bar and the bottom of the
//! window, and it slides in from the rail's edge, over the sidebar. It changes nothing
//! itself. It draws the config as it is and answers one [`Change`]; the
//! app puts the change into its config, redraws what the change touches, and writes the
//! file. So the panel, the window and the file always say the same thing.
//!
//! The elements are deliberately large: a setting is a row with a name and a control,
//! not a compact table. A free value, such as the export directory, is not here: it is a
//! line in the file.

use std::collections::HashMap;

use egui::{Align, Align2, Layout, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::config::{
    Config, CursorStyle, SidebarSide, Status, StatusStyle, FONT_SIZE, FONT_WEIGHT, LANGUAGES,
    LINK_KEYS, MARGIN, SCROLLBACK,
};
use crate::keys::Action;
use crate::theme::Theme;

use super::controls::row::{paint_row, NavItem};
use super::controls::{button, choice, field, paint};
use super::icons::Icon;
use super::material::roles::Roles;
use super::material::{motion, space, type_scale};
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
const ROW: f32 = space::ROW;
const ROW_GAP: f32 = space::MD;
/// The width a row's name keeps. Wide enough for the longest label.
const NAME: f32 = 200.0;
/// The width a row's control keeps.
const CONTROL: f32 = 300.0;
/// The height of a value box: a little under the standard control, so the text sits
/// close to the box.
const VALUE_HEIGHT: f32 = space::CONTROL_COMPACT;
/// The widths of the short value boxes: a typed number, and a one-line text value.
const NUMBER: f32 = 52.0;
const VALUE: f32 = 240.0;

/// One setting the panel changed.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// The name of another theme.
    Theme(String),
    /// The family of the grid's face, as an installed font names it.
    FontFamily(String),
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
    /// The interface language code.
    Language(String),
    /// The empty border the grid keeps from every edge of the window.
    Margin(u32),
    StatusBar(bool),
    /// Whether the logo is drawn at the start of the tab bar.
    Logo(bool),
    /// Whether tab labels start with their number, as in `2:shell`.
    TabNumbers(bool),
    /// Whether a profile tab closes when its session ends by itself.
    CloseProfileTabs(bool),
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
    Appearance,
    Terminal,
    Window,
    Status,
    Keys,
    Snippets,
}

impl Page {
    const ALL: [Page; 6] = [
        Page::Appearance,
        Page::Terminal,
        Page::Window,
        Page::Status,
        Page::Keys,
        Page::Snippets,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Appearance => strings::SETTINGS_APPEARANCE,
            Page::Terminal => strings::SETTINGS_TERMINAL,
            Page::Window => strings::SETTINGS_WINDOW,
            Page::Status => strings::SETTINGS_STATUS_SECTION,
            Page::Keys => strings::SETTINGS_KEYS,
            Page::Snippets => strings::SETTINGS_SNIPPETS,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Appearance => Icon::Settings,
            Page::Terminal => Icon::Terminal,
            Page::Window => Icon::Monitor,
            Page::Status => Icon::Cpu,
            Page::Keys => Icon::Keyboard,
            Page::Snippets => Icon::Scissors,
        }
    }

    /// The row labels this group shows, for the search field.
    fn rows(self, config: &Config) -> Vec<String> {
        let fixed: &[&str] = match self {
            Page::Appearance => &[
                strings::SETTINGS_THEME,
                strings::SETTINGS_FONT,
                strings::SETTINGS_FONT_SIZE,
                strings::SETTINGS_FONT_WEIGHT,
                strings::SETTINGS_BOLD_WEIGHT,
            ],
            Page::Terminal => &[
                strings::SETTINGS_SCROLLBACK,
                strings::SETTINGS_CURSOR_SHAPE,
                strings::SETTINGS_CURSOR_BLINK,
                strings::SETTINGS_LINK_KEY,
                strings::SETTINGS_EXPORT_DIR,
            ],
            Page::Window => &[
                strings::SETTINGS_MARGIN,
                strings::SETTINGS_LOGO,
                strings::SETTINGS_TAB_NUMBERS,
                strings::SETTINGS_ONBOARDING,
                strings::SETTINGS_LANGUAGE,
                strings::SETTINGS_STATUS_BAR,
                strings::SETTINGS_CLOSE_PROFILE_TABS,
                strings::SETTINGS_RESTORE_SESSION,
            ],
            Page::Status => &[
                strings::SETTINGS_STATUS_STYLE,
                strings::SETTINGS_STATUS_SHOWS,
                strings::SETTINGS_CPU,
                strings::SETTINGS_MEMORY,
                strings::SETTINGS_DISK,
                strings::SETTINGS_DISK_MOUNTS,
                strings::SETTINGS_NETWORK,
                strings::SETTINGS_PROGRESS,
            ],
            Page::Keys => &[],
            Page::Snippets => &[],
        };
        let mut rows: Vec<String> = fixed.iter().map(|row| (*row).to_string()).collect();
        match self {
            Page::Keys => rows.extend(Action::ALL.iter().map(|action| action.label().to_string())),
            Page::Snippets => {
                rows.extend(config.snippets.iter().map(|snippet| snippet.name.clone()));
                rows.push(strings::SNIPPETS_NEW.to_string());
            }
            _ => {}
        }
        rows
    }
}

/// Whether the panel is out, how far it has slid, and which group is open.
pub struct State {
    open: bool,
    /// 0 is beyond the window's edge, 1 is its place inside the window.
    slide: f32,
    /// The edge the panel slides in from, read from the config on the last frame.
    side: SidebarSide,
    page: Page,
    /// The action whose row was pressed, and which waits for the next key to be its chord.
    listening: Option<Action>,
    /// Why the last chord was refused. It stays until the next row press or chord.
    refused: Option<String>,
    /// The disk mounts as they are being typed, before they are committed.
    disk_mounts: Option<String>,
    /// A numeric setting's draft while its field has the keys.
    numbers: HashMap<&'static str, String>,
    /// The words typed into the search field.
    query: String,
    /// Where the panel was drawn on the last frame, while it is out.
    rect: Option<Rect>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            slide: 0.0,
            side: SidebarSide::default(),
            page: Page::default(),
            listening: None,
            refused: None,
            disk_mounts: None,
            numbers: HashMap::new(),
            query: String::new(),
            rect: None,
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
        self.query.clear();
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
        self.numbers.clear();
        self.query.clear();
    }

    /// Closes the panel at once, with no slide. The walkthrough uses this so the panel
    /// is gone before the guide card draws.
    pub fn close_now(&mut self) {
        self.open = false;
        self.slide = 0.0;
        self.listening = None;
        self.refused = None;
        self.disk_mounts = None;
        self.numbers.clear();
        self.query.clear();
        self.rect = None;
    }

    /// Where the panel was drawn on the last frame, while it is out.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// True while the panel is open on the Snippets group.
    pub fn on_snippets_page(&self) -> bool {
        self.open && self.page == Page::Snippets
    }

    /// Clears the search words. Answers true when there was something to clear, so
    /// Escape can close the panel on the next press only.
    pub fn clear_search(&mut self) -> bool {
        if self.query.is_empty() {
            false
        } else {
            self.query.clear();
            true
        }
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
    /// to the panel, not to the grid it is drawn across. The panel hugs the sidebar's edge,
    /// and the slide lets a press through only once it is out of the window.
    pub fn covers(&self, at: Pos2, screen: Rect) -> bool {
        if self.slide <= 0.001 {
            return false;
        }
        match self.side {
            SidebarSide::Right => at.x >= screen.right() - self.slide * WIDTH,
            SidebarSide::Left => at.x <= screen.left() + self.slide * WIDTH,
        }
    }

    /// The panel's left edge at this slide, from the sidebar's side.
    fn left(&self, screen: Rect) -> f32 {
        match self.side {
            SidebarSide::Right => screen.right() - self.slide * WIDTH,
            SidebarSide::Left => screen.left() - (1.0 - self.slide) * WIDTH,
        }
    }

    /// Draws the panel while it is out and answers the one setting it changed, if any.
    /// `families` is every font family the machine has, for the font chooser. `toggle` is
    /// the title-bar Settings button while it is shown: a press there is the button's own
    /// toggle, not an outside press.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        config: &Config,
        families: &[String],
        toggle: Rect,
    ) -> Option<Change> {
        self.side = config.sidebar_side;
        let screen = ctx.screen_rect();
        // The band starts under the tab bar and ends at the window's floor: the sidebar's
        // own edge, which the status bar no longer crosses. The tab bar is always shown.
        let top = screen.top() + title_bar::HEIGHT;
        let size = Vec2::new(WIDTH, (screen.bottom() - top).max(1.0));
        // A press anywhere else in the window puts the panel away, as Escape does. A
        // press on the settings tile is not here: the sidebar read it first, and it
        // already turned the panel off.
        if self.open {
            let here = Rect::from_min_size(Pos2::new(self.left(screen), top), size);
            let pressed = ctx.input(|input| input.pointer.any_pressed());
            let away = ctx
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|pos| !here.contains(pos) && !toggle.contains(pos));
            if pressed && away {
                // A panel that goes away stops listening too: no key is given to an
                // action the panel no longer shows.
                self.close();
            }
        }
        // Escape clears the search words first; a second press closes the panel.
        if self.open
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            && !self.clear_search()
        {
            self.close();
        }
        let target = if self.open { 1.0 } else { 0.0 };
        let dt = ctx.input(|input| input.stable_dt).clamp(0.0, 0.05);
        // The slide keeps its ease and takes its time from the long motion token.
        let rate = 1.0 - (-dt / (motion::LONG * 0.25)).exp();
        self.slide += (target - self.slide) * rate;
        if (self.slide - target).abs() < 0.004 {
            self.slide = target;
        } else {
            ctx.request_repaint();
        }
        if self.slide <= 0.001 {
            self.rect = None;
            return None;
        }

        let rect = Rect::from_min_size(Pos2::new(self.left(screen), top), size);
        self.rect = Some(rect);

        let mut change = None;
        let mut close = false;
        let mut page = self.page;
        let mut pick = None;
        let names = Theme::names();
        let mut listening = self.listening;
        let mut refused = self.refused.clone();
        let roles = Roles::of(theme);
        let mut query = self.query.clone();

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
                painter.rect_filled(
                    panel,
                    egui::CornerRadius::ZERO,
                    paint::colour(roles.surface),
                );
                let edge_x = match self.side {
                    SidebarSide::Right => panel.left() + 0.5,
                    SidebarSide::Left => panel.right() - 0.5,
                };
                painter.vline(
                    edge_x,
                    panel.y_range(),
                    Stroke::new(1.0_f32, paint::colour(roles.outline)),
                );
                painter.hline(
                    panel.x_range(),
                    panel.top() + title_bar::HEIGHT - 0.5,
                    Stroke::new(1.0_f32, paint::colour(roles.outline)),
                );

                // The header: the panel's own name and the way out.
                ui.allocate_ui_with_layout(
                    Vec2::new(WIDTH, title_bar::HEIGHT),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add_space(PAD);
                        ui.label(
                            RichText::new(strings::SETTINGS_TITLE)
                                .font(type_scale::Style::TitleLarge.font()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(PAD);
                            if button::Button::new(strings::SETTINGS_CLOSE)
                                .kind(button::Kind::Text)
                                .show(ui, theme)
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
                            egui::Frame::NONE
                                .inner_margin(egui::Margin::symmetric(8, 0))
                                .show(ui, |ui| {
                                    ui.set_width(CATEGORY - 16.0);
                                    ui.add_space(12.0);
                                    field::text_field_id(
                                        ui,
                                        theme,
                                        egui::Id::new("settings-search"),
                                        CATEGORY - 16.0,
                                        space::CONTROL,
                                        &mut query,
                                        strings::SETTINGS_SEARCH_HINT,
                                        true,
                                        true,
                                    );
                                    ui.add_space(8.0);
                                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
                                    for each in Page::ALL {
                                        if NavItem::new(each.icon(), each.label())
                                            .selected(each == page)
                                            .show(ui, theme)
                                            .clicked()
                                        {
                                            pick = Some(each);
                                            query.clear();
                                        }
                                    }
                                });
                        },
                    );
                    ui.painter().vline(
                        panel.left() + CATEGORY,
                        panel.y_range(),
                        Stroke::new(1.0_f32, paint::colour(roles.outline)),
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
                                            if query.trim().is_empty() {
                                                match page {
                                                    Page::Appearance => appearance(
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
                                                    Page::Window => window(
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
                                            } else {
                                                let needle = query.trim().to_lowercase();
                                                let mut found = false;
                                                for each in Page::ALL {
                                                    let group_match =
                                                        contains_lowercase(each.label(), &needle);
                                                    let matches: Vec<String> = each
                                                        .rows(config)
                                                        .into_iter()
                                                        .filter(|row| {
                                                            group_match
                                                                || contains_lowercase(row, &needle)
                                                        })
                                                        .collect();
                                                    if matches.is_empty() {
                                                        continue;
                                                    }
                                                    found = true;
                                                    heading(ui, theme, each.label());
                                                    for row in matches {
                                                        if search_row(ui, theme, &row) {
                                                            pick = Some(each);
                                                            query.clear();
                                                        }
                                                    }
                                                    ui.add_space(8.0);
                                                }
                                                if !found {
                                                    ui.label(
                                                        RichText::new(
                                                            strings::SETTINGS_SEARCH_NONE,
                                                        )
                                                        .font(type_scale::Style::BodyMedium.font())
                                                        .color(paint::colour(
                                                            roles.on_surface_variant,
                                                        )),
                                                    );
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
        self.query = query;
        if close {
            self.open = false;
        }
        change
    }
}

/// Case-insensitive substring check for a lowercased needle. ASCII labels need no
/// allocation; other text falls back to lowercasing as before.
fn contains_lowercase(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        let haystack = haystack.as_bytes();
        let needle = needle.as_bytes();
        haystack.len() >= needle.len()
            && haystack
                .windows(needle.len())
                .any(|window| window.eq_ignore_ascii_case(needle))
    } else {
        haystack.to_lowercase().contains(needle)
    }
}

/// The header of a group: its name, then a line under it.
fn heading(ui: &mut egui::Ui, theme: &Theme, title: &str) {
    let roles = Roles::of(theme);
    ui.label(
        RichText::new(title)
            .font(type_scale::Style::TitleMedium.font())
            .color(paint::colour(roles.on_surface)),
    );
    ui.add_space(6.0);
    let (line, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(
        line.x_range(),
        line.top() + 0.5,
        Stroke::new(1.0_f32, paint::colour(roles.outline)),
    );
    ui.add_space(12.0);
}

/// One row: a name on the left, its control on the right. The name keeps its column, and
/// a longer name is cut, so every control starts at the same point.
fn row(ui: &mut egui::Ui, theme: &Theme, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    let roles = Roles::of(theme);
    ui.horizontal(|ui| {
        // The label owns the full name column, and its text is centered vertically in
        // that column, so its middle lines up with the control beside it while every
        // control still starts at the same point. The painter keeps the label inside its
        // column without moving the parent layout.
        let (column, _) = ui.allocate_exact_size(Vec2::new(NAME, ROW), Sense::hover());
        ui.painter().with_clip_rect(column).text(
            column.left_center(),
            Align2::LEFT_CENTER,
            label,
            type_scale::Style::BodyMedium.font(),
            paint::colour(roles.on_surface_variant),
        );
        add(ui);
    });
    ui.add_space(ROW_GAP);
}

/// One search result: a clickable row under its group heading.
fn search_row(ui: &mut egui::Ui, theme: &Theme, word: &str) -> bool {
    let roles = Roles::of(theme);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), space::CONTROL),
        Sense::click(),
    );
    let response = paint::hand(response, true);
    if response.hovered() {
        paint_row(ui.painter(), theme, rect, false, true);
    }
    ui.painter().text(
        rect.left_center() + Vec2::new(8.0, 0.0),
        Align2::LEFT_CENTER,
        word,
        type_scale::Style::BodyMedium.font(),
        paint::colour(roles.on_surface),
    );
    response.clicked()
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
        let response = field::value_field(ui, theme, VALUE, VALUE_HEIGHT, text, hint, true);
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

/// One small step button, as the back and forward arrows use.
fn arrow(ui: &mut egui::Ui, theme: &Theme, word: &str) -> bool {
    // A tonal step gives the arrow its own place beside the bar instead of a loose
    // glyph on the panel.
    button::Button::new(word)
        .kind(button::Kind::Tonal)
        .show(ui, theme)
        .clicked()
}

/// A value between two buttons. Answers which button was pressed.
fn stepped(ui: &mut egui::Ui, theme: &Theme, value: &str) -> (bool, bool) {
    let roles = Roles::of(theme);
    let mut back = false;
    let mut forward = false;
    ui.horizontal(|ui| {
        back = arrow(ui, theme, strings::SETTINGS_BACK);
        let (boxed, _) =
            ui.allocate_exact_size(Vec2::new(74.0, VALUE_HEIGHT), egui::Sense::hover());
        ui.painter().text(
            boxed.center(),
            Align2::CENTER_CENTER,
            value,
            type_scale::Style::BodyMedium.font(),
            paint::colour(roles.on_surface),
        );
        forward = arrow(ui, theme, strings::SETTINGS_FORWARD);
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
    numbers: &mut HashMap<&'static str, String>,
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
        if arrow(ui, theme, strings::SETTINGS_BACK) {
            pending = Some(snapped(value - step));
        }
        let mut shown = pending.unwrap_or(value);
        let slider = field::Slider::new(&mut shown, low..=high)
            .step(step)
            .size(128.0, VALUE_HEIGHT)
            .show(ui, theme);
        if slider.changed() {
            pending = Some(snapped(shown));
        }
        if arrow(ui, theme, strings::SETTINGS_FORWARD) {
            pending = Some(snapped(pending.unwrap_or(value) + step));
        }
        let display = pending.unwrap_or(value);
        let current = format!("{display:.0}");
        // The draft exists only while the field is being edited. Without a draft the field
        // reads the current value every frame, so an arrow or slider change is visible in
        // it at once.
        let mut text = numbers.remove(id).unwrap_or_else(|| current.clone());
        let response = field::value_field(ui, theme, NUMBER, VALUE_HEIGHT, &mut text, "", true);
        if let Some(next) = pending {
            if (next - value).abs() > f64::EPSILON {
                *change = Some(make(next));
            }
        } else {
            let enter =
                response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if response.lost_focus() || enter {
                if let Ok(typed) = text.trim().parse::<f64>() {
                    let next = snapped(typed);
                    if (low..=high).contains(&typed) && (next - value).abs() > f64::EPSILON {
                        *change = Some(make(next));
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
fn toggle(ui: &mut egui::Ui, theme: &Theme, on: bool) -> Option<bool> {
    let response = choice::Switch::new(on).show(ui, theme);
    response.clicked().then_some(!on)
}

/// The look: the theme, the face, its size and its two weights.
fn appearance(
    ui: &mut egui::Ui,
    theme: &Theme,
    config: &Config,
    families: &[String],
    names: &[&str],
    change: &mut Option<Change>,
    numbers: &mut HashMap<&'static str, String>,
) {
    heading(ui, theme, strings::SETTINGS_APPEARANCE);
    row(ui, theme, strings::SETTINGS_THEME, |ui| {
        let options: Vec<&str> = names.iter().map(|name| Theme::label(name)).collect();
        let selected = names
            .iter()
            .position(|name| *name == config.theme_name.as_str())
            .unwrap_or(0);
        if let Some(index) = choice::select(
            ui,
            theme,
            "settings-theme",
            CONTROL,
            &options,
            selected,
            true,
        ) {
            *change = Some(Change::Theme(names[index].to_string()));
        }
    });
    row(ui, theme, strings::SETTINGS_FONT, |ui| {
        let shown = face_name(&config.font_family);
        let mut options: Vec<&str> = families.iter().map(String::as_str).collect();
        let selected = match options.iter().position(|family| *family == shown.as_str()) {
            Some(index) => index,
            None => {
                options.push(shown.as_str());
                options.len() - 1
            }
        };
        if let Some(index) = choice::select(
            ui,
            theme,
            "settings-font",
            CONTROL,
            &options,
            selected,
            true,
        ) {
            *change = Some(Change::FontFamily(options[index].to_string()));
        }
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
    numbers: &mut HashMap<&'static str, String>,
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
        if let Some(on) = toggle(ui, theme, config.cursor_blink) {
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
        let roles = Roles::of(theme);
        // The path gives the buttons their room first, so Reset never runs past the
        // panel's edge. Without a Reset button the path gets the wider share.
        let reset = !config.export_dir.trim().is_empty();
        let reserve = if reset { 196.0 } else { 104.0 };
        let path = (ui.available_width() - reserve).max(60.0);
        ui.add_sized(
            Vec2::new(path, ROW),
            egui::Label::new(
                RichText::new(shown)
                    .font(type_scale::Style::BodySmall.font())
                    .color(paint::colour(roles.on_surface_variant)),
            )
            .truncate(),
        );
        if button::Button::new(strings::SETTINGS_EXPORT_CHOOSE)
            .kind(button::Kind::Outlined)
            .show(ui, theme)
            .clicked()
        {
            *change = Some(Change::ExportDirChoose);
        }
        if reset
            && button::Button::new(strings::SETTINGS_EXPORT_CLEAR)
                .kind(button::Kind::Text)
                .show(ui, theme)
                .clicked()
        {
            *change = Some(Change::ExportDirClear);
        }
    });
}

/// The window: the margin, the logo, the walkthrough, the language and the tab switches.
fn window(
    ui: &mut egui::Ui,
    theme: &Theme,
    config: &Config,
    change: &mut Option<Change>,
    numbers: &mut HashMap<&'static str, String>,
) {
    heading(ui, theme, strings::SETTINGS_WINDOW);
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
        if let Some(on) = toggle(ui, theme, config.logo) {
            *change = Some(Change::Logo(on));
        }
    });
    row(ui, theme, strings::SETTINGS_TAB_NUMBERS, |ui| {
        if let Some(on) = toggle(ui, theme, config.tab_numbers) {
            *change = Some(Change::TabNumbers(on));
        }
    });
    row(ui, theme, strings::SETTINGS_ONBOARDING, |ui| {
        if button::Button::new(strings::SETTINGS_ONBOARDING_AGAIN)
            .kind(button::Kind::Outlined)
            .show(ui, theme)
            .clicked()
        {
            *change = Some(Change::OnboardingAgain);
        }
    });
    row(ui, theme, strings::SETTINGS_LANGUAGE, |ui| {
        // English is the only language today; the selector reads the same list the
        // config validates against, so a new translation only adds its code there.
        let options = vec![strings::LANGUAGE_ENGLISH; LANGUAGES.len()];
        let selected = LANGUAGES
            .iter()
            .position(|code| *code == config.language.as_str())
            .unwrap_or(0);
        if let Some(index) = choice::select(
            ui,
            theme,
            "settings-language",
            160.0,
            &options,
            selected,
            true,
        ) {
            *change = Some(Change::Language(LANGUAGES[index].to_string()));
        }
    });
    row(ui, theme, strings::SETTINGS_STATUS_BAR, |ui| {
        if let Some(on) = toggle(ui, theme, config.status_bar) {
            *change = Some(Change::StatusBar(on));
        }
    });
    row(ui, theme, strings::SETTINGS_CLOSE_PROFILE_TABS, |ui| {
        if let Some(on) = toggle(ui, theme, config.close_profile_tabs) {
            *change = Some(Change::CloseProfileTabs(on));
        }
    });
    row(ui, theme, strings::SETTINGS_RESTORE_SESSION, |ui| {
        if let Some(on) = toggle(ui, theme, config.restore_session) {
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
        let options = [
            strings::SETTINGS_STATUS_PERCENT,
            strings::SETTINGS_STATUS_BARS,
        ];
        let selected = match config.status_style {
            StatusStyle::Percent => 0,
            StatusStyle::Bars => 1,
        };
        let (_, picked) = choice::Segmented::new(&options, selected).show(ui, theme);
        if let Some(index) = picked {
            let style = if index == 0 {
                StatusStyle::Percent
            } else {
                StatusStyle::Bars
            };
            *change = Some(Change::StatusStyle(style));
        }
    });
    heading(ui, theme, strings::SETTINGS_STATUS_SHOWS);
    let status = config.status;
    // One switch per number, written out so the row it belongs to is plain.
    row(ui, theme, strings::SETTINGS_CPU, |ui| {
        if let Some(on) = toggle(ui, theme, status.cpu) {
            *change = Some(Change::Status(Status { cpu: on, ..status }));
        }
    });
    row(ui, theme, strings::SETTINGS_MEMORY, |ui| {
        if let Some(on) = toggle(ui, theme, status.memory) {
            *change = Some(Change::Status(Status {
                memory: on,
                ..status
            }));
        }
    });
    row(ui, theme, strings::SETTINGS_DISK, |ui| {
        if let Some(on) = toggle(ui, theme, status.disk) {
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
        if let Some(on) = toggle(ui, theme, status.network) {
            *change = Some(Change::Status(Status {
                network: on,
                ..status
            }));
        }
    });
    row(ui, theme, strings::SETTINGS_PROGRESS, |ui| {
        if let Some(on) = toggle(ui, theme, status.progress) {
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
    let roles = Roles::of(theme);
    heading(ui, theme, strings::SETTINGS_KEYS);
    for action in Action::ALL {
        let waiting = *listening == Some(action);
        row(ui, theme, action.label(), |ui| {
            let word = if waiting {
                strings::SETTINGS_KEYS_PRESS.to_string()
            } else {
                config.keys.chord(action).to_string()
            };
            if button::Button::new(&word)
                .kind(button::Kind::Outlined)
                .show(ui, theme)
                .clicked()
            {
                *listening = Some(action);
                *refused = None;
            }
        });
    }
    if let Some(why) = refused {
        ui.label(
            RichText::new(why.as_str())
                .font(type_scale::Style::BodySmall.font())
                .color(paint::colour(roles.error)),
        );
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new(strings::SETTINGS_KEYS_NOTE)
            .font(type_scale::Style::BodySmall.font())
            .color(paint::colour(roles.on_surface_variant)),
    );
}

/// Every snippet: its name, the text it types, the chord that runs it, and the two
/// buttons that change or take it away. `+ New snippet` opens the same popup the sidebar's
/// list opens, so a snippet is made and changed in one place.
fn snippets(ui: &mut egui::Ui, theme: &Theme, config: &Config, change: &mut Option<Change>) {
    let roles = Roles::of(theme);
    heading(ui, theme, strings::SETTINGS_SNIPPETS);
    if config.snippets.is_empty() {
        ui.colored_label(
            paint::colour(roles.on_surface_variant),
            strings::SNIPPETS_NONE,
        );
        ui.add_space(8.0);
    }
    for (index, snippet) in config.snippets.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized(
                Vec2::new(120.0, ROW),
                egui::Label::new(
                    RichText::new(&snippet.name)
                        .font(type_scale::Style::BodyMedium.font())
                        .color(paint::colour(roles.on_surface)),
                ),
            );
            ui.add_sized(
                Vec2::new(150.0, ROW),
                egui::Label::new(
                    RichText::new(one_line(&snippet.text))
                        .font(type_scale::Style::BodySmall.font())
                        .color(paint::colour(roles.on_surface_variant)),
                )
                .truncate(),
            );
            let key = snippet.key.as_deref().unwrap_or(strings::SNIPPET_NO_KEY);
            ui.add_sized(
                Vec2::new(96.0, ROW),
                egui::Label::new(
                    RichText::new(key)
                        .font(type_scale::Style::BodySmall.font())
                        .color(paint::colour(roles.on_surface_variant)),
                ),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if button::Button::new(strings::SNIPPET_DELETE)
                    .kind(button::Kind::Danger)
                    .show(ui, theme)
                    .clicked()
                {
                    *change = Some(Change::SnippetDropped(index));
                }
                if button::Button::new(strings::SNIPPETS_EDIT)
                    .kind(button::Kind::Text)
                    .show(ui, theme)
                    .clicked()
                {
                    *change = Some(Change::SnippetEdit(index));
                }
            });
        });
        ui.add_space(4.0);
    }
    ui.add_space(8.0);
    if button::Button::new(strings::SNIPPETS_NEW)
        .show(ui, theme)
        .clicked()
    {
        *change = Some(Change::SnippetNew);
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new(strings::SNIPPETS_NOTE)
            .font(type_scale::Style::BodySmall.font())
            .color(paint::colour(roles.on_surface_variant)),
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

/// The font family as the panel shows it: the bundled face keeps its own name, and an
/// empty name is the default.
fn face_name(family: &str) -> String {
    if family.trim().is_empty() {
        crate::font::BUNDLED_FAMILY.to_string()
    } else {
        family.to_string()
    }
}
