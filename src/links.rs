//! Links in the terminal: finding the URL under a cell and opening it with the desktop.
//!
//! A URL is read from the visible row's text, and an OSC 8 hyperlink is read from the
//! cell's attributes by the emulator. Opening uses the desktop's own opener with an
//! argument list, never a shell.

/// The URL in `text` that covers character column `col`, when one does.
pub fn at(text: &str, col: usize) -> Option<String> {
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(found) = {
        let rest = &text[from..];
        match (rest.find("http://"), rest.find("https://")) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    } {
        let start = from + found;
        let rest = &text[start..];
        let end = rest
            .char_indices()
            .find(|(_, ch)| ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | '\''))
            .map(|(at, _)| start + at)
            .unwrap_or(text.len());
        let mut url = &text[start..end];
        while url
            .chars()
            .next_back()
            .is_some_and(|ch| matches!(ch, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}'))
        {
            url = &url[..url.len() - 1];
        }
        let end = start + url.len();
        if col >= start && col < end && end > start {
            return Some(url.to_string());
        }
        from = end.max(start + 1).min(bytes.len());
        if from >= bytes.len() {
            break;
        }
    }
    None
}

/// Opens `url` with the desktop's opener. Only HTTP and HTTPS links are opened.
pub fn open(url: &str) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(format!("link: refusing to open '{url}'"));
    }
    std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("link: cannot open {url}: {err}"))
}

#[cfg(test)]
mod tests {
    use super::at;

    #[test]
    fn a_url_is_found_under_its_columns() {
        let line = "see https://example.org/a?b=1, and more";
        let start = line.find("https://").expect("the link");
        let end = start + "https://example.org/a?b=1".len();
        assert_eq!(
            at(line, start).as_deref(),
            Some("https://example.org/a?b=1")
        );
        assert_eq!(
            at(line, end - 1).as_deref(),
            Some("https://example.org/a?b=1")
        );
        assert_eq!(at(line, end), None, "the comma is not part of the link");
        assert_eq!(at(line, 0), None);
    }

    #[test]
    fn a_plain_http_link_is_found_too() {
        assert_eq!(
            at("open http://localhost:8080/x", 8).as_deref(),
            Some("http://localhost:8080/x")
        );
    }
}
