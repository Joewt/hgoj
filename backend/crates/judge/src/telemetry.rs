use hgoj_domain::JudgeNodeMetrics;
use std::sync::Mutex;
use std::time::Instant;

struct PrevCpu {
    total: u64,
    idle: u64,
}

pub struct TelemetryCollector {
    started_at: Instant,
    prev_cpu: Mutex<Option<PrevCpu>>,
}

impl Default for TelemetryCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryCollector {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            prev_cpu: Mutex::new(read_proc_cpu()),
        }
    }

    pub fn collect(
        &self,
        cache_bytes: u64,
        cache_entries: usize,
        cache_hits: u64,
        cache_misses: u64,
    ) -> JudgeNodeMetrics {
        let cpu_pct = self.sample_cpu_pct();
        let (mem_used_mb, mem_total_mb) = read_proc_mem_mb();
        let load_1m = read_proc_load_1m();

        JudgeNodeMetrics {
            cpu_pct,
            mem_used_mb,
            mem_total_mb,
            load_1m,
            cache_bytes,
            cache_entries,
            cache_hits,
            cache_misses,
            uptime_sec: self.started_at.elapsed().as_secs(),
        }
    }

    fn sample_cpu_pct(&self) -> f32 {
        let Some(curr) = read_proc_cpu() else {
            return 0.0;
        };
        let mut guard = self.prev_cpu.lock().unwrap();
        let pct = if let Some(ref prev) = *guard {
            let dt = curr.total.saturating_sub(prev.total);
            let di = curr.idle.saturating_sub(prev.idle);
            if dt > 0 {
                let busy = dt.saturating_sub(di) as f64;
                ((busy / dt as f64) * 100.0).clamp(0.0, 100.0) as f32
            } else {
                0.0
            }
        } else {
            0.0
        };
        *guard = Some(curr);
        (pct * 10.0).round() / 10.0
    }
}

fn read_proc_cpu() -> Option<PrevCpu> {
    let text = std::fs::read_to_string("/proc/stat").ok()?;
    let line = text.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let nums: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
    if nums.len() < 4 {
        return None;
    }
    let idle = nums[3].saturating_add(*nums.get(4).unwrap_or(&0));
    let total: u64 = nums.iter().copied().sum();
    Some(PrevCpu { total, idle })
}

fn read_proc_mem_mb() -> (u64, u64) {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return (0, 0);
    };
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
        }
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    (used_kb / 1024, total_kb / 1024)
}

fn read_proc_load_1m() -> f32 {
    let Ok(text) = std::fs::read_to_string("/proc/loadavg") else {
        return 0.0;
    };
    text.split_whitespace()
        .next()
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(0.0)
}
