//! The built-in demo config: three local profiles that run a short start script from
//! the system temp folder, four harmless snippets that cover every option, and the
//! demo keys. Nothing here is read from or written to the user's files.

use std::path::{Path, PathBuf};

use crate::config::{Config, Profile, Snippet};
use crate::keys::{Action, Keys};
use crate::ui::strings;

/// The demo data and the temp folder that holds its start script. Dropping it removes
/// the folder.
pub struct Demo {
    pub config: Config,
    dir: PathBuf,
}

impl Demo {
    /// Builds the demo config from the user's config: the user's look and window
    /// settings stay, while profiles, snippets and keys are replaced.
    pub fn build(user: &Config) -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!(
            "trybit-walkthrough-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|since| since.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir)
            .map_err(|err| format!("walkthrough: cannot create {}: {err}", dir.display()))?;
        let script = dir.join("start.sh");
        let text = format!(
            r#"#!/bin/sh
printf '%s\n' '{title}'
printf '%s\n' '{hint}'
i=1
while [ "$i" -le 40 ]; do
    printf 'demo: sample line %02d\n' "$i"
    i=$((i + 1))
done
exec "${{SHELL:-/bin/sh}}" -i
"#,
            title = strings::ONBOARDING_DEMO_TERMINAL_TITLE,
            hint = strings::ONBOARDING_DEMO_TERMINAL_HINT,
        );
        if let Err(err) = std::fs::write(&script, text) {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!(
                "walkthrough: cannot write {}: {err}",
                script.display()
            ));
        }

        let mut config = user.clone();
        config.profiles = demo_profiles(&script);
        config.snippets = demo_snippets();
        config.keys = demo_keys();
        // The status bar step has a bar to switch, and the rail has tiles to press.
        config.status_bar = true;
        config.sidebar = true;
        config.recent_profiles.clear();
        Ok(Self { config, dir })
    }

    /// The temp folder that holds the demo start script.
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for Demo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn demo_profiles(script: &Path) -> Vec<Profile> {
    // Profile commands split on whitespace, so the temp path is kept plain: the
    // system temp folder on Linux has no spaces, and the file name has none either.
    let command = format!("sh {}", script.display());
    let entries: [(&str, &str); 3] = [
        (strings::ONBOARDING_DEMO_SHELL, "terminal"),
        (strings::ONBOARDING_DEMO_LOGS, "folder"),
        (strings::ONBOARDING_DEMO_BOX, "home"),
    ];
    entries
        .iter()
        .map(|(name, icon)| Profile {
            name: (*name).to_string(),
            command: command.clone(),
            ssh: None,
            icon: (*icon).to_string(),
            colour: None,
            look: Default::default(),
        })
        .collect()
}

fn demo_snippets() -> Vec<Snippet> {
    vec![
        // Global with a key.
        Snippet {
            name: strings::ONBOARDING_DEMO_SNIPPET_STATUS.to_string(),
            text: strings::ONBOARDING_DEMO_SNIPPET_STATUS_TEXT.to_string(),
            pins: Vec::new(),
            key: Some(strings::ONBOARDING_DEMO_KEY_GLOBAL.to_string()),
        },
        // Pinned to the active demo profile with a key.
        Snippet {
            name: strings::ONBOARDING_DEMO_SNIPPET_LOGS.to_string(),
            text: strings::ONBOARDING_DEMO_SNIPPET_LOGS_TEXT.to_string(),
            pins: vec![strings::ONBOARDING_DEMO_SHELL.to_string()],
            key: Some(strings::ONBOARDING_DEMO_KEY_PINNED.to_string()),
        },
        // Global without a key.
        Snippet {
            name: strings::ONBOARDING_DEMO_SNIPPET_WHERE.to_string(),
            text: strings::ONBOARDING_DEMO_SNIPPET_WHERE_TEXT.to_string(),
            pins: Vec::new(),
            key: None,
        },
        // Pinned to another demo profile without a key.
        Snippet {
            name: strings::ONBOARDING_DEMO_SNIPPET_HOST.to_string(),
            text: strings::ONBOARDING_DEMO_SNIPPET_HOST_TEXT.to_string(),
            pins: vec![strings::ONBOARDING_DEMO_LOGS.to_string()],
            key: None,
        },
    ]
}

/// The window chords the walkthrough steps use, at their defaults, so the steps do not
/// depend on the user's keymap.
fn demo_keys() -> Keys {
    let mut keys = Keys::default();
    for action in Action::ALL {
        keys.set(action, action.chord().to_string());
    }
    keys
}
