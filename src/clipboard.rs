//! The desktop's clipboard: copy and paste of plain text.
//!
//! The terminal owns the clipboard (ADR 0008 keeps egui's own off), so this is the one
//! place that talks to it. `arboard` is MIT or Apache-2.0 and speaks Wayland, X11 and the
//! other desktops with one API. A clipboard that cannot be opened is a message, not a
//! crash: a copy on a machine with no clipboard loses nothing that was on the screen.

/// Puts `text` on the clipboard.
pub fn copy(text: &str) -> Result<(), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|err| format!("no clipboard to copy to: {err}"))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|err| format!("cannot copy: {err}"))
}

/// The clipboard's text. Empty when the clipboard holds none, which is what a paste of
/// nothing should do.
pub fn paste() -> Result<String, String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|err| format!("no clipboard to paste from: {err}"))?;
    match clipboard.get_text() {
        Ok(text) => Ok(text),
        Err(arboard::Error::ContentNotAvailable) => Ok(String::new()),
        Err(err) => Err(format!("cannot paste: {err}")),
    }
}
