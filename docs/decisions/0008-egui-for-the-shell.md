Summary: why the window shell is drawn with egui 0.32 instead of the cell grid or another native layer, and what it costs.

# ADR 0008: egui for the window shell

Date: 2026-12-13. Status: accepted, by the owner's decision of the same day.

## The question

The title bar and the panels that follow it need hover, a working close button, text
fields and scrolling. The first title bar was drawn into the cell grid as text, which is
cheap and testable but looks basic and cannot hover. The layer that draws them needs to
be chosen before phase 6 goes further.

## Options

| Option | What it costs | Why not |
|---|---|---|
| Keep drawing the bar as cells | No new dependency, no second text stack, one drawing path | No hover, no drag, no text field; the bar reads as terminal text, which the owner rejected |
| egui 0.32 | A second text stack and about a hundred crates; MIT or Apache-2.0 | Chosen |
| egui 0.33 or later | Same, plus a newer wgpu | 0.33 needs wgpu 26 and 0.36 needs wgpu 30; both force a renderer upgrade before the shell exists |
| iced, floem | Own the window, the event loop and the surface | The terminal renderer and the latency probe would have to move inside them |
| Slint | A second UI language | GPL-3.0 by default, which `deny.toml` refuses |
| Dioxus with Rust/UI | Webview by default, Tailwind and a Node toolchain | The charter says no web view in the interface layer, and Rust/UI needs Dioxus |
| gpui | Large, API in flux | Not a fit for one maintainer |

## Decision

`egui` 0.32 with `egui-wgpu` 0.32 and `egui-winit` 0.32.

- 0.32 is the release that depends on **wgpu 25**, which this tree already uses. The
  versions move together or not at all.
- `egui-wgpu::Renderer::render` draws into a render pass we already own, so the terminal
  grid and the shell share one surface, one frame, one submit. That is the mitigation
  ADR 0005 and the charter's risk table already name: grid first, panels after.
- The terminal grid stays on our own painter and our own atlas. egui never draws a
  character of the terminal.

## Shape

- The title bar is `egui::TopBottomPanel::top` with an exact height, drawn in
  `src/ui/title_bar.rs`. Its colours come from the theme tokens, converted to
  `egui::Color32`; nothing in the UI file holds a colour.
- The grid is drawn with the render pass's viewport moved down by the bar height, so the
  terminal's own pixel geometry does not change: one `set_viewport` call, no offsets
  inside the shader.
- Input goes to `egui_winit::State` first. What egui consumes does not reach the
  terminal; that is what a text field in the settings panel will need.
- The shell is always shown in the V1 build: the tab bar is permanent, and `ui.logo`
  switches only the logo inside it. The original `ui.tab_bar` switch was removed in the
  V1 review on 2026-12-16.

## What it costs, and how it is checked

- A second text stack: egui keeps its own atlas, so the bar's text is rasterised a second
  time. The faces are not two: the shell is given the terminal's own family through
  `fontdb`, found with the same query the atlas uses, so both layers draw the same face.
- Two of egui's default features are off. `default_fonts` would bring
  `epaint_default_fonts` with an OFL and an Ubuntu font licence, and egui-winit's clipboard
  is not wanted: the terminal owns the clipboard. The shell draws with the terminal's face.
  The terminal's own clipboard talks to `arboard` directly, which is MIT or Apache-2.0
  (checked in phase 6, the earlier note here said BSL and was wrong), so `deny.toml` keeps
  its permissive-only list with no new entry.
- The keyboard stays the terminal's. The title bar is driven by the pointer, and egui's
  window state is never given a key event: egui-winit consumes Tab always, because Tab
  moves egui's own focus, and then every key is consumed because a widget holds it. A text
  field in the settings panel is the change that hands keys over again.
- Frame cost: the shell is one extra pass over a 38 px band plus the tessellation. The
  frame budget is checked after the change, on the same run that measures the live fill
  of a screen of new Chinese text, because a shell that eats the frame time is not worth
  its looks.
- The input-latency budget is unchanged and re-scored after the change.
- Licences: egui is MIT or Apache-2.0, so `deny.toml` and the notices file keep working.
