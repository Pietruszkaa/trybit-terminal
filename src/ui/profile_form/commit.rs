//! Applying the profile popup: keyring changes and the profile value built from the
//! form's fields.

use crate::config::{Profile, Ssh};
use crate::profile::Overrides;
use crate::secrets::{self, Secret};

use super::{Form, Kind};

/// Applies the keyring changes and builds the profile from the form's fields. A keyring
/// failure leaves the form open with an error that names the entry, never the password.
pub(super) fn commit(
    form: &mut Form,
    named: &str,
    port: Option<u16>,
    font_size: Option<f32>,
) -> Result<Profile, String> {
    if form.kind == Kind::Ssh {
        let forgotten = form.forgotten.clone();
        if !form.password.is_empty() {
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
    }
    let ssh = match form.kind {
        Kind::Ssh => Some(Ssh {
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
        }),
        Kind::Custom => None,
    };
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
        command: if ssh.is_some() {
            String::new()
        } else {
            form.command.trim().to_string()
        },
        ssh,
        icon: form.icon.trim().to_string(),
        colour: form.colour,
        look,
    })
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

        std::env::remove_var(secrets::TOOL_ENV);
        let _ = fs::remove_dir_all(dir);
    }
}
