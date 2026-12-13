//! The status bar: the machine's own numbers, and the progress a program reports.
//!
//! It is a band at the bottom of the window, in the same egui context as the title bar, so
//! it costs one more panel in a frame that already draws one. Every number has its own
//! switch in the config, and `ui.status_bar` takes the whole band away. See ADR 0008.

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Vec2};

use crate::config::Status;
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
/// The corner grip: a drag there resizes the window from its bottom right corner. The
/// window has no frame, so this band is where the handle lives.
const GRIP: f32 = 16.0;

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}

/// One icon and its number, as the band draws them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub icon: Icon,
    pub text: String,
}

impl Segment {
    fn new(icon: Icon, text: String) -> Self {
        Self { icon, text }
    }
}

/// The left group: one segment per switch that is on, in a fixed order. Pure, so the
/// switches can be checked without a window.
pub fn segments(stats: &Stats, status: &Status) -> Vec<Segment> {
    let mut out = Vec::new();
    if status.cpu {
        out.push(Segment::new(Icon::Cpu, format!("{:.0}%", stats.cpu)));
    }
    if status.memory && stats.memory_total > 0 {
        out.push(Segment::new(
            Icon::Memory,
            format!(
                "{} / {}",
                bytes(stats.memory_used),
                bytes(stats.memory_total)
            ),
        ));
    }
    if status.disk {
        for disk in &stats.disks {
            let share = if disk.total > 0 {
                disk.used as f64 / disk.total as f64 * 100.0
            } else {
                0.0
            };
            out.push(Segment::new(
                Icon::Disk,
                format!("{} {share:.0}%", disk.mount),
            ));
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

/// How wide one segment is, icon and number together.
fn width(segment: &Segment, painter: &egui::Painter, font: &FontId) -> f32 {
    let text = painter
        .layout_no_wrap(segment.text.clone(), font.clone(), Color32::WHITE)
        .size()
        .x;
    ICON + ICON_GAP + text
}

/// Draws the band for one frame: the numbers on the left, the network on the right, and
/// the progress line along the bottom edge when a program reports one.
pub fn show(
    ctx: &egui::Context,
    theme: &Theme,
    stats: &Stats,
    progress: Progress,
    status: &Status,
) -> bool {
    let ui_theme = &theme.ui;
    let mut resizing = false;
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
            let draw = |segment: &Segment, x: f32, colour: Color32| {
                for shape in segment.icon.shapes(icon_at(x), colour) {
                    painter.add(shape);
                }
                painter.text(
                    egui::pos2(x + ICON + ICON_GAP, middle),
                    Align2::LEFT_CENTER,
                    &segment.text,
                    font.clone(),
                    colour,
                );
            };

            // The left group: one segment per switch that is on, in a fixed order.
            let mut x = full.left() + PADDING;
            for segment in &segments(stats, status) {
                draw(segment, x, muted);
                x += width(segment, painter, &font) + GAP;
            }

            // The right group: what the network did since the sample before, right to
            // left. It stops short of the grip in the corner.
            let mut right = full.right() - GRIP - PADDING / 2.0;
            for segment in network(stats, status).iter().rev() {
                let w = width(segment, painter, &font);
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

            // The corner grip: three short lines, and a drag that resizes the window.
            let grip = Rect::from_min_size(
                egui::pos2(full.right() - GRIP, full.bottom() - GRIP),
                Vec2::splat(GRIP),
            );
            let response = ui
                .interact(grip, ui.id().with("window-grip"), Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
            for step in 0..3 {
                let offset = 4.0 + step as f32 * 4.0;
                painter.line_segment(
                    [
                        egui::pos2(grip.right() - offset, grip.bottom() - 2.0),
                        egui::pos2(grip.right() - 2.0, grip.bottom() - offset),
                    ],
                    Stroke::new(1.0_f32, muted),
                );
            }
            if response.drag_started() {
                resizing = true;
            }
        });
    resizing
}
