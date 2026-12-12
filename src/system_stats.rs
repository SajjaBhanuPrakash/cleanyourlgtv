use std::fs;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemStats {
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_avail_mb: u64,
    pub storage_used_mb: u64,
    pub storage_total_mb: u64,
    pub storage_free_mb: u64,
    pub last_poll: i64,
}

impl SystemStats {
    pub fn tick(&mut self, active: bool, now: i64) -> bool {
        if !active || (self.last_poll != 0 && now.saturating_sub(self.last_poll) < 5) {
            return false;
        }
        let previous = *self;
        self.last_poll = now;

        let (ram_used, ram_total, ram_avail) = read_meminfo();
        self.ram_used_mb = ram_used;
        self.ram_total_mb = ram_total;
        self.ram_avail_mb = ram_avail;

        let (stor_used, stor_total, stor_free) = read_storage();
        self.storage_used_mb = stor_used;
        self.storage_total_mb = stor_total;
        self.storage_free_mb = stor_free;

        (
            self.ram_used_mb,
            self.ram_total_mb,
            self.ram_avail_mb,
            self.storage_used_mb,
            self.storage_total_mb,
            self.storage_free_mb,
        ) != (
            previous.ram_used_mb,
            previous.ram_total_mb,
            previous.ram_avail_mb,
            previous.storage_used_mb,
            previous.storage_total_mb,
            previous.storage_free_mb,
        )
    }
}

fn parse_meminfo_text(text: &str) -> (u64, u64, u64) {
    let mut total_kb = 0_u64;
    let mut avail_kb = None;
    let mut free_kb = 0_u64;
    let mut buffers_kb = 0_u64;
    let mut cached_kb = 0_u64;

    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };
        let Some(val) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        match key {
            "MemTotal:" => total_kb = val,
            "MemAvailable:" => avail_kb = Some(val),
            "MemFree:" => free_kb = val,
            "Buffers:" => buffers_kb = val,
            "Cached:" => cached_kb = val,
            _ => {}
        }
    }

    let avail = avail_kb.unwrap_or(free_kb + buffers_kb + cached_kb);
    let total_mb = total_kb / 1024;
    let avail_mb = (avail / 1024).min(total_mb);
    let used_mb = total_mb.saturating_sub(avail_mb);
    (used_mb, total_mb, avail_mb)
}

fn read_meminfo() -> (u64, u64, u64) {
    match fs::read_to_string("/proc/meminfo") {
        Ok(text) => parse_meminfo_text(&text),
        Err(_) => (0, 0, 0),
    }
}

#[cfg(feature = "webos")]
#[allow(clippy::unnecessary_cast)]
fn read_storage() -> (u64, u64, u64) {
    for path in [c"/mnt/lg/appstore", c"/media/developer", c"/"] {
        let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(path.as_ptr(), &mut stat) } == 0 {
            let block_size = if stat.f_frsize > 0 {
                stat.f_frsize as u64
            } else {
                stat.f_bsize as u64
            };
            let total_bytes = (stat.f_blocks as u64).saturating_mul(block_size);
            let free_bytes = (stat.f_bavail as u64).saturating_mul(block_size);
            if total_bytes > 0 {
                let total_mb = total_bytes / (1024 * 1024);
                let free_mb = (free_bytes / (1024 * 1024)).min(total_mb);
                let used_mb = total_mb.saturating_sub(free_mb);
                return (used_mb, total_mb, free_mb);
            }
        }
    }
    (0, 0, 0)
}

#[cfg(not(feature = "webos"))]
fn read_storage() -> (u64, u64, u64) {
    (0, 0, 0)
}

pub fn format_gb_or_mb(mb: u64) -> String {
    if mb >= 1024 {
        format!("{:.1} GB", mb as f64 / 1024.0)
    } else {
        format!("{mb} MB")
    }
}

pub fn percent(used: u64, total: u64) -> u64 {
    if total == 0 {
        0
    } else {
        (used.saturating_mul(100) / total).min(100)
    }
}
