Summary: fixes one product token, one config directory, one environment prefix and one application ID, and keeps them equal to the legacy project's scheme.

# ADR 0003: naming and paths

Status: accepted in phase 0 unless the owner overrides it.
Date: 2026-12-11.

## Decision

| Thing | Value |
|---|---|
| Product token | `trybit-terminal` |
| Package and binary | `trybit-terminal` |
| Repository | `trybit-terminal` on GitHub, `Pietruszkaa/trybit-terminal` |
| Working tree | `~/.config/freebuff-desktop/local-projects/d5677f10-0eba-4187-b9a4-b9c3937e3744` |
| Config | `~/.config/trybit/terminal/` |
| Data | `~/.local/share/trybit/terminal/` |
| Cache | `~/.cache/trybit/terminal/` |
| Environment prefix | `TRYBIT_TERMINAL_` |
| Application ID | `io.trybit.Terminal` |
| Config file | `~/.config/trybit/terminal/trybit.toml` |
| Themes | `~/.config/trybit/terminal/themes/*.toml` |

## Why

- The brand `trybit` covers several products, so the token must carry the product, not the brand. A bare `trybit` binary or `~/.config/trybit/` file would collide with the next product.
- The legacy project at `~/Projekty/TryBitTerminal` already uses this scheme in `docs/decisions/0002-naming-and-brand.md`. One brand with two naming schemes is a support problem, and there is no gain in changing it.
- `TRYBIT_TERMINAL_` matches the config directory. A prefix that names something else is a trap in a bug report.
- `io.trybit.Terminal` follows the reverse-DNS rule that desktop entries, portals and single-instance sockets expect.
- The working tree is the harness project folder because that is the folder the owner's harness opens for this project. It is a location, not a name; the product token stays `trybit-terminal`.

## Rejected alternatives

- `trybit` alone: short, and wrong for a multi-product brand.
- `tbt`: short, unreadable in a process list, and searches badly.
- `~/.config/trybit-terminal/`: reads fine, contradicts the legacy scheme.

## Cost

- Two path segments in every path (`trybit/terminal`), which is longer than one. Accepted.
- The binary name is longer than `vt` or `tb`. Accepted.

## Rule

Every new file, directory, environment variable and identifier uses these values. A document that invents a variant is a bug in the document.
