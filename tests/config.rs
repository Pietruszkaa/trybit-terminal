//! The config file: the defaults it writes, what it accepts, and what it refuses.

use std::path::{Path, PathBuf};

use trybit_terminal::config::{Config, DEFAULT_TOML};
use trybit_terminal::keys::Action;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("trybit-config-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp directory");
    dir
}

fn parse(text: &str) -> Result<Config, String> {
    Config::parse(text, Path::new("."))
}

#[test]
fn the_written_default_file_is_the_defaults() {
    let config = parse(DEFAULT_TOML).expect("the committed default file must parse");
    let defaults = Config::default();
    assert_eq!(config.theme_name, defaults.theme_name);
    assert_eq!(config.theme.name, defaults.theme.name);
    assert_eq!(config.font_family, defaults.font_family);
    assert_eq!(config.font_size, defaults.font_size);
    assert_eq!(config.scrollback, defaults.scrollback);
    assert_eq!(config.logo, defaults.logo);
    assert!(defaults.logo, "the logo shows by default");
}

#[test]
fn a_font_that_did_not_build_is_not_recorded() {
    // The window keeps the font it has when a new one does not build, so the config keeps
    // it too; the rest of the new file still applies.
    let old = parse("font_family = \"Adwaita Mono\"\nfont_size = 15.0\n").expect("the old file");
    let new = parse("font_family = \"No Such Face\"\nfont_size = 20.0\ntheme = \"light\"\n")
        .expect("the new file");
    let kept = new.clone().keep_font_of(&old);
    assert_eq!(
        kept.font_family, "Adwaita Mono",
        "the font on screen stays recorded"
    );
    assert_eq!(kept.font_size, 15.0);
    assert_eq!(
        kept.theme_name, new.theme_name,
        "the rest of the file applies"
    );
    assert_eq!(
        new.font_family, "No Such Face",
        "the file itself is untouched"
    );
}

#[test]
fn the_font_settings_are_the_ones_the_file_names() {
    let config = parse(
        "font_weight = 300\nfont_bold_family = \"Adwaita Mono\"\nfont_bold_weight = 800\nmargin = 12\n",
    )
    .expect("four font settings");
    assert_eq!(config.font_weight, 300);
    assert_eq!(config.font_bold_family, "Adwaita Mono");
    assert_eq!(config.font_bold_weight, 800);
    assert_eq!(config.margin, 12);
    assert_eq!(
        config.fonts().bold_family(),
        "Adwaita Mono",
        "bold text names its own family"
    );

    let defaults = Config::default();
    assert_eq!(defaults.font_weight, 400);
    assert_eq!(defaults.font_bold_weight, 700);
    assert_eq!(
        defaults.fonts().bold_family(),
        defaults.font_family,
        "an empty bold family is the normal one"
    );

    for (key, value) in [
        ("font_weight", "50"),
        ("font_bold_weight", "1000"),
        ("margin", "500"),
    ] {
        let err = parse(&format!("{key} = {value}\n")).unwrap_err();
        assert!(err.contains(key), "{err}");
    }
}

#[test]
fn the_disks_are_the_ones_the_file_names() {
    let config = parse("[status]\ndisk_mounts = [\"/\", \"/data\"]\n").expect("two disks");
    assert_eq!(config.disk_mounts, ["/", "/data"]);
    assert_eq!(
        Config::default().disk_mounts,
        ["/"],
        "one disk until the file says otherwise"
    );
    let empty = parse("[status]\ndisk_mounts = []\n").expect("no disks is a choice");
    assert!(empty.disk_mounts.is_empty());
    let err = parse("[status]\ndisk_mounts = [\"data\"]\n").unwrap_err();
    assert!(err.contains("disk_mounts"), "{err}");
}

#[test]
fn a_profile_tab_can_be_kept_open_at_the_end() {
    let kept = parse("[ui]\nclose_profile_tabs = false\n").expect("the switch parses");
    assert!(!kept.close_profile_tabs, "the file keeps the tab");
    assert!(
        parse("").expect("the defaults").close_profile_tabs,
        "a profile tab closes at the end by default"
    );
    assert!(
        kept.to_toml().contains("close_profile_tabs = false"),
        "the switch is written back"
    );
}

#[test]
fn session_restore_has_a_switch_on_by_default() {
    let defaults = parse(DEFAULT_TOML).expect("the default file");
    assert!(defaults.restore_session, "the switch is on by default");
    let kept = parse("[ui]\nrestore_session = false\n").expect("the switch parses");
    assert!(!kept.restore_session, "the file turns it off");
    assert!(
        kept.to_toml().contains("restore_session = false"),
        "the switch is written back"
    );
}

#[test]
fn the_keys_table_names_a_chord_per_action() {
    let config = parse("[keys]\nsidebar = \"ctrl+shift+m\"\n").expect("the table parses");
    assert_eq!(
        config.keys.chord(Action::Sidebar),
        "Ctrl+Shift+M",
        "one spelling for every chord"
    );
    assert_eq!(
        config.keys.chord(Action::NewTab),
        "Ctrl+Shift+T",
        "an action the table does not name keeps its chord"
    );
    assert!(
        config.to_toml().contains("sidebar = \"Ctrl+Shift+M\""),
        "the chord is written back"
    );
}

#[test]
fn a_chord_belongs_to_one_action() {
    let taken = parse("[keys]\nnew_tab = \"Ctrl+Shift+B\"\n").expect_err("a taken chord");
    assert!(
        taken.contains("keys.new_tab") && taken.contains("keys.sidebar"),
        "{taken}"
    );
    let broken = parse("[keys]\ncopy = \"Hyper+C\"\n").expect_err("not a chord");
    assert!(broken.contains("not a chord"), "{broken}");
}

#[test]
fn a_snippet_key_may_not_take_another_chord() {
    let action = parse("[snippets.deploy]\ntext = \"cargo deploy\"\nkey = \"Ctrl+Shift+T\"\n")
        .expect_err("a window action's chord");
    assert!(action.contains("keys.new_tab"), "{action}");
    let twice = parse(
        "[snippets.a]\ntext = \"one\"\nkey = \"Ctrl+Shift+1\"\n\
         [snippets.b]\ntext = \"two\"\nkey = \"ctrl+shift+1\"\n",
    )
    .expect_err("two snippets on one chord");
    assert!(twice.contains("both ask for"), "{twice}");
    let kept = parse("[snippets.a]\ntext = \"one\"\nkey = \"ctrl+shift+1\"\n").expect("a chord");
    assert_eq!(
        kept.snippets[0].key.as_deref(),
        Some("Ctrl+Shift+1"),
        "one spelling for every chord"
    );
}

#[test]
fn snippets_on_separate_profiles_may_share_a_key() {
    let shared = parse(
        "[snippets.a]\ntext = \"one\"\nprofiles = [\"box\"]\nkey = \"Ctrl+1\"\n\
         [snippets.b]\ntext = \"two\"\nprofiles = [\"gate\"]\nkey = \"Ctrl+1\"\n",
    )
    .expect("disjoint pins share a chord");
    assert_eq!(shared.snippets.len(), 2);
    let overlap = parse(
        "[snippets.a]\ntext = \"one\"\nprofiles = [\"box\", \"gate\"]\nkey = \"Ctrl+1\"\n\
         [snippets.b]\ntext = \"two\"\nprofiles = [\"gate\"]\nkey = \"Ctrl+1\"\n",
    )
    .expect_err("one shared pin is a conflict");
    assert!(overlap.contains("both ask for"), "{overlap}");
    let global = parse(
        "[snippets.a]\ntext = \"one\"\nkey = \"Ctrl+1\"\n\
         [snippets.b]\ntext = \"two\"\nprofiles = [\"box\"]\nkey = \"Ctrl+1\"\n",
    )
    .expect_err("a global snippet runs everywhere");
    assert!(global.contains("both ask for"), "{global}");
}

#[test]
fn the_logo_can_be_switched_off() {
    let hidden = parse("[ui]\nlogo = false\n").expect("the logo switch parses");
    assert!(!hidden.logo);
    assert!(hidden.to_toml().contains("logo = false"));
}

#[test]
fn the_old_sidebar_mode_and_width_keys_are_migrated() {
    let old = parse("[ui]\nsidebar = \"unfolded\"\nsidebar_width = 240\n")
        .expect("an old file still loads");
    assert!(old.sidebar, "an old mode word becomes the shown rail");
    let written = old.to_toml();
    assert!(written.contains("sidebar = true\n"), "{written}");
    assert!(!written.contains("sidebar_width"), "{written}");
    let hidden = parse("[ui]\nsidebar = false\n").expect("the switch parses");
    assert!(!hidden.sidebar);
    assert!(hidden.to_toml().contains("sidebar = false"));
    assert!(Config::default().sidebar, "the rail shows by default");
}

#[test]
fn the_sidebar_side_defaults_to_right_and_round_trips() {
    use trybit_terminal::config::SidebarSide;
    let defaults = parse(DEFAULT_TOML).expect("the default file");
    assert_eq!(defaults.sidebar_side, SidebarSide::Right);
    assert_eq!(
        parse("").expect("a file without the key").sidebar_side,
        SidebarSide::Right,
        "a missing key reads as right"
    );
    let left = parse("[ui]\nsidebar_side = \"left\"\n").expect("left parses");
    assert_eq!(left.sidebar_side, SidebarSide::Left);
    let written = left.to_toml();
    assert!(written.contains("sidebar_side = \"left\""), "{written}");
    let back = parse(&written).expect("the written file parses");
    assert_eq!(back.sidebar_side, SidebarSide::Left);
    let bad = parse("[ui]\nsidebar_side = \"top\"\n").expect_err("only two edges exist");
    assert!(
        bad.contains("sidebar_side") && bad.contains("right") && bad.contains("left"),
        "{bad}"
    );
}

#[test]
fn the_language_and_onboarding_keys_round_trip() {
    let defaults = parse(DEFAULT_TOML).expect("the default file");
    assert_eq!(defaults.language, "en");
    assert!(
        defaults.onboarding,
        "the walkthrough is on in a new default file"
    );
    assert!(
        !Config::default().onboarding && !parse("theme = \"dark\"\n").unwrap().onboarding,
        "a file without the key keeps the walkthrough off"
    );
    let off = parse("language = \"en\"\n[ui]\nonboarding = false\n").expect("keys parse");
    assert!(!off.onboarding);
    assert!(off.to_toml().contains("onboarding = false"));
    let on = parse("[ui]\nonboarding = true\n").expect("the switch parses");
    assert!(on.onboarding);
    let err = parse("language = \"xx\"\n").expect_err("an unknown language");
    assert!(err.contains("language"), "{err}");
}

#[test]
fn the_old_sidebar_mode_chord_is_still_read() {
    let config = parse("[keys]\nsidebar_mode = \"ctrl+shift+m\"\n").expect("the old chord name");
    assert_eq!(config.keys.chord(Action::Sidebar), "Ctrl+Shift+M");
    assert!(
        config.to_toml().contains("sidebar = \"Ctrl+Shift+M\""),
        "the new name is written"
    );
}

#[test]
fn a_partial_file_keeps_the_defaults_for_the_rest() {
    let config = parse("font_size = 13.0\n").expect("a partial file is valid");
    assert_eq!(config.font_size, 13.0);
    assert_eq!(config.theme_name, "dark");
    assert!(config.logo);
    assert_eq!(config.scrollback, 3500);
}

#[test]
fn a_file_can_choose_a_theme_by_its_lead() {
    let config = parse("theme = \"light-blue\"\n").expect("a theme name works");
    assert_eq!(config.theme.name, "light-blue");
    assert_eq!(
        config.theme.ui.chev, config.theme.ui.accent,
        "the lead is the chevron's colour"
    );
}

#[test]
fn an_old_theme_name_is_read_as_the_look_it_was() {
    let config = parse("theme = \"trybit-dark\"\n").expect("an old name keeps the window");
    assert_eq!(config.theme_name, "dark");
    let config = parse("theme = \"classic-dark\"\n").expect("an old name keeps the window");
    assert_eq!(config.theme_name, "dark");
    let config = parse("theme = \"trybit-light\"\n").expect("an old name keeps the window");
    assert_eq!(config.theme_name, "light");
}

#[test]
fn an_unknown_key_is_refused_and_names_itself() {
    let err = parse("colour = 1\n").unwrap_err();
    assert!(err.contains("colour"), "the error names the key: {err}");
}

#[test]
fn a_broken_file_is_refused_without_panicking() {
    assert!(parse("theme = \n").is_err());
    assert!(parse("theme = 3\n").is_err());
}

#[test]
fn a_value_out_of_range_is_refused() {
    let err = parse("font_size = 200.0\n").unwrap_err();
    assert!(err.contains("font_size"), "{err}");
    assert!(parse("scrollback = 50001\n").is_err());
    assert!(parse("scrollback = 50000\n").is_ok());
    assert!(parse("font_size = 6.0\n").is_ok());
}

#[test]
fn an_unknown_theme_lists_the_names_it_knows() {
    let err = parse("theme = \"nope\"\n").unwrap_err();
    assert!(
        err.contains("dark-red") && err.contains("light-blue"),
        "{err}"
    );
}

#[test]
fn a_theme_file_beside_the_config_is_loaded() {
    let dir = temp_dir("theme-file");
    std::fs::write(dir.join("mine.toml"), trybit_terminal::theme::DARK_LOOK).expect("write");
    let config = Config::parse("theme = \"mine.toml\"\n", &dir).expect("a theme path loads");
    assert_eq!(config.theme.name, "TryBit dark");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_export_directory_is_the_one_the_file_names() {
    let config = parse("export_dir = \"~/exports\"\n").expect("an export directory");
    assert_eq!(config.export_dir, "~/exports");
    assert_eq!(
        Config::default().export_dir,
        "",
        "beside the program by default"
    );
    let config = parse("export_dir = \"/tmp/trybit\"\n").expect("a path from the root");
    assert_eq!(config.export_dir, "/tmp/trybit");
    let err = parse("export_dir = \"exports\"\n").expect_err("a relative path names no place");
    assert!(err.contains("export_dir"), "{err}");
}

#[test]
fn the_first_run_writes_the_default_file() {
    let dir = temp_dir("first-run");
    let path = dir.join("nested/config.toml");
    let (config, message) = Config::load_or_first_run(&path);
    assert_eq!(config.theme_name, "dark");
    assert!(
        config.onboarding,
        "a newly written first-run config shows the walkthrough"
    );
    let message = message.expect("the first run says what it did");
    assert!(message.contains("wrote"), "{message}");
    assert_eq!(
        std::fs::read_to_string(&path).expect("the file"),
        DEFAULT_TOML
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "the config file is readable only by its owner");
    }
    // And the file it wrote reads back as the same settings.
    let again = Config::load(&path).expect("the written file parses");
    assert_eq!(again.theme_name, config.theme_name);
    assert_eq!(again.logo, config.logo);
    assert!(
        again.onboarding,
        "the written file keeps the walkthrough on"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_broken_file_keeps_the_defaults_and_says_why() {
    let dir = temp_dir("broken");
    let path = dir.join("config.toml");
    std::fs::write(&path, "theme = \n").expect("write");
    let (config, message) = Config::load_or_first_run(&path);
    assert_eq!(config.theme_name, "dark", "the defaults stay");
    let message = message.expect("the failure is reported");
    assert!(message.contains("config.toml"), "{message}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_watch_list_holds_the_config_and_a_theme_file() {
    let dir = temp_dir("watch");
    let path = dir.join("config.toml");
    let builtin = Config::default();
    assert_eq!(
        trybit_terminal::config::watch_paths(&path, &builtin),
        vec![path.clone()]
    );
    std::fs::write(dir.join("mine.toml"), trybit_terminal::theme::DARK_LOOK).expect("write");
    let custom = Config::parse("theme = \"mine.toml\"\n", &dir).expect("theme");
    let paths = trybit_terminal::config::watch_paths(&path, &custom);
    assert_eq!(paths.len(), 2);
    assert_eq!(paths[1], dir.join("mine.toml"));

    // A profile's custom theme file is watched too, without a duplicate entry.
    let profile = Config::parse(
        "theme = \"mine.toml\"\n\n[profiles.box]\ntheme = \"mine.toml\"\ncommand = \"sh\"\n",
        &dir,
    )
    .expect("profile with the same theme file");
    let paths = trybit_terminal::config::watch_paths(&path, &profile);
    assert_eq!(paths, vec![path.clone(), dir.join("mine.toml")]);
    let other = Config::parse(
        "[profiles.box]\ntheme = \"other.toml\"\ncommand = \"sh\"\n",
        &dir,
    )
    .expect("profile with its own theme file");
    let paths = trybit_terminal::config::watch_paths(&path, &other);
    assert_eq!(
        paths,
        vec![path.clone(), dir.join("other.toml")],
        "a profile theme file is polled"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// A reload that switches the theme to a file must start watching that file, or the
/// edits to it would never be seen.
#[test]
fn a_theme_path_change_starts_a_new_watch() {
    use std::sync::mpsc;
    use std::time::Duration;
    use trybit_terminal::config::{self, Config};
    use trybit_terminal::theme::DARK_LOOK;

    let dir = std::env::temp_dir().join(format!("trybit-follow-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("config.toml");
    std::fs::write(&path, "theme = \"dark\"\n").expect("write config");

    let builtin = Config::load(&path).expect("config with a built-in theme");
    let first = config::watch_paths(&path, &builtin);
    assert_eq!(first, vec![path.clone()], "only the config file so far");

    let (tx, _rx) = mpsc::channel::<()>();
    let running = config::watch::spawn(first, Duration::from_millis(100), move || {
        let _ = tx.send(());
    });

    // The user now points the config at a theme file of their own.
    std::fs::write(dir.join("mine.toml"), DARK_LOOK).expect("theme file");
    std::fs::write(&path, "theme = \"mine.toml\"\n").expect("write config");
    let custom = Config::load(&path).expect("config with a theme file");
    let second = config::watch_paths(&path, &custom);
    assert_eq!(second.len(), 2, "the config and the theme file");
    assert!(
        !running.covers(&second),
        "the app must replace the watcher when the list grows"
    );
    drop(running);

    // A watcher over the new list sees an edit of the theme file.
    let (tx, rx) = mpsc::channel::<()>();
    let _fresh = config::watch::spawn(second, Duration::from_millis(100), move || {
        let _ = tx.send(());
    });
    while rx.try_recv().is_ok() {}
    std::fs::write(dir.join("mine.toml"), "").expect("change the theme file");
    rx.recv_timeout(Duration::from_secs(3))
        .expect("an edit to the theme file wakes the app");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_profiles_are_the_ones_the_file_names() {
    let config = parse("[profiles]\nwork = \"fish -l\"\nserver = \"ssh example.org\"\n")
        .expect("a file with two profiles");
    let names: Vec<&str> = config.profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["server", "work"], "in name order");
    assert_eq!(
        config.profiles[0].command, "ssh example.org",
        "each profile is the command it starts"
    );
    assert_eq!(config.profiles[0].colour, None);
    assert_eq!(config.profiles[0].icon, "", "the rail's fallback icon");
}

#[test]
fn a_profile_can_name_its_icon_and_its_colour() {
    let config = parse(
        "[profiles.build]\ncommand = \"cargo watch\"\nicon = \"git-branch\"\ncolour = \"#2f6f4f\"\n",
    )
    .expect("a profile with its own tile");
    let profile = &config.profiles[0];
    assert_eq!(profile.command, "cargo watch");
    assert_eq!(profile.icon, "git-branch");
    assert_eq!(profile.colour.unwrap().to_hex(), "#2f6f4f");
    let err = parse("[profiles.bad]\ncommand = \"sh\"\ncolour = \"green\"\n")
        .expect_err("a colour is hex");
    assert!(err.contains("profiles.bad.colour"), "{err}");
}

#[test]
fn an_ssh_profile_round_trips_and_starts_the_system_ssh() {
    let text = "[profiles.box]\nicon = \"server\"\n\n[profiles.box.ssh]\nhost = \"box.example.org\"\nuser = \"lester\"\nport = 2222\nhops = [\"gate\"]\n";
    let config = parse(text).expect("an SSH profile");
    let profile = &config.profiles[0];
    assert_eq!(profile.name, "box");
    assert!(profile.command.is_empty());
    let ssh = profile.ssh.as_ref().expect("a host");
    assert_eq!(ssh.host, "box.example.org");
    assert_eq!(ssh.port, 2222);
    let (program, args) = profile.start(&config.profiles).expect("something to start");
    assert_eq!(program, "ssh");
    assert_eq!(
        args,
        [
            "-o",
            "StrictHostKeyChecking=ask",
            "-p",
            "2222",
            "-J",
            "gate",
            "lester@box.example.org"
        ]
    );
    let back = parse(&config.to_toml()).expect("the written file");
    assert_eq!(back.profiles, config.profiles);
}

#[test]
fn a_hop_may_name_another_ssh_profile() {
    let text = "[profiles.gate]\n\n[profiles.gate.ssh]\nhost = \"gate.example.org\"\nuser = \"me\"\n\n[profiles.box]\n\n[profiles.box.ssh]\nhost = \"box.example.org\"\nport = 22\nhops = [\"gate\"]\nkey = \"~/.ssh/id_ed25519\"\n";
    let config = parse(text).expect("two SSH profiles");
    let boxed = config
        .profiles
        .iter()
        .find(|profile| profile.name == "box")
        .expect("the box profile");
    assert_eq!(
        boxed.ssh.as_ref().and_then(|ssh| ssh.key.as_deref()),
        Some("~/.ssh/id_ed25519"),
        "the identity file is the profile's own"
    );
    let (program, args) = boxed.start(&config.profiles).expect("something to start");
    assert_eq!(program, "ssh");
    assert_eq!(
        &args[args.len() - 3..],
        ["-J", "me@gate.example.org", "box.example.org"],
        "a hop that names a profile is written as that profile's own target"
    );
    let back = parse(&config.to_toml()).expect("the written file");
    assert_eq!(back.profiles, config.profiles, "the key round trips");
}

#[test]
fn a_snippet_names_its_profiles_and_its_key() {
    let text = "[snippets]\nplain = \"git status\"\n\n\
                [snippets.logs]\ntext = \"journalctl -u box\"\n\
                profiles = [\"box\", \"gate\", \"box\"]\nkey = \"Ctrl+L\"\n";
    let config = parse(text).expect("two snippets");
    let names: Vec<&str> = config.snippets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["logs", "plain"], "in name order");
    let logs = &config.snippets[0];
    assert_eq!(logs.text, "journalctl -u box");
    assert_eq!(logs.pins, ["box", "gate"], "the same pin twice is one pin");
    assert_eq!(logs.key.as_deref(), Some("Ctrl+L"));
    assert!(
        config.snippets[1].pins.is_empty(),
        "the short form has no pins"
    );
    let back = parse(&config.to_toml()).expect("the written file");
    assert_eq!(back.snippets, config.snippets, "a snippet round trips");
}

#[test]
fn a_snippet_with_no_text_is_refused() {
    let err =
        parse("[snippets.empty]\ntext = \"   \"\n").expect_err("a snippet must type something");
    assert!(err.contains("snippets"), "{err}");
}

#[test]
fn a_profile_with_no_command_is_refused() {
    let err = parse("[profiles]\nempty = \"   \"\n").expect_err("a profile must name a command");
    assert!(err.contains("profiles"), "{err}");
}

#[test]
fn a_profile_with_both_a_command_and_ssh_is_refused() {
    let err = parse(
        "[profiles.both]\ncommand = \"sh\"\n\n[profiles.both.ssh]\nhost = \"box.example.org\"\n",
    )
    .expect_err("a profile starts one way, not both");
    assert!(err.contains("both command and ssh"), "{err}");
}

#[test]
fn a_config_written_by_the_panel_reads_back_as_itself() {
    let mut config = parse(DEFAULT_TOML).expect("the committed default file");
    config.profiles.push(trybit_terminal::config::Profile {
        name: "work box".to_string(),
        command: "ssh example.org".to_string(),
        ssh: None,
        icon: "server".to_string(),
        colour: Some(trybit_terminal::colour::Colour {
            r: 47,
            g: 111,
            b: 79,
        }),
        look: Default::default(),
    });
    config.sidebar = false;
    config.onboarding = false;
    config.language = "en".to_string();
    config.margin = 6;
    let back = parse(&config.to_toml()).expect("the file the panel wrote must parse");
    assert_eq!(
        back.profiles, config.profiles,
        "a profile with a space in its name keeps its tile"
    );
    assert!(!back.sidebar);
    assert!(!back.onboarding);
    assert_eq!(back.language, config.language);
    assert_eq!(back.margin, 6);
    assert_eq!(back.theme_name, config.theme_name);
}

#[test]
fn a_profile_can_override_the_theme_and_the_font() {
    use trybit_terminal::profile::{Look, Overrides};
    let text = "[profiles.work]\ncommand = \"sh\"\ntheme = \"light\"\nfont_family = \"DejaVu Sans Mono\"\nfont_size = 16\nfont_weight = 500\n\n[profiles.home]\ncommand = \"sh\"\n";
    let config = parse(text).expect("profiles with look overrides");
    let work = config
        .profiles
        .iter()
        .find(|profile| profile.name == "work")
        .expect("the work profile");
    let home = config
        .profiles
        .iter()
        .find(|profile| profile.name == "home")
        .expect("the home profile");
    assert_eq!(
        work.look,
        Overrides {
            theme: Some("light".to_string()),
            font_family: Some("DejaVu Sans Mono".to_string()),
            font_size: Some(16.0),
            font_weight: Some(500),
            font_bold_family: None,
            font_bold_weight: None,
        }
    );
    assert_eq!(home.look, Overrides::default());
    let resolved = Look::resolve(&config, Some(work));
    assert_eq!(resolved.theme_name, "light");
    assert_eq!(resolved.font_family, "DejaVu Sans Mono");
    assert_eq!(resolved.font_size, 16.0);
    assert_eq!(resolved.font_weight, 500);
    assert_eq!(resolved.font_bold_family, config.font_bold_family);
    let plain = Look::resolve(&config, Some(home));
    assert_eq!(plain.theme_name, config.theme_name);
    assert_eq!(plain.font_family, config.font_family);
    assert_eq!(plain.font_size, config.font_size);
    assert_eq!(Look::resolve(&config, None), plain);
    let back = parse(&config.to_toml()).expect("the written file");
    assert_eq!(back.profiles, config.profiles);
    let err = parse("[profiles.bad]\ncommand = \"sh\"\nfont_size = 100\n")
        .expect_err("a font size outside the range is refused");
    assert!(err.contains("profiles.bad.font_size"), "{err}");
    let err = parse("[profiles.bad]\ncommand = \"sh\"\nfont_weight = 10\n")
        .expect_err("a font weight outside the range is refused");
    assert!(err.contains("profiles.bad.font_weight"), "{err}");
}

#[test]
fn an_ssh_profile_keeps_only_the_keyring_entry_name() {
    let text = "[profiles.box]\ntheme = \"light\"\nfont_size = 14\n\n[profiles.box.ssh]\nhost = \"box.example.org\"\npassword = \"box\"\n";
    let config = parse(text).expect("a profile with a keyring reference");
    assert_eq!(config.profiles[0].look.theme.as_deref(), Some("light"));
    assert_eq!(config.profiles[0].look.font_size, Some(14.0));
    let ssh = config.profiles[0].ssh.as_ref().expect("a host");
    assert_eq!(ssh.password.as_deref(), Some("box"));
    let written = config.to_toml();
    assert!(written.contains("password = \"box\""), "{written}");
    let back = parse(&written).expect("the written file");
    assert_eq!(back.profiles, config.profiles);
}

#[test]
fn the_cursor_shape_and_blink_are_the_ones_the_file_names() {
    use trybit_terminal::config::CursorStyle;
    let defaults = parse(DEFAULT_TOML).expect("the default file");
    assert_eq!(defaults.cursor_style, CursorStyle::Block);
    assert!(defaults.cursor_blink);
    for (name, style) in [
        ("block", CursorStyle::Block),
        ("bar", CursorStyle::Bar),
        ("underline", CursorStyle::Underline),
    ] {
        let config = parse(&format!(
            "cursor_style = \"{name}\"\ncursor_blink = false\n"
        ))
        .expect(name);
        assert_eq!(config.cursor_style, style);
        assert!(!config.cursor_blink);
        assert!(config
            .to_toml()
            .contains(&format!("cursor_style = \"{name}\"")));
    }
    let err = parse("cursor_style = \"beam\"\n").expect_err("unknown style");
    assert!(err.contains("cursor_style"), "{err}");
}

#[test]
fn link_key_and_recent_profiles_round_trip() {
    use trybit_terminal::config::{link_key_matches, link_key_text, parse_link_key};
    let config = parse(
        "[ui]\nlink_key = \"shift+ctrl\"\n\
         recent_profiles = [\"work\", \" home \", \"work\", \"\"]\n",
    )
    .expect("link key and recents");
    assert_eq!(config.link_key, "Ctrl+Shift");
    assert_eq!(config.recent_profiles, ["work", "home"]);
    assert_eq!(link_key_text("ctrl+shift"), Some("Ctrl+Shift".to_string()));
    assert_eq!(parse_link_key(""), Some((false, false, false)));
    assert!(link_key_matches("Ctrl+Shift", true, true, false));
    assert!(!link_key_matches("Ctrl+Shift", true, false, false));
    let back = parse(&config.to_toml()).expect("the written file");
    assert_eq!(back.link_key, config.link_key);
    assert_eq!(back.recent_profiles, config.recent_profiles);
    let err = parse("[ui]\nlink_key = \"Meta\"\n").expect_err("unknown modifier");
    assert!(err.contains("ui.link_key"), "{err}");
}

#[test]
fn the_snippet_group_action_has_its_own_chord() {
    let config = parse(DEFAULT_TOML).expect("the default file");
    assert_eq!(config.keys.chord(Action::SnippetGroup), "Ctrl+Shift+Space");
    let custom = parse("[keys]\nsnippet_group = \"Ctrl+Shift+G\"\n").expect("a chord");
    assert_eq!(custom.keys.chord(Action::SnippetGroup), "Ctrl+Shift+G");
    assert!(custom
        .to_toml()
        .contains("snippet_group = \"Ctrl+Shift+G\""));
}
