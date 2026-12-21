Summary: fixes one product token, one config directory, one environment prefix and one application ID, and keeps them equal to the brand's existing scheme.

# ADR 0003: naming and paths

Status: accepted 2026-12-11 with the charter.
Date: 2026-12-11.

## Decision

| Thing | Value |
|---|---|
| Product token | `trybit-terminal` |
| Package and binary | `trybit-terminal` |
| Repository | `trybit-terminal` on GitHub, `Pietruszkaa/trybit-terminal` |
| Config | `~/.config/trybit/terminal/` |
| Data | `~/.local/share/trybit/terminal/` |
| Cache | `~/.cache/trybit/terminal/` |
| Environment prefix | `TRYBIT_TERMINAL_` |
| Application ID | `io.trybit.Terminal` |
| Config file | `~/.config/trybit/terminal/config.toml` |
| Themes | `~/.config/trybit/terminal/themes/*.toml` |

## Why

- The brand `trybit` covers several products, so the token must carry the product, not the brand. A bare `trybit` binary or `~/.config/trybit/` file would collide with the next product.
- Other TryBit projects already use `trybit/terminal` paths and the `TRYBIT_` prefix. One brand with two naming schemes is a support problem, and there is no gain in changing it.
- `TRYBIT_TERMINAL_` matches the config directory. A prefix that names something else is a trap in a bug report.
- `io.trybit.Terminal` follows the reverse-DNS rule that desktop entries, portals and single-instance sockets expect.

## Rejected alternatives

- `trybit` alone: short, and wrong for a multi-product brand.
- `tbt`: short, unreadable in a process list, and searches badly.
- `~/.config/trybit-terminal/`: reads fine, contradicts the existing scheme.

## Cost

- Two path segments in every path (`trybit/terminal`), which is longer than one. Accepted.
- The binary name is longer than `vt` or `tb`. Accepted.

## Rule

Every new file, directory, environment variable and identifier uses these values. A document that invents a variant is a bug in the document.
