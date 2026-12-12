//! Sends keys to the focused window of a Wayland session, for the latency harness.
//!
//! It uses `org_kde_kwin_fake_input`, the protocol the measurement plan names: the
//! keys go to the focused surface of the session it is pointed at, so a private
//! compositor keeps them away from the owner's windows.
//!
//! Usage: `type_keys [count] [gap_ms]`, with `WAYLAND_DISPLAY` set.

use std::time::Duration;

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::OrgKdeKwinFakeInput;

struct State;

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

impl Dispatch<OrgKdeKwinFakeInput, ()> for State {
    fn event(
        _: &mut Self,
        _: &OrgKdeKwinFakeInput,
        _: <OrgKdeKwinFakeInput as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// Linux input codes: `KEY_A`, `KEY_ENTER`.
const KEY_A: u32 = 30;
const KEY_ENTER: u32 = 28;

fn main() {
    let mut args = std::env::args().skip(1);
    let count: usize = args
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(200);
    let gap_ms: u64 = args
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(200);

    let conn = match Connection::connect_to_env() {
        Ok(conn) => conn,
        Err(err) => {
            eprintln!("cannot connect: {err}");
            std::process::exit(2);
        }
    };
    let (globals, mut queue) = match registry_queue_init::<State>(&conn) {
        Ok(pair) => pair,
        Err(err) => {
            eprintln!("cannot read the registry: {err}");
            std::process::exit(3);
        }
    };
    let qh = queue.handle();
    let fake: OrgKdeKwinFakeInput = match globals.bind(&qh, 1..=5, ()) {
        Ok(fake) => fake,
        Err(err) => {
            eprintln!("the session has no fake input: {err}");
            std::process::exit(4);
        }
    };
    let mut state = State;
    fake.authenticate(
        "trybit-latency".to_string(),
        "input latency measurement".to_string(),
    );
    if let Err(err) = queue.roundtrip(&mut state) {
        eprintln!("cannot authenticate: {err}");
        std::process::exit(5);
    }

    for index in 0..count {
        fake.keyboard_key(KEY_A, 1);
        fake.keyboard_key(KEY_A, 0);
        if (index + 1) % 40 == 0 {
            fake.keyboard_key(KEY_ENTER, 1);
            fake.keyboard_key(KEY_ENTER, 0);
        }
        if let Err(err) = queue.roundtrip(&mut state) {
            eprintln!("the session closed after {index} keys: {err}");
            std::process::exit(6);
        }
        std::thread::sleep(Duration::from_millis(gap_ms));
    }
    println!("sent {count} keys with a {gap_ms} ms gap");
}
