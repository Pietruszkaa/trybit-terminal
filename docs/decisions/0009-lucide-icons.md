Summary: why the shell's icons are Lucide drawings stroked by egui instead of an icon font, and which parts of the drawing are kept.

# 9. Lucide icons, drawn as strokes

Date: 2026-12-13

## Status

Accepted.

## Context

The status bar needs pictures as well as numbers: a processor, a memory card, a disk and
two arrows. The set the owner named is [Lucide](https://lucide.dev), which is a family of
SVG drawings on a 24 by 24 grid with a 2 unit stroke and round caps, published under the
ISC licence.

The shell is drawn with egui, which paints paths, and the terminal grid is drawn with our
own painter, which paints quads from a glyph atlas.

## Decision

`src/ui/icons.rs` holds the icons the interface uses as strokes: a rounded rectangle, a
line, a circle and a polygon, placed in the caller's box and stroked in the caller's
colour and width. The processor and the two arrows keep the geometry of the Lucide files.
The memory card and the disk are rounded shapes that stand for the same pictures, because
those two files are built from curves this brush does not draw; the difference is a
rounded corner where the original has a notch. The `pin` icon keeps the set's outline but
uses straight corners in place of its curves, for the same reason. The additional profile
icons (key, shield, wifi, monitor, laptop, rocket, mail) use the same hand-placed lines
and arcs on the 24 by 24 grid.

No icon font is added. Lucide publishes an icon font, but a font would need the same
loading, licensing and fallback work as the terminal face and would draw an icon at the
size its glyph was rasterised at. A stroke follows the theme's colour and any size, and it
costs no dependency.

## Licence

Lucide is ISC licensed. The drawings used here are its geometry, and its licence text is
in `LICENSES/lucide.txt` beside the other third party notices.
