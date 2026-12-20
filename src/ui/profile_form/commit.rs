//! Applying the profile popup: keyring changes and the profile value built from the
//! form's fields.

use crate::config::{Profile, Snippet, Ssh};
use crate::profile::Overrides;
use crate::secrets::{self, Secret};

use super::Form;

/// Applies the keyring changes and builds the profile from the form's fields. A keyring
/// failure leaves the form open with an error that names the entry, never the password.
pub(super) fn commit(
    form: &mut Form,
    named: &str,
    port: Option<u16>,
    font_size: Option<f32>,
) -> Result<Profile, String> {
    let forgotten = form.forgotten.clone();
    if !form.allow_keyring {
        // The walkthrough's demo profile never touches the user's keyring.
        form.password.clear();
        form.forgotten = None;
    } else if !form.password.is_empty() {
        let entry = form.credential.clone().unwrap_or_else(|| named.to_string());
        secrets::store(&entry, &Secret::new(form.password.clone()))?;
        if let Some(old) = forgotten.as_deref().filter(|old| *old != entry) {
            secrets::remove(old)?;
        }
        form.password.clear();
        form.credential = Some(entry);
        form.forgotten = None;
    } else if let Some(old) = forgotten {
        secrets::remove(&old)?;
        form.credential = None;
        form.forgotten = None;
    }
    let ssh = Some(Ssh {
        host: form.host.trim().to_string(),
        user: form.user.trim().to_string(),
        port: port.unwrap_or(22),
        hops: form
            .hops
            .split(',')
            .map(str::trim)
            .filter(|hop| !hop.is_empty())
            .map(str::to_string)
            .collect(),
        key: match form.key.trim() {
            "" => None,
            key => Some(key.to_string()),
        },
        password: form.credential.clone(),
    });
    let look = Overrides {
        theme: clean(form.theme.clone()),
        font_family: clean(form.font_family.clone()),
        font_size,
        font_weight: form.base_look.font_weight,
        font_bold_family: form.base_look.font_bold_family.clone(),
        font_bold_weight: form.base_look.font_bold_weight,
    };
    Ok(Profile {
        name: named.to_string(),
        command: String::new(),
        ssh,
        icon: form.icon.trim().to_string(),
        colour: form.colour,
        look,
    })
}

/// The snippet an older command profile becomes: its name and command text, global.
pub(super) fn migrate(form: &Form) -> Snippet {
    let name = form.name.trim();
    Snippet {
        name: if name.is_empty() {
            "command".to_string()
        } else {
            name.to_string()
        },
        text: form.command.trim().to_string(),
        pins: Vec::new(),
        key: None,
    }
}

/// Builds one SSH profile per imported host, giving each a unique name.
pub(super) fn profiles_from_hosts(
    hosts: &[crate::ssh_config::Host],
    existing: &[Profile],
) -> Vec<Profile> {
    let mut names: Vec<String> = existing
        .iter()
        .map(|profile| profile.name.clone())
        .collect();
    let mut out = Vec::new();
    for host in hosts {
        let mut name = host.name.clone();
        let mut suffix = 2;
        while names.contains(&name) {
            name = format!("{}-{suffix}", host.name);
            suffix += 1;
        }
        names.push(name.clone());
        out.push(Profile {
            name,
            command: String::new(),
            ssh: Some(Ssh {
                host: host.host.clone(),
                user: host.user.clone(),
                port: host.port,
                hops: host.hops.clone(),
                key: host.key.clone(),
                password: None,
            }),
            icon: String::new(),
            colour: None,
            look: Overrides::default(),
        });
    }
    out
}

/// A trimmed non-empty string, or `None` so the global setting is inherited.
fn clean(value: String) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Profile, Ssh};
    use crate::profile::Overrides;
    use crate::secrets;
    use crate::ui::profile_form::State;
    use crate::ui::strings;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn ssh_profile(entry: Option<&str>) -> Profile {
        Profile {
            name: "box".to_string(),
            command: String::new(),
            ssh: Some(Ssh {
                host: "box.example.org".to_string(),
                user: "lester".to_string(),
                port: 22,
                hops: Vec::new(),
                key: None,
                password: entry.map(str::to_string),
            }),
            icon: String::new(),
            colour: None,
            look: Overrides::default(),
        }
    }

    fn fake_keyring() -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("trybit-forget-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        let base = dir.join("value");
        let tool = dir.join("secret-tool");
        let script = format!(
            "#!/bin/sh\nbase='{}'\nfor last; do :; done\nfile=\"$base.$last\"\ncase \"$1\" in\n  lookup) [ -f \"$file\" ] && cat \"$file\" || exit 1;;\n  store) cat > \"$file\";;\n  clear) rm -f \"$file\";;\n  *) exit 2;;\nesac\n",
            base.display()
        );
        fs::write(&tool, script).expect("fake tool");
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).expect("chmod");
        (dir, base, tool)
    }

    #[test]
    fn forget_waits_for_save_and_cancel_keeps_the_entry() {
        let (dir, base, tool) = fake_keyring();
        std::env::set_var(secrets::TOOL_ENV, &tool);
        let value = base.with_extension("box");
        fs::write(&value, "old-secret\n").expect("seed entry");
        let profile = ssh_profile(Some("box"));
        let mut state = State::default();

        // Opening Edit shows the saved entry; Forget keeps the entry and shows a pending
        // removal hint until Save.
        state.open_edit(0, &profile);
        let form = state.form.as_mut().expect("form");
        assert_eq!(form.credential.as_deref(), Some("box"));
        assert_eq!(form.password_hint(), strings::PROFILE_FORM_PASSWORD_SAVED);
        assert_eq!(
            form.password_note(),
            Some((strings::PROFILE_FORM_CREDENTIALS, "box"))
        );
        form.forget();
        assert!(
            secrets::exists("box"),
            "Forget does not remove the keyring entry"
        );
        assert_eq!(form.credential, None);
        assert_eq!(form.forgotten.as_deref(), Some("box"));
        assert_eq!(form.password_hint(), strings::PROFILE_FORM_PASSWORD_PENDING);
        assert_eq!(
            form.password_note(),
            Some((strings::PROFILE_FORM_CREDENTIALS_PENDING, "box"))
        );

        // Cancel keeps the keyring entry and its value.
        state.close();
        assert!(secrets::exists("box"));
        assert_eq!(fs::read_to_string(&value).expect("entry"), "old-secret\n");

        // Save after Forget removes the keyring entry and clears the reference.
        state.open_edit(0, &profile);
        let form = state.form.as_mut().expect("form");
        form.forget();
        let saved = commit(form, "box", Some(22), None).expect("save");
        assert_eq!(saved.ssh.expect("ssh").password, None);
        assert!(!secrets::exists("box"), "Save removes the entry");
        assert!(!value.exists(), "the fake tool deleted the value");

        // A new password replaces the saved value under the same entry name.
        fs::write(&value, "old-secret\n").expect("seed entry again");
        state.open_edit(0, &profile);
        let form = state.form.as_mut().expect("form");
        form.password = "new-secret".to_string();
        let saved = commit(form, "box", Some(22), None).expect("save replacement");
        assert_eq!(saved.ssh.expect("ssh").password.as_deref(), Some("box"));
        assert_eq!(
            fs::read_to_string(&value).expect("entry"),
            "new-secret\n",
            "Save replaces the keyring value"
        );

        // An entry removed outside the app reads as unsaved: no note, no Forget, and
        // Save drops the stale reference without calling the keyring.
        fs::remove_file(&value).expect("simulate secret-tool clear");
        state.open_edit(0, &profile);
        let form = state.form.as_mut().expect("form");
        assert_eq!(
            form.credential, None,
            "a missing entry is not shown as saved"
        );
        assert_eq!(form.password_hint(), strings::PROFILE_FORM_PASSWORD_HINT);
        assert_eq!(form.password_note(), None);
        let saved = commit(form, "box", Some(22), None).expect("save stale reference");
        assert_eq!(saved.ssh.expect("ssh").password, None);

        // A broken keyring keeps the error free of the password and names the entry;
        // clearing the password field still saves the profile for system ssh.
        std::env::set_var(secrets::TOOL_ENV, "/definitely/not/secret-tool");
        state.open_edit(0, &profile);
        let form = state.form.as_mut().expect("form");
        assert_eq!(form.credential, None);
        form.password = "s3cr3t-value".to_string();
        let err = commit(form, "box", Some(22), None).expect_err("the keyring fails");
        assert!(err.contains("box"), "{err}");
        assert!(!err.contains("s3cr3t-value"), "{err}");
        assert_eq!(form.password, "s3cr3t-value");
        form.password.clear();
        let saved = commit(form, "box", Some(22), None).expect("save without a password");
        assert_eq!(saved.ssh.expect("ssh").password, None);

        std::env::remove_var(secrets::TOOL_ENV);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_old_command_profile_migrates_to_a_snippet() {
        let profile = Profile {
            name: "build".to_string(),
            command: "cargo watch".to_string(),
            ssh: None,
            icon: String::new(),
            colour: None,
            look: Overrides::default(),
        };
        let mut state = State::default();
        state.open_edit(0, &profile);
        let form = state.form.as_ref().expect("form");
        assert!(
            form.legacy,
            "an older command profile shows the migration path"
        );
        let snippet = migrate(form);
        assert_eq!(snippet.name, "build");
        assert_eq!(snippet.text, "cargo watch");
        assert!(snippet.pins.is_empty());
        assert_eq!(snippet.key, None);
    }

    #[test]
    fn importing_all_hosts_gives_each_profile_a_unique_name() {
        let hosts = vec![crate::ssh_config::Host {
            name: "box".to_string(),
            host: "box".to_string(),
            user: "me".to_string(),
            port: 2222,
            hops: vec!["gate".to_string()],
            key: Some("~/.ssh/id_box".to_string()),
        }];
        let existing = vec![ssh_profile(None)];
        let profiles = profiles_from_hosts(&hosts, &existing);
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "box-2");
        let ssh = profiles[0].ssh.as_ref().expect("ssh");
        assert_eq!(ssh.host, "box");
        assert_eq!(ssh.user, "me");
        assert_eq!(ssh.port, 2222);
        assert_eq!(ssh.hops, ["gate"]);
        assert_eq!(ssh.key.as_deref(), Some("~/.ssh/id_box"));
    }
}
