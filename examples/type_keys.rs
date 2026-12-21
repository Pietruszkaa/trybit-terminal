//! Sends keys to the focused window of a Wayland session, for the latency harness.
//!
//! It uses `org_kde_kwin_fake_input`, the protocol the measurement plan names: the
//! keys go to the focused surface of the session it is pointed at, so a private
//! compositor keeps them away from the owner's windows.
//!
//! Usage:
//!   `type_keys [count] [gap_ms]` sends `A`, and `Enter` every 40 keys.
//!   `type_keys actions <gap_ms> <action>...` sends the window chords the feature
//!   benchmark names: `palette`, `settings`, `sidebar`, `snippet_group`,
//!   `split_horizontal`, `split_vertical`, `close_pane`, `new_tab` or `escape`.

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

/// Linux input codes: `KEY_A`, `KEY_ENTER`, the modifiers and the chord keys.
const KEY_A: u32 = 30;
const KEY_ENTER: u32 = 28;
const KEY_ESC: u32 = 1;
const KEY_LEFTCTRL: u32 = 29;
const KEY_LEFTSHIFT: u32 = 42;
const KEY_P: u32 = 25;
const KEY_S: u32 = 31;
const KEY_B: u32 = 48;
const KEY_D: u32 = 32;
const KEY_E: u32 = 18;
const KEY_W: u32 = 17;
const KEY_T: u32 = 20;
const KEY_SPACE: u32 = 57;

fn chord(action: &str) -> Option<(bool, bool, u32)> {
    Some(match action {
        "escape" => (false, false, KEY_ESC),
        "palette" => (true, true, KEY_P),
        "settings" => (true, true, KEY_S),
        "sidebar" => (true, true, KEY_B),
        "snippet_group" => (true, true, KEY_SPACE),
        "split_horizontal" => (true, true, KEY_D),
        "split_vertical" => (true, true, KEY_E),
        "close_pane" => (true, true, KEY_W),
        "new_tab" => (true, true, KEY_T),
        _ => return None,
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let actions = args.first().is_some_and(|arg| arg == "actions");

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

    let mut send = |code: u32, pressed: bool| {
        fake.keyboard_key(code, u32::from(pressed));
        if let Err(err) = queue.roundtrip(&mut state) {
            eprintln!("the session closed while sending key {code}: {err}");
            std::process::exit(6);
        }
    };

    if actions {
        let gap_ms: u64 = args
            .get(1)
            .and_then(|value| value.parse().ok())
            .unwrap_or(400);
        let names = &args[2..];
        if names.is_empty() {
            eprintln!("usage: type_keys actions <gap_ms> <action>...");
            std::process::exit(7);
        }
        for name in names {
            let Some((ctrl, shift, key)) = chord(name) else {
                eprintln!("unknown action: {name}");
                std::process::exit(7);
            };
            if ctrl {
                send(KEY_LEFTCTRL, true);
            }
            if shift {
                send(KEY_LEFTSHIFT, true);
            }
            send(key, true);
            send(key, false);
            if shift {
                send(KEY_LEFTSHIFT, false);
            }
            if ctrl {
                send(KEY_LEFTCTRL, false);
            }
            std::thread::sleep(Duration::from_millis(gap_ms));
        }
        println!(
            "sent {} action chord(s) with a {gap_ms} ms gap",
            names.len()
        );
        return;
    }

    let count: usize = args
        .first()
        .and_then(|value| value.parse().ok())
        .unwrap_or(200);
    let gap_ms: u64 = args
        .get(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(200);
    for index in 0..count {
        send(KEY_A, true);
        send(KEY_A, false);
        if (index + 1) % 40 == 0 {
            send(KEY_ENTER, true);
            send(KEY_ENTER, false);
        }
        std::thread::sleep(Duration::from_millis(gap_ms));
    }
    println!("sent {count} keys with a {gap_ms} ms gap");
}
