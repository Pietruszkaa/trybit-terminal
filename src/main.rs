//! TryBit Terminal: arguments, then the window.
//!
//! Everything else lives in the library, where it can be tested without a display.

use std::process::ExitCode;

fn main() -> ExitCode {
    match trybit_terminal::app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
