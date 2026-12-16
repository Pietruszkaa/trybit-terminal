Summary: the profile and settings ideas that are not in the window yet, kept so they are not lost or half-built.

# Future steps

The parts of the profile and settings work that are not in the window yet, kept here so
they are not lost and not half-built. Each one is a step of its own.

## SSH keys kept in the terminal

Today an SSH profile starts the system `ssh`, so the machine's keys, agent and config do
all the work. The next step is keys the terminal holds itself:

- make an Ed25519 key, in a passphrase-protected file under the config directory, and keep
  the passphrase in the desktop's secret service (not in the config file);
- start `ssh` with that key through `SSH_AUTH_SOCK` or `-i`, so the rest of the system is
  untouched;
- use the best method the platform offers; libsodium (age) or OpenSSH's own format are the
  two choices to compare before writing code.

## A secure export of those keys

- one file, encrypted with a long password the user gives at export time, using `age` with
  a passphrase (scrypt) so it opens on a machine without this terminal;
- the export says how to decrypt it (`age --decrypt`), in plain text beside the payload;
- nothing is written unencrypted, not even for a moment.

## Snippets

The snippets tile is a placeholder. The step is a list of saved commands: name, command
and a key binding, started in the focused pane; the list is a `[snippets]` table in the
config, so it has the same file and the same write as the profiles.

## Fonts

- The chooser lists every family the machine has. A downloader for Nerd Fonts is a step of
  its own: fetch one family to `~/.local/share/fonts/trybit/`, check its archive hash, and
  add it to the database without a restart. Tabby itself does not download fonts either:
  it lists the installed ones, so a Nerd Font must be installed first.
- A bold family of its own, beside the bold weight, when a family's bold cut is a separate
  face.

## Profiles

- Import every host from `~/.ssh/config` at once, instead of one from the form.
- The credential store: today a profile takes an identity file (`key`), and the system
  `ssh` reads `~/.ssh/config` and the agent. Passwords and passphrases are not stored; a
  per-host store belongs with the keys-kept-in-the-terminal step above, in the desktop's
  secret service, never in the config file.
- Port forwards, and a jump host picked from a list of the config's SSH profiles rather
  than typed by name.

## Settings

- Free text where the keyboard is worth taking: `export_dir`, and a path for the font.
- The disk mounts of the status bar.
