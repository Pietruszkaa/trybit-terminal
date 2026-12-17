//! What `~/.ssh/config` says about its hosts, read far enough to offer them as profiles.
//!
//! The import follows `Include` files and asks the system `ssh -G -F <config> <alias>` for
//! each literal `Host` alias, so `Match` rules, `HostName`, `User`, `Port`, `ProxyJump`
//! and `IdentityFile` resolve the same way they do when `ssh` connects. The alias itself
//! is stored as the profile's host, so the system `ssh` still reads the config file.

use std::path::{Path, PathBuf};

/// One host the file names, with the values a profile takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    /// The alias the `Host` line gives, which is what `ssh` is asked for.
    pub name: String,
    /// The alias stored as the profile's host, so `ssh` reads the config again.
    pub host: String,
    pub user: String,
    pub port: u16,
    pub hops: Vec<String>,
    /// An identity file the config names for this host, when one is named.
    pub key: Option<String>,
}

/// The path of the user's SSH config file, or `None` without a home directory.
pub fn path() -> Option<PathBuf> {
    Some(
        std::env::var_os("HOME")
            .map(PathBuf::from)?
            .join(".ssh/config"),
    )
}

/// The directory the identity file chooser starts in: the user's `~/.ssh`, else home.
pub fn key_directory() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let ssh = home.join(".ssh");
    if ssh.is_dir() {
        ssh
    } else {
        home
    }
}

/// The hosts in `~/.ssh/config`; none when the file is missing or unreadable.
pub fn hosts() -> Vec<Host> {
    let Some(path) = path() else {
        return Vec::new();
    };
    hosts_at(&path)
}

/// The hosts in the config file at `path`, resolved through the system `ssh`.
pub fn hosts_at(path: &Path) -> Vec<Host> {
    let aliases = aliases_at(path);
    let explicit = explicit_keys(path);
    aliases
        .into_iter()
        .filter_map(|alias| resolve(path, &alias, &explicit))
        .collect()
}

/// The hosts in one `ssh_config` text, in the file's order. This is the plain reader for
/// a text with no file beside it; `hosts_at` resolves `Include` and `Match` through `ssh`.
pub fn parse(text: &str) -> Vec<Host> {
    let mut hosts: Vec<Host> = Vec::new();
    let mut current: Vec<Host> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(char::is_whitespace) {
            Some((key, value)) => (key, value.trim()),
            None => match line.split_once('=') {
                Some((key, value)) => (key, value.trim()),
                None => continue,
            },
        };
        let value = value.trim_start_matches('=').trim();
        match key.to_lowercase().as_str() {
            "host" => {
                hosts.append(&mut current);
                for name in value.split_whitespace() {
                    if name.is_empty() || name.contains(['*', '?', '!']) {
                        continue;
                    }
                    current.push(Host {
                        name: name.to_string(),
                        host: name.to_string(),
                        user: String::new(),
                        port: 22,
                        hops: Vec::new(),
                        key: None,
                    });
                }
            }
            "match" => {
                hosts.append(&mut current);
            }
            "hostname" => {
                for host in &mut current {
                    if !value.is_empty() {
                        host.host = value.to_string();
                    }
                }
            }
            "user" => {
                for host in &mut current {
                    host.user = value.to_string();
                }
            }
            "port" => {
                for host in &mut current {
                    if let Ok(port) = value.parse() {
                        host.port = port;
                    }
                }
            }
            "proxyjump" => {
                for host in &mut current {
                    host.hops = value
                        .split(',')
                        .map(str::trim)
                        .filter(|hop| !hop.is_empty() && *hop != "none")
                        .map(str::to_string)
                        .collect();
                }
            }
            "identityfile" => {
                for host in &mut current {
                    if host.key.is_none() && !value.is_empty() {
                        host.key = Some(value.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    hosts.append(&mut current);
    hosts
}

/// Every literal `Host` alias in `path` and the files it includes, in file order.
fn aliases_at(path: &Path) -> Vec<String> {
    let mut seen = Vec::new();
    let mut aliases = Vec::new();
    collect_aliases(path, &mut seen, &mut aliases);
    aliases
}

fn collect_aliases(path: &Path, seen: &mut Vec<PathBuf>, aliases: &mut Vec<String>) {
    let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if seen.contains(&key) {
        return;
    }
    seen.push(key);
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(char::is_whitespace) {
            Some((key, value)) => (key, value.trim()),
            None => match line.split_once('=') {
                Some((key, value)) => (key, value.trim()),
                None => continue,
            },
        };
        let value = value.trim_start_matches('=').trim();
        match key.to_lowercase().as_str() {
            "include" => {
                for pattern in value.split_whitespace() {
                    for included in expand_include(base, pattern) {
                        collect_aliases(&included, seen, aliases);
                    }
                }
            }
            "host" => {
                for name in value.split_whitespace() {
                    if !name.is_empty()
                        && !name.contains(['*', '?', '!'])
                        && !aliases.iter().any(|alias| alias == name)
                    {
                        aliases.push(name.to_string());
                    }
                }
            }
            _ => {}
        }
    }
}

/// Every explicit `IdentityFile` value in `path` and its includes, expanded to a path.
fn explicit_keys(path: &Path) -> Vec<PathBuf> {
    let mut seen = Vec::new();
    let mut keys = Vec::new();
    collect_keys(path, &mut seen, &mut keys);
    keys
}

fn collect_keys(path: &Path, seen: &mut Vec<PathBuf>, keys: &mut Vec<PathBuf>) {
    let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if seen.contains(&key) {
        return;
    }
    seen.push(key);
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(char::is_whitespace) {
            Some((key, value)) => (key, value.trim()),
            None => match line.split_once('=') {
                Some((key, value)) => (key, value.trim()),
                None => continue,
            },
        };
        let value = value.trim_start_matches('=').trim();
        match key.to_lowercase().as_str() {
            "include" => {
                for pattern in value.split_whitespace() {
                    for included in expand_include(base, pattern) {
                        collect_keys(&included, seen, keys);
                    }
                }
            }
            "identityfile" if !value.is_empty() => {
                keys.push(expand_tilde(value, base));
            }
            _ => {}
        }
    }
}

/// Expands an `Include` pattern: `~`, a relative path from the config's directory, and
/// simple `*` and `?` wildcards in the file name.
fn expand_include(base: &Path, pattern: &str) -> Vec<PathBuf> {
    let expanded = expand_tilde(pattern, base);
    let Some(name) = expanded.file_name().and_then(|name| name.to_str()) else {
        return Vec::new();
    };
    if !name.contains(['*', '?']) {
        return vec![expanded];
    }
    let Some(dir) = expanded.parent() else {
        return Vec::new();
    };
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = read
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|candidate| wildcard(name, candidate))
        })
        .map(|entry| entry.path())
        .collect();
    out.sort();
    out
}

fn expand_tilde(value: &str, base: &Path) -> PathBuf {
    let value = value.trim().trim_matches('"');
    if let Some(rest) = value.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            return home.join(rest);
        }
    }
    let path = PathBuf::from(value);
    if path.is_absolute() {
        path
    } else {
        base.join(path)
    }
}

fn wildcard(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut dp = vec![vec![false; t.len() + 1]; p.len() + 1];
    dp[0][0] = true;
    for i in 1..=p.len() {
        if p[i - 1] == '*' {
            dp[i][0] = dp[i - 1][0];
        }
    }
    for i in 1..=p.len() {
        for j in 1..=t.len() {
            dp[i][j] = match p[i - 1] {
                '*' => dp[i - 1][j] || dp[i][j - 1],
                '?' => dp[i - 1][j - 1],
                ch => dp[i - 1][j - 1] && ch == t[j - 1],
            };
        }
    }
    dp[p.len()][t.len()]
}

/// Asks the system `ssh` what `alias` resolves to in `path`.
fn resolve(path: &Path, alias: &str, explicit: &[PathBuf]) -> Option<Host> {
    let output = std::process::Command::new("ssh")
        .arg("-G")
        .arg("-F")
        .arg(path)
        .arg(alias)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut host = Host {
        name: alias.to_string(),
        host: alias.to_string(),
        user: String::new(),
        port: 22,
        hops: Vec::new(),
        key: None,
    };
    let mut identities: Vec<String> = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(' ') else {
            continue;
        };
        let value = value.trim();
        match key.to_lowercase().as_str() {
            // The alias stays the profile host so system `ssh` reads the config again.
            "hostname" => {}
            "user" => host.user = value.to_string(),
            "port" => {
                if let Ok(port) = value.parse() {
                    host.port = port;
                }
            }
            "proxyjump" => {
                host.hops = value
                    .split(',')
                    .map(str::trim)
                    .filter(|hop| !hop.is_empty() && *hop != "none")
                    .map(str::to_string)
                    .collect();
            }
            "identityfile" => identities.push(value.to_string()),
            _ => {}
        }
    }
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    host.key = identities.into_iter().find(|identity| {
        let identity = expand_tilde(identity, base);
        explicit.iter().any(|key| same_path(key, &identity))
    });
    Some(host)
}

fn same_path(a: &Path, b: &Path) -> bool {
    let a = std::fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf());
    let b = std::fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf());
    a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_block_keeps_its_values() {
        let hosts = parse(
            "Host work\n  HostName box.example.org\n  User lester\n  Port 2222\n  ProxyJump gate\n",
        );
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].name, "work");
        assert_eq!(hosts[0].host, "box.example.org");
        assert_eq!(hosts[0].user, "lester");
        assert_eq!(hosts[0].port, 2222);
        assert_eq!(hosts[0].hops, ["gate"]);
    }

    #[test]
    fn a_pattern_is_not_a_host() {
        let hosts = parse("Host *\n  User nobody\nHost *.example.org\nHost real\n");
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].name, "real");
        assert_eq!(hosts[0].host, "real");
        assert_eq!(hosts[0].port, 22);
    }

    #[test]
    fn aliases_follow_include_and_skip_patterns() {
        let dir = std::env::temp_dir().join(format!("trybit-sshcfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("conf.d")).expect("temp dir");
        std::fs::write(
            dir.join("config"),
            "Include conf.d/*\nHost *\n  User nobody\nHost direct\n",
        )
        .expect("config");
        std::fs::write(
            dir.join("conf.d/one"),
            "Host included\n  HostName box.example.org\n",
        )
        .expect("include");
        let aliases = aliases_at(&dir.join("config"));
        assert_eq!(aliases, ["included", "direct"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ssh_resolves_an_alias_and_keeps_the_alias_as_the_host() {
        let dir = std::env::temp_dir().join(format!("trybit-sshresolve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let config = dir.join("config");
        std::fs::write(
            &config,
            "Host work\n  HostName box.example.org\n  User lester\n  Port 2222\n  ProxyJump gate\n  IdentityFile ~/.ssh/id_work\n",
        )
        .expect("config");
        let hosts = hosts_at(&config);
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].name, "work");
        assert_eq!(hosts[0].host, "work", "the alias stays the profile host");
        assert_eq!(hosts[0].user, "lester");
        assert_eq!(hosts[0].port, 2222);
        assert_eq!(hosts[0].hops, ["gate"]);
        assert_eq!(hosts[0].key.as_deref(), Some("~/.ssh/id_work"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
