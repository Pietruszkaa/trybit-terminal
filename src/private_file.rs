//! Private files: the config, session and export text written for the owner only.
//!
//! On Unix every file is created with mode 0600, so another local user cannot read
//! session scrollback, snippets, profile metadata or an exported screen, and new
//! directories are created with mode 0700. Existing directories keep their mode.
//! Session writes and exports use a brand-new file and never open an existing path or
//! follow a symlink there.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Creates a new file at `path`, failing when it already exists, with mode 0600 on
/// Unix. Because it never opens an existing file, it does not follow a symlink.
fn create_new(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}

/// Creates a new file with `text`; a failed write removes it again.
fn write_new(path: &Path, text: &str) -> io::Result<()> {
    let mut file = create_new(path)?;
    if let Err(err) = file.write_all(text.as_bytes()).and_then(|()| file.flush()) {
        let _ = fs::remove_file(path);
        return Err(err);
    }
    Ok(())
}

/// Creates `dir` and its missing parents, with mode 0700 on new directories on Unix.
pub fn create_dir(dir: &Path) -> Result<(), String> {
    #[cfg(unix)]
    let result = {
        use std::os::unix::fs::DirBuilderExt as _;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    };
    #[cfg(not(unix))]
    let result = fs::create_dir_all(dir);
    result.map_err(|err| format!("cannot create {}: {err}", dir.display()))
}

/// Writes `text` over `path` with mode 0600 on Unix. A symlinked config keeps its
/// link, as a writer that replaces the file's content does.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        create_dir(dir)?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|err| format!("cannot write {}: {err}", path.display()))?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.flush())
        .map_err(|err| format!("cannot write {}: {err}", path.display()))?;
    // A file created before this rule existed may still be readable by others.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|err| format!("cannot protect {}: {err}", path.display()))?;
    }
    Ok(())
}

/// Writes `text` through a new temporary file beside `path`, then renames it into
/// place. The target ends with mode 0600 on Unix.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        create_dir(dir)?;
    }
    let temp = temp_path(path);
    if let Err(err) = write_new(&temp, text) {
        return Err(format!("cannot write {}: {err}", path.display()));
    }
    if let Err(err) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(format!("cannot write {}: {err}", path.display()));
    }
    Ok(())
}

/// Writes `text` to a new `dir/<stem>.txt`, adding `-2`, `-3` and so on when that
/// name is taken. The file is mode 0600 on Unix and never replaces an existing file
/// or follows a symlink.
pub fn write_new_txt(dir: &Path, stem: &str, text: &str) -> Result<PathBuf, String> {
    let mut last = String::new();
    for number in 1..=1000 {
        let name = if number == 1 {
            format!("{stem}.txt")
        } else {
            format!("{stem}-{number}.txt")
        };
        let path = dir.join(name);
        match write_new(&path, text) {
            Ok(()) => return Ok(path),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                last = err.to_string();
            }
            Err(err) => return Err(format!("cannot write {}: {err}", path.display())),
        }
    }
    Err(format!(
        "cannot write a new file in {}: {last}",
        dir.display()
    ))
}

/// A sibling path for the temporary file, unique to this process and instant.
fn temp_path(path: &Path) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or(0);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "trybit".to_string());
    path.with_file_name(format!(".{name}.tmp-{}-{stamp}", std::process::id()))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn an_export_never_replaces_a_file_or_follows_a_symlink() {
        let dir = std::env::temp_dir().join(format!("trybit-private-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        let first = write_new_txt(&dir, "trybit-1", "first").expect("the first export");
        assert_eq!(
            first.file_name().and_then(|n| n.to_str()),
            Some("trybit-1.txt")
        );
        assert_eq!(
            fs::metadata(&first).expect("metadata").permissions().mode() & 0o777,
            0o600,
            "the export is readable only by its owner"
        );
        let target = dir.join("target");
        fs::write(&target, "keep").expect("target");
        std::os::unix::fs::symlink(&target, dir.join("trybit-1-2.txt")).expect("symlink");
        let second = write_new_txt(&dir, "trybit-1", "second").expect("a new name");
        assert_eq!(
            second.file_name().and_then(|n| n.to_str()),
            Some("trybit-1-3.txt"),
            "the existing file and the symlink are both skipped"
        );
        assert_eq!(
            fs::read_to_string(&first).expect("the first export"),
            "first"
        );
        assert_eq!(fs::read_to_string(&target).expect("the target"), "keep");
        let _ = fs::remove_dir_all(&dir);
    }
}
