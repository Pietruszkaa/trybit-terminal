Summary: ADR 0010 keeps SSH passwords in the desktop Secret Service through the `secret-tool` program instead of adding a keyring crate, so no new Rust dependency enters the budget.

# 0010: the keyring through `secret-tool`

## Context

Phase 7 needs a credential that stays secret outside the config file. The charter
names the OS keyring (ADR 0002) and the dependency budget is 20 direct crates; 19
are already direct dependencies. A keyring crate such as `keyring` would add
Secret Service, D-Bus and crypto crates and would need an ADR for a new dependency.

## Decision

Keep passwords in the desktop Secret Service via the `secret-tool` CLI, under
service `trybit-terminal` and the profile's entry name. `secret-tool store` reads
the value from stdin; `secret-tool lookup` writes it to stdout; `secret-tool clear`
removes it. The value never enters an argument list or the environment.

The app's `Secret` type redacts `Debug` and `Display`, is not serializable, and
exposes its value only to the keyring call and the `trybit-terminal-askpass` helper.
The helper reads the entry *name* from `TRYBIT_ASKPASS_SECRET`, loads the entry and
prints only the value to stdout. `ssh` is started with `SSH_ASKPASS` pointing at
the helper and `SSH_ASKPASS_REQUIRE=force`.

## Alternatives

- **`keyring` crate**: direct Secret Service support without a helper process, but
  a new direct dependency and a larger crate tree for a feature that needs only
  store, lookup and clear. Removal plan would be to swap the three functions in
  `src/secrets/` if the CLI becomes a problem.
- **Encrypted file with `gpg`**: works without a keyring but adds a vault
  passphrase and an unlock surface that this phase does not have. The legacy vault
  design is evidence, not this phase's scope.
- **No stored password**: the system `ssh` already handles keys and agent, but
  then the phase's keyring criterion is unmet.

## Consequences

- No new Cargo dependency; the dependency budget stays at 19 direct crates.
- Linux desktops without `secret-tool` or a running Secret Service cannot save a
  password; the popup shows a message naming the entry and the rest of the profile
  still works.
- Tests run against a fake `secret-tool` script selected by `TRYBIT_SECRET_TOOL`;
  they do not touch the owner's keyring.
- The askpass helper is an extra binary built from the same package; if it is not
  beside the terminal binary, the app logs one line and `ssh` prompts in the
  terminal instead.
