Summary: compares a full WezTerm fork, a downstream patch layer and a workspace on `wezterm-term`, and chooses the workspace on a pinned git rev.

# ADR 0001: what of WezTerm we take

Status: accepted 2026-12-11. The owner confirmed the crate-consumer base, refused a fork, and set a vendoring budget of three crates.
Date: 2026-12-11.
Measured against: `wezterm/wezterm` at `01821526971234923bc13a67bb3296556b56260f` (2026-12-10), MIT.

## Facts the decision needs

Rust lines in the upstream tree, from the checkout above: 401,748 total, minus `deps/`.

| Part | Lines | What it is |
|---|---|---|
| `wezterm-gui` | 178,066 | window, renderer, tab bar, key assignment, Lua event wiring |
| `window` | 23,100 | own windowing layer over X11, Wayland, Cocoa, Win32 |
| `mux` | 11,757 | tabs, panes, domains, server protocol |
| `wezterm-escape-parser` | 10,917 | escape parsing |
| `term` | 10,469 | the emulator model, input encoding, images |
| `termwiz` | 10,377 | second emulator and terminal utilities |
| `wezterm-font` | 10,267 | font discovery, shaping, rasterising |
| `config` | 9,833 | Lua configuration, colour schemes, key tables |
| `wezterm-surface` | 5,242 | lines, cells, sequences |
| `lua-api-crates` | 4,362 | 15 Lua binding crates |
| `wezterm-cell` | 1,913 | cell and attribute types |

Published on crates.io (checked 2026-12-11): `termwiz` 0.23.3, `vtparse` 0.7.0, `portable-pty` 0.9.0, `wezterm-ssh` 0.4.0 (2022). Not published: `wezterm-term`, `wezterm-gui`, `wezterm-font`, `wezterm-surface`, `wezterm-cell`, `wezterm-escape-parser`, `config`, `mux`. Upstream says why: the emulation API has no stability guarantee (issue #2799, comment by wez on 2024-01-27).

Dependency facts from the manifests:

- `wezterm-term` needs 18 external crates, among them `image`, `terminfo`, `lru`, `url`, `serde`, plus 6 upstream crates (`termwiz`, `wezterm-cell`, `wezterm-surface`, `wezterm-escape-parser`, `wezterm-bidi`, `wezterm-dynamic`). It does not need `config`, `mux`, `gui` or Lua.
- `mux` depends on `config`; `config` depends on `mlua` with a vendored Lua 5.4.
- `wezterm-gui` depends on `config`, `mux`, `mux-lua`, `mlua`, `wezterm-ssh`, `wezterm-client`, `window`, `wezterm-font`, `wezterm-term`.

## Option A: full fork

Copy the repository, delete what we do not want, ship our own binary.

- Build simplicity: high. One workspace, everything builds as upstream builds it.
- Upstream tracking: bad. Every release is a manual merge of a 400k-line tree whose main branch moves daily. Our diffs sit inside files upstream also edits.
- Review burden: bad. We review upstream commits that touch our patched areas, and we cannot tell a conflict from a behaviour change without reading it.
- Trimming: only by editing code we did not write. `wezterm-gui` is the interface we want to replace, and it is 44% of the tree. Removing Lua means cutting `config` out of `mux` and `gui`, which is a refactor of both.
- Binary size: still large. The GUI, Lua, `wezterm-ssh` with libssh2, and four bundled fonts are linked in unless each is cut and kept compiling.
- Verdict: rejected. The work is in the part we are replacing.

## Option B: thin downstream layer that patches and vendors crates

Keep upstream's crates, add a patch series, rebuild upstream's binary with our changes.

- Build simplicity: medium. A `[patch]` section or a vendored directory, plus a patch series applied at build time.
- Upstream tracking: better than A, because our changes are a list of diffs rather than a tree. Still manual: each rev bump re-applies the series.
- Review burden: medium, and it grows with each patch.
- Trimming: limited to Cargo features (`vendored-fonts`, `wayland`) unless we patch `gui` internals. Feature flags cannot remove the Lua config, because it is threaded through `gui` and `mux` code rather than gated.
- Binary size: as upstream, minus the fonts.
- Verdict: rejected for v1. It only pays off if we keep `wezterm-gui`, and the product we want is a different interface.

## Option C: workspace that consumes the emulator and replaces the UI

Our repository; `wezterm-term` as a git dependency on a pinned rev; our own UI, pty plumbing, config, theming and profiles.

- Build simplicity: high. One dependency line with a rev; cargo resolves the upstream workspace-internal path dependencies (confirmed by an independent spike on `fe3006aef`, 2026-08-12). We cannot publish our binary's crates to crates.io while a git dependency is in the tree. We do not plan to.
- Upstream tracking: good. A bump is one rev in one file, then we read the compile errors. All contact with their API is in `src/emulator/`.
- Review burden: small. We review diffs in the crates we use: `term`, `surface`, `escape-parser`, `cell`, `termwiz`, `bidi`, `dynamic`.
- Trimming: nearly all of it is possible. We use about 40k of 402k upstream lines, and none of the GUI, mux, Lua, font stack or SSH client.
- Binary size: no GUI, no Lua, no bundled fonts, no libssh2. We still pay for image decoding and a terminfo database, both required by `wezterm-term` features for sixel and iTerm2 images.
- What we owe: an implementation of `TerminalConfiguration` (30 method declarations) and a host type for images and clipboard; our own scrollback policy, hyperlink table, image limits, selection, search and rendering.
- Cost accepted: no semver. A rev bump can break our adapter, and we fix it. Upstream bug fixes reach us only when we bump.
- Verdict: chosen.

## What is load-bearing and expensive to remove

| Part | Why it is expensive |
|---|---|
| Lua config (`config` + `lua-api-crates` + `mlua`) | The config is not a module that can be unplugged: `mux` and `gui` call it. Cutting it touches both, and cutting it while keeping `gui` is the costliest single change in the tree. |
| `wezterm-gui` | 178k lines that mix rendering, window chrome, tab UI, key assignment and Lua events. There is no seam to take half of it. |
| `window` | Their own windowing layer, replacing winit. Keeping it means adopting their input abstraction; removing it means writing the window layer anyway, in a design that expects theirs. |
| `mux` | Tabs and panes live here, but it depends on `config`, so it drags the Lua VM. |
| `wezterm-font` | Shaping and rasterising are genuinely hard, but the crate is unpublished and pulls native font libraries. Our alternative is pure Rust (`swash` + `fontdb`). |

## What is cheap to cut

`wezterm-mux-server`, `wezterm-mux-server-impl`, `wezterm-client`, `wezterm-uds`, `codec`, `wezterm-toast-notification`, `wezterm-open-url`, `frecency`, `ratelim`, `tabout`, `procinfo`, `env-bootstrap`, `wezterm-ssh`, the GUI, the Lua crates, the bundled fonts, the serial and telnet tabs. None of them is a dependency of `wezterm-term`.

## Licence obligations

- WezTerm is MIT. We must keep the copyright line and the permission text in copies and substantial portions of the software, which for a binary means a notices file. MIT allows modification and redistribution, needs no source disclosure and has no copyleft.
- `wezterm-bidi` is "MIT AND Unicode-DFS-2016" and comes with `wezterm-term`, so the Unicode licence text must be in the notices file.
- WezTerm's bundled fonts are OFL 1.1. We inherit nothing from them because we ship no WezTerm font binary. Any font we bundle needs its own OFL notice.
- Per-crate manifests are inconsistent: 18 of 46 `Cargo.toml` files declare a licence, the rest rely on the repository `LICENSE.md`. The repository file is the authority and it is MIT.

## Rules that follow

1. The pinned rev is a build input. It is recorded in `Cargo.toml`, in `docs/perf/README.md` and in every performance report.
2. All use of upstream types stays behind `src/emulator/`. No other module names a `wezterm_*` type.
3. A rev bump is its own phase item, with the full command set from `agents.md` and a note of what changed.
4. If we ever need to modify upstream code, we vendor the six crates into `vendor/` and keep the same adapter seam. We do not carry a patch series silently.

## Known advisory: `lru` 0.16.4 (RUSTSEC-2026-0253)

Checked 2026-12-21 against the pinned rev and `Cargo.lock`.

- **Advisory:** unsound, not a remote vulnerability. In `lru` 0.16.4, `LruCache::pop()`
  drops the key before it detaches the node. If that key's `Drop` panics while unwinding,
  the node stays in the list and a later eviction can write to freed memory. It needs
  unwinding panics, `catch_unwind`, and a key type whose `Drop` can panic.
- **Reachability in TryBit: not reachable.** TryBit has no direct `lru` dependency. The
  only path is `wezterm-term`, which holds one cache, `image_cache:
  LruCache<[u8; 32], Arc<ImageData>>` (`term/src/terminalstate/mod.rs`), and only calls
  `get` and `put` on it (`term/src/terminalstate/image.rs`). It never calls `pop`,
  `pop_entry`, `pop_lru` or `pop_mru`. The key `[u8; 32]` is a copy type with no `Drop`,
  and `put` detaches a node before returning the replaced entry. The release profile also
  sets `panic = "abort"`, so there is no unwinding, and neither TryBit nor `wezterm-term`
  calls `catch_unwind`.
- **Plan when `wezterm-term` is vendored (TASK-018):** in the vendored
  `vendor/wezterm-term/Cargo.toml`, replace `lru.workspace = true` with
  `lru = "0.18.2"` (or the newest 0.18 release). The `LruCache::new`, `get` and `put`
  calls it uses are unchanged. Regenerate `Cargo.lock`, confirm `cargo tree --offline -i
  lru` shows 0.18.2 and `cargo audit --no-fetch` no longer lists RUSTSEC-2026-0253, and
  run the image parsing tests. If a rev bump moves `wezterm-term`'s own `lru` line first,
  keep the bump and only carry this change while the lock still resolves 0.16.4. Until
  then, keep the "no `pop` on the image cache" condition in the release security check.

## Known unmaintained crates: `adler`, `paste` and `ttf-parser`

Checked 2026-12-21 with `cargo audit --no-fetch` and `cargo tree --offline --locked -i`
against the pinned rev and `Cargo.lock`. All three are unmaintained warnings, not known
vulnerabilities, and none has a fixed upgrade.

- **`adler` 1.0.2 (RUSTSEC-2025-0056): runtime crate, not reachable in TryBit today.**
  The only path is `wezterm-term` -> `miniz_oxide` 0.7.4 -> `adler`. `miniz_oxide` is
  called in one place, `term/src/terminalstate/kitty.rs`, to inflate zlib Kitty
  graphics payloads. `TerminalConfiguration::enable_kitty_graphics()` defaults to
  `false`, and TryBit's `AdapterConfig` does not override it, so the Kitty path
  returns early before decompression. Keep Kitty graphics off, or check this path
  again, if image support is enabled. When `wezterm-term` is vendored (TASK-018), move
  to a newer `miniz_oxide` that uses `adler2` if its API still fits.
- **`paste` 1.0.15 (RUSTSEC-2024-0436): build-time only.** It is a proc-macro used by
  `rav1e` when `ravif` and `image` (with the `avif` feature) compile. Proc-macro code
  runs only at build time and is not linked into the app. No runtime mitigation is
  needed; the warning clears when `image` or `rav1e` moves to a maintained
  replacement such as `pastey`.
- **`ttf-parser` 0.25.1 (RUSTSEC-2026-0192): reachable at runtime.** The path is
  `egui` -> `epaint` -> `ab_glyph` -> `owned_ttf_parser` -> `ttf-parser`. It parses
  fonts for the egui shell at runtime; the terminal grid uses `swash` instead. Today
  the only font bytes are bundled and fixed in the binary: `src/font.rs::database()`
  loads the bundled LiterationMono face, and the shell gives egui the bundled Roboto
  and terminal faces. Keep system font loading off until this is rechecked. When
  `egui` or `ab_glyph` moves to a maintained font parser such as `skrifa`, take that
  update at the next rev or dependency bump.

## Revision 2026-12-11: the owner's intent, and what "fix the biggest issues" means

The owner said: WezTerm is the base because it is Rust, a fork was never the idea, and the stale release leaves room to update things, read the issues and fix the biggest ones.

Facts checked on 2026-12-11 against `wezterm/wezterm` (the repository moved from `wez/wezterm`):

- Last tagged release `20240203-110809-5046fc22`, published 2024-02-03. That is 2 years and 10 months, so the owner is right about the age.
- `main` head is `018215269712` from 2026-12-10, **1009 commits ahead** of that release. We pin `main`, so the age of the release never reaches us.
- 1561 open issues. The most-wanted are UI features: quake or visor hotkey (#1751, 265 reactions), tmux control mode (#336), tab drag-reorder (#549), cursor trail (#7387), switchable pane layouts (#3516), popup windows (#270), menu bar and command palette (#1485). Those sit in the `wezterm-gui` layer that this ADR replaces, so they are other people's roadmap, not our bug list.

So the decision does not change, and the owner's three intentions fit inside it:

1. **Rust base:** yes. `wezterm-term` and its neighbours are the emulator, in Rust, from a pinned rev.
2. **No fork:** yes. Option C is a consumer of crates, not a copy of the tree.
3. **Fix the biggest issues:** split by where the bug lives.
   - *In a crate we consume* (parser, grid, images, bidi, input encoding): we fix it in our tree, add a regression test, and offer the patch upstream. This is the only class we can fix without carrying the GUI.
   - *In the GUI, mux or Lua config:* not ours. We do not ship that code. Several of those requests we answer by design: the command palette, the saved layout, the settings screen.
   - *Staleness:* nothing is inherited from the 2024 release. Our own manifests pull current crate versions, and our compiler is 1.100.1.

Cost of fixing upstream code, stated plainly: a local patch needs a vendored crate, so a rev bump becomes a rebase of that patch instead of a version edit. The budget that keeps this honest:

- Up to three vendored crates at a time (the owner's answer, 2026-12-11), and only for a bug a user can hit in our app. Above three, a rev bump costs more than the fixes are worth, and the case goes back to the owner.
- Every patch gets a row in `docs/upstream-patches.md`: what it fixes, the upstream issue number, the test that covers it, and the condition that lets us drop it.
- A patch with no upstream issue and no test is deleted at the next rev bump.
- We send the patch upstream when it applies to `main`; if upstream takes it, we drop the vendor at the next bump.
