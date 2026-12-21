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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    /// A pushpin: a pinned tab.
    Pin,
    /// A prompt with its cursor: a shell on this machine.
    Terminal,
    /// A machine with two lights: a host.
    Server,
    /// A circle with its lines: a place on the network.
    Globe,
    /// A folder with its tab.
    Folder,
    /// Three joined circles: somewhere in the sky.
    Cloud,
    /// A drum with its lines: stored data.
    Database,
    /// A body with its shackle.
    Lock,
    /// A branch with its two commits.
    GitBranch,
    /// A roof with its walls.
    Home,
    /// A parcel with its tape.
    Package,
    /// A cog with its teeth: the settings panel.
    Settings,
    /// Two blades and their rings: a saved snippet.
    Scissors,
    /// A cross of two lines: one more of something.
    Plus,
    /// A key: its ring and its teeth.
    Key,
    /// A keyboard: its frame and its keys.
    Keyboard,
    /// A shield: protection or a gateway.
    Shield,
    /// Radio waves: a wireless network.
    Wifi,
    /// A screen on a stand: a desktop machine.
    Monitor,
    /// A screen with a keyboard: a portable machine.
    Laptop,
    /// A rocket: a build or deploy host.
    Rocket,
    /// An envelope: mail or a message host.
    Mail,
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
            // The pushpin: its head, its neck, its flared base and the needle below.
            Icon::Pin => vec![
                Shape::Path(egui::epaint::PathShape::closed_line(
                    vec![
                        at(9.0, 7.0),
                        at(8.0, 6.0),
                        at(8.0, 3.0),
                        at(9.0, 2.0),
                        at(15.0, 2.0),
                        at(16.0, 3.0),
                        at(16.0, 6.0),
                        at(15.0, 7.0),
                        at(15.0, 10.8),
                        at(19.0, 15.0),
                        at(19.0, 17.0),
                        at(5.0, 17.0),
                        at(5.0, 15.0),
                        at(9.0, 10.8),
                    ],
                    stroke,
                )),
                line((12.0, 17.0), (12.0, 22.0)),
            ],
            Icon::Maximize => vec![boxed((3.0, 3.0), (21.0, 21.0), 2.0)],
            Icon::Close => vec![
                line((18.0, 6.0), (6.0, 18.0)),
                line((6.0, 6.0), (18.0, 18.0)),
            ],
            Icon::Up => vec![
                line((12.0, 19.0), (12.0, 5.0)),
                Shape::line(vec![at(5.0, 12.0), at(12.0, 5.0), at(19.0, 12.0)], stroke),
            ],
            // The prompt: its chevron, then the cursor line.
            Icon::Terminal => vec![
                Shape::line(vec![at(4.0, 17.0), at(10.0, 12.0), at(4.0, 7.0)], stroke),
                line((12.0, 19.0), (20.0, 19.0)),
            ],
            // The host: two units, each with its own light.
            Icon::Server => vec![
                boxed((2.0, 3.0), (22.0, 10.0), 2.0),
                boxed((2.0, 14.0), (22.0, 21.0), 2.0),
                dot(6.0, 6.5),
                dot(6.0, 17.5),
            ],
            // The world: its circle, its meridian and its equator.
            Icon::Globe => vec![
                Shape::circle_stroke(rect.center(), 9.0 * scale, stroke),
                Shape::rect_stroke(
                    Rect::from_center_size(rect.center(), Vec2::new(9.0, 18.0) * scale),
                    egui::CornerRadius::same(127),
                    stroke,
                    StrokeKind::Middle,
                ),
                line((3.0, 12.0), (21.0, 12.0)),
            ],
            // The folder: its body and the line under its tab.
            Icon::Folder => vec![
                boxed((2.0, 4.0), (22.0, 20.0), 2.0),
                line((2.0, 9.0), (22.0, 9.0)),
            ],
            // The cloud: three circles on a base.
            Icon::Cloud => vec![
                Shape::circle_stroke(at(7.0, 14.0), 3.5 * scale, stroke),
                Shape::circle_stroke(at(12.5, 11.0), 5.0 * scale, stroke),
                Shape::circle_stroke(at(17.5, 14.0), 3.5 * scale, stroke),
                line((4.0, 19.0), (20.0, 19.0)),
            ],
            // The drum: its body and its two plates.
            Icon::Database => vec![
                boxed((3.0, 3.0), (21.0, 21.0), 8.0),
                line((3.0, 9.0), (21.0, 9.0)),
                line((3.0, 15.0), (21.0, 15.0)),
            ],
            // The lock: its body and its shackle.
            Icon::Lock => vec![
                boxed((4.0, 11.0), (20.0, 21.0), 2.0),
                Shape::line(
                    vec![
                        at(7.0, 11.0),
                        at(7.0, 8.0),
                        at(12.0, 5.0),
                        at(17.0, 8.0),
                        at(17.0, 11.0),
                    ],
                    stroke,
                ),
            ],
            // The branch: two commits on one line and one on its own.
            Icon::GitBranch => vec![
                Shape::circle_stroke(at(6.0, 5.0), 2.0 * scale, stroke),
                Shape::circle_stroke(at(6.0, 19.0), 2.0 * scale, stroke),
                Shape::circle_stroke(at(18.0, 9.0), 2.0 * scale, stroke),
                line((6.0, 7.0), (6.0, 17.0)),
                Shape::line(vec![at(18.0, 11.0), at(18.0, 14.0), at(6.0, 14.0)], stroke),
            ],
            // The house: its roof, its walls and its door.
            Icon::Home => vec![
                Shape::line(vec![at(3.0, 11.0), at(12.0, 3.0), at(21.0, 11.0)], stroke),
                boxed((6.0, 10.0), (18.0, 21.0), 1.0),
                line((10.0, 21.0), (10.0, 15.0)),
                line((14.0, 21.0), (14.0, 15.0)),
            ],
            // The parcel: its box, its tape and its two folds.
            Icon::Package => vec![
                boxed((3.0, 4.0), (21.0, 21.0), 2.0),
                line((3.0, 10.0), (21.0, 10.0)),
                line((12.0, 4.0), (12.0, 10.0)),
            ],
            // The gear: a flat-toothed rim and the hole in its middle. It is one closed
            // outline rather than a ring with rays, which would read as a sun.
            Icon::Settings => {
                const TEETH: usize = 8;
                let centre = at(12.0, 12.0);
                let step = std::f32::consts::TAU / TEETH as f32;
                let mut points = Vec::with_capacity(TEETH * 4);
                for tooth in 0..TEETH {
                    let start = tooth as f32 * step;
                    for (share, radius) in [(0.04, 6.8), (0.16, 9.0), (0.34, 9.0), (0.46, 6.8)] {
                        let angle = start + share * step;
                        points
                            .push(centre + Vec2::new(angle.cos(), angle.sin()) * (radius * scale));
                    }
                }
                vec![
                    Shape::Path(egui::epaint::PathShape::closed_line(points, stroke)),
                    Shape::circle_stroke(centre, 3.2 * scale, stroke),
                ]
            }
            // The scissors: two rings and the blades between them.
            Icon::Scissors => vec![
                Shape::circle_stroke(at(6.0, 7.0), 2.6 * scale, stroke),
                Shape::circle_stroke(at(6.0, 17.0), 2.6 * scale, stroke),
                line((8.2, 8.6), (20.0, 16.0)),
                line((8.2, 15.4), (20.0, 8.0)),
            ],
            // The plus: one line each way, through the middle.
            Icon::Plus => vec![
                line((12.0, 5.0), (12.0, 19.0)),
                line((5.0, 12.0), (19.0, 12.0)),
            ],
            // The key: its ring, its shaft and two teeth.
            Icon::Key => vec![
                Shape::circle_stroke(at(7.5, 15.5), 4.0 * scale, stroke),
                line((10.5, 12.5), (20.0, 3.0)),
                line((16.0, 7.0), (18.5, 9.5)),
                line((18.5, 4.5), (20.5, 6.5)),
            ],
            // The keyboard: its frame, two rows of keys and the long space bar.
            Icon::Keyboard => vec![
                boxed((2.0, 4.0), (22.0, 20.0), 2.0),
                dot(6.0, 8.0),
                dot(10.0, 8.0),
                dot(14.0, 8.0),
                dot(18.0, 8.0),
                dot(8.0, 12.0),
                dot(12.0, 12.0),
                dot(16.0, 12.0),
                line((7.0, 16.0), (17.0, 16.0)),
            ],
            // The shield: its top edge, sides and point.
            Icon::Shield => vec![Shape::Path(egui::epaint::PathShape::closed_line(
                vec![
                    at(12.0, 2.5),
                    at(20.0, 6.0),
                    at(20.0, 12.0),
                    at(12.0, 21.5),
                    at(4.0, 12.0),
                    at(4.0, 6.0),
                ],
                stroke,
            ))],
            // The wireless waves: three arcs above a dot.
            Icon::Wifi => {
                let arc = |radius: f32, spread: f32| {
                    let mut points = Vec::new();
                    for step in 0..=8 {
                        let angle = -spread + spread * 2.0 * step as f32 / 8.0;
                        points.push(at(12.0 + radius * angle.sin(), 18.0 - radius * angle.cos()));
                    }
                    Shape::line(points, stroke)
                };
                vec![
                    arc(3.0, 0.6),
                    arc(6.5, 0.65),
                    arc(10.0, 0.7),
                    dot(12.0, 19.0),
                ]
            }
            // The monitor: its screen and its stand.
            Icon::Monitor => vec![
                boxed((2.0, 3.0), (22.0, 17.0), 2.0),
                line((12.0, 17.0), (12.0, 21.0)),
                line((7.0, 21.0), (17.0, 21.0)),
            ],
            // The laptop: its screen and its wide base.
            Icon::Laptop => vec![
                boxed((4.0, 4.0), (20.0, 16.0), 2.0),
                Shape::line(vec![at(2.0, 20.0), at(4.0, 16.0)], stroke),
                Shape::line(vec![at(22.0, 20.0), at(20.0, 16.0)], stroke),
                line((2.0, 20.0), (22.0, 20.0)),
            ],
            // The rocket: its body, its window and its fins.
            Icon::Rocket => vec![
                Shape::Path(egui::epaint::PathShape::closed_line(
                    vec![
                        at(12.0, 2.5),
                        at(16.0, 7.0),
                        at(16.0, 13.0),
                        at(19.0, 17.0),
                        at(15.0, 16.0),
                        at(12.0, 21.5),
                        at(9.0, 16.0),
                        at(5.0, 17.0),
                        at(8.0, 13.0),
                        at(8.0, 7.0),
                    ],
                    stroke,
                )),
                Shape::circle_stroke(at(12.0, 9.0), 1.8 * scale, stroke),
            ],
            // The envelope: its box and its flap.
            Icon::Mail => vec![
                boxed((2.5, 5.0), (21.5, 19.5), 2.0),
                Shape::line(vec![at(3.0, 6.5), at(12.0, 13.0), at(21.0, 6.5)], stroke),
            ],
        }
    }

    /// How wide the drawing is at its widest, in grid units: the caller adds room for
    /// the stroke, because a stroke is drawn on both sides of its line.
    pub fn width(self) -> f32 {
        match self {
            Icon::Cpu | Icon::Memory | Icon::Disk => 22.0,
            Icon::Down | Icon::Up => 19.0,
            Icon::Minimize | Icon::Maximize | Icon::Close | Icon::Pin => 18.0,
            Icon::Plus => 14.0,
            Icon::Scissors => 18.0,
            Icon::Key
            | Icon::Keyboard
            | Icon::Shield
            | Icon::Wifi
            | Icon::Monitor
            | Icon::Laptop
            | Icon::Rocket
            | Icon::Mail => 20.0,
            Icon::Terminal
            | Icon::Server
            | Icon::Globe
            | Icon::Folder
            | Icon::Cloud
            | Icon::Database
            | Icon::Lock
            | Icon::GitBranch
            | Icon::Home
            | Icon::Package
            | Icon::Settings => 20.0,
        }
    }

    /// The icons the profile popup offers, in the order it draws them. A curated list
    /// rather than the whole set: these are the ones a terminal host is likely to be.
    pub const CURATED: [Icon; 22] = [
        Icon::Terminal,
        Icon::Server,
        Icon::Globe,
        Icon::Folder,
        Icon::Cloud,
        Icon::Database,
        Icon::Lock,
        Icon::Key,
        Icon::GitBranch,
        Icon::Home,
        Icon::Package,
        Icon::Settings,
        Icon::Scissors,
        Icon::Cpu,
        Icon::Memory,
        Icon::Disk,
        Icon::Monitor,
        Icon::Laptop,
        Icon::Wifi,
        Icon::Shield,
        Icon::Rocket,
        Icon::Mail,
    ];

    /// The Lucide name this icon is drawn from, which is what a profile's `icon` key
    /// keeps and what the picker shows.
    pub fn name(self) -> &'static str {
        match self {
            Icon::Cpu => "cpu",
            Icon::Memory => "memory",
            Icon::Disk => "disk",
            Icon::Down => "down",
            Icon::Up => "up",
            Icon::Minimize => "minimize",
            Icon::Maximize => "maximize",
            Icon::Close => "close",
            Icon::Pin => "pin",
            Icon::Terminal => "terminal",
            Icon::Server => "server",
            Icon::Globe => "globe",
            Icon::Folder => "folder",
            Icon::Cloud => "cloud",
            Icon::Database => "database",
            Icon::Lock => "lock",
            Icon::GitBranch => "git-branch",
            Icon::Home => "home",
            Icon::Package => "package",
            Icon::Settings => "settings",
            Icon::Scissors => "scissors",
            Icon::Plus => "plus",
            Icon::Key => "key",
            Icon::Keyboard => "keyboard",
            Icon::Shield => "shield",
            Icon::Wifi => "wifi",
            Icon::Monitor => "monitor",
            Icon::Laptop => "laptop",
            Icon::Rocket => "rocket",
            Icon::Mail => "mail",
        }
    }

    /// The icon a profile's `icon` key names, or `None` when the name is not one of the
    /// set. Every name is a Lucide name, so a profile can point at the set's own page.
    pub fn named(name: &str) -> Option<Icon> {
        Some(match name.trim().to_lowercase().as_str() {
            "terminal" | "terminal-square" | "square-terminal" => Icon::Terminal,
            "pin" | "pushpin" => Icon::Pin,
            "cpu" | "processor" | "chip" => Icon::Cpu,
            "memory" | "ram" => Icon::Memory,
            "disk" | "drive" => Icon::Disk,
            "server" | "hard-drive" | "host" => Icon::Server,
            "globe" | "www" | "network" => Icon::Globe,
            "folder" | "folder-open" => Icon::Folder,
            "cloud" => Icon::Cloud,
            "database" => Icon::Database,
            "lock" | "key-round" => Icon::Lock,
            "key" => Icon::Key,
            "keyboard" | "keys" => Icon::Keyboard,
            "shield" | "firewall" => Icon::Shield,
            "wifi" | "wireless" => Icon::Wifi,
            "monitor" | "desktop" => Icon::Monitor,
            "laptop" | "computer" => Icon::Laptop,
            "rocket" | "deploy" => Icon::Rocket,
            "mail" | "email" | "envelope" => Icon::Mail,
            "git-branch" | "branch" | "git" => Icon::GitBranch,
            "home" | "house" => Icon::Home,
            "package" | "box" => Icon::Package,
            "settings" | "cog" | "gear" => Icon::Settings,
            "scissors" | "snippet" | "code" => Icon::Scissors,
            "plus" | "add" => Icon::Plus,
            _ => return None,
        })
    }

    /// The icon a profile with no known name draws: the host, which is what most of them
    /// are.
    pub const FALLBACK: Icon = Icon::Server;
}
