Summary: chooses wgpu with winit for the window and the grid, from the numbers of the phase 3 spike, and states what that costs.

# ADR 0005: the UI stack

Status: accepted by the owner on 2026-12-12, with Vulkan as a supported backend.
Date: 2026-12-11, accepted 2026-12-12. Measured on the machine in `docs/perf/README.md`.

## What the spike built

One window, one `wgpu` surface, one instanced quad pipeline, one glyph atlas rasterised with `swash` from a system font, and one vertex buffer of quads. `src/render/` is 470 lines including the WGSL shader. The window showed an 80x24 grid from the adapter: 206 quads (one background plus 205 glyphs), 720x480 px, cell 9x20 px, Adwaita Mono at 15 px.

## Numbers

`./target/release/grid-spike --frames 120`, 60 Hz display, vsync on, each backend chosen with `--backend`.

| Metric | GL backend | Vulkan backend |
|---|---|---|
| Frame interval p50 / p95 | 16.68 / 16.83 ms | 16.66 / 17.03 ms |
| CPU per frame (build + submit) p50 / p95 | 0.24 / 0.28 ms | 16.60 / 16.97 ms |
| `present()` p50 / p95 | 16.41 / 16.59 ms | 0.03 / 0.04 ms |
| Synthetic input to present p50 / p95 | 16.69 / 16.74 ms | 16.76 / 17.00 ms |
| Exit code | 0 | 0 |

How to read the two columns: the total frame cost is the same, about one refresh. GL blocks in `present()`; Vulkan blocks in `submit()`. The numbers say our drawing code is not the limit at 80x24: 0.24 ms of CPU work sits inside a 16.7 ms frame.

About the display rate: the interval is 16.7 ms, so this panel runs at 60 Hz. A key that arrives just after a present waits up to one full frame. The measured 16.7 ms is that wait, not our code. An absolute `p95 <= 16 ms` budget cannot be met on a 60 Hz display by any renderer, which is why the owner adopted a display-relative budget on 2026-12-12: at most 1.00 of upstream at the same display rate, and at most 2 frames (`docs/perf/README.md`).

About what this does not measure: the synthetic feed skips the operating system input path and the compositor. There is no photon timestamp. The number is a lower bound, and `wtype` was not used because it types into whatever window has focus.

## Decision

Use `wgpu` for the surface and the grid, `winit` for the window, `swash` + `fontdb` for text. Use the Vulkan backend when it exists and fall back to GL, with `PowerPreference::HighPerformance`, which on this machine picks Vulkan; with `LowPower` it picked GL. The owner accepted this on 2026-12-12 and named Vulkan as a supported backend, so both backends stay in the measured set and a change that breaks one is a defect.

## Why, and what it costs

| Choice | Cost |
|---|---|
| **wgpu** (chosen) | `wgpu`, `winit`, `swash`, `fontdb`, `pollster` and `bytemuck` are 7 direct dependencies; unique normal crates went from 253 to 377, so +124 transitive crates. The spike binary is 19.7 MB unstripped, and stripping, LTO and `codegen-units = 1` are phase 8 work. One API covers Vulkan, GL, Metal and DX12, and the same WGSL shader runs on both backends we measured. Upstream WezTerm also uses wgpu at this rev, so the reference code for surfaces, glyph atlases and subpixel positioning is one directory away. |
| `glutin` + `glow` | Smaller tree and a simpler build, and GL was fast here (0.24 ms CPU). Cost: GL only, a second backend for macOS later, no compute shaders for the image and ligature work, and no upstream reference to read. It also means writing GL state by hand where wgpu gives us pipelines and layouts. |
| `softbuffer` (CPU drawing) | No GPU driver risk and a tiny dependency. Cost: a full-screen blit per frame from the CPU at window size, which fails the input-latency and throughput targets on a large window, and no glyph atlas on the GPU. |
| Egui for the whole grid | One drawing path for panels and grid. Cost: egui's grid is a widget tree, not a cell buffer; a terminal needs cell-level control and per-cell damage, which is where the latency budget lives. Panels keep egui, the grid keeps quads. |

## What the spike taught besides the choice

- The process segfaulted after the last frame until the surface was dropped before the window. The app must own that order explicitly; a shutdown path that drops the window first will crash on Wayland.
- `fontdb` did not answer a `Monospace` query on this machine even with 2,362 fonts installed, and fell back to the first monospaced face. The real font layer needs a named-family config, not a guess: phase 5 decides the default family and phase 3's fallback is a spike shortcut.
- The atlas holds ASCII only. The CJK and combining characters in fixture 05 render as blanks in the window, though the emulator produces them. Font fallback is phase 4 work.

## Consequences for phase 4

- The grid renderer becomes a module with a damage model: only changed rows rebuild the vertex data. The expectation in the first draft was that a full rebuild per frame would not hold at 300x100; measurement on 2026-12-12 says it does. 30,061 quads cost 0.59 ms of CPU on GL, against 0.25 ms for the 1,981 quads of an 80x24 frame, and the interval stays on one refresh. The damage model is therefore about GPU work and power, and it is no longer on the critical path for input latency.
- The atlas needs a fallback chain and a per-font cache keyed by (family, weight, size).
- The grid must ask the adapter for cell colours and attributes, which means the adapter surface grows in phase 4 (ADR 0004 rules still hold).
