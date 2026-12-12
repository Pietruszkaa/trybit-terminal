//! Watches the config and theme files for a change, with a 500 ms poll.
//!
//! A theme that needs a restart is not a theme system, and a file watcher that pulls in
//! a notification crate is more than one file needs. The thread compares modification
//! times and calls the app's callback once per change.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How often the files are looked at.
pub const POLL: Duration = Duration::from_millis(500);

/// What tells one version of the files from another: the modification time and the
/// size, so a rewrite that keeps the timestamp still counts.
pub type Fingerprint = Vec<(Option<SystemTime>, u64)>;

/// One fingerprint per path, in order.
pub fn fingerprint(paths: &[PathBuf]) -> Fingerprint {
    paths
        .iter()
        .map(|path| match std::fs::metadata(path) {
            Ok(meta) => (meta.modified().ok(), meta.len()),
            Err(_) => (None, 0),
        })
        .collect()
}

/// A watcher that is running: the files it polls and the flag that stops it.
///
/// The app replaces the watcher when the config starts naming other files, because a
/// watch list is built from the config and a stale list would miss the theme it names.
pub struct Running {
    paths: Vec<PathBuf>,
    stop: Arc<AtomicBool>,
}

impl Running {
    /// True when this watcher already polls exactly these files.
    pub fn covers(&self, paths: &[PathBuf]) -> bool {
        self.paths == paths
    }

    /// The files polled, in the order the config named them.
    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Polls `paths` and calls `on_change` when the fingerprint moves. Dropping the
/// returned value stops the thread within one poll.
pub fn spawn(
    paths: Vec<PathBuf>,
    every: Duration,
    on_change: impl Fn() + Send + 'static,
) -> Running {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let polled = paths.clone();
    // Taken before the thread starts, so a write that lands right after this call is
    // seen rather than swallowed as the first state.
    let mut seen = fingerprint(&polled);
    std::thread::Builder::new()
        .name("config-watch".to_string())
        .spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(every);
                if flag.load(Ordering::Relaxed) {
                    break;
                }
                let now = fingerprint(&polled);
                if now != seen {
                    seen = now;
                    on_change();
                }
            }
        })
        .expect("the watcher thread must start");
    Running { paths, stop }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rewrite_moves_the_fingerprint() {
        let dir = std::env::temp_dir().join(format!("trybit-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "theme = \"trybit-dark\"\n").unwrap();
        let paths = vec![path.clone()];
        let before = fingerprint(&paths);
        std::fs::write(&path, "theme = \"classic-dark\"\n").unwrap();
        let after = fingerprint(&paths);
        assert_ne!(before, after, "the size or time must move");
        std::fs::remove_dir_all(&dir).ok();
    }
}
