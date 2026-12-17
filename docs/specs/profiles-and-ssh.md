Summary: phase 7 adds per-profile theme and font overrides, a ranked launcher over the profiles, the system `ssh` host key policy, and passwords kept in the system keyring behind an askpass helper.

# Profiles and SSH (phase 7)

## Goal

Named hosts with credentials that stay secret: two profiles with different hosts,
fonts and themes open from the launcher in two keystrokes; SSH runs through the
system `ssh`; a changed host key is refused; no secret appears in the config, a
log or a panic message.

## The profile model

A profile is one entry of `[profiles]` in the config file:

| Field | Meaning |
|---|---|
| `name` | the table key; two profiles never share it |
| `command` | the program and arguments of a custom profile |
| `ssh` | the host, user, port, hops, key file and password entry of an SSH profile |
| `icon`, `colour` | the tile on the sidebar rail |
| `theme`, `font_family`, `font_size`, `font_weight`, `font_bold_family`, `font_bold_weight` | look overrides; a missing or empty value inherits the global setting |

An SSH `password` field holds the **name of a system keyring entry**, never the
password itself. The profile form's masked password field writes the value to the
keyring and stores only that entry name in the config.

A profile is either a `command` or an `ssh` table; a profile that names neither or
both is refused when the file is read. New profiles are SSH; the profile form has no
Command choice. An older command profile still loads and starts, and editing it shows
its command with a `Convert to snippet` button that turns the command into a global
snippet and removes the profile. A font size must be 6 to 48 and a weight 100 to 900,
the same limits as the global font settings. In the profile popup, theme, font family
and font size are dropdown lists with `Use global` as the inheriting first entry. The
icon picker offers the curated Lucide set (22 icons, including key, shield, wifi,
monitor, laptop, rocket and mail), and the tile colour is chosen on a circular
hue/saturation wheel with a brightness slider; the file still stores `#rrggbb`.

## The look

`profile::Look` resolves the global `Config` with the focused tab's profile
overrides. The window applies the resolved look as one picture: theme, font family,
size, weight and bold face, plus the renderer background and every session's theme.
When a tab without an override is focused, or the profile is deleted, the global
look returns without a restart.

Limits:

- One glyph atlas serves the window, so the focused tab's profile supplies the
  font and theme for the whole window. Two profiles in two tabs show different
  looks when each tab has the keyboard, not inside one split.
- A profile theme that cannot be loaded logs a `profile:` line and falls back to
  the global theme. A profile font that cannot be built keeps the previous font.
- A custom theme file named by a profile is watched like the global theme file.
- The settings panel still edits and shows the global config values.
- Overrides are set in the profile popup (theme, font family, font size) and in
  the file (also weights and the bold family). Scrollback, environment, startup
  command and snippets are not part of this phase.

## The launcher

`Ctrl+Shift+P` opens the command palette over every window action, including
`Open profile: <name>` rows. Search is a case-insensitive subsequence over the
whole query; a word start scores higher and adjacent letters score higher still.
The matching rows are sorted by score, stably, so `Open profile` stays above
`Edit profile` and `Delete profile` for the same profile. Typing two letters of a
profile's name puts its open row on top; Enter opens it as a tab. Opened profiles are
remembered in `ui.recent_profiles`, newest first, and those rows receive a small rank
bonus while a query is typed so recent profiles sit ahead of other matching profiles.

## SSH

The system `ssh` runs on a pty. `Ssh::start` in `src/config` builds the argument
list, never a shell string; `src/ssh/` holds host key recognition and the askpass
environment:

- `-o StrictHostKeyChecking=ask` pins the host key policy: a new host asks in the
  terminal, and a changed host key is refused by `ssh` itself.
- `-i <key>` when the profile names a key file, with `~` expanded.
- `-p <port>` when the port is not 0 or 22.
- `-J <hops>` when hops are set; a hop that names another profile is replaced by
  that profile's `user@host`.
- `user@host` as the target.

The profile form's `Import from ~/.ssh/config` reads literal `Host` aliases through
`Include` files and asks `ssh -G -F <config> <alias>` for each alias, so `Match` rules,
`HostName`, `User`, `Port`, `ProxyJump`, explicit `IdentityFile` and agent settings
resolve as the system `ssh` resolves them. The identity file comes from the explicit
`IdentityFile` value, with `~`, relative paths and `%` tokens expanded; when the config
names no key, the first default identity file that exists on disk is taken, so a
key-only host that relies on `~/.ssh/id_ed25519` gets that key in its profile. The alias
is stored as the profile's host, so `ssh` still reads the config file; `Import all`
creates one profile per host with a unique name.

The user's `~/.ssh/config`, agent and `known_hosts` are otherwise in charge. When
the child exits with an error, the pane's visible text is checked with
`ssh::host_key_refused`; a matching pane says
`[host key refused: the host key changed; press a key to connect again]` instead
of the generic connection-lost line. The pane keeps its place and the next key or
press reconnects.

## Secrets and the keyring

- `secrets::Secret` wraps a value. `Debug` and `Display` print `[redacted]`; the
  type is not serializable; `expose()` is the only accessor and is used by the
  keyring call and the askpass helper.
- The keyring is the desktop Secret Service through `secret-tool`, with service
  `trybit-terminal` and the entry name as username. Store sends the value on stdin;
  load reads it from stdout; the value never enters an argument list or the
  environment. The choice and alternatives are in ADR 0010.
- The helper binary `trybit-terminal-askpass` sits beside the terminal binary.
  `src/ssh::env` sets `SSH_ASKPASS` to it, `SSH_ASKPASS_REQUIRE=force`, and
  `TRYBIT_ASKPASS_SECRET=<entry name>`. The helper loads that entry and writes the
  value to stdout; a missing secret or missing keyring exits non-zero and prints
  nothing.
- The profile popup's "Forget" button keeps the keyring entry in place until Save
  and switches the password row to a pending-removal hint and note
  (`Host credentials (will be removed on Save): <entry>`). Save removes the keyring
  entry and writes the cleared reference; Cancel or closing the popup leaves the
  keyring entry and the config untouched. While an entry exists the password row
  says it is saved, shows Forget and names the entry under Host credentials; with
  no entry it asks for a password to save and shows neither. Opening an existing SSH
  profile checks the keyring, so a missing entry is not shown as saved. A keyring
  error names the entry, never the value.
- A profile without a password reference keeps the system `ssh` behaviour: agent,
  config or a prompt in the terminal.

Limits:

- Linux only, and only when `secret-tool` and a Secret Service provider are
  installed. Without them, saving a typed password shows an error and keeps the
  form open; clearing the password field still saves the profile for system `ssh`
  authentication.
- No key generation, no passphrase-protected key store, no vault window and no
  screen locking in this phase; those stay in `future-steps.md`.
- No tunnel panel and no reconnect prompt: an SSH pane reconnects on the next key
  or press, as phase 6 did.
- Deleting a profile leaves its keyring entry in place, because another profile may
  use the same entry name.

## Verification

- `tests/config.rs`: profile look overrides parse, refuse out-of-range values and
  round-trip; a profile with both command and ssh is refused; an SSH profile keeps
  only the keyring entry name; SSH arguments carry the policy and target; a profile
  theme file joins the watch list.
- `tests/ssh.rs`: the host key policy, refusal text without a loose word match,
  askpass environment (entry name and helper only), and two hosts kept apart.
- `tests/askpass.rs`: the helper prints the secret from a fake `secret-tool` on
  stdout, fails silently on a missing entry, and never puts the value in argv.
- `src/secrets/mod.rs` unit tests: redaction, keyring round trip and existence
  check through a fake tool, and an error that names the entry rather than the
  secret.
- `src/ui/profile_form/commit.rs` unit test: Forget keeps the keyring entry and shows a
  pending-removal hint, Cancel keeps both entry and config reference, and Save
  removes the entry and clears the reference.
- `src/profile/mod.rs` unit tests: fuzzy scoring and word-start ranking.
- `tests/palette.rs`: two profiles with different hosts, fonts and themes; two
  typed letters plus Enter open the right profile.
- `tests/settings.rs`: the popup draws its rows and the same frame width for the
  command form and the SSH form; the popup is 540 points wide and holds the pointer on
  its frame.
- Seen on 2026-12-16 in a private KWin session before the review fixes: the
  profile popup's look and password rows, the stable popup width, keyring save and
  Forget wording, two profile tabs switching theme and font, and a password login
  through the app against a temporary local OpenSSH sshd accepted via the askpass
  helper.
- The by-hand checks for the owner's standard work environment, including the
  current Forget/Save behaviour, are in
  [manual-verification.md](../manual-verification.md).
