//! When the compositor says our frame reached the display.
//!
//! This is part of the input-latency measurement, not of the product: the caller builds
//! it only when `TRYBIT_TERMINAL_LATENCY_LOG` names a file, and it needs the Wayland
//! window's own surface, which the vendored `winit` exposes (`WindowExtWayland::
//! wayland_surface`). The patch is in `vendor/winit`; see `docs/perf/input-latency-method.md`.
//!
//! How it works: just before the frame is committed we ask the compositor for a
//! `wp_presentation` feedback on the surface, then commit. The compositor answers with a
//! `presented` event that carries the clock and the time the frame was shown, which is
//! what the 2-frame limit is about.

use std::time::{Duration, Instant};

use wayland_client::backend::ObjectId;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy as _, QueueHandle};
use wayland_protocols::wp::presentation_time::client::wp_presentation::{
    self as wp_presentation, WpPresentation,
};
use wayland_protocols::wp::presentation_time::client::wp_presentation_feedback::{
    self as feedback, WpPresentationFeedback,
};

/// What the compositor last told us, in nanoseconds of the clock it names.
#[derive(Default)]
struct Seen {
    clock: Option<u32>,
    presented_ns: Option<u64>,
    /// The compositor's own frame period for this surface, in nanoseconds.
    refresh_ns: Option<u32>,
}

struct State {
    seen: Seen,
    /// The feedback we are waiting for. An answer to an older request is thrown away:
    /// the first frame of a run is presented long after it was committed, and its
    /// timestamp would otherwise be read as this frame's.
    want: Option<ObjectId>,
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as wayland_client::Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpPresentation, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpPresentation,
        event: wp_presentation::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_presentation::Event::ClockId { clk_id } = event {
            state.seen.clock = Some(clk_id);
        }
    }
}

impl Dispatch<WpPresentationFeedback, ()> for State {
    fn event(
        state: &mut Self,
        feedback: &WpPresentationFeedback,
        event: feedback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.want.as_ref() != Some(&feedback.id()) {
            return;
        }
        if let feedback::Event::Presented {
            tv_sec_hi,
            tv_sec_lo,
            tv_nsec,
            refresh,
            ..
        } = event
        {
            state.seen.refresh_ns = Some(refresh);
            let seconds = (u64::from(tv_sec_hi) << 32) | u64::from(tv_sec_lo);
            state.seen.presented_ns = Some(seconds * 1_000_000_000 + u64::from(tv_nsec));
        }
    }
}

pub struct Present {
    conn: Connection,
    queue: EventQueue<State>,
    presentation: WpPresentation,
    state: State,
    outstanding: Option<WpPresentationFeedback>,
    surface: WlSurface,
    /// The frame period is worth one line per run, not one per key.
    logged_refresh: bool,
}

impl Present {
    /// Binds `wp_presentation` on the connection that owns `surface`. `None` when the
    /// compositor does not offer it, which turns the measurement off rather than failing.
    pub fn new(surface: WlSurface) -> Option<Self> {
        let backend = surface.backend().upgrade()?;
        let conn = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<State>(&conn).ok()?;
        let qh = queue.handle();
        let presentation: WpPresentation = globals.bind(&qh, 1..=2, ()).ok()?;
        let mut me = Self {
            conn,
            queue,
            presentation,
            state: State {
                seen: Seen::default(),
                want: None,
            },
            outstanding: None,
            surface,
            logged_refresh: false,
        };
        // `clock_id` is sent once, when the object is created.
        let _ = me.queue.roundtrip(&mut me.state);
        Some(me)
    }

    /// Asks for feedback on the frame that is about to be committed, and makes sure the
    /// request leaves before the commit does.
    pub fn request(&mut self) {
        // The protocol has no destructor; dropping the proxy is enough.
        self.outstanding = None;
        self.state.seen.presented_ns = None;
        let feedback = self
            .presentation
            .feedback(&self.surface, &self.queue.handle(), ());
        self.state.want = Some(feedback.id());
        self.outstanding = Some(feedback);
        let _ = self.conn.flush();
    }

    /// The clock the compositor names, once it has said.
    pub fn clock(&self) -> Option<u32> {
        self.state.seen.clock
    }

    /// Waits up to `budget` for the `presented` event of the outstanding frame and
    /// returns its timestamp in nanoseconds. The wait reads the socket itself, because
    /// the window is idle between two frames and nothing else would.
    pub fn wait(&mut self, budget: Duration) -> Option<u64> {
        // The timestamp only means something against our own clock: CLOCK_MONOTONIC is
        // the one `latency::monotonic_ns` reads, and anything else would be a number on
        // a different scale reported as if it were not.
        if self.state.seen.clock != Some(1) {
            return None;
        }
        let deadline = Instant::now() + budget;
        loop {
            let _ = self.conn.flush();
            if let Some(guard) = self.conn.prepare_read() {
                let _ = guard.read();
            }
            let _ = self.queue.dispatch_pending(&mut self.state);
            if !self.logged_refresh {
                if let Some(ns) = self.state.seen.refresh_ns {
                    eprintln!("latency: compositor frame period {ns} ns");
                    self.logged_refresh = true;
                }
            }
            if let Some(at) = self.state.seen.presented_ns.take() {
                return Some(at);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_micros(200));
        }
    }
}
