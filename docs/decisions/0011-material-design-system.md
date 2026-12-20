Summary: the shell follows Material Design through one rule layer over the existing theme tokens, with Roboto as the UI font and the grid font unchanged.

# ADR 0011: Material Design for the shell

Date: 2026-12-19. Status: accepted by the owner's approval of
`docs/specs/material-ui.md` of the same day.

## The question

The egui shell had no shared design rules. Controls had different corners, sizes, state
colours and no focus state. Settings was hard to navigate. The owner asked for Material
Design as the base for the default themes, with the colour themes kept.

## Options

| Option | What it costs | Why not |
|---|---|---|
| No system, keep fixing single controls | No new layer, but every screen keeps its own numbers | The inconsistency stays |
| A full Material page layout | Bottom navigation, app bar, floating button, a left drawer | Fights the owner's brief and the terminal's space |
| Material rules over the existing tokens | One rule layer, shared controls, new UI font | Chosen |
| Another design system (Fluent, Carbon, GNOME) | A different look and new rules | The existing design is already close to Material, and Material gives the widest set of control states |

## Decision

- `src/ui/material/` holds the rules: colour roles, state layers, shape, spacing, type
  scale, motion and elevation. `src/ui/style.rs` pushes them into egui's visuals.
- Roles and state layers are derived from the theme's `ui` tokens. No token changes, no
  colour literal enters the shell, and custom theme files keep working.
- The UI font is bundled Roboto (regular and medium, Apache 2.0 in
  `LICENSES/roboto.txt`). The desktop UI face is the fallback for a glyph Roboto lacks,
  then the terminal face. The grid keeps its own font and atlas.
- egui's own fonts stay off, and no new dependency is added.

## What it changes

ADR 0008 said the shell draws in the terminal's own family. That line is replaced for the
UI: the shell draws in Roboto, and only the grid draws in the terminal's family. Everything
else in ADR 0008 stands: egui 0.32, wgpu 25, one render pass, no colour literals, the frame
and input budgets.
