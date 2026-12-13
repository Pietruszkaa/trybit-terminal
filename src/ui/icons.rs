//! The interface's icons, drawn as strokes on the 24 unit grid the Lucide set uses.
//!
//! The drawing follows [Lucide](https://lucide.dev) (ISC licence): a 24 by 24 box, a 2
//! unit stroke, round caps. The processor and the two arrows keep that drawing's own
//! geometry. The memory card and the disk are rounded shapes that stand for the same
//! pictures, because this layer's brush draws lines and rounded rectangles and not the
//! curves of those two files; the attribution is in `docs/decisions/0009-lucide-icons.md`.
//!
//! Nothing here chooses a colour or a size: the caller hands both in, so the icons follow
//! the theme tokens like every other part of the shell.

use egui::{Color32, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

/// The icons the shell uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// A processor: a chip with its pins.
    Cpu,
    /// A memory card with its pins.
    Memory,
    /// A disk drive with its two lights.
    Disk,
    /// An arrow pointing down: what came in.
    Down,
    /// An arrow pointing up: what went out.
    Up,
    /// A line: the window goes to the task bar.
    Minimize,
    /// A square: the window fills the screen.
    Maximize,
    /// A cross: the window closes.
    Close,
}

/// The box the drawing was made in.
const GRID: f32 = 24.0;
/// The stroke width of the drawing, in the same units.
const STROKE: f32 = 2.0;

impl Icon {
    /// The strokes of `self` inside `rect`, in `colour`, with the drawing's own stroke.
    /// `rect` should be square: the two sides are scaled apart, so a square keeps the
    /// drawing's proportions.
    pub fn shapes(self, rect: Rect, colour: Color32) -> Vec<Shape> {
        let scale = rect.width().min(rect.height()) / GRID;
        let stroke = Stroke::new(STROKE * scale, colour);
        let at = |x: f32, y: f32| -> Pos2 { rect.min + Vec2::new(x, y) * scale };
        let line = |a: (f32, f32), b: (f32, f32)| {
            Shape::line_segment([at(a.0, a.1), at(b.0, b.1)], stroke)
        };
        let boxed = |min: (f32, f32), max: (f32, f32), radius: f32| {
            Shape::rect_stroke(
                Rect::from_min_max(at(min.0, min.1), at(max.0, max.1)),
                egui::CornerRadius::same((radius * scale) as u8),
                stroke,
                StrokeKind::Inside,
            )
        };
        let dot = |x: f32, y: f32| Shape::circle_filled(at(x, y), stroke.width / 2.0, colour);
        match self {
            // The chip: a body, a smaller body inside it, and eight pins.
            Icon::Cpu => {
                let mut shapes = vec![boxed((4.0, 4.0), (20.0, 20.0), 2.0)];
                shapes.push(boxed((9.0, 9.0), (15.0, 15.0), 1.0));
                for (x, y) in [(9.0, 2.0), (15.0, 2.0), (9.0, 20.0), (15.0, 20.0)] {
                    shapes.push(line((x, y), (x, y + 2.0)));
                }
                for (x, y) in [(2.0, 9.0), (2.0, 15.0), (20.0, 9.0), (20.0, 15.0)] {
                    shapes.push(line((x, y), (x + 2.0, y)));
                }
                shapes
            }
            // The card: its body, the line across it, and the pins on both sides.
            Icon::Memory => {
                let mut shapes = vec![
                    boxed((2.0, 5.0), (22.0, 19.0), 2.0),
                    line((2.0, 15.0), (22.0, 15.0)),
                ];
                for x in [7.0, 11.0, 15.0] {
                    shapes.push(line((x, 11.0), (x, 9.0)));
                }
                for x in [5.0, 9.0, 13.0, 17.0] {
                    shapes.push(line((x, 19.0), (x, 22.0)));
                }
                shapes
            }
            // The drive: a body, the line that divides it, and its two lights.
            Icon::Disk => vec![
                boxed((2.0, 4.0), (22.0, 20.0), 2.0),
                line((2.0, 12.0), (22.0, 12.0)),
                dot(6.0, 16.0),
                dot(10.0, 16.0),
            ],
            Icon::Down => vec![
                line((12.0, 5.0), (12.0, 19.0)),
                Shape::line(vec![at(19.0, 12.0), at(12.0, 19.0), at(5.0, 12.0)], stroke),
            ],
            Icon::Minimize => vec![line((5.0, 12.0), (19.0, 12.0))],
            Icon::Maximize => vec![boxed((3.0, 3.0), (21.0, 21.0), 2.0)],
            Icon::Close => vec![
                line((18.0, 6.0), (6.0, 18.0)),
                line((6.0, 6.0), (18.0, 18.0)),
            ],
            Icon::Up => vec![
                line((12.0, 19.0), (12.0, 5.0)),
                Shape::line(vec![at(5.0, 12.0), at(12.0, 5.0), at(19.0, 12.0)], stroke),
            ],
        }
    }

    /// How wide the drawing is at its widest, in grid units: the caller adds room for
    /// the stroke, because a stroke is drawn on both sides of its line.
    pub fn width(self) -> f32 {
        match self {
            Icon::Cpu | Icon::Memory | Icon::Disk => 22.0,
            Icon::Down | Icon::Up => 19.0,
            Icon::Minimize | Icon::Maximize | Icon::Close => 18.0,
        }
    }
}
