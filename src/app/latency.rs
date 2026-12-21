//! The input-latency probe, off unless `TRYBIT_TERMINAL_LATENCY_LOG` names a file.
//!
//! It records four instants for one key press: when the window system handed us the key,
//! when the child's answer reached the emulator, when our own drawing of the frame that
//! shows it was done, and when that frame was handed to the compositor. The last of
//! those is the number the perf contract asks for; the third is the one upstream's log
//! can also give, so the two apps can be compared on the same point.
//!
//! The same file gets one `startup` line when the first shell output reaches the
//! display, and one `action=...` line for each window action (palette, settings, sidebar
//! and split chords) the benchmark sends. These are measurements, not features: with no
//! variable set they cost one branch.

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
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn realtime_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_nanos()).ok())
        .unwrap_or(0)
}

/// One UI action (a palette, settings or split chord) waiting for its frame.
struct Action {
    name: &'static str,
    key: Instant,
    drawn: Option<Instant>,
}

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
    /// The same zero on `CLOCK_REALTIME`, so the benchmark can compare the shown time
    /// with the instant just before it started the process.
    start_wall_ns: u64,
    /// A window action from a chord, with no child echo to wait for.
    action: Option<Action>,
    /// The first child output on startup, and the frame that shows it.
    startup_echo: Option<Instant>,
    startup_drawn: Option<Instant>,
    startup_done: bool,
    /// Whether to read `wp_presentation` feedback. Off for action-only runs, where a
    /// panel that repaints every frame would otherwise make the probe read the shared
    /// Wayland socket too often and lose input.
    use_present: bool,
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
        let use_present =
            std::env::var("TRYBIT_TERMINAL_NO_PRESENT").map_or(true, |value| value != "1");
        Self {
            out,
            start: Instant::now(),
            key: None,
            echo: None,
            drawn: None,
            start_ns: monotonic_ns(),
            start_wall_ns: realtime_ns(),
            action: None,
            startup_echo: None,
            startup_drawn: None,
            startup_done: false,
            use_present,
        }
    }

    pub fn is_on(&self) -> bool {
        self.out.is_some()
    }

    /// True when the probe should read compositor presentation feedback.
    pub fn uses_present(&self) -> bool {
        self.out.is_some() && self.use_present
    }

    /// The child's first output reached the app; the next frame that shows it is the
    /// startup frame.
    pub fn on_startup_echo(&mut self) {
        if self.out.is_some() && self.startup_echo.is_none() && !self.startup_done {
            self.startup_echo = Some(Instant::now());
        }
    }

    /// A window action chord reached the app. Its first drawn frame is the answer.
    pub fn on_action(&mut self, name: &'static str) {
        if self.out.is_some() {
            self.action = Some(Action {
                name,
                key: Instant::now(),
                drawn: None,
            });
            // An action and a terminal key are alternatives; drop any stale key wait.
            self.key = None;
            self.echo = None;
            self.drawn = None;
        }
    }

    /// A key press reached the focused pane.
    pub fn on_key(&mut self) {
        if self.out.is_some() {
            self.key = Some(Instant::now());
            self.echo = None;
            self.drawn = None;
            self.action = None;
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
        if self.out.is_none() {
            return;
        }
        let now = Instant::now();
        if self.key.is_some() && self.echo.is_some() && self.drawn.is_none() {
            self.drawn = Some(now);
        }
        if let Some(action) = self.action.as_mut() {
            if action.drawn.is_none() {
                action.drawn = Some(now);
            }
        }
        if self.startup_echo.is_some() && self.startup_drawn.is_none() && !self.startup_done {
            self.startup_drawn = Some(now);
        }
    }

    /// A frame was handed to the compositor, and the compositor said when it was shown
    /// (`None` if it did not say within the wait). Writes one line per pending sample.
    pub fn on_present(&mut self, present_at: Instant, presented_ns: Option<u64>) {
        let micros = |at: Instant| at.duration_since(self.start).as_micros();
        let present_us = micros(present_at);
        // The compositor's timestamp is on CLOCK_MONOTONIC, the same clock as our
        // `monotonic_ns`, so the difference lands on the probe's own zero.
        let presented = presented_ns
            .map(|ns| ns.saturating_sub(self.start_ns) / 1_000)
            // A frame cannot be shown before it was sent; such a timestamp belongs to
            // an older frame and is dropped rather than reported.
            .filter(|us| u128::from(*us) >= present_us);
        let presented_text = presented
            .map(|us| us.to_string())
            .unwrap_or_else(|| "-1".to_string());
        let presented_wall = presented
            .and(presented_ns)
            .map(|ns| {
                self.start_wall_ns
                    .saturating_add(ns.saturating_sub(self.start_ns))
                    .to_string()
            })
            .unwrap_or_else(|| "-1".to_string());
        let Some(out) = self.out.as_mut() else {
            return;
        };
        let mut wrote = false;
        if !self.startup_done {
            if let (Some(echo), Some(drawn)) = (self.startup_echo, self.startup_drawn) {
                let _ = writeln!(
                    out,
                    "startup echo_us={} drawn_us={} present_us={} presented_us={} presented_wall_ns={}",
                    micros(echo),
                    micros(drawn),
                    present_us,
                    presented_text,
                    presented_wall
                );
                self.startup_done = true;
                wrote = true;
            }
        }
        if let Some(action) = self.action.as_ref() {
            if let Some(drawn) = action.drawn {
                let _ = writeln!(
                    out,
                    "action={} key_us={} drawn_us={} present_us={} presented_us={}",
                    action.name,
                    micros(action.key),
                    micros(drawn),
                    present_us,
                    presented_text
                );
                self.action = None;
                wrote = true;
            }
        }
        if let (Some(key), Some(echo)) = (self.key, self.echo) {
            let drawn = self.drawn.unwrap_or(echo);
            let _ = writeln!(
                out,
                "key_us={} echo_us={} drawn_us={} present_us={} presented_us={}",
                micros(key),
                micros(echo),
                micros(drawn),
                present_us,
                presented_text
            );
            self.key = None;
            self.echo = None;
            self.drawn = None;
            wrote = true;
        }
        if wrote {
            let _ = out.flush();
        }
    }
}
