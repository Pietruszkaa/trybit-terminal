Summary: the owner's brief for the window shell: a stylised titlebar that carries the tabs, and one right sidebar that holds profiles, snippets and the settings entry.

# Interface brief

Status: from the owner, 2026-12-11. This is a design constraint, not a proposal. Edit it only with the owner's words.

## The shell

- **A stylised title bar.** The window has its own title bar, not the desktop's. Tabs, sessions and terminals live in it. It must not look cluttered: the bar carries the tab strip and little else.
- **One right sidebar.** It is the only side panel.
  - **Settings sit at the bottom** of the sidebar. Settings open as a panel that slides out from the right edge of the window. They are not a tab. They close when the user interacts with the terminal area, for example a click on the terminal.
  - **Snippets sit above the settings entry**, in the lower part of the sidebar. Two groups: global snippets, and snippets pinned to the active profile.
  - **The rest of the sidebar is profiles**, mostly SSH connections. This is the largest part of it.

## What this rules out

- No tab strip below the title bar or at the bottom of the window.
- No settings tab, and no settings window that steals focus and stays open.
- No second side panel, no left dock, no tool panel inside the grid.

## Answers from the owner (2026-12-11)

1. **The sidebar hides by a key.** It is not permanent furniture. Its default state during a session is open, and a key closes it. The settings panel slides out over the sidebar, not instead of it.
2. **The sidebar stays slim.** It is a rail of tiles, not a dashboard: no descriptions, no cards. A profile is a tile with an icon and a background colour, both chosen in the config, and the names come out of the rail rather than sitting in it. (The owner replaced the 220 px column with this on 2026-12-14; the earlier width range was 160 to 320.)
   - Three modes: permanently unfolded, dynamic, and permanently folded.
   - Folded, a hovered tile's name slides out, and the names of the tiles next to it, and the ones next to those, each a little smaller. The hover is read over the whole sidebar, so the names shrink and grow as the pointer moves.
   - A hovered profile tile grows a little and pushes nearby profile tiles away; it stays on the right edge, and its name comes out to the left. The settings, snippets and `+` tiles show icons only.
3. **Close rule:** any click outside the settings panel closes it, and so does Escape. A click on the title bar, the sidebar or the grid all count as outside.
4. **A snippet types its text into the active terminal.** It does not open a pane and it does not send keys. A Ctrl press during the click also presses Enter, which runs the line. Default modifier `Ctrl`, overridable in the keymap; the exact default is decided in phase 6 and written here.
5. **The sidebar side is switchable.** The sidebar can sit on the left or the right edge of the window. The right side stays the default.

## Keys to settle in phase 6

| Action | Proposed default |
|---|---|
| Toggle the sidebar | `Ctrl+Shift+B` |
| Run a snippet instead of inserting it | `Ctrl` held during the click |
| Close the settings panel | click outside, `Escape` |
