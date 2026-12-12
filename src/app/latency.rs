//! The input-latency probe, off unless `TRYBIT_TERMINAL_LATENCY_LOG` names a file.
//!
//! It records three instants for one key press: when the window system handed us the
//! key, when the child's answer reached the emulator, and when the frame that shows it
//! was handed to the compositor. The difference from the first to the last is the
//! number the perf contract asks for, measured inside the app with its own clock.
//!
//! It is a measurement, not a feature: with no variable set it costs one branch.

use std::fs::File;
use std::io::Write;
use std::time::Instant;

/// Collects one measurement per key press and appends it to a file.
pub struct Latency {
    out: Option<File>,
    start: Instant,
    key: Option<Instant>,
    echo: Option<Instant>,
}

impl Latency {
    /// Reads `TRYBIT_TERMINAL_LATENCY_LOG`. A missing or unwritable file turns the
    /// probe off and says so once, because a measurement must not stop the app.
    pub fn from_env() -> Self {
        let out = std::env::var("TRYBIT_TERMINAL_LATENCY_LOG")
            .ok()
            .and_then(|path| match File::create(&path) {
                Ok(file) => Some(file),
                Err(err) => {
                    eprintln!("latency: cannot write {path}: {err}");
                    None
                }
            });
        if out.is_some() {
            eprintln!("latency: recording to the file named by TRYBIT_TERMINAL_LATENCY_LOG");
        }
        Self {
            out,
            start: Instant::now(),
            key: None,
            echo: None,
        }
    }

    pub fn is_on(&self) -> bool {
        self.out.is_some()
    }

    /// A key press reached the focused pane.
    pub fn on_key(&mut self) {
        if self.out.is_some() {
            self.key = Some(Instant::now());
            self.echo = None;
        }
    }

    /// The child's answer reached the emulator.
    pub fn on_echo(&mut self) {
        if self.out.is_some() && self.key.is_some() && self.echo.is_none() {
            self.echo = Some(Instant::now());
        }
    }

    /// A frame was handed to the compositor. Writes the line when it belongs to a
    /// press that had already come back.
    pub fn on_present(&mut self) {
        let (Some(key), Some(echo)) = (self.key, self.echo) else {
            return;
        };
        let Some(out) = self.out.as_mut() else {
            return;
        };
        let now = Instant::now();
        let micros = |at: Instant| at.duration_since(self.start).as_micros();
        let _ = writeln!(
            out,
            "key_us={} echo_us={} present_us={}",
            micros(key),
            micros(echo),
            micros(now)
        );
        let _ = out.flush();
        self.key = None;
        self.echo = None;
    }
}
