//! The theme files and the rule that keeps colours in them.

use std::path::{Path, PathBuf};

use trybit_terminal::theme::{Theme, ANSI_NAMES, BUILTINS};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read the source tree") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn every_builtin_theme_parses_and_covers_the_sixteen_ansi_colours() {
    assert_eq!(BUILTINS.len(), 2);
    for (name, text) in BUILTINS {
        let theme = Theme::parse(text).unwrap_or_else(|err| panic!("{name}: {err}"));
        assert_eq!(theme.ansi.len(), ANSI_NAMES.len());
        assert!(!theme.name.is_empty());
    }
}

#[test]
fn a_theme_missing_a_token_is_refused() {
    let text = BUILTINS[0].1.replace("led3 =", "led_3 =");
    let err = Theme::parse(&text).unwrap_err();
    assert!(err.contains("led_3") || err.contains("led3"), "{err}");
}

#[test]
fn no_colour_literal_lives_outside_the_colour_type() {
    // The rule from the style guide: colours come from a tokens file, and the only
    // Rust file that may spell one out is the colour type itself.
    let root = Path::new("src");
    let mut files = Vec::new();
    rust_files(root, &mut files);
    let mut found = Vec::new();
    for path in files {
        if path.ends_with("src/colour.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read");
        for (number, line) in text.lines().enumerate() {
            let hash = line.match_indices('#').any(|(at, _)| {
                let rest = &line[at + 1..at + 1 + 6.min(line.len() - at - 1)];
                rest.len() == 6 && rest.chars().all(|c| c.is_ascii_hexdigit())
            });
            let literal = line
                .split(|c: char| !c.is_ascii_hexdigit() && c != 'x')
                .any(|word| {
                    word.len() == 8
                        && word.starts_with("0x")
                        && word[2..].chars().all(|c| c.is_ascii_hexdigit())
                });
            if hash || literal {
                found.push(format!(
                    "{}:{}: {}",
                    path.display(),
                    number + 1,
                    line.trim()
                ));
            }
        }
    }
    assert!(
        found.is_empty(),
        "colours belong in assets/themes/*.toml, not in the code:\n{}",
        found.join("\n")
    );
}
