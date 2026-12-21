//! The machine's own numbers for the status bar: processor load, memory, disk use and
//! network speed.
//!
//! Nothing here is guessed. The numbers come from `/proc` and from `statvfs`, and the two
//! that only make sense as a difference (processor load and network speed) are measured
//! between two samples. The parsers are pure, so a sample file can be tested without the
//! machine that wrote it.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// One mounted filesystem that holds data a terminal user cares about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    pub mount: String,
    pub used: u64,
    pub total: u64,
}

/// The numbers of one sample. A field is zero when it is not known yet, which is what the
/// first sample of a difference reads.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stats {
    /// Processor load since the sample before, 0.0 to 100.0.
    pub cpu: f32,
    pub memory_used: u64,
    pub memory_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second, received and sent, over every interface but the loopback.
    pub rx: f64,
    pub tx: f64,
}

/// Keeps the sample before, so the two numbers that need a difference have one.
pub struct Sampler {
    stats: Stats,
    cpu: Option<(u64, u64)>,
    net: Option<(u64, u64)>,
    at: Option<Instant>,
    period: Duration,
    /// The mounts the config names, measured once a period.
    mounts: Vec<String>,
    /// Counts the samples whose numbers changed.
    generation: u64,
}

/// The disk a fresh window watches before the config says otherwise.
pub const DEFAULT_MOUNT: &str = "/";

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Sampler {
    pub fn new() -> Self {
        Self {
            stats: Stats::default(),
            cpu: None,
            net: None,
            at: None,
            period: Duration::from_millis(1000),
            mounts: vec![DEFAULT_MOUNT.to_string()],
            generation: 0,
        }
    }

    /// Watches these mounts from the next sample on. An empty list is kept as it is:
    /// the owner asked for no disks.
    pub fn set_mounts(&mut self, mounts: Vec<String>) {
        if mounts == self.mounts {
            return;
        }
        self.mounts = mounts;
        // Read again on the next frame, so the band shows the new disks at once.
        self.at = None;
    }

    /// The last numbers, without reading anything. A frame that must stay short uses
    /// this, and the sample is refreshed after the frame instead.
    pub fn current(&self) -> &Stats {
        &self.stats
    }

    /// Counts the samples whose numbers changed, so a frame can tell whether the band
    /// needs to draw again without cloning `Stats`.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The numbers, read again at most once a period. Reading them costs a few small
    /// files and one `statvfs` per disk, so a frame that comes sooner keeps the last ones.
    pub fn stats(&mut self) -> &Stats {
        let due = self
            .at
            .map(|at| at.elapsed() >= self.period)
            .unwrap_or(true);
        if due {
            self.refresh();
        }
        &self.stats
    }

    fn refresh(&mut self) {
        let before = self.stats.clone();
        let now = Instant::now();
        let since = self
            .at
            .map(|at| now.duration_since(at).as_secs_f64())
            .unwrap_or(0.0);

        if let Some((busy, total)) = read("/proc/stat").and_then(|text| cpu_times(&text)) {
            if let (Some((busy_before, total_before)), true) = (self.cpu, since > 0.0) {
                let busy = busy.saturating_sub(busy_before) as f64;
                let total = total.saturating_sub(total_before) as f64;
                if total > 0.0 {
                    self.stats.cpu = (busy / total * 100.0) as f32;
                }
            }
            self.cpu = Some((busy, total));
        }

        if let Some((used, total)) = read("/proc/meminfo").and_then(|text| memory(&text)) {
            self.stats.memory_used = used;
            self.stats.memory_total = total;
        }

        self.stats.disks = disks(&self.mounts, disk_usage);

        if let Some((rx, tx)) = read("/proc/net/dev").and_then(|text| net_totals(&text)) {
            if let (Some((rx_before, tx_before)), true) = (self.net, since > 0.0) {
                self.stats.rx = rx.saturating_sub(rx_before) as f64 / since;
                self.stats.tx = tx.saturating_sub(tx_before) as f64 / since;
            }
            self.net = Some((rx, tx));
        }

        self.at = Some(now);
        if self.stats != before {
            self.generation += 1;
        }
    }
}

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Busy and total processor time, from the first `cpu` line of `/proc/stat`. Idle and
/// waiting time are not busy.
pub fn cpu_times(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find(|line| line.starts_with("cpu "))?;
    let fields: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|field| field.parse().ok())
        .collect();
    if fields.len() < 4 {
        return None;
    }
    let total: u64 = fields.iter().sum();
    let idle = fields[3] + fields.get(4).copied().unwrap_or(0);
    Some((total - idle, total))
}

/// Used and total memory, in bytes: what is not available counts as used, as `free` and
/// every system monitor do it.
pub fn memory(text: &str) -> Option<(u64, u64)> {
    let mut total = None;
    let mut available = None;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let name = parts.next()?;
        let value: u64 = parts.next()?.parse().ok()?;
        match name {
            "MemTotal:" => total = Some(value * 1024),
            "MemAvailable:" => available = Some(value * 1024),
            _ => {}
        }
    }
    let total = total?;
    let available = available?;
    Some((total.saturating_sub(available), total))
}

/// Received and sent bytes over every interface but the loopback.
pub fn net_totals(text: &str) -> Option<(u64, u64)> {
    let mut rx = 0u64;
    let mut tx = 0u64;
    for line in text.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        if name.trim() == "lo" {
            continue;
        }
        let fields: Vec<u64> = rest
            .split_whitespace()
            .filter_map(|field| field.parse().ok())
            .collect();
        if fields.len() < 9 {
            continue;
        }
        rx += fields[0];
        tx += fields[8];
    }
    Some((rx, tx))
}

/// The disks the owner watches, measured with `usage`: one entry per mount the config
/// names, in that order. A mount that cannot be measured is left out, so a disk that is
/// not plugged in is not a row of zeroes.
pub fn disks(mounts: &[String], usage: impl Fn(&str) -> Option<(u64, u64)>) -> Vec<Disk> {
    let mut out = Vec::new();
    for mount in mounts {
        if out.iter().any(|disk: &Disk| &disk.mount == mount) {
            continue;
        }
        let Some((used, total)) = usage(mount) else {
            continue;
        };
        out.push(Disk {
            mount: mount.clone(),
            used,
            total,
        });
    }
    out
}

/// How full `mount` is, from `statvfs`.
fn disk_usage(mount: &str) -> Option<(u64, u64)> {
    use std::ffi::CString;
    let path = CString::new(mount).ok()?;
    // SAFETY: `path` is a valid NUL-terminated string and `out` is a fresh struct that
    // `statvfs` fills. The call owns nothing else.
    unsafe {
        let mut out: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut out) != 0 {
            return None;
        }
        let block = out.f_frsize.max(1) as u64;
        let total = out.f_blocks as u64 * block;
        let free = out.f_bfree as u64 * block;
        Some((total.saturating_sub(free), total))
    }
}

/// The login name of this process, so a tab can say who and where it is.
pub fn user() -> String {
    std::env::var("USER")
        .ok()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "user".to_string())
}

/// The machine's own name.
pub fn host() -> String {
    static HOST: OnceLock<String> = OnceLock::new();
    HOST.get_or_init(|| {
        read("/proc/sys/kernel/hostname")
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "localhost".to_string())
    })
    .clone()
}

/// `user@host`, the name a tab carries when its pane has none of its own.
pub fn user_at_host() -> String {
    format!("{}@{}", user(), host())
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAT: &str = "cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 50 0 50 350 50 0 0 0 0 0\n";

    #[test]
    fn the_processor_time_leaves_idle_and_waiting_out() {
        // Busy is 200, idle 700, waiting 100: total 1000.
        assert_eq!(cpu_times(STAT), Some((200, 1000)));
        assert_eq!(cpu_times("nothing here\n"), None);
    }

    #[test]
    fn memory_is_total_minus_what_is_available() {
        let text = "MemTotal:       16000000 kB\nMemFree: 1000000 kB\nMemAvailable: 8000000 kB\n";
        assert_eq!(memory(text), Some((8_000_000 * 1024, 16_000_000 * 1024)));
        assert_eq!(memory("MemTotal: 1 kB\n"), None, "no MemAvailable line");
    }

    #[test]
    fn the_network_totals_skip_the_loopback() {
        let text = "Inter-|   Receive                                                |  Transmit\n\
                    face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed\n\
                    lo: 999999 0 0 0 0 0 0 0 999999 0 0 0 0 0 0 0\n\
                    enp5s0: 1000 1 0 0 0 0 0 0 200 1 0 0 0 0 0 0\n\
                    wlan0: 500 1 0 0 0 0 0 0 100 1 0 0 0 0 0 0\n";
        assert_eq!(net_totals(text), Some((1500, 300)));
    }

    #[test]
    fn the_disks_are_the_mounts_the_owner_named() {
        let mounts = ["/", "/data", "/missing", "/"].map(str::to_string);
        let usage = |mount: &str| match mount {
            "/" => Some((100, 500 << 30)),
            "/data" => Some((1, 2 << 40)),
            _ => None,
        };
        let disks = super::disks(&mounts, usage);
        let named: Vec<&str> = disks.iter().map(|disk| disk.mount.as_str()).collect();
        assert_eq!(
            named,
            ["/", "/data"],
            "in order, once, and only if it answers"
        );
        assert_eq!(disks[0].total, 500 << 30);
        assert!(super::disks(&[], usage).is_empty(), "no disk asked for");
    }

    #[test]
    fn the_generation_counts_only_samples_that_change_the_numbers() {
        let mut sampler = Sampler::new();
        assert_eq!(sampler.generation(), 0);
        let _ = sampler.stats();
        assert_eq!(
            sampler.generation(),
            1,
            "the first sample fills the empty stats"
        );
        let before = sampler.generation();
        let _ = sampler.stats();
        assert_eq!(
            sampler.generation(),
            before,
            "a call before the period reads nothing"
        );
    }

    #[test]
    fn the_name_of_the_machine_is_not_empty() {
        assert!(!host().is_empty());
        assert!(user_at_host().contains('@'));
    }

    #[test]
    fn a_sample_reads_the_machine_and_a_second_one_dares_the_speed() {
        let mut sampler = Sampler::new();
        let first = sampler.stats().clone();
        assert!(first.memory_total > 0, "the machine has memory");
        assert!(!first.disks.is_empty(), "the machine has a disk");
        // The next read is a second away; asking again sooner keeps the same numbers.
        std::thread::sleep(Duration::from_millis(1100));
        let second = sampler.stats().clone();
        assert!(second.cpu >= 0.0 && second.cpu <= 100.0);
        assert!(second.rx >= 0.0 && second.tx >= 0.0);
    }
}
