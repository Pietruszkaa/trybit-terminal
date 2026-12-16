//! The tab switcher: the list of open tabs shown over the window while `Ctrl+Tab`
//! walks them, as a browser or a desktop switcher does.
//!
//! The app moves the tabs and tells this panel which one is now active; the panel only
//! draws the list and answers a press on a row. It goes away when the Ctrl key is let
//! go, so the terminal keeps its keyboard while it is out.

use egui::{Align2, Color32, Rect, Sense, Stroke, Vec2};

use crate::theme::Theme;

use super::strings;
use super::title_bar::Tab;

/// The panel's width in logical points.
const WIDTH: f32 = 420.0;
/// The height of one row, the gap between two rows, and the room beside a row's words.
const ROW: f32 = 30.0;
const GAP: f32 = 2.0;
const PAD: f32 = 12.0;
/// The frame's own margin around the panel, and how far below the top edge it sits.
const MARGIN: f32 = 6.0;
const TOP: f32 = 72.0;

/// Whether the switcher is out, which tab is lit, and what it drew last frame.
#[derive(Default)]
pub struct State {
    open: bool,
    selected: usize,
    rect: Option<Rect>,
    rows: Vec<Rect>,
}

impl State {
    /// Shows the switcher with the tab at `active` lit, or puts it away when the window
    /// has fewer than two tabs to switch between.
    pub fn follow(&mut self, active: usize, count: usize) {
        if count < 2 {
            self.close();
            return;
        }
        self.open = true;
        self.selected = active.min(count - 1);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn close(&mut self) {
        self.open = false;
        self.rows.clear();
        self.rect = None;
    }

    /// Where the panel was drawn on the last frame, while it is out.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// The rectangle of the row at `index` on the last frame.
    pub fn row_rect(&self, index: usize) -> Option<Rect> {
        self.rows.get(index).copied()
    }

    /// Draws the list while it is out and answers the tab whose row was pressed, if any.
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme, tabs: &[Tab]) -> Option<usize> {
        if !self.open {
            return None;
        }
        if tabs.len() < 2 {
            self.close();
            return None;
        }
        self.selected = self.selected.min(tabs.len() - 1);
        let font = egui::FontId::proportional(14.0);
        let frame = egui::Frame::popup(&ctx.style())
            .inner_margin(egui::Margin::same(MARGIN as i8))
            .fill(colour(theme.ui.surface))
            .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
        let mut picked = None;
        let output = egui::Area::new(egui::Id::new("tab-switcher"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, TOP))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(WIDTH);
                    let count = tabs.len();
                    let height = count as f32 * ROW + (count.saturating_sub(1)) as f32 * GAP;
                    let (outer, _) =
                        ui.allocate_exact_size(Vec2::new(WIDTH, height), Sense::hover());
                    let mut y = outer.top();
                    self.rows.clear();
                    for (index, tab) in tabs.iter().enumerate() {
                        let rect =
                            Rect::from_min_size(egui::pos2(outer.left(), y), Vec2::new(WIDTH, ROW));
                        self.rows.push(rect);
                        let response = ui.interact(
                            rect,
                            egui::Id::new(("switcher-row", index)),
                            Sense::click(),
                        );
                        let lit = index == self.selected;
                        if lit {
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(5),
                                colour(theme.ui.accent),
                            );
                        } else if response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(5),
                                colour(theme.ui.surface_2),
                            );
                        }
                        let ink = if lit {
                            theme.ui.accent_contrast
                        } else {
                            theme.ui.text
                        };
                        let label = format!("{}{} {}", index + 1, strings::TAB_NUMBER, tab.title);
                        ui.painter().text(
                            egui::pos2(rect.left() + PAD, rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            font.clone(),
                            colour(ink),
                        );
                        if response.clicked() {
                            picked = Some(index);
                        }
                        y += ROW + GAP;
                    }
                });
            });
        let rect = output.response.rect;
        self.rect = Some(rect);
        if let Some(index) = picked {
            self.close();
            return Some(index);
        }
        None
    }
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
