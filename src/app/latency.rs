//! The input-latency probe, off unless `TRYBIT_TERMINAL_LATENCY_LOG` names a file.
//!
//! It records four instants for one key press: when the window system handed us the key,
//! when the child's answer reached the emulator, when our own drawing of the frame that
//! shows it was done, and when that frame was handed to the compositor. The last of
//! those is the number the perf contract asks for; the third is the one upstream's log
//! can also give, so the two apps can be compared on the same point.
//!
//! It is a measurement, not a feature: with no variable set it costs one branch.

pub fn monotonic_ns() -> u64 {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // Safety: `clock_gettime` writes into a timespec we own.
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now);
    }
    (now.tv_sec as u64) * 1_000_000_000 + now.tv_nsec as u64
}

use std::fs::File;
use std::io::Write;
use std::time::Instant;

/// Collects one measurement per key press and appends it to a file.
pub struct Latency {
    out: Option<File>,
    start: Instant,
    key: Option<Instant>,
    echo: Option<Instant>,
    drawn: Option<Instant>,
    /// The probe's zero on `CLOCK_MONOTONIC`, in nanoseconds, so a timestamp from the
    /// compositor can be put on the same clock as the rest.
    start_ns: u64,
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
            drawn: None,
            start_ns: monotonic_ns(),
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
            self.drawn = None;
        }
    }

    /// The child's answer reached the emulator.
    pub fn on_echo(&mut self) {
        if self.out.is_some() && self.key.is_some() && self.echo.is_none() {
            self.echo = Some(Instant::now());
        }
    }

    /// Our own drawing of the frame is done.
    pub fn on_drawn(&mut self) {
        if self.out.is_some() && self.key.is_some() && self.echo.is_some() && self.drawn.is_none() {
            self.drawn = Some(Instant::now());
        }
    }

    /// A frame was handed to the compositor, and the compositor said when it was shown
    /// (`None` if it did not say within the wait). Writes one line per press that had
    /// already come back.
    pub fn on_present(&mut self, present_at: Instant, presented_ns: Option<u64>) {
        let (Some(key), Some(echo)) = (self.key, self.echo) else {
            return;
        };
        let drawn = self.drawn.unwrap_or(echo);
        let Some(out) = self.out.as_mut() else {
            return;
        };
        let micros = |at: Instant| at.duration_since(self.start).as_micros();
        // The compositor's timestamp is on CLOCK_MONOTONIC, the same clock as our
        // `monotonic_ns`, so the difference lands on the probe's own zero.
        let presented = presented_ns
            .map(|ns| ns.saturating_sub(self.start_ns) / 1_000)
            // A frame cannot be shown before it was sent; such a timestamp belongs to
            // an older frame and is dropped rather than reported.
            .filter(|us| u128::from(*us) >= micros(present_at))
            .map(|us| us.to_string())
            .unwrap_or_else(|| "-1".to_string());
        let _ = writeln!(
            out,
            "key_us={} echo_us={} drawn_us={} present_us={} presented_us={}",
            micros(key),
            micros(echo),
            micros(drawn),
            micros(present_at),
            presented
        );
        let _ = out.flush();
        self.key = None;
        self.echo = None;
        self.drawn = None;
    }
}
