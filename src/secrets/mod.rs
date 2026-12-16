//! Secrets and the system keyring.
//!
//! A secret is wrapped in [`Secret`], whose `Debug` and `Display` print `[redacted]`; it
//! is never serialized and never written to a log. The keyring is the desktop's Secret
//! Service through the `secret-tool` program: the value goes over stdin on store and
//! comes back over stdout on load, so it never appears in an argument list or the
//! environment. The askpass helper reads one entry for `ssh`, again with the value only
//! on stdout.

use std::io::Write;
use std::process::{Command, Stdio};

/// The service name every TryBit Terminal credential is stored under.
pub const SERVICE: &str = "trybit-terminal";
/// The variable that names the keyring entry the askpass helper should read.
pub const ASKPASS_ENTRY: &str = "TRYBIT_ASKPASS_SECRET";
/// The variable that overrides the `secret-tool` program, for tests and unusual systems.
pub const TOOL_ENV: &str = "TRYBIT_SECRET_TOOL";

/// A secret value. Its `Debug` and `Display` print `[redacted]`, so a panic message or a
/// log line that formats it cannot show the value.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The value itself, only where it must be sent: the keyring and the askpass helper.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}

impl std::fmt::Display for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.clear();
    }
}

/// The keyring entry name, trimmed and checked. The name is not secret; an empty or
/// control-filled name is refused so it cannot break the helper's protocol.
fn name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("the credential name is empty".to_string());
    }
    if name.chars().any(char::is_control) {
        return Err("the credential name contains a control character".to_string());
    }
    Ok(name)
}

fn tool() -> String {
    std::env::var(TOOL_ENV)
        .ok()
        .filter(|tool| !tool.trim().is_empty())
        .unwrap_or_else(|| "secret-tool".to_string())
}

/// Stores `secret` in the keyring under `entry`.
pub fn store(entry: &str, secret: &Secret) -> Result<(), String> {
    store_with(&tool(), entry, secret)
}

/// Loads the secret stored under `entry`. `None` means no entry with that name.
pub fn load(entry: &str) -> Result<Option<Secret>, String> {
    load_with(&tool(), entry)
}

/// True when the keyring holds a non-empty entry named `entry`.
pub fn exists(entry: &str) -> bool {
    exists_with(&tool(), entry)
}

fn exists_with(program: &str, entry: &str) -> bool {
    matches!(load_with(program, entry), Ok(Some(_)))
}

/// Removes the entry named `entry`. Missing entries are not an error.
pub fn remove(entry: &str) -> Result<(), String> {
    remove_with(&tool(), entry)
}

fn store_with(program: &str, entry: &str, secret: &Secret) -> Result<(), String> {
    let entry = name(entry)?;
    let label = format!("--label=TryBit Terminal: {entry}");
    let args = ["store", &label, "service", SERVICE, "username", entry];
    let (ok, _, code) = run_full(program, &args, Some(secret.expose()))
        .map_err(|err| format!("{err} (credential '{entry}')"))?;
    if ok {
        Ok(())
    } else {
        Err(format!(
            "keyring: could not store the credential for '{entry}' (exit {code:?})"
        ))
    }
}

fn load_with(program: &str, entry: &str) -> Result<Option<Secret>, String> {
    let entry = name(entry)?;
    let args = ["lookup", "service", SERVICE, "username", entry];
    let (ok, out, _) =
        run_full(program, &args, None).map_err(|err| format!("{err} (credential '{entry}')"))?;
    if !ok {
        return Ok(None);
    }
    let value = out.trim_end_matches(['\r', '\n']);
    if value.is_empty() {
        return Ok(None);
    }
    Ok(Some(Secret::new(value.to_string())))
}

fn remove_with(program: &str, entry: &str) -> Result<(), String> {
    let entry = name(entry)?;
    let args = ["clear", "service", SERVICE, "username", entry];
    let (ok, _, code) =
        run_full(program, &args, None).map_err(|err| format!("{err} (credential '{entry}')"))?;
    if ok {
        Ok(())
    } else {
        Err(format!(
            "keyring: could not remove the credential for '{entry}' (exit {code:?})"
        ))
    }
}

/// Runs the keyring tool with `args`; `input` is written to its stdin, never put in the
/// argument list. Answers success, stdout and the exit code, without exposing stderr.
fn run_full(
    program: &str,
    args: &[&str],
    input: Option<&str>,
) -> Result<(bool, String, Option<i32>), String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|err| format!("keyring: cannot start {program}: {err}"))?;
    if let Some(input) = input {
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| "keyring: the tool has no stdin".to_string())?;
        if let Err(err) = stdin
            .write_all(input.as_bytes())
            .and_then(|()| stdin.write_all(b"\n"))
            .and_then(|()| stdin.flush())
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("keyring: cannot send the secret: {err}"));
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|err| format!("keyring: cannot wait for {program}: {err}"))?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        output.status.code(),
    ))
}

/// The askpass helper's whole job: read the entry name from the environment, load it
/// from the keyring and print the value on stdout. Anything wrong exits non-zero and
/// prints nothing.
pub fn askpass() -> std::process::ExitCode {
    let Some(entry) = std::env::var(ASKPASS_ENTRY)
        .ok()
        .filter(|name| !name.is_empty())
    else {
        return std::process::ExitCode::FAILURE;
    };
    let Ok(Some(secret)) = load(&entry) else {
        return std::process::ExitCode::FAILURE;
    };
    let mut out = std::io::stdout().lock();
    if out
        .write_all(secret.expose().as_bytes())
        .and_then(|()| out.write_all(b"\n"))
        .and_then(|()| out.flush())
        .is_err()
    {
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn fake_tool() -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "trybit-secrets-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).expect("temp dir");
        let log = dir.join("args.log");
        let store = dir.join("value");
        let tool = dir.join("secret-tool");
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nbase='{}'\nfor last; do :; done\nfile=\"$base.$last\"\ncase \"$1\" in\n  store) cat > \"$file\"; exit 0;;\n  lookup) [ -f \"$file\" ] && cat \"$file\" || exit 1;;\n  clear) rm -f \"$file\"; exit 0;;\n  *) exit 2;;\nesac\n",
            log.display(),
            store.display()
        );
        fs::write(&tool, script).expect("write fake tool");
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).expect("chmod fake tool");
        (tool, log, dir)
    }

    #[test]
    fn a_secret_never_prints_its_value() {
        let secret = Secret::new("hunter2");
        assert_eq!(format!("{secret:?}"), "[redacted]");
        assert_eq!(format!("{secret}"), "[redacted]");
        assert_eq!(secret.expose(), "hunter2");
        assert!(!format!("{:?} {secret}", secret).contains("hunter2"));
    }

    #[test]
    fn the_keyring_round_trip_keeps_the_secret_out_of_the_arguments() {
        let (tool, log, dir) = fake_tool();
        let program = tool.to_string_lossy().to_string();
        let secret = Secret::new("s3cr3t-value");
        store_with(&program, "box", &secret).expect("store");
        assert!(exists_with(&program, "box"), "the stored entry exists");
        let loaded = load_with(&program, "box").expect("load").expect("an entry");
        assert_eq!(loaded.expose(), "s3cr3t-value");
        remove_with(&program, "box").expect("remove");
        assert!(!exists_with(&program, "box"), "the removed entry is gone");
        assert!(load_with(&program, "box").expect("load").is_none());
        let args = fs::read_to_string(&log).expect("the fake tool's arguments");
        assert!(args.contains("username box"), "{args}");
        assert!(
            !args.contains("s3cr3t-value"),
            "the secret is not in argv: {args}"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_broken_keyring_reports_the_entry_but_not_the_secret() {
        let secret = Secret::new("s3cr3t-value");
        let err = store_with("/definitely/not/secret-tool", "box", &secret)
            .expect_err("a missing tool is an error");
        assert!(!err.contains("s3cr3t-value"), "{err}");
        assert!(err.contains("box"), "{err}");
    }
}
