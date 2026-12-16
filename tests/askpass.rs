//! The askpass helper reads the name from the environment, loads the keyring entry and
//! prints only the value on stdout.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

#[test]
fn the_askpass_helper_prints_the_secret_and_nothing_else() {
    let dir = std::env::temp_dir().join(format!("trybit-askpass-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("temp dir");
    let store = dir.join("value");
    let log = dir.join("args.log");
    let tool = dir.join("secret-tool");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nbase='{}'\nfor last; do :; done\nfile=\"$base.$last\"\ncase \"$1\" in\n  lookup) [ -f \"$file\" ] && cat \"$file\" || exit 1;;\n  store) cat > \"$file\"; exit 0;;\n  clear) rm -f \"$file\"; exit 0;;\n  *) exit 2;;\nesac\n",
        log.display(),
        store.display()
    );
    fs::write(&tool, script).expect("fake secret-tool");
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).expect("executable fake");
    fs::write(
        format!("{}.box", store.display()),
        "correct horse battery staple\n",
    )
    .expect("stored secret");
    let helper = env!("CARGO_BIN_EXE_trybit-terminal-askpass");
    let out = Command::new(helper)
        .env("TRYBIT_SECRET_TOOL", &tool)
        .env("TRYBIT_ASKPASS_SECRET", "box")
        .output()
        .expect("run askpass");
    assert!(out.status.success(), "exit {:?}", out.status.code());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "correct horse battery staple\n",
        "only the secret is written to stdout"
    );
    let args = fs::read_to_string(&log).expect("the fake tool's arguments");
    assert!(
        args.contains("lookup service trybit-terminal username box"),
        "{args}"
    );
    assert!(
        !args.contains("correct horse"),
        "the secret is not in argv: {args}"
    );

    let missing = Command::new(helper)
        .env("TRYBIT_SECRET_TOOL", &tool)
        .env("TRYBIT_ASKPASS_SECRET", "missing")
        .output()
        .expect("run askpass");
    assert!(!missing.status.success(), "a missing entry fails");
    assert!(missing.stdout.is_empty(), "and prints no value");
    assert!(missing.stderr.is_empty(), "and says nothing on stderr");
    let _ = fs::remove_dir_all(dir);
}
