use crate::error::{AppError, AppResult};
use crate::metrics::{
    CpuStats, DiskStats, LoadAvg, MemoryStats, MetricsSnapshot, SystemInfo,
};
use std::collections::HashMap;

/// Marker-delimited bash script that dumps everything in one round-trip.
/// CPU is sampled twice with 250ms between samples to compute deltas.
pub const COLLECT_SCRIPT: &str = r#"
echo "===HOSTNAME==="; hostname 2>/dev/null
echo "===UNAME==="; uname -srm
echo "===OSRELEASE==="; cat /etc/os-release 2>/dev/null || true
echo "===NPROC==="; nproc 2>/dev/null
echo "===MEMINFO==="; cat /proc/meminfo
echo "===LOADAVG==="; cat /proc/loadavg
echo "===UPTIME==="; cat /proc/uptime
echo "===STAT1==="; cat /proc/stat
sleep 0.25
echo "===STAT2==="; cat /proc/stat
echo "===DF==="; df -B1 -x tmpfs -x devtmpfs -x squashfs -x overlay --output=source,target,size,used,avail 2>/dev/null
echo "===END==="
"#;

/// Splits the script output into named sections.
fn split_sections(raw: &str) -> HashMap<String, String> {
    let mut sections = HashMap::new();
    let mut current_name: Option<String> = None;
    let mut current_buf = String::new();

    for line in raw.lines() {
        if let Some(name) = line
            .strip_prefix("===")
            .and_then(|s| s.strip_suffix("==="))
        {
            if let Some(prev) = current_name.take() {
                sections.insert(prev, std::mem::take(&mut current_buf));
            }
            if name != "END" {
                current_name = Some(name.to_string());
            }
        } else if current_name.is_some() {
            current_buf.push_str(line);
            current_buf.push('\n');
        }
    }
    if let Some(prev) = current_name.take() {
        sections.insert(prev, current_buf);
    }
    sections
}

pub fn parse_all(raw: &str) -> AppResult<(SystemInfo, MetricsSnapshot)> {
    let sections = split_sections(raw);

    let get = |k: &str| -> AppResult<&str> {
        sections
            .get(k)
            .map(|s| s.as_str())
            .ok_or_else(|| AppError::Parse(format!("missing section: {}", k)))
    };

    let hostname = get("HOSTNAME")?.trim().to_string();
    let (kernel, arch) = parse_uname(get("UNAME")?);
    let (os_name, os_version) = parse_os_release(get("OSRELEASE").unwrap_or(""));
    let cores: u32 = get("NPROC")
        .unwrap_or("1")
        .trim()
        .parse()
        .unwrap_or(1);

    let memory = parse_meminfo(get("MEMINFO")?)?;
    let load = parse_loadavg(get("LOADAVG")?)?;
    let uptime_secs = parse_uptime(get("UPTIME")?)?;
    let cpu = parse_cpu(get("STAT1")?, get("STAT2")?, cores)?;
    let disks = parse_df(get("DF").unwrap_or(""));

    let info = SystemInfo {
        hostname: hostname.clone(),
        os_name,
        os_version,
        kernel,
        arch,
    };
    let snapshot = MetricsSnapshot {
        cpu,
        memory,
        disks,
        load,
        uptime_secs,
    };
    Ok((info, snapshot))
}

fn parse_uname(s: &str) -> (String, String) {
    // `uname -srm` -> "Linux 6.5.0-21-generic x86_64"
    let parts: Vec<&str> = s.split_whitespace().collect();
    let kernel = format!(
        "{} {}",
        parts.first().unwrap_or(&""),
        parts.get(1).unwrap_or(&"")
    )
    .trim()
    .to_string();
    let arch = parts.get(2).unwrap_or(&"").to_string();
    (kernel, arch)
}

fn parse_os_release(s: &str) -> (String, String) {
    let mut name = String::from("Linux");
    let mut version = String::new();
    for line in s.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
            name = strip_quotes(v).to_string();
        } else if name == "Linux" {
            if let Some(v) = line.strip_prefix("NAME=") {
                name = strip_quotes(v).to_string();
            }
        }
        if let Some(v) = line.strip_prefix("VERSION=") {
            version = strip_quotes(v).to_string();
        } else if version.is_empty() {
            if let Some(v) = line.strip_prefix("VERSION_ID=") {
                version = strip_quotes(v).to_string();
            }
        }
    }
    (name, version)
}

fn strip_quotes(s: &str) -> &str {
    s.trim().trim_matches('"').trim_matches('\'')
}

fn parse_meminfo(s: &str) -> AppResult<MemoryStats> {
    let mut map = HashMap::new();
    for line in s.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let kb: u64 = v
                .trim()
                .split_whitespace()
                .next()
                .unwrap_or("0")
                .parse()
                .unwrap_or(0);
            map.insert(k.trim().to_string(), kb * 1024);
        }
    }
    let total = *map.get("MemTotal").unwrap_or(&0);
    let free = *map.get("MemFree").unwrap_or(&0);
    let buffers = *map.get("Buffers").unwrap_or(&0);
    let cached = *map.get("Cached").unwrap_or(&0);
    let available = map.get("MemAvailable").copied();
    let used = match available {
        Some(av) => total.saturating_sub(av),
        None => total.saturating_sub(free + buffers + cached),
    };
    let swap_total = *map.get("SwapTotal").unwrap_or(&0);
    let swap_free = *map.get("SwapFree").unwrap_or(&0);
    let swap_used = swap_total.saturating_sub(swap_free);

    Ok(MemoryStats {
        total_bytes: total,
        used_bytes: used,
        free_bytes: free,
        cached_bytes: cached,
        buffers_bytes: buffers,
        swap_total_bytes: swap_total,
        swap_used_bytes: swap_used,
    })
}

fn parse_loadavg(s: &str) -> AppResult<LoadAvg> {
    let line = s.lines().next().unwrap_or("");
    let parts: Vec<&str> = line.split_whitespace().collect();
    let one: f32 = parts.first().unwrap_or(&"0").parse().unwrap_or(0.0);
    let five: f32 = parts.get(1).unwrap_or(&"0").parse().unwrap_or(0.0);
    let fifteen: f32 = parts.get(2).unwrap_or(&"0").parse().unwrap_or(0.0);
    Ok(LoadAvg { one, five, fifteen })
}

fn parse_uptime(s: &str) -> AppResult<u64> {
    let line = s.lines().next().unwrap_or("");
    let first = line.split_whitespace().next().unwrap_or("0");
    let secs: f64 = first.parse().unwrap_or(0.0);
    Ok(secs as u64)
}

/// `/proc/stat` line: `cpu user nice system idle iowait irq softirq steal guest guest_nice`
/// `total = sum`, `idle_total = idle + iowait`. Usage = 1 - (delta_idle / delta_total).
fn parse_stat_line(line: &str) -> Option<(String, u64, u64)> {
    let mut parts = line.split_whitespace();
    let label = parts.next()?.to_string();
    if !label.starts_with("cpu") {
        return None;
    }
    let nums: Vec<u64> = parts.map(|x| x.parse().unwrap_or(0)).collect();
    if nums.len() < 4 {
        return None;
    }
    let idle = nums[3];
    let iowait = nums.get(4).copied().unwrap_or(0);
    let idle_total = idle + iowait;
    let total: u64 = nums.iter().sum();
    Some((label, total, idle_total))
}

fn parse_cpu(s1: &str, s2: &str, cores: u32) -> AppResult<CpuStats> {
    let mut t1: HashMap<String, (u64, u64)> = HashMap::new();
    for line in s1.lines() {
        if let Some((l, total, idle)) = parse_stat_line(line) {
            t1.insert(l, (total, idle));
        }
    }
    let mut totals: HashMap<String, f32> = HashMap::new();
    for line in s2.lines() {
        if let Some((l, total2, idle2)) = parse_stat_line(&line) {
            if let Some((total1, idle1)) = t1.get(&l) {
                let dt = total2.saturating_sub(*total1) as f32;
                let di = idle2.saturating_sub(*idle1) as f32;
                let usage = if dt > 0.0 { (1.0 - di / dt) * 100.0 } else { 0.0 };
                totals.insert(l, usage.clamp(0.0, 100.0));
            }
        }
    }

    let total_usage_pct = totals.get("cpu").copied().unwrap_or(0.0);

    let mut per_core: Vec<(u32, f32)> = totals
        .iter()
        .filter_map(|(k, v)| k.strip_prefix("cpu").and_then(|n| n.parse::<u32>().ok()).map(|n| (n, *v)))
        .collect();
    per_core.sort_by_key(|(i, _)| *i);
    let per_core: Vec<f32> = per_core.into_iter().map(|(_, v)| v).collect();

    Ok(CpuStats {
        total_usage_pct,
        per_core,
        cores,
    })
}

fn parse_df(s: &str) -> Vec<DiskStats> {
    let mut out = Vec::new();
    for (idx, line) in s.lines().enumerate() {
        if idx == 0 {
            continue; // header
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let device = parts[0].to_string();
        let mount = parts[1].to_string();
        let total: u64 = parts[2].parse().unwrap_or(0);
        let used: u64 = parts[3].parse().unwrap_or(0);
        let avail: u64 = parts[4].parse().unwrap_or(0);
        if total == 0 {
            continue;
        }
        out.push(DiskStats {
            device,
            mount,
            total_bytes: total,
            used_bytes: used,
            available_bytes: avail,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meminfo() {
        let s = "MemTotal:        8000000 kB\nMemFree:         1000000 kB\nMemAvailable:    3000000 kB\nBuffers:          200000 kB\nCached:          1500000 kB\nSwapTotal:       2000000 kB\nSwapFree:        2000000 kB\n";
        let m = parse_meminfo(s).unwrap();
        assert_eq!(m.total_bytes, 8000000 * 1024);
        assert_eq!(m.used_bytes, (8000000 - 3000000) * 1024);
        assert_eq!(m.swap_total_bytes, 2000000 * 1024);
        assert_eq!(m.swap_used_bytes, 0);
    }

    #[test]
    fn parses_loadavg() {
        let l = parse_loadavg("0.50 0.30 0.20 1/200 12345\n").unwrap();
        assert!((l.one - 0.5).abs() < 0.001);
        assert!((l.fifteen - 0.2).abs() < 0.001);
    }

    #[test]
    fn parses_cpu_delta() {
        let s1 = "cpu  100 0 50 1000 0 0 0 0\ncpu0 50 0 25 500 0 0 0 0\n";
        let s2 = "cpu  200 0 100 1500 0 0 0 0\ncpu0 100 0 50 750 0 0 0 0\n";
        let c = parse_cpu(s1, s2, 1).unwrap();
        // delta_total = 650, delta_idle = 500, usage = 1 - 500/650 ~ 23%
        assert!((c.total_usage_pct - 23.07692).abs() < 0.1);
        assert_eq!(c.per_core.len(), 1);
    }
}
