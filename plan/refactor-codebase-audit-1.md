---
goal: Audit and upgrade the TryBit Terminal codebase (1.1.0 baseline) before adding features, covering dead code, hot-path allocations, the wezterm-term adapter, dependencies, binary size, and verification.
version: 1.0
date_created: 2026-12-21
last_updated: 2026-12-21
owner: TryBit Terminal maintainer
status: 'Completed'
tags: [refactor, audit, performance, dependencies, cleanup]
---

# Introduction

![Status: Completed](https://img.shields.io/badge/status-Completed-brightgreen)

This plan records the December 2026 whole-codebase audit of TryBit Terminal 1.1.0
(26,660 lines of Rust in 81 files, 478 locked packages, one vendored `winit`, and the pinned
`wezterm-term` rev `01821526971234923bc13a67bb3296556b56260f`) and turns the findings into
ordered, verifiable work before new features are added.

The audit found no default-level `clippy` warnings and no memory-safety defect in the small
`unsafe` surface, but it found these concrete problems:

- The active theme palette never reaches `wezterm-term`'s `TerminalConfiguration`. Color
  queries (`OSC 4`, `OSC 10`, `OSC 11`, `OSC 12`, `OSC 104`) are answered from WezTerm's
  default palette, and dynamic palette changes made by programs are never rendered.
- Every frame calls `Screen::lines_in_phys_range`, which clones every visible `Line` (cell
  storage included). The adapter also allocates a new cell grid and resolves every color on
  every frame.
- Upstream `Screen::with_phys_lines` has a slice-index bug when the `VecDeque` wraps, so it
  cannot be used as a drop-in borrowed accessor.
- The shell rebuilds an owned `FrameKey` on every frame, cloning `Theme`, `Stats`,
  `Sidebar`, `Config.profiles`, `Config.snippets`, tab titles and sidebar rows even on cursor
  blink or echo frames that the cache then skips.
- Seven unused UI string constants and one unused `tab_menu` method remain; `ssh_config` has
  three copies of directive parsing and two separate file walks.
- The release binary is at ratio 0.599 of upstream against a 0.60 cap, and it links image
  decoders (`image` default formats: jpeg, gif, webp, tiff, exr, qoi, avif/rav1e) and the
  `pest` tmux-control parser from `wezterm-term`, although no image renderer exists yet.
- `winit` is built with its default `wayland-csd-adwaita` feature, which TryBit never uses
  because its window is frameless (`.with_decorations(false)`).

Status: phases 1-5 are complete. TASK-001 to TASK-017 and TASK-019 to TASK-024 are done.
TASK-018 is deferred because `opt-level = "s"` met the 0.55 binary-size target (stripped
ratio 0.469), so vendoring `wezterm-term` is not needed now.

No product code is changed by this document; the tasks below are the implementation contract.

## 1. Requirements & Constraints

- **REQ-001**: Keep `wezterm-term` pinned at rev `01821526971234923bc13a67bb3296556b56260f`. All upstream type names stay inside `src/emulator/mod.rs` (ADR 0004); no upstream type may leak to the renderer, UI or app.
- **REQ-002**: Pass the active TryBit theme palette into the emulator configuration. `AdapterConfig::color_palette` returns the active palette, `Emulator::set_theme` updates the shared configuration and calls `Terminal::set_config`, `generation()` increments on each palette change, and cell rendering resolves through `Terminal::palette()` so `OSC 4/10/11/12/104` queries and dynamic changes use TryBit's colors.
- **REQ-003**: Remove every `Screen::lines_in_phys_range` call from the adapter's read paths and never clone a `Line` per frame. Do not call upstream `Screen::with_phys_lines` while its second-slice indexing bug exists at `term/src/screen.rs:931-949`.
- **REQ-004**: Remove per-frame clones and unbounded per-frame allocations in the shell frame cache and `App::draw`: no owned clones of `Config.profiles`, `Config.snippets`, `Theme`, `Stats`, `Sidebar`, tab titles or sidebar rows before the quiet-frame check; reuse the cell grids for the draw path.
- **REQ-005**: Remove confirmed dead code and duplicated helpers: the seven unused constants in `src/ui/strings.rs`, the unused `State::rename_open` in `src/ui/tab_menu.rs`, and the repeated directive parsing and `Include` walks in `src/ssh_config.rs`.
- **REQ-006**: Reduce release binary size risk without losing functionality: disable unused `winit` default features; gate `wezterm-term`'s image and tmux-control stack behind a default-off Cargo feature or upstream patch; keep the stripped release binary at or below 0.55 of upstream (16,105,443 bytes), and never above the 0.60 budget cap.
- **REQ-007**: Preserve all six performance budgets. Any change that touches rendering, input, the emulator adapter or scrollback policy is verified with `./scripts/bench.sh all` and recorded in `docs/perf/README.md`; a claim is allowed only with the machine, toolchain, rev and command line in the same table.
- **REQ-008**: Keep the build and test contract green: `cargo clippy --offline --workspace --all-targets --all-features -- -D warnings`, `cargo test --offline --all-features` (with `CARGO_BUILD_JOBS=2`), `cargo doc` with `RUSTDOCFLAGS="-D warnings"`, `./scripts/check-docs.sh`, `python3 scripts/notices.py --check`, and `cargo deny check` when installed.
- **REQ-009**: Keep documentation synchronized with the code: `docs/codemap.md`, `docs/modules/emulator.md`, `docs/modules/render.md`, `docs/perf/README.md`, and `scripts/ci.sh` comments.
- **SEC-001**: Add no new `unsafe` code. Audit the existing `unsafe` blocks in `src/pty/mod.rs`, `src/session/mod.rs`, `src/stats/mod.rs` and `src/app/latency.rs`; confine the pty writer thread to an owned, duplicated file descriptor so a raw descriptor integer cannot outlive its `MasterPty` or be reused by another open file while the thread still holds it.
- **SEC-002**: Secrets (keyring values, askpass environment, SSH passwords) must never be logged, printed, serialized or placed in panic messages. The palette and emulator changes must not add any logging path that can include them.
- **CON-001**: Do not add new third-party crates for this cleanup. Dependency additions are allowed only to replace a heavier existing stack, and require regenerated notices and a clean `cargo deny check`.
- **CON-002**: Keep Linux Wayland and X11 support and the latency probe's `wp_presentation` path. The vendored `winit` patch for `WindowExtWayland::wayland_surface` stays in `vendor/winit` until upstream accepts it.
- **CON-003**: Keep configuration backward compatibility: the intentionally ignored legacy keys `ui.sidebar_width` and legacy string form of `ui.sidebar` remain parseable until the next major config format change; do not delete them in this cleanup.
- **CON-004**: Except for the palette-contract fix, rendering output must not change: fixture tests and the golden image test (`tests/golden.rs`, `tests/golden/grid-80x24.png`) pass unchanged.
- **GUD-001**: Follow project conventions: colors come from theme tokens (no new color literals in Rust UI code), user-visible words live in `src/ui/strings.rs`, comments explain why rather than restating code.
- **GUD-002**: Prefer an upstream fix or patch proposal for `wezterm-term` and `winit`; local vendoring is governed by ADR 0001 (no more than three vendored crates; currently one, `vendor/winit`).
- **GUD-003**: Measure before and after each performance-sensitive task; do not merge a micro-optimization without a benchmark or a clear allocation reduction.
- **PAT-001**: Use `Screen::for_each_phys_line` as the safe borrowed traversal on the pinned revision, `Line::get_cell(col)` for single-cell lookup, and `Line::changed_since(seqno)` for any future dirty-row cache.
- **PAT-002**: Use a cheap frame fingerprint or revision counter as the shell frame-cache key, checked before any expensive UI work, with explicit invalidation on config, theme, sidebar, tab, profile and stats changes.
- **PAT-003**: Reuse row buffers in the emulator and compose path, and resolve palette-index colors through a small lookup table built once per palette snapshot; convert true-color cells only when needed.

## 2. Implementation Steps

### Implementation Phase 1

- GOAL-001: Remove dead code, remove duplicated parsing helpers, document the module map, and harden the pty descriptor lifetime.

| Task | Description | Completed | Date |
|------|-------------|-----------|------|
| TASK-001 | In `src/ui/strings.rs`, delete the seven constants with zero references: `SIDEBAR_NEW_PROFILE` (line 53), `SIDEBAR_SNIPPETS` (56), `SIDEBAR_SETTINGS` (57), `PROFILE_FORM_TYPE` (89), `PROFILE_TYPE_CUSTOM` (90), `PROFILE_TYPE_SSH` (91), `PROFILE_FORM_COMMAND` (92). A repository-wide search confirmed no references outside these definitions. Run `cargo test --offline --lib`. | Yes | 2026-12-21 |
| TASK-002 | In `src/ui/tab_menu.rs`, delete `State::rename_open` (lines 93-96). Its comment says tests use it, but no file in `src/` or `tests/` calls it (`rg -n rename_open src tests` returns only the definition). | Yes | 2026-12-21 |
| TASK-003 | Refactor `src/ssh_config.rs`: add one private directive helper such as `fn directive(line: &str) -> Option<(&str, &str)>` and use it in `parse` (line 66), `collect_aliases` (153), `collect_keys` (208) and `resolve` (315) where the same comment/whitespace/key-value split is repeated; merge `aliases_at` (146) and `explicit_keys` (201) into one `Include`-following traversal with one `seen` set that returns both aliases and explicit keys; replace per-line `key.to_lowercase()` allocations with `eq_ignore_ascii_case` comparisons. Keep `parse`, `hosts()`, `hosts_at()` and `Host` behavior and existing tests intact. | Yes | 2026-12-21 |
| TASK-004 | In `src/config/mod.rs::to_toml` (lines 907-1020), replace the 53 `out.push_str(&format!(...))` calls (first at line 913) with `write!`/`writeln!` through `std::fmt::Write` or direct `push_str`; the serialized bytes must be identical. Verify with existing config round-trip tests and a byte comparison of `Config::default().to_toml()` before and after. | Yes | 2026-12-21 |
| TASK-005 | Update `docs/codemap.md` with the missing module rows: `src/app/walkthrough.rs`, `src/clipboard.rs`, `src/keys.rs`, `src/ssh_config.rs`, `src/ui/context_menu.rs`, `src/ui/corners.rs`, `src/ui/controls/`, `src/ui/material/`, `src/ui/palette.rs`, `src/ui/profile_form/`, `src/ui/profile_menu.rs`, `src/ui/session_notice.rs`, `src/ui/settings.rs`, `src/ui/sidebar.rs`, `src/ui/snippet_form.rs`, `src/ui/snippet_list.rs`, `src/ui/snippet_palette.rs`, `src/ui/switcher.rs`, and `src/ui/tab_menu.rs` (already listed, keep). Fix `scripts/ci.sh` line 2, which cites a nonexistent `agents.md §P`, so it names the checks the script actually runs. Run `./scripts/check-docs.sh`. | Yes | 2026-12-21 |
| TASK-006 | Harden the pty raw descriptor lifetime in `src/pty/mod.rs`: duplicate the master fd with `libc::dup` into an `OwnedFd` (Unix only) during `Pty::spawn_with_env_in` (lines 180-245), keep it in an `Arc` shared by `Direct` (lines 34-40) and the writer thread closure (`write_loop`/`write_chunk`/`write_all_fd`, lines 320-385), and pass the borrowed descriptor instead of a bare `i32`; add a `stop: Arc<AtomicBool>` checked with a bounded poll timeout so `Pty::kill` ends a blocked writer thread. Keep the existing `// SAFETY:` rationale for each remaining `unsafe` call. Run `tests/session.rs` and `tests/programs.rs`. | Yes | 2026-12-21 |

### Implementation Phase 2

- GOAL-002: Fix the emulator palette contract and replace cloning screen reads with safe borrowed traversal; record the upstream `wezterm-term` findings.

| Task | Description | Completed | Date |
|------|-------------|-----------|------|
| TASK-007 | In `src/emulator/mod.rs`, change `AdapterConfig` (lines 70-84) to own `policy: Policy`, `palette: std::sync::RwLock<ColorPalette>` and `generation: AtomicUsize`. Implement `color_palette()` by cloning the read-guard palette (recover from poisoning with `unwrap_or_else(|p| p.into_inner())`) and `generation()` with an `Ordering::Relaxed` load. Add `config: Arc<AdapterConfig>` to `Emulator` (struct at lines 238-246); in `with_writer` (253-283), create the config with `ColorPalette::default()`, pass `Arc::clone(&config)` as `Arc<dyn TerminalConfiguration + Send + Sync>` to `Terminal::new`, and store the Arc. In `set_theme` (347-350), build `palette_from(theme)`, write it into `config.palette`, fetch-add 1 on the generation, and call `self.term.set_config(self.config.clone())`. Remove the stale duplicated palette field or make it strictly derived from the config; ensure `default_colours()` updates immediately after `set_theme`. | Yes | 2026-12-21 |
| TASK-008 | In `src/emulator/mod.rs`, make `visible_cells` (370-415) and `default_colours` (352-359) read a snapshot of `self.term.palette()` once per call instead of the private palette, so dynamic `OSC 4/10/11/12/104` overrides made by programs are rendered and reset by `OSC 104`. Add a small palette lookup table for the 256 indexed colors plus default foreground/background, and use it for `ColorAttribute::Default` and `ColorAttribute::PaletteIndex`; convert true-color attributes with `from_srgba` as before. Preserve reverse-video swapping and every `Cell` field. Add unit tests that write an `OSC 11` query and an `OSC 4` color change into the emulator's writer and check both the response and the resulting `Cell` colors; verify a theme switch changes the response and increments generation. | Yes | 2026-12-21 |
| TASK-009 | Replace every `screen.lines_in_phys_range(...)` in `src/emulator/mod.rs` (lines 335, 387, 422, 438, 479) with a private borrowed-range helper implemented on `Screen::for_each_phys_line` (for example `fn for_lines(screen: &Screen, start: usize, end: usize, mut f: impl FnMut(usize, &Line))`) that filters `idx >= start && idx < end`; use it in `hyperlink_at`, `visible_cells`, `visible_row_text`, `history_lines` and `visible_lines`. In `hyperlink_at`, replace the linear scan over `line.visible_cells()` with `line.get_cell(col)` and read `attrs().hyperlink()`. In `visible_row_text` and `visible_lines`, use `line.as_str().into_owned()` instead of collecting chars. Change `Session::text()` (`src/session/mod.rs:231-239`) to join `self.emulator.visible_lines()` with `\n` instead of building colored `Cell`s. Add a test that feeds enough lines to wrap the scrollback `VecDeque` (more than `physical_rows + scrollback`), scrolls the view, and checks `visible_cells`, `visible_row_text`, `visible_lines`, `history_lines` and `hyperlink_at` against expected output. | Yes | 2026-12-21 |
| TASK-010 | Document the upstream `wezterm-term` findings in `docs/modules/emulator.md`: `Screen::lines_in_phys_range` at upstream `term/src/screen.rs:901-908` clones every `Line`; `Screen::with_phys_lines` at `term/src/screen.rs:931-949` indexes its second slice with an un-rebased range (unlike `with_phys_lines_mut` at lines 951-972) and can panic or return wrong lines once the `VecDeque` wraps; `TerminalConfiguration::color_palette`/`generation`/`Terminal::set_config`/`Terminal::palette` define the palette contract (upstream `term/src/config.rs:198-224`, `term/src/terminalstate/mod.rs:677-705`, `term/src/terminalstate/performer.rs:946-1080`). State that TryBit uses `for_each_phys_line` and does not use `with_phys_lines`. | Yes | 2026-12-21 |

### Implementation Phase 3

- GOAL-003: Remove per-frame allocation and cloning from the shell frame cache, `App::draw`, the emulator cell path and the compose path.

| Task | Description | Completed | Date |
|------|-------------|-----------|------|
| TASK-011 | Add a generation counter to `Sampler` in `src/stats/mod.rs`: a `generation: u64` field on `Sampler` (struct at lines 33-43), incremented at the end of `refresh()` (lines 96-135), and `pub fn generation(&self) -> u64`. In `App::draw` (`src/app/mod.rs`), remove `let stats = self.sampler.current().clone()` (line 2619): pass `self.sampler.current()` by reference to `shell.run` (line 2659), capture the generation before the frame, and after `self.sampler.stats()` determine `stats_changed` by comparing the generation and the `Arc`/snapshot identity instead of cloning and comparing a full `Stats` value. Update the shell frame key input from the cloned `Stats` to the generation (see TASK-012). | Yes | 2026-12-21 |
| TASK-012 | In `src/ui/shell.rs`, remove the owned `FrameKey`/`FrameConfig` structs (lines 98-131) and the cloning key build (lines 271-306). Add a private `fn frame_hash(...) -> u64` that writes every previously compared input from borrowed data into a `std::collections::hash_map::DefaultHasher`: size, scale, theme tokens/name, tabs (title, active, pinned, custom), stats generation, progress, scroll, focus rect (f32 bits), rows (name, icon, color), profile name, every compared `Sidebar` field (visible, side, weights, pulse, names, last pointer/move bits, hidden, tile/rail rects), `can_copy`, snackbar message/state, logo, tab numbers, status bar, restore session, export dir, cursor style/blink, link key, status flags, status style, language, all profiles and all snippets (every field, f32 via `to_bits`). Store the last hash (and last size/scale) on `Shell`; replace the comparison at line 309 with `quiet && self.frame_hash == Some(hash)`, and have `invalidate()` clear it. Add unit tests that change each input category (theme, profile, snippet, sidebar visibility, stats generation, tab title, snackbar, config flag) and assert the hash changes. Keep the `quiet` check before any snippet-row work (lines 312+). | Yes | 2026-12-21 |
| TASK-013 | In `src/app/mod.rs`, remove `App::draw` per-frame clone/alloc work outside the shell cache: `focus_marker` (lines 285-303) calls `tab.panes().len()`, allocating a `Vec` for every single-pane tab; add `Tab::pane_count(&self) -> usize` in `src/mux/mod.rs` (recursive leaf count without allocation) and use it. Change `profile_of` (1560-1564) and `active_profile` (1568-1571) to return `Option<&str>` instead of cloning a `String` through `tab_profiles`; update every caller. Keep `tabs()` (371-388) and `rows` (2632-2641) functional; if their remaining per-frame title/row `String` clones are still measurable in `TRYBIT_SHELL_TIMING`, cache the tab list in `App` keyed by a tab-state revision, but do not add unverified complexity. | Yes | 2026-12-21 |
| TASK-014 | Add reusable emulator cell buffers: in `src/emulator/mod.rs`, add `pub fn fill_visible_cells(&self, out: &mut Vec<Vec<Cell>>)` that resizes/reuses the outer rows and each inner row in place (filling with the blank cell, reusing existing row capacity) and builds the palette lookup table once per call; keep `visible_cells()` as a wrapper that allocates a fresh `Vec` and calls it (existing tests and `grid_spike` keep working). Add `Session::fill_cells(&self, out: &mut Vec<Vec<Cell>>)` in `src/session/mod.rs` delegating to the emulator. Use TASK-009's borrowed traversal inside the fill function so no `Line` clone happens. Test that filling twice into the same buffer yields identical cells to `visible_cells()`, including after resize and theme change. | Yes | 2026-12-21 |
| TASK-015 | In `src/app/compose.rs`, add `compose_with_cursor_into(mux, grid, theme, shape, screen: &mut Vec<Vec<Cell>>, scratch: &mut Vec<Vec<Cell>>, view)` that fills the caller's screen buffer and reuses `scratch` rows for pane cells instead of allocating a new screen grid; for a single full-pane view it fills `screen` directly from the live view buffer; for split tabs it copies pane cells into `screen` as before. Keep the existing `compose` and `compose_with_cursor` wrappers (tests unchanged). In `App` (`src/app/mod.rs`), add `screen: Vec<Vec<Cell>>` and `pane_scratch: Vec<Vec<Cell>>` fields; use the into variant in `App::draw` (line 2653) with a compose closure that calls `Session::fill_cells` into `screen` for the single-pane fast path and into `scratch` for split panes; leave rare paths (`selection_text` line 688, `export` line 810, mouse-press at 2474) on the existing `compose()` wrappers unless a borrow change is trivial. Test that `compose_with_cursor_into` equals `compose_with_cursor` for single-pane, split and cursor-shape cases, and that reusing buffers does not leak old cells after shrinking. | Yes | 2026-12-21 |
| TASK-016 | Remove low-risk startup and UI micro-allocations: in `src/font.rs::families_in` (lines 134-143), use `sort_by_cached_key(|name| name.to_lowercase())` instead of lowercasing inside the comparator; in `src/render/atlas.rs::Chain::load` (lines 681-693), precompute the monospaced/family sort key per face once instead of cloning family names inside the comparator, and in `Chain::recent_face` (line 744) iterate a stack copy of `recent[..len]` instead of cloning the `Vec`; in `src/ui/settings.rs` search view (lines 567-596), avoid recomputing lowercased row labels on every frame by precomputing the lowercase search text once per config/query change or comparing with a case-insensitive substring check; in `src/ui/status_bar.rs::width` (lines 143-155), avoid cloning the `FontId` and text owned value per segment measurement if an egui borrowed layout API is available, otherwise document the small cost. | Yes | 2026-12-21 |

### Implementation Phase 4

- GOAL-004: Reduce dependency weight and release binary size while preserving the performance budgets.

| Task | Description | Completed | Date |
|------|-------------|-----------|------|
| TASK-017 | In `Cargo.toml` line 43, change `winit = "0.30.13"` to `winit = { version = "0.30.13", default-features = false, features = ["rwh_06", "x11", "wayland", "wayland-dlopen"] }` so the unused `wayland-csd-adwaita`/`sctk-adwaita` code is not compiled; the window is frameless and draws its own controls. Update the comment beside the dependency. Regenerate `Cargo.lock`, verify `cargo tree --offline -i sctk-adwaita` prints nothing, run the test suite, build the release binary, and manually check that the window starts, draws, resizes, moves and shows its menus on a Wayland session and on X11 (`WAYLAND_DISPLAY=`/X11 session). If the compositor requires a window-decoration path that this feature supplied, re-enable it and record the reason instead of keeping a broken window. | Yes: manual Wayland and X11 check passed (window opens, draws, moves, resizes, shows menus, starts a terminal) | 2026-12-21 |
| TASK-018 | Gate the unused image and tmux-control stack in `wezterm-term`: copy the pinned `term/` crate from wezterm rev `0182152...` into `vendor/wezterm-term/` (second vendored crate, within ADR 0001's limit), replace its `workspace = true` entries in `Cargo.toml` with explicit git dependencies on the same wezterm rev for the sibling crates (`termwiz`, `wezterm-bidi`, `wezterm-cell`, `wezterm-dynamic`, `wezterm-escape-parser`, `wezterm-surface`, `wezterm-input-types`, etc.), and add a `[patch."https://github.com/wezterm/wezterm"] wezterm-term = { path = "vendor/wezterm-term" }` entry. In the vendored crate, add a default-off `images` Cargo feature and disable `termwiz` default features (`image`, `tmux_cc`) and the `use_image` features of `termwiz`, `wezterm-cell`, `wezterm-escape-parser` and `wezterm-surface`; cfg-gate the image modules and references in `terminalstate/mod.rs`, `terminalstate/image.rs`, `terminalstate/sixel.rs`, `terminalstate/iterm.rs` and the image protocol arms in `terminalstate/performer.rs` behind `#[cfg(feature = "images")]`, keeping the non-image escape handling identical. Wire a matching `images` feature in the root `Cargo.toml` (default off; enable it in Phase 13 when the renderer exists). Verify `cargo tree --offline` no longer contains `rav1e`, `ravif`, `zune-jpeg`, `pest`, `pest_derive`, `image-webp`, `gif`, `tiff`, `exr`, `qoi` or `sha2` from this path, that `tests/fixtures.rs`, `tests/emulator`/`tests/session.rs` and the parser fixtures pass, and record the stripped binary size before and after. If the vendored copy grows beyond the two-file change or blocks a clean build, stop and record the blocker rather than keeping a broken patch. | Deferred: `opt-level = "s"` met the 0.55 binary-size target (ratio 0.469), so vendoring is not needed now | 2026-12-21 |
| TASK-019 | After TASK-017 and TASK-018, build the stripped release binary and compute the ratio against upstream's 29,282,624 bytes (recorded in `docs/perf/README.md`). If the ratio is above 0.55, run a size experiment by temporarily setting `opt-level = "s"` in the `[profile.release]` block (`Cargo.toml` lines 69-77), build, and run `./scripts/bench.sh all`; keep `opt-level = "s"` only if all six performance budgets still pass and parity limit is met, otherwise revert it and keep the measured best configuration. Record the chosen setting and the resulting bytes in `docs/perf/README.md`. | Yes | 2026-12-21 |
| TASK-020 | Regenerate dependency metadata after either TASK-017 or TASK-018 changes features, vendored crates or `Cargo.lock`: run `python3 scripts/notices.py` to rewrite `THIRD-PARTY-NOTICES.md`, confirm the vendored `wezterm-term` licence is included, run `python3 scripts/notices.py --check`, run `cargo deny check` if installed, and verify `THIRD-PARTY-NOTICES.md` has no stale entries for removed crates. If `notices.py` does not scan `vendor/wezterm-term` (it already handles `vendor/winit`), extend its source list and test it. | Yes | 2026-12-21 |

### Implementation Phase 5

- GOAL-005: Add regression tests, run the complete check and benchmark set, and finish the documentation and audit report.

| Task | Description | Completed | Date |
|------|-------------|-----------|------|
| TASK-021 | Add focused regression tests: (1) emulator palette tests for `OSC 11` background query before and after `set_theme`, `OSC 4` set/query and `OSC 104` reset, and `visible_cells`/`default_colours` reflecting the dynamic palette; (2) wrapped-scrollback tests for `visible_cells`, `visible_row_text`, `visible_lines`, `history_lines`, `hyperlink_at` (`tests/session.rs` or a new `tests/emulator.rs`); (3) buffer-reuse equivalence tests for `fill_visible_cells` and `compose_with_cursor_into` (`tests/compose.rs`); (4) shell frame-hash invalidation tests for theme, profiles, snippets, sidebar, stats generation, tabs, snackbar and config flags; (5) existing `ssh_config` and `config` round-trip tests. Use display-free tests only. | Yes | 2026-12-21 |
| TASK-022 | Run the full verification set from a clean state in this worktree: `CARGO_BUILD_JOBS=2 cargo test --offline --all-features`, `./scripts/ci.sh`, `cargo clippy --offline --workspace --all-targets --all-features -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --offline --workspace --no-deps`, `./scripts/check-docs.sh`, `python3 scripts/notices.py --check`, and `cargo deny check` if available. Fix every failure rather than suppressing it. | Yes | 2026-12-21 |
| TASK-023 | Run `CARGO_NET_OFFLINE=true BENCH_ALLOW_WINDOW=1 ./scripts/bench.sh all` (with `BENCH_ALLOW_WINDOW=1`) and compare the six metrics with the 1.1.0 record `docs/perf/runs/20261220T220026-all.txt`: stripped binary, idle RSS, full-scrollback RSS, cold start, 200 MB throughput, and private 60 Hz latency (drawn and presented). Require all budgets to pass; if latency parity misses, re-run once and report the actual session result honestly, as the 1.1.0 notes do. Add a dated "Post-1.1.0 cleanup measurements" section with the table, machine, rev and command line to `docs/perf/README.md` and save the raw run under `docs/perf/runs/`. | Yes | 2026-12-21 |
| TASK-024 | Update `docs/modules/render.md` with the buffer-reuse and palette-LUT changes, update `docs/modules/emulator.md` with the palette contract and upstream traversal notes, and finalize `docs/codemap.md`. Review the complete `git diff` for leftover debug output, new color literals, secret logging, dead code, and accidental changes; run `git status --short` and leave the tree ready for a review commit (do not commit or push without an owner request). Report any audit item not completed in the final summary. | Yes | 2026-12-21 |

## 3. Alternatives

- **ALT-001**: Keep the full `wezterm-term` image/tmux stack and rely only on `opt-level = "s"` and `panic = "abort"` to fit the 0.60 binary-size budget. Simpler and avoids a second vendored crate, but leaves unused decoders (jpeg, gif, webp, tiff, exr, qoi, avif/rav1e) and `pest` in every binary, adds build time and linked code, and gives up performance headroom. Not chosen.
- **ALT-002**: Fork the whole wezterm repository or publish a separate fork remote for the two upstream fixes. Gives upstream-style git dependencies but adds a remote fork to maintain and breaks the pinned-rev strategy in ADR 0001. Not chosen; a local vendored crate plus an upstream patch proposal is smaller.
- **ALT-003**: Implement the GPU damage model (re-upload only changed rows and rebuild vertex data only when rows change) now. ADR 0005 measured full-grid CPU cost at 0.59 ms for 300x100 on GL and says the damage model is a GPU-work/power issue, not an input-latency blocker. Deferred until after the measured allocation fixes show a remaining need.
- **ALT-004**: Replace `wezterm-term` with a custom emulator or a different crate. Contradicts the charter ("no new emulation work") and the adapter contract in ADR 0004. Not chosen.
- **ALT-005**: Collapse the full library surface to `pub(crate)` and move integration tests in-crate. Would let the compiler report unused internal items, but requires rewriting many integration tests and the measuring binaries; the dead-code items found by search are handled directly in TASK-001 and TASK-002. Not chosen.

## 4. Dependencies

- **DEP-001**: `wezterm-term` at rev `01821526971234923bc13a67bb3296556b56260f`; required upstream APIs: `Screen::for_each_phys_line`, `Line::get_cell`, `Line::changed_since`, `TerminalConfiguration::{color_palette, generation, scrollback_size}`, `Terminal::{set_config, palette, palette_mut}`, and upstream `term/src/screen.rs` for the `with_phys_lines` bug check.
- **DEP-002**: `winit` 0.30.13 and the two-file vendor patch `vendor/winit` adding `WindowExtWayland::wayland_surface` for the presentation-feedback latency probe; the patch remains required until the latency-rig design changes.
- **DEP-003**: Rust 1.100.1 / Cargo 1.100.1 offline toolchain and local registry cache; all cargo commands use `--offline` or `CARGO_NET_OFFLINE=true`.
- **DEP-004**: Existing verification tools: `scripts/ci.sh`, `scripts/check-docs.sh`, `scripts/notices.py`, `scripts/bench.sh`, `scripts/latency.sh`, optional `cargo-deny`, and the private `kwin_wayland` + `bwrap` latency rig for TASK-023.
- **DEP-005**: Phase 13 image work depends on re-enabling the `images` Cargo feature added in TASK-018; until then the emulator parses image escape sequences only as far as the non-image path allows, matching the current "no image renderer" contract.

## 5. Files

- **FILE-001**: `Cargo.toml` — dependency features for `winit` and the patched `wezterm-term`, optional `images` feature, release profile experiment.
- **FILE-002**: `Cargo.lock` — regenerated after feature/vendoring changes.
- **FILE-003**: `src/emulator/mod.rs` — shared palette config, terminal palette reads, borrowed screen traversal, reusable cell buffer.
- **FILE-004**: `src/session/mod.rs` — `text()` and `fill_cells()` changes, close/thread lifetime interaction.
- **FILE-005**: `src/pty/mod.rs` — owned duplicated pty descriptor and writer-thread stop handling.
- **FILE-006**: `src/app/mod.rs` — `draw` allocation cleanup, stats generation, active profile borrows, scratch screen buffers.
- **FILE-007**: `src/app/compose.rs` — `compose_with_cursor_into` and buffer reuse.
- **FILE-008**: `src/mux/mod.rs` — `Tab::pane_count` helper.
- **FILE-009**: `src/stats/mod.rs` — `Sampler` generation counter.
- **FILE-010**: `src/ui/shell.rs` — frame hash cache replacing owned `FrameKey` clones.
- **FILE-011**: `src/ui/strings.rs` — remove seven unused constants.
- **FILE-012**: `src/ui/tab_menu.rs` — remove unused `rename_open`.
- **FILE-013**: `src/ssh_config.rs` — shared directive parser and single `Include` walk.
- **FILE-014**: `src/config/mod.rs` — `to_toml` formatting cleanup.
- **FILE-015**: `src/font.rs`, `src/render/atlas.rs`, `src/ui/settings.rs`, `src/ui/status_bar.rs` — startup/search/measurement allocation cleanups.
- **FILE-016**: `vendor/wezterm-term/` and `vendor/wezterm-term/Cargo.toml` plus its `src/terminalstate/` files — image/tmux feature gating.
- **FILE-017**: `docs/codemap.md`, `docs/modules/emulator.md`, `docs/modules/render.md`, `docs/perf/README.md`, `scripts/ci.sh` — synchronized documentation.
- **FILE-018**: `tests/emulator.rs` (new), `tests/session.rs`, `tests/compose.rs`, `tests/config.rs`, plus emulator/shell unit tests — regression coverage.
- **FILE-019**: `THIRD-PARTY-NOTICES.md`, `scripts/notices.py` — regenerated notices and vendor scanning if needed.

## 6. Testing

- **TEST-001**: Palette contract test: `OSC 11` background query returns the active theme background, `OSC 4` set/query and `OSC 104` reset update both responses and rendered cells, and `Emulator::set_theme` increments generation and changes responses immediately.
- **TEST-002**: Wrapped scrollback test: feed more than `physical_rows + scrollback` lines, scroll the view, and verify `visible_cells`, `visible_row_text`, `visible_lines`, `history_lines` and `hyperlink_at` match expected values without panics or duplicate/skipped rows.
- **TEST-003**: Buffer reuse test: two fills into the same `Vec<Vec<Cell>>` and `compose_with_cursor_into` equal fresh `visible_cells`/`compose_with_cursor` output for single pane, split panes, cursor shapes, shrink and theme change.
- **TEST-004**: Shell frame hash test: changing each input category invalidates the cached frame; an unchanged quiet frame skips the rebuild; `invalidate()` forces a rebuild.
- **TEST-005**: Parser and config tests: existing `ssh_config` unit tests and `tests/config.rs` pass after the directive-helper refactor and `to_toml` rewrite.
- **TEST-006**: Dependency checks: `cargo tree --offline -i sctk-adwaita` is empty after TASK-017; image/tmux crates are absent from the default tree after TASK-018; `python3 scripts/notices.py --check` passes.
- **TEST-007**: Full checks: `CARGO_BUILD_JOBS=2 cargo test --offline --all-features`, `./scripts/ci.sh`, clippy with `-D warnings`, `cargo doc` with `RUSTDOCFLAGS="-D warnings"`, `./scripts/check-docs.sh`, and `cargo deny check` if installed.
- **TEST-008**: Manual desktop check (not covered by automated tests): launch the rebuilt release binary on Wayland and X11, confirm the frameless window opens, the title bar controls and menus work, a terminal starts, a theme switch works, and `OSC 11` background detection in a shell or terminal program matches the theme.
- **TEST-009**: Performance and size check: `./scripts/bench.sh all` produces a new recorded run; all six budgets pass; stripped binary ratio is at or below 0.55 and never above 0.60; `docs/perf/README.md` has the exact command, machine, rev and table.

## 7. Risks & Assumptions

- **RISK-001**: Passing the TryBit palette into upstream `TerminalConfiguration` changes responses to color queries and enables dynamic palette forks; incorrect handling could make programs pick unreadable colors. Mitigate with TEST-001 and manual TERM color checks; keep the old WezTerm default only as the pre-`set_theme` initial state.
- **RISK-002**: Vendoring `wezterm-term` adds a second vendored crate and must be updated on every upstream rev bump. Mitigate by keeping the patch minimal (feature gate plus Cargo manifest), documenting it in `docs/modules/emulator.md` and ADR 0001, and offering the change upstream.
- **RISK-003**: Feature-gating image code may break escape parsing or tests that expect image sequences to be consumed. Mitigate with fixture and emulator tests, a default-off `images` feature, and keeping non-image escape handling byte-identical.
- **RISK-004**: Disabling `winit`'s `wayland-csd-adwaita` could change window-decoration behavior on some compositors. Mitigate with a manual Wayland/X11 check (TEST-008) and by restoring the feature if needed.
- **RISK-005**: Perf changes in the cell/compose path could regress input latency or throughput. Mitigate by changing one layer at a time and running `bench.sh` after Phase 2 and Phase 3; fix or revert any metric that regresses by more than 10% or fails a budget.
- **RISK-006**: A frame-hash cache that omits an input field can freeze part of the UI until the next event. Mitigate by hashing every field from the current `FrameKey` (including all `Sidebar` fields), adding invalidation tests, and keeping `invalidate()` on every explicit font/theme/state change.
- **RISK-007**: Upstreaming the `with_phys_lines` fix and borrowed `Line` accessor may take time; the plan deliberately does not depend on it because the adapter uses `for_each_phys_line` instead.
- **ASSUMPTION-001**: The pinned `wezterm-term` rev stays `01821526971234923bc13a67bb3296556b56260f` for this cleanup; no upstream version bump is part of the work.
- **ASSUMPTION-002**: The 1.1.0 baseline measurements in `docs/perf/README.md` (`20261220T220026-all.txt`) remain the comparison point on the same machine and toolchain.
- **ASSUMPTION-003**: The owner still requires the 0.60 binary-size cap and accepts a tighter 0.55 internal target; if not, adjust REQ-006 before TASK-019.
- **ASSUMPTION-004**: Image rendering (kitty/sixel/iTerm) is not needed until Phase 13, so disabling decoders by default now loses no user-visible feature.
- **ASSUMPTION-005**: Linux Wayland and X11 remain the only supported platforms for this cleanup; the vendored `winit` non-Linux sources stay untouched and unbuilt.

## 8. Related Specifications / Further Reading

- `docs/decisions/0001-fork-strategy.md` — upstream pinning, local patches and vendoring limits.
- `docs/decisions/0004-emulator-adapter-surface.md` — the `src/emulator/` boundary.
- `docs/decisions/0005-ui-stack.md` — renderer measurements and the deferred damage model.
- `docs/decisions/0008-egui-for-the-shell.md` — one surface, one frame loop, shell frame cache history.
- `docs/decisions/0011-material-design-system.md` — color-role and UI conventions.
- `docs/modules/emulator.md`, `docs/modules/render.md`, `docs/modules/app.md`, `docs/modules/session.md` — module behavior and invariants.
- `docs/perf/README.md`, `docs/perf/input-latency-method.md`, `docs/perf/runs/20261220T220026-all.txt` — measurement contract and 1.1.0 record.
- `docs/specs/future-steps.md` — Phase 13 image work that depends on the `images` feature gate.
- Upstream `wezterm` rev `0182152` files: `term/src/config.rs:198-224`, `term/src/screen.rs:901-990`, `term/src/terminalstate/mod.rs:677-705`, `term/src/terminalstate/performer.rs:946-1080`, `term/Cargo.toml`.
