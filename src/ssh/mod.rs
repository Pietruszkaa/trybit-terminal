//! The SSH child's environment and host key refusal: where the askpass helper lives,
//! which keyring entry it should read, and how a refused host key is recognised.
//!
//! The user's `~/.ssh/config`, agent and `known_hosts` stay in charge. The argument list
//! and `StrictHostKeyChecking=ask` live with the SSH profile in `src/config`.

use std::path::{Path, PathBuf};

use crate::config::Ssh;

/// The name of the helper next to the terminal binary.
pub const ASKPASS_BINARY: &str = "trybit-terminal-askpass";
/// The environment variable that carries the keyring entry *name*, never the secret.
pub use crate::secrets::ASKPASS_ENTRY;

/// The environment for a profile with a keyring credential. It names the helper and the
/// keyring entry; the secret itself never enters the environment.
pub fn env(ssh: &Ssh, helper: Option<&Path>) -> Vec<(String, String)> {
    let Some(entry) = ssh
        .password
        .as_deref()
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    else {
        return Vec::new();
    };
    let Some(helper) = helper else {
        return Vec::new();
    };
    vec![
        (
            "SSH_ASKPASS".to_string(),
            helper.to_string_lossy().into_owned(),
        ),
        ("SSH_ASKPASS_REQUIRE".to_string(), "force".to_string()),
        (ASKPASS_ENTRY.to_string(), entry.to_string()),
    ]
}

/// The askpass helper beside the running binary, when it was built or installed there.
pub fn askpass_helper() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let helper = exe.parent()?.join(ASKPASS_BINARY);
    helper.exists().then_some(helper)
}

/// True when the output shows that `ssh` refused the host key. The app says so instead of
/// the generic lost-connection line, so a changed key reads as a refusal.
pub fn host_key_refused(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("host key verification failed")
        || text.contains("remote host identification has changed")
        || (text.contains("host key for") && text.contains("has changed"))
}
