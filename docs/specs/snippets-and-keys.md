Summary: saved commands (snippets), the settings group that manages them, and the keys that run them.

# Snippets and keys

A snippet is a line of text with a name, a list of profiles it belongs to, and an optional
key. The sidebar's snippets tile opens the list (`src/ui/snippet_list.rs`): the snippets
of the profile whose tab is active, then the ones that belong to no profile. A press types
the text into the focused pane; a `Ctrl` press also presses Enter, as `docs/ui-brief.md`
says. `+ New snippet` opens the popup (`src/ui/snippet_form.rs`), and a right press on a
row opens the same popup on that snippet, where it can be changed or removed. A snippet
whose pin names no profile shows `(gone)` beside it, so saving it does not drop the host
it came from. The settings panel's `Snippets` group lists every snippet, with the same
popup behind `Edit` and `+ New snippet`. The popup's `×` button at the top right, Escape
and Cancel close it without saving.

## The file

```toml
[snippets.deploy]
text = "cargo deploy --release"
profiles = ["box", "gate"]   # a bare string is a snippet with no pins
key = "Ctrl+D"               # optional: the chord that runs it
deploy = "cargo deploy"      # the short form: text alone, no pins, no key
```

A name is the snippet's id, so it is unique. `text` is required. A pin is a profile name;
`profiles` may name more than one, and then the snippet shows under each of them.

## A host that is gone

**A pin to a name that no profile has is a past host.** Deleting a profile writes nothing
into the snippets: the pin still says `box`, the rail cannot show it, because no tile is
called `box`. If a profile called `box` is made again, its snippets come back by
themselves. Nothing is migrated, no text is lost, and a snippet pinned to two hosts never
loses the other. The snippet itself stays in the `Snippets` group, marked `(gone)`.

A rename is the one write: the popup rewrites the old name to the new one in every pin
list, so a snippet stays with its host under its new name.

## The Snippets group in the settings panel

The settings panel has a `Snippets` category, beside Appearance, Terminal, Window,
Status bar and Keybinds. It lists every snippet in the file, one row each:

```
Snippets
──────────────────────────────────────────────
deploy    cargo deploy --release   Ctrl+Shift+1   [Edit] [Delete]
logs      journalctl -u box        No key         [Edit] [Delete]
[+ New snippet]
```

- **Edit** opens the snippet popup on that snippet, and **Delete** takes it out of the
  config and the file.
- **+ New snippet** opens the same popup on an empty snippet.
- The row shows the chord that runs the snippet, or `No key`.

## Keybinds

A `Keybinds` category lists every action the window answers with its chord: the sidebar's
the sidebar toggle, split, close pane, copy, paste, new tab, the settings panel and the command
palette. A press on a row starts listening, the next chord is taken, and a chord already
in use is refused with the name of the action that has it. The file keeps a `[keys]`
table: `sidebar = "Ctrl+Shift+B"` (the old name `sidebar_mode` is still read and written as `sidebar`). The palette's own `Ctrl+Shift+P` opens the search
list over every window action (`docs/specs/window-shell.md`).

The `Snippet group` action (`Ctrl+Shift+Space` by default) opens a palette-like list of
the snippets that run in the active profile: its pinned snippets and the global ones.
The list has a search field, arrow and Enter selection and a press on a row; a chosen
snippet types into the focused pane as a press on the snippet list's row does. Existing
per-snippet chords and profile pins still apply.

A snippet's own `key` is caught the same way, in the snippet popup: a press on its `Key`
button starts listening, the next chord becomes the key, and `Escape` keeps the old one.
A chord a window action already answers is refused, and the popup says which action has
it. Two snippets may share a key when both are pinned to profiles and their pin lists do
not overlap. A snippet with no pins runs in every terminal, so it conflicts with any
other snippet on the same key. The popup disables Save and the config reader refuses the
same conflicts. A pressed snippet key types the matching snippet into the focused pane,
picked by the focused tab's profile when several snippets share the chord.
`Ctrl+Shift+letter` is the room the window's own chords and the snippets share, so a
snippet key is best chosen from the letters no action holds.

The panel takes the keyboard while it listens, as a popup does, but the chord is caught in
the app and not in egui: `App::on_key` reads the key and the modifiers as the desktop
sends them, before anything reaches the program or a text field of the shell, and the key
runs only the chord it becomes. `Escape` alone keeps the chord that was there. A refused
chord leaves the old one in place and the panel says which action has it.

A chord no action holds goes to the program, as every other key does, so a shortcut that
is not in the table still reaches the shell inside the pane.
