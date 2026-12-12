//! The phase 2 check: feed VT fixtures through the emulator and print the final screen.
//!
//! It is a check, not the product. The window is `trybit-terminal`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use trybit_terminal::emulator::{Emulator, Geometry, Policy};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let targets = if args.is_empty() {
        vec![PathBuf::from("tests/fixtures")]
    } else {
        args.iter().map(PathBuf::from).collect()
    };

    let mut fixtures = Vec::new();
    for target in &targets {
        match collect(target) {
            Ok(mut found) => fixtures.append(&mut found),
            Err(message) => {
                eprintln!("{message}");
                return ExitCode::FAILURE;
            }
        }
    }
    fixtures.sort();

    if fixtures.is_empty() {
        eprintln!("no .vt fixtures found in the given paths");
        return ExitCode::FAILURE;
    }

    let mut failures = 0;
    for path in &fixtures {
        match run(path) {
            Ok(screen) => {
                println!("=== {}", path.display());
                for line in &screen.lines {
                    println!("{line}");
                }
                println!(
                    "--- {} rows visible, {} rows in scrollback",
                    screen.lines.len(),
                    screen.scrollback
                );
                println!();
            }
            Err(message) => {
                eprintln!("{}: {message}", path.display());
                failures += 1;
            }
        }
    }

    if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

struct Screen {
    lines: Vec<String>,
    scrollback: usize,
}

fn run(path: &Path) -> Result<Screen, String> {
    let bytes = fs::read(path).map_err(|err| format!("cannot read: {err}"))?;
    let mut emulator = Emulator::new(Geometry::default(), Policy::default());
    emulator.feed(&bytes);
    Ok(Screen {
        lines: emulator.visible_lines(),
        scrollback: emulator.scrollback_rows(),
    })
}

fn collect(target: &Path) -> Result<Vec<PathBuf>, String> {
    let metadata = fs::metadata(target).map_err(|err| format!("{}: {err}", target.display()))?;
    if metadata.is_file() {
        return Ok(vec![target.to_path_buf()]);
    }
    let mut found = Vec::new();
    let entries = fs::read_dir(target).map_err(|err| format!("{}: {err}", target.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("{}: {err}", target.display()))?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "vt") {
            found.push(path);
        }
    }
    Ok(found)
}
