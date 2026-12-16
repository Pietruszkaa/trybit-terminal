//! The askpass helper `ssh` starts for a profile with a keyring credential.
//!
//! It reads only the entry name from `TRYBIT_ASKPASS_SECRET`, loads the value from the
//! system keyring and writes the value to stdout. `ssh` reads the stdout as the answer; a
//! missing entry or keyring exits non-zero without printing the secret.

fn main() -> std::process::ExitCode {
    trybit_terminal::secrets::askpass()
}
