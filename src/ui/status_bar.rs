//! The status bar: the machine's own numbers, and the progress a program reports.
//!
//! It is a band at the bottom of the window, left of the sidebar, in the same egui context
//! as the title bar, so it costs one more panel in a frame that already draws one. Every
//! number has its own switch in the config, `ui.status_bar` takes the whole band away, and
//! `status.style` chooses between a percentage and a small bar. See ADR 0008.

use egui::{Align2, Color32, FontId, Rect, Stroke, Vec2};

use crate::config::{Status, StatusStyle};
use crate::emulator::Progress;
use crate::stats::Stats;
use crate::theme::Theme;

use super::icons::Icon;
use super::strings;

/// The band's height in logical points.
pub const HEIGHT: f32 = 22.0;
/// The progress line's height, inside the band's bottom edge.
const LINE: f32 = 2.0;
const PADDING: f32 = 10.0;
const FONT_SIZE: f32 = 11.0;
/// The icon's box, square, in points.
const ICON: f32 = 13.0;
/// Between an icon and its number.
const ICON_GAP: f32 = 5.0;
/// Between two segments.
const GAP: f32 = 14.0;
/// A bar's length and thickness, in points.
const BAR: f32 = 58.0;
const BAR_HEIGHT: f32 = 6.0;

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}

/// One icon and its number, as the band draws them.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub icon: Icon,
    pub text: String,
    /// The name the bar keeps beside it: a disk's mount, and empty for the rest.
    pub label: String,
    /// The share the bar fills with, or `None` for a reading with no whole.
    pub share: Option<f32>,
}

impl Segment {
    fn new(icon: Icon, text: String) -> Self {
        Self {
            icon,
            text,
            label: String::new(),
            share: None,
        }
    }
}

/// The left group: one segment per switch that is on, in a fixed order. Pure, so the
/// switches can be checked without a window.
pub fn segments(stats: &Stats, status: &Status) -> Vec<Segment> {
    let mut out = Vec::new();
    if status.cpu {
        out.push(Segment {
            share: Some((stats.cpu / 100.0).clamp(0.0, 1.0)),
            ..Segment::new(Icon::Cpu, format!("{:.0}%", stats.cpu))
        });
    }
    if status.memory && stats.memory_total > 0 {
        let share = stats.memory_used as f64 / stats.memory_total as f64;
        out.push(Segment {
            share: Some(share.clamp(0.0, 1.0) as f32),
            ..Segment::new(
                Icon::Memory,
                format!(
                    "{} / {}",
                    bytes(stats.memory_used),
                    bytes(stats.memory_total)
                ),
            )
        });
    }
    if status.disk {
        for disk in &stats.disks {
            let share = if disk.total > 0 {
                disk.used as f64 / disk.total as f64 * 100.0
            } else {
                0.0
            };
            out.push(Segment {
                share: Some((share / 100.0).clamp(0.0, 1.0) as f32),
                label: disk.mount.clone(),
                ..Segment::new(Icon::Disk, format!("{} {share:.0}%", disk.mount))
            });
        }
    }
    out
}

/// The right group: what the network did since the sample before. Empty when the
/// network switch is off.
pub fn network(stats: &Stats, status: &Status) -> Vec<Segment> {
    if !status.network {
        return Vec::new();
    }
    vec![
        Segment::new(Icon::Down, rate(stats.rx)),
        Segment::new(Icon::Up, rate(stats.tx)),
    ]
}

/// `5.2 GB`: a byte count as a person reads it.
fn bytes(value: u64) -> String {
    let units = strings::BYTE_UNITS;
    let mut size = value as f64;
    let mut unit = 0;
    while size >= 1000.0 && unit + 1 < units.len() {
        size /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value} {}", units[0])
    } else {
        format!("{size:.1} {}", units[unit])
    }
}

/// `1.2 MB/s`: a rate as a person reads it.
fn rate(value: f64) -> String {
    format!(
        "{}{}",
        bytes(value.round().max(0.0) as u64),
        strings::PER_SECOND
    )
}

/// The word for a view that sits above the newest line: how many rows back it is. It is
/// drawn in the accent, so a number that is not a reading does not read as one.
pub fn scrolled(rows: usize) -> Segment {
    Segment::new(Icon::Up, format!("{rows} {}", strings::SCROLLED_BACK))
}

/// Whether a segment draws as a bar rather than as a number.
fn as_bar(segment: &Segment, style: StatusStyle) -> Option<f32> {
    match style {
        StatusStyle::Bars => segment.share,
        StatusStyle::Percent => None,
    }
}

/// How wide one segment is, icon, label, number or bar together.
fn width(segment: &Segment, style: StatusStyle, painter: &egui::Painter, font: &FontId) -> f32 {
    let text_width = |text: &str| {
        painter
            .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    let mut width = ICON + ICON_GAP;
    match as_bar(segment, style) {
        Some(_) => {
            if !segment.label.is_empty() {
                width += text_width(&segment.label) + ICON_GAP;
            }
            width + BAR
        }
        None => width + text_width(&segment.text),
    }
}

/// Draws the band for one frame: the numbers on the left, the network on the right, and
/// the progress line along the bottom edge when a program reports one. `scroll` is how
/// far the focused pane's view sits above the newest line, when it does.
pub fn show(
    ctx: &egui::Context,
    theme: &Theme,
    stats: &Stats,
    progress: Progress,
    scroll: Option<usize>,
    status: &Status,
    style: StatusStyle,
) {
    let ui_theme = &theme.ui;
    let frame = egui::Frame::NONE.fill(colour(ui_theme.surface));
    egui::TopBottomPanel::bottom("status-bar")
        .exact_height(HEIGHT)
        .frame(frame)
        .show(ctx, |ui| {
            let font = FontId::proportional(FONT_SIZE);
            let full = ui.max_rect();
            let middle = full.center().y;
            let muted = colour(ui_theme.text_muted);
            let text = colour(ui_theme.text);
            let painter = ui.painter();
            painter.hline(
                full.x_range(),
                full.top() + 0.5,
                Stroke::new(1.0_f32, colour(ui_theme.border)),
            );

            let icon_at = |x: f32| {
                Rect::from_center_size(egui::pos2(x + ICON / 2.0, middle), Vec2::splat(ICON))
            };
            let draw = |segment: &Segment, x: f32, ink: Color32| {
                for shape in segment.icon.shapes(icon_at(x), ink) {
                    painter.add(shape);
                }
                let mut left = x + ICON + ICON_GAP;
                match as_bar(segment, style) {
                    Some(share) => {
                        if !segment.label.is_empty() {
                            painter.text(
                                egui::pos2(left, middle),
                                Align2::LEFT_CENTER,
                                &segment.label,
                                font.clone(),
                                ink,
                            );
                            left += painter
                                .layout_no_wrap(segment.label.clone(), font.clone(), ink)
                                .size()
                                .x
                                + ICON_GAP;
                        }
                        // The track, then the share that fills it.
                        let track = Rect::from_min_size(
                            egui::pos2(left, middle - BAR_HEIGHT / 2.0),
                            Vec2::new(BAR, BAR_HEIGHT),
                        );
                        // The track holds the muted ink, so the bar's own background
                        // stands clear of the band's rather than merging with it.
                        painter.rect_filled(
                            track,
                            egui::CornerRadius::same(3),
                            colour(ui_theme.surface_2.mix(ui_theme.text_muted)),
                        );
                        if share > 0.0 {
                            painter.rect_filled(
                                Rect::from_min_size(
                                    track.min,
                                    Vec2::new(BAR * share.clamp(0.0, 1.0), BAR_HEIGHT),
                                ),
                                egui::CornerRadius::same(3),
                                colour(ui_theme.accent),
                            );
                        }
                    }
                    None => {
                        painter.text(
                            egui::pos2(left, middle),
                            Align2::LEFT_CENTER,
                            &segment.text,
                            font.clone(),
                            ink,
                        );
                    }
                }
            };

            // The left group: one segment per switch that is on, in a fixed order.
            let mut x = full.left() + PADDING;
            for segment in &segments(stats, status) {
                draw(segment, x, muted);
                x += width(segment, style, painter, &font) + GAP;
            }

            // The right group: a view above the newest line first, then what the network
            // did since the sample before, right to left.
            let mut right = full.right() - PADDING;
            if let Some(rows) = scroll.filter(|rows| *rows > 0) {
                let segment = scrolled(rows);
                let w = width(&segment, style, painter, &font);
                right -= w;
                draw(&segment, right, colour(ui_theme.accent));
                right -= GAP;
            }
            for segment in network(stats, status).iter().rev() {
                let w = width(segment, style, painter, &font);
                right -= w;
                draw(segment, right, text);
                right -= GAP;
            }

            // The progress line: 2 points along the bottom edge, only while a program
            // says it is working. A failed one is red, and a busy one has no share.
            if status.progress {
                let line = Rect::from_min_size(
                    egui::pos2(full.left(), full.bottom() - LINE),
                    Vec2::new(full.width(), LINE),
                );
                match progress {
                    Progress::None => {}
                    Progress::Value(share) => {
                        painter.rect_filled(
                            Rect::from_min_size(
                                line.min,
                                Vec2::new(line.width() * share.clamp(0.0, 1.0), LINE),
                            ),
                            egui::CornerRadius::ZERO,
                            colour(ui_theme.accent),
                        );
                    }
                    Progress::Error(share) => {
                        painter.rect_filled(
                            Rect::from_min_size(
                                line.min,
                                Vec2::new(line.width() * share.clamp(0.0, 1.0), LINE),
                            ),
                            egui::CornerRadius::ZERO,
                            colour(ui_theme.danger),
                        );
                    }
                    Progress::Busy => {
                        painter.rect_filled(
                            Rect::from_min_size(line.min, Vec2::new(48.0, LINE)),
                            egui::CornerRadius::ZERO,
                            muted,
                        );
                    }
                }
            }
        });
}
