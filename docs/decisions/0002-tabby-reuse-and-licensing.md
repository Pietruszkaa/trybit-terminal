Summary: records which Tabby features v1 reimplements in Rust, which are dropped, and why no Tabby code or asset is copied.

# ADR 0002: what we take from Tabby

Status: accepted 2026-12-11. The owner approved the v1 feature set and moved plugins to the last, optional item after v1.
Date: 2026-12-11.
Licence check: Tabby's `LICENSE` is MIT, "Copyright (c) 2017 Tabby Developers" (read 2026-12-11). Tabby is TypeScript on Electron, with Angular in `tabby-core`, `tabby-terminal`, `tabby-ssh`, `tabby-local`, `tabby-serial`, `tabby-telnet`, `tabby-settings`, `tabby-plugin-manager`, `tabby-linkifier`, `tabby-web`.

## Is any Tabby code reused?

No.

- The code is TypeScript and Angular running on Electron. None of it links into a Rust binary, and a port is a rewrite with extra steps.
- Copying UI assets, icons or locale strings is legally allowed under MIT and would still be a mistake: it adds provenance questions to every file and gives us art that does not match our tokens.
- We copy behaviour, not expression: which features exist, what the shortcuts do, where the sidebar sits, what the settings screen offers. Product ideas are not licensed the way code is.

Obligation that follows: none for Tabby code. The MIT notice goes into `THIRD-PARTY-NOTICES.md` anyway, with a line saying we use no Tabby code but its product design informed ours. That is honest and cheap.

## Features reimplemented in Rust (v1)

| Tabby feature | Our form | Why it is in v1 |
|---|---|---|
| Connection manager with profiles | `src/profile/`: profile model with groups, inheritance and a searchable launcher | A terminal that cannot name a host is a console with a wide window |
| Sidebar | `src/ui/sidebar`: profiles and recent targets, collapsible | The launcher answers "what", the sidebar answers "where am I" |
| Tabs on any side, remembers tabs and panes | `src/mux/` plus a saved layout file | Losing the layout on restart is the most common complaint about terminals |
| Nested split panes | `src/mux/`: split tree, focus by direction, per-pane pty size | Already standard; WezTerm's own layout code is in the part we do not take |
| Settings screen | `src/ui/settings`: every key from the config, editable, with reset | The config file alone is fine for us, not for the owner's audience |
| Theming and colour schemes | `src/theme/` over the project-style token contract | The opinionated default lives here; live switching is a v1 condition |
| Command palette, tab switcher, activity marks | `src/ui/palette`, `src/mux/tabs` state | Keyboard-first is the difference between an app and a console |
| Encrypted secrets | `src/secrets/`: OS keyring only | Profiles hold hosts, so they need credentials; a keyring beats a second password |

## Features dropped from v1

| Tabby feature | Cost of dropping | Cost of adding later |
|---|---|---|
| Encrypted container with a master passphrase | Only the OS keyring path exists; a machine without a keyring has no secret store | Medium: an encrypted file with a passphrase, plus a migration from keyring entries |
| SSH agent forwarding, X11 forwarding, Pageant | System `ssh` handles what it is configured for; we do not surface per-host toggles in v1 | Low: `ssh -A`, `-X` options passed through our host policy |
| Zmodem file transfer | No in-session transfer; the system tools still work inside the terminal | Medium: protocol plus a transfer UI |
| Telnet and serial | Not in v1 | Medium for serial (device enumeration, line settings), low for telnet |
| Quake mode, global hotkey | Needs a desktop portal hotkey and window placement rules | Low to medium, mostly platform work |
| WinSCP, PuTTY integration, portable mode | Windows concerns, and Windows is after v1 | Low each |
| Tab completion on Windows, Clink | Windows only | Not planned |
| SFTP browser | A protocol client and an explorer view; it is a phase of its own | Medium to high. Planned as v1.1 |

## After v1, last and optional: plugins
The owner's answer (2026-12-11): plugins are the last feature after v1 and completely optional. Two reasons, both recorded. A plugin system lets users extend the terminal without waiting for us. And the best existing plugin sets are a source of feature ideas: we read what Tabby and WezTerm plugin authors built, then decide whether a feature belongs in the core.

Cost, stated plainly: an extension ABI (WASM or a helper process), a registry, versioning, a sandbox and a trust model. It is a project, not a phase. It stays out of v1, out of the phase table and out of the dependency budget until the owner opens it. When it opens, it gets its own ADR, and the first question is what a plugin may touch.

What it must not become: a way to keep alive a feature we decided not to build. A core feature is switched by the config (charter, feature switches); a plugin feature is somebody else's code.

## Features WezTerm already gives us, kept out of scope

Escape parsing, SGR and colour handling, alternate screen, wide and combining characters, scrollback with a size limit, bracketed paste, mouse and focus reporting, kitty keyboard protocol, sixel and iTerm2 images, OSC 8 hyperlinks, bidirectional text, terminfo. They arrive through `wezterm-term`; writing them again would be our bugs for their features.

## Consequence for the schedule

The v1 usability set is seven features, not twenty. The dropped list is a release note, not a backlog promise.
