//! The SSH child: the argument list, the host key policy and the askpass environment.

use trybit_terminal::config::{Config, Ssh};
use trybit_terminal::ssh;

fn ssh(password: Option<&str>) -> Ssh {
    Ssh {
        host: "box.example.org".to_string(),
        user: "lester".to_string(),
        port: 2222,
        hops: vec!["gate".to_string()],
        key: Some("~/.ssh/id_ed25519".to_string()),
        password: password.map(str::to_string),
    }
}

#[test]
fn a_changed_host_key_is_refused_and_a_new_one_asks() {
    let ssh = ssh(None);
    let (program, args) = ssh.start(&[]);
    assert_eq!(program, "ssh");
    let policy = args
        .windows(2)
        .find(|pair| pair[0] == "-o")
        .map(|pair| pair[1].as_str());
    assert_eq!(policy, Some("StrictHostKeyChecking=ask"));
    assert!(ssh::host_key_refused("Host key verification failed."));
    assert!(ssh::host_key_refused(
        "WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!"
    ));
    assert!(ssh::host_key_refused(
        "Host key for box.example.org has changed and you have requested strict checking."
    ));
    assert!(!ssh::host_key_refused("Connection closed by remote host"));
    assert!(
        !ssh::host_key_refused("the output contains an offending word"),
        "a word alone is not a host key refusal"
    );
}

#[test]
fn the_askpass_environment_names_the_helper_and_entry_never_the_secret() {
    let profile = ssh(Some("box"));
    let env = ssh::env(
        &profile,
        Some(std::path::Path::new("/opt/trybit/trybit-terminal-askpass")),
    );
    let get = |name: &str| {
        env.iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    assert_eq!(
        get("SSH_ASKPASS"),
        Some("/opt/trybit/trybit-terminal-askpass")
    );
    assert_eq!(get("SSH_ASKPASS_REQUIRE"), Some("force"));
    assert_eq!(get(ssh::ASKPASS_ENTRY), Some("box"));
    assert!(ssh::env(&ssh(None), Some(std::path::Path::new("/helper"))).is_empty());
    assert!(ssh::env(&ssh(Some("box")), None).is_empty());
}

#[test]
fn a_profile_with_different_hosts_keeps_both_targets() {
    let config = Config::parse(
        "[profiles.work]\n\n[profiles.work.ssh]\nhost = \"work.example\"\npassword = \"work\"\n\n         [profiles.home]\n\n[profiles.home.ssh]\nhost = \"home.example\"\n",
        std::path::Path::new("."),
    )
    .expect("two SSH profiles");
    let work = config
        .profiles
        .iter()
        .find(|p| p.name == "work")
        .expect("work");
    let home = config
        .profiles
        .iter()
        .find(|p| p.name == "home")
        .expect("home");
    let (_, work_args) = work.start(&config.profiles).expect("work starts");
    let (_, home_args) = home.start(&config.profiles).expect("home starts");
    assert!(work_args.iter().any(|arg| arg == "work.example"));
    assert!(home_args.iter().any(|arg| arg == "home.example"));
    assert!(!work_args.iter().any(|arg| arg == "home.example"));
    assert!(!home_args.iter().any(|arg| arg == "work.example"));
    let password_ref = work.ssh.as_ref().and_then(|ssh| ssh.password.as_deref());
    assert_eq!(password_ref, Some("work"));
}
