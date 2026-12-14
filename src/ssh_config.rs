//! What `~/.ssh/config` says about its hosts, read far enough to offer them as profiles.
//!
//! Only the four keys a profile needs are read: `HostName`, `User`, `Port` and
//! `ProxyJump`. A `Host` line with a pattern (`*`, `?`, `!`) names a rule rather than a
//! host, so it is skipped. The file's own `Include` lines are not followed.

use std::path::PathBuf;

/// One host the file names, with the values a profile takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    /// The name the `Host` line gives, which is what `ssh` is asked for.
    pub name: String,
    pub host: String,
    pub user: String,
    pub port: u16,
    pub hops: Vec<String>,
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
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(_) => Vec::new(),
    }
}

/// The hosts in one `ssh_config` text, in the file's order.
pub fn parse(text: &str) -> Vec<Host> {
    let mut hosts: Vec<Host> = Vec::new();
    let mut current: Option<Host> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // The key and the value are split on the first space or `=`; ssh_config accepts
        // both, and a value may hold spaces.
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
                if let Some(host) = current.take() {
                    hosts.push(host);
                }
                // Only the first pattern, and only when it is a real name.
                let name = value.split_whitespace().next().unwrap_or_default();
                if name.is_empty() || name.contains(['*', '?', '!']) {
                    continue;
                }
                current = Some(Host {
                    name: name.to_string(),
                    host: name.to_string(),
                    user: String::new(),
                    port: 22,
                    hops: Vec::new(),
                });
            }
            "hostname" => {
                if let Some(host) = &mut current {
                    if !value.is_empty() {
                        host.host = value.to_string();
                    }
                }
            }
            "user" => {
                if let Some(host) = &mut current {
                    host.user = value.to_string();
                }
            }
            "port" => {
                if let Some(host) = &mut current {
                    if let Ok(port) = value.parse() {
                        host.port = port;
                    }
                }
            }
            "proxyjump" => {
                if let Some(host) = &mut current {
                    host.hops = value
                        .split(',')
                        .map(str::trim)
                        .filter(|hop| !hop.is_empty() && *hop != "none")
                        .map(str::to_string)
                        .collect();
                }
            }
            _ => {}
        }
    }
    if let Some(host) = current {
        hosts.push(host);
    }
    hosts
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
}
