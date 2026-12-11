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

## Open points for the owner

1. The sidebar itself: is it always visible, with the settings panel sliding out over it, or does the whole sidebar slide out from the right edge on demand? The brief says the settings panel slides out; it does not say the sidebar does.
2. "Close on interaction": does a click anywhere outside the panel close it, or only a click on the terminal grid? The first is easier to predict, the second is safer when the user drags a selection.
3. Snippets: is a snippet text that is typed into the shell, or a key sequence, or a command that runs in a new pane? They need one meaning before phase 5.
