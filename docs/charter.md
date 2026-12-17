Summary: the project charter for TryBit Terminal: mission, non-goals, assumptions, open questions with defaults, module map, risks and the phase table. Phase 0 needs the owner's approval before any code.

# TryBit Terminal: project charter

Status: approved by the owner on 2026-12-11, with two changes: plugins are the last optional item after v1, and every user-facing feature has an off switch. Updated for the V1 review on 2026-12-16: the tab bar is always shown, the logo has its own switch, and the remaining notices are phased in `docs/specs/future-steps.md`.

## Mission
A desktop terminal that keeps WezTerm's emulation core and adds the parts that make Tabby feel like an application: profiles with a real connection list, a sidebar, panels, a settings screen, themes that apply without a restart, and a layout that survives a reboot. Lighter and more opinionated than WezTerm, faster and more predictable than Tabby. One person maintains it, so every feature must pay for its own upkeep.

## Non-goals for v1
- Not a WezTerm replacement. Its Lua configuration, its multiplexer protocol and its SSH client internals do not come along. Its plugin surface does not either: a plugin system is the last, optional item after v1 (ADR 0002).
- Not an Electron-class application. No web view in the interface layer.
- No plugins in v1: no extension API and no scripting language. Plugins come last and stay optional.
- No Windows build. No mobile, no browser UI.
- No SFTP browser, no serial, no telnet, no Zmodem, no quake mode, no global hotkey.
- No telemetry, no accounts, no cloud sync.
- No new emulation work: the parser, the grid, images, bidi and input encoding are upstream's.
- No performance claim before the baseline is measured.

## Assumptions
1. `wezterm-term` builds from a pinned git rev as a dependency (evidence: an independent project resolved the same crate tree this way; our own build check is phase 2).
2. Its licence is MIT, which allows a closed or open derivative with a notices file.
3. `wezterm-term` gives us a full emulator and needs a `TerminalConfiguration` implementation (30 method declarations) plus a host for images and clipboard.
4. The owner tests on Linux with an Intel Arc B580, KDE Plasma Wayland, rustc 1.100.1.
5. The owner is the only maintainer and reviews every phase.
6. The legacy project's feature IDs are the scope vocabulary, not a backlog.
7. Input and IME can be verified by hand; automated key injection is not guaranteed on Wayland.

## Open questions, with proposed defaults

| # | Question | Default |
|---|---|---|
| 1 | Name and naming scheme | `trybit-terminal`, `~/.config/trybit/terminal/`, `TRYBIT_TERMINAL_`, `io.trybit.Terminal` (ADR 0003) |
| 2 | v1 platforms | Linux X11 + Wayland; macOS builds, Windows later |
| 3 | Fork, patch layer, or crate consumer | Crate consumer on a pinned rev, no fork. Emulator bugs are fixed in our tree and offered upstream (ADR 0001 and its 2026-12-11 revision) |
| 4 | How much WezTerm Lua survives | None. TOML only. No compatibility layer, ever |
| 5 | Tabby features in v1 | Profiles, sidebar, tabs/splits with restore, settings UI, themes, palette and switcher, keyring secrets (ADR 0002) |
| 6 | Numbers behind "lightweight" | Ratios against the measured baseline: binary ≤ 0.60, idle RSS ≤ 0.70, start ≤ 1.00, input-to-photon p95 ≤ 1.00 of upstream at the same display rate and ≤ 2 frames, throughput ≥ 1.00 |
| 7 | GPU API | `wgpu`, provisional until the phase 3 spike; `glutin` + `glow` is the alternative |
| 8 | Text stack | `swash` + `fontdb`; ligatures after v1 |
| 9 | Repository location | the harness project folder `~/.config/freebuff-desktop/local-projects/d5677f10-0eba-4187-b9a4-b9c3937e3744`; the legacy tree stays untouched at `~/Projekty/TryBitTerminal` |
| 10 | Forge | GitHub `Pietruszkaa/trybit-terminal`, private until the first release |
| 11 | Autonomy | level 2, report after each phase |
| 12 | First-run look | opinionated default theme, one-key swap to `light`, changeable later |
| 13 | Voice for prose | neutral technical register; a Polish sample can become the voice sample later |
| 14 | Window shell | stylised title bar carrying the tabs; one slim right sidebar for profiles, snippets and the settings entry, toggled by a key, with settings sliding over it (`docs/ui-brief.md`) |
| 15 | Upstream stance | consume a pinned `main`; fix consumed-crate bugs locally and offer patches upstream; up to three vendored crates at a time |
| 16 | Feature switches | every user-facing feature has one config key that turns it off, default on, with a test in both states |
| 17 | Plugins | the last feature after v1, completely optional; the best plugin sets are a source of feature ideas (ADR 0002) |

## Interface brief
The owner's brief is in `docs/ui-brief.md`. In one line: a stylised title bar that carries the tabs, and one slim right sidebar that holds profiles (mostly SSH), snippets above the settings entry, and a settings panel that slides out over the sidebar and closes on any click outside it or on Escape. The sidebar toggles with a key. A snippet types its text into the active terminal, and a held modifier also presses Enter. There is no second panel and no settings tab.

## Feature switches
Every user-facing feature has one config key that turns it off. The default is on, except where a row says otherwise. Off means off: no work in the background, no memory set aside, no key bound. Each switch gets a test in both states, and the settings screen shows the same key, so the file and the interface cannot disagree. A feature with no switch is not finished.

The V1 review on 2026-12-16 made two exceptions explicit. The tab bar is always shown and has no off key; the logo inside it has the `ui.logo` switch. Phase 11 made Language a real selector driven by the validated `language` key; English is the only language until translations arrive after the first release.

## Module map

| Module | Responsibility (one sentence) |
|---|---|
| `src/main.rs` | Arguments, config load, window start. Nothing else. |
| `src/app/` | The event loop and the wiring of window, sessions, panels and persistence. |
| `src/emulator/` | The only place that touches `wezterm-term`: builds the terminal, implements its configuration trait, exposes screen lines and input encoding. |
| `src/session/` | One terminal: a pty, an emulator, a write queue and the state a pane needs to live. |
| `src/pty/` | Spawning, resizing, reading and writing a child on `portable-pty`, including a bounded write queue. |
| `src/session_store/` | The session file: tabs, splits, names, pins, profiles, working directories and scrollback, validated and restored. |
| `src/mux/` | Tabs, names, pins, the split tree, focus, close guards and restore. Pure data. Zoom is not built yet. |
| `src/render/` | GPU surface, glyph atlas, cell quads, cursor, selection and window chrome. |
| `src/ui/` | Sidebar, command palette, tab switcher, settings screen, launcher, toasts and dialogs on `egui`. |
| `src/config/` | The TOML schema, defaults, validation, first-run file and live reload. |
| `src/theme/` | The token contract, the eight project-style themes, the opinionated default and live switching. |
| `src/profile/` | Profile model, group inheritance, SSH config import, launcher search, saved recents. |
| `src/ssh/` | A system `ssh` child, host key policy, jump hosts and the errors a user can act on. |
| `src/secrets/` | Keyring wrapper. Secret types never print, never log, never serialize. |
| `src/platform/` | Notifications, single-instance handoff, desktop integration, per-OS calls. |
| `src/diag/` | Logging with levels and rotation, startup diagnostics, no terminal content by default. |

## Risks

| Risk | Severity | Mitigation | Trigger to act |
|---|---|---|---|
| Upstream API churn on the pinned rev | high | All contact behind `src/emulator/`; a bump is a phase item with tests | Adapter edits spread outside `src/emulator/` |
| The `TerminalConfiguration` surface is larger than it looks | medium | Implement it in one file with tests; read the trait before designing around it | More than 3 days on the trait in phase 2 |
| UI stack choice wrong (wgpu vs glow) | medium | Phase 3 spike with frame and latency numbers, ADR 0005 after | Frame budget missed by more than 20% |
| Two drawing paths (grid and egui) fight over one surface | medium | One surface, one frame loop, grid drawn first, panels after | Flicker, wrong z-order, or two swapchains |
| Wayland input and IME cannot be tested automatically | medium | Manual check each UI phase, X11 as a second target | A key path only tested by unit test for two phases |
| Profiles and SSH grow into a whole product | high | ADR 0002 caps v1 at seven usability features | A new profile field without a user story |
| Secrets leak through logs or panics | high | One module owns secrets; redaction tests; review item | Any secret in a log line |
| Binary or memory target missed | medium | Measured in phase 1, checked every phase that touches the core | Ratio above target twice in a row |
| Licence obligation missed (OFL font, Unicode tables) | medium | `THIRD-PARTY-NOTICES.md` generated in phase 1 and on every dependency change | A new bundled asset without a licence entry |
| Scope creep from the legacy inventory | high | The inventory is evidence; every v1 item needs a line in the charter | A feature with no charter row |

## Fork and licence decisions
Recorded in full in `docs/decisions/0001-fork-strategy.md` and `0002-tabby-reuse-and-licensing.md`.

- WezTerm: MIT, copyright 2018-present Wez Furlong. We modify nothing and ship a notices file. Bundled fonts are OFL 1.1 and we ship none of them. `wezterm-bidi` adds a Unicode-DFS-2016 notice.
- Tabby: MIT, copyright 2017 Tabby Developers. No code, asset or string is copied; its product design informs ours.
- Strategy: a workspace that consumes `wezterm-term` and friends from a pinned rev, with our own UI, pty plumbing, config, themes and profiles. A vendored patch is the fallback, and only with an ADR.

## Phase plan
One goal per phase, one session, one readable commit, verification from `agents.md` §8.

| # | Phase | Goal | Completion criteria |
|---|---|---|---|
| 0 | Charter | Decisions written and approved before code | Owner approves this charter and ADRs 0001-0003; licences recorded with obligations; no product code exists |
| 1 | Baseline and budgets | A measured reference point, so later claims mean something | Upstream built at a recorded rev on the named machine; six metrics in `docs/perf/README.md` with commands; budgets frozen; `scripts/bench.sh`, `ci.sh`, `check-docs.sh` exist and run; no product code |
| 2 | Walking skeleton | Prove the pinned emulator works inside our tree | One binary feeds six VT fixtures through `src/emulator/` and prints the final screen; `cargo tree` count and clean build time recorded; ADR 0004 on the adapter surface accepted |
| 3 | Renderer spike | Decide the UI stack with numbers, not taste | A window shows an 80x24 grid from the emulator with one font; frame time and input-to-photon recorded; ADR 0005 (wgpu or glow) accepted; budget from phase 1 held for these two metrics |
| 4 | Local sessions | A usable terminal: pty, tabs, splits, resize | `vim`, `htop`, `less` and `tmux` behave; each pane has its own pty size; split/tab/focus/resize/close-guard tests pass; latency budget still holds |
| 5 | Config and theme | The opinionated look, escapable in one step | Default committed file reproduces the window exactly; first-run swap to `light` in one action; theme change without restart; no hex outside the tokens file; every default overridable |
| 6 | App shell | The application feel: title bar with the tabs, right sidebar, palette, switcher, settings slide-out | Every action reachable from the keyboard and the palette; focus always visible; the settings panel edits every config key and closes on a click in the grid; no user-facing string inside a widget |
| 7 | Profiles and SSH | Named hosts with credentials that stay secret | Two profiles with different hosts, fonts and themes open from the launcher in two keystrokes; SSH through the system `ssh`; a changed host key is refused; no secret in config, log or panic message |
| 8 | Hardening and package | A build we can hand to someone else | Budgets met and reported; `cargo deny` clean; notices file complete; desktop entry and man page installed from the package; release notes state what is missing |
| 8b | V1 review pass | Finish the small owner notices and correct the docs for V1 | Small UI, config and popup tweaks applied, empty Vault page removed, status memory percent only, wider profile-name range, export notice added, shared snippet keys checked, README written, docs updated, planning files and duplicate assets removed from git history |
| 9 | Tabs and session restore | Close the largest V1 gap and finish tab workflow | Tabs, splits, active tab and scrollback restore between sessions; drag reorder; right-click rename, pin and duplicate |
| 10 | Terminal and snippet workflow | Finish the daily terminal interactions | Snippet groups launched by one chord; system export directory chooser; SSH config import overhaul; cursor shapes and blinking; optional link-open key; command profiles retired after migration |
| 11 | Shell polish and startup | Make the shell faster to read and quicker to appear | Stylized lists and buttons; one slim sidebar rail; more profile icons; circular colour picker and slider controls; onboarding; first frame shows the main shell before deferred work; real language support |
| 12 | Custom themes and app icon (after V1) | Let users shape and brand their own theme | Theme editor for colours, rounding, borders, grid background and logo colours; app icon follows the active theme |
| 13 | Images and detached windows (after V1) | Finish the long-term window and drawing features | Image protocol host and renderer; detach tabs, splits or grids into separate windows with saved state |
| 14 | Docker manager (after V1) | Manage containers from the terminal window | Container list, lifecycle actions, logs and shell attach through system Docker |
| 15 | Windows build (after V1) | Make the terminal available on Windows | Windowing, rendering, pty, keyring and packaging work on Windows while Linux stays primary |

Each phase ends with a report and a stop. Scope changes need approval before the next phase starts. The detailed TODO list for Phases 9 to 15 is in `docs/specs/future-steps.md`.
