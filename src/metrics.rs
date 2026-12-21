//! System measurements used by the "before and after" comparison.

use crate::paths;
use crate::powershell::NO_WINDOW;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use sysinfo::{ProcessesToUpdate, System};

/// One measurement of the machine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snap {
    pub ram_mb: f64,
    pub ram_pct: f64,
    pub cpu: f32,
    pub procs: usize,
    pub services: usize,
}

impl Snap {
    /// Measures RAM, CPU (averaged over a short window), process count and running services.
    pub fn measure() -> Snap {
        // the simulated mode only needs a quick, plausible number
        let (samples, interval) = if paths::dry_run() { (1u32, 150) } else { (4, 500) };

        let mut sys = System::new();
        sys.refresh_cpu_usage();
        let mut total = 0.0f32;
        for _ in 0..samples {
            std::thread::sleep(Duration::from_millis(interval));
            sys.refresh_cpu_usage();
            total += sys.global_cpu_usage();
        }
        sys.refresh_memory();
        sys.refresh_processes(ProcessesToUpdate::All, true);

        let used = sys.used_memory() as f64;
        let total_mem = sys.total_memory().max(1) as f64;
        Snap {
            ram_mb: used / 1024.0 / 1024.0,
            ram_pct: used / total_mem * 100.0,
            cpu: total / samples as f32,
            procs: sys.processes().len(),
            services: running_services(),
        }
    }
}

fn running_services() -> usize {
    Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-Service | Where-Object Status -eq 'Running').Count",
        ])
        .creation_flags(NO_WINDOW)
        .output()
        .ok()
        .and_then(|out| String::from_utf8_lossy(&out.stdout).trim().parse().ok())
        .unwrap_or(0)
}

/// Difference between two values of the same metric.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delta {
    pub abs: f64,
    pub pct: f64,
}

pub fn delta(before: f64, after: f64) -> Delta {
    let abs = after - before;
    let pct = if before.abs() > f64::EPSILON {
        abs / before * 100.0
    } else {
        0.0
    };
    Delta { abs, pct }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delta_is_negative_when_the_value_drops() {
        let d = delta(200.0, 150.0);
        assert_eq!(d.abs, -50.0);
        assert_eq!(d.pct, -25.0);
    }

    #[test]
    fn delta_is_positive_when_the_value_grows() {
        assert_eq!(delta(10.0, 15.0).pct, 50.0);
    }

    #[test]
    fn delta_from_zero_does_not_divide_by_zero() {
        let d = delta(0.0, 5.0);
        assert_eq!(d.abs, 5.0);
        assert_eq!(d.pct, 0.0);
    }

    #[test]
    fn a_measurement_looks_like_a_real_machine() {
        std::env::set_var(paths::ENV_DRYRUN, "1");
        let s = Snap::measure();
        assert!(s.ram_mb > 0.0, "{s:?}");
        assert!(s.ram_pct > 0.0 && s.ram_pct <= 100.0, "{s:?}");
        assert!(s.procs > 0, "{s:?}");
        assert!(s.services > 0, "{s:?}");
    }
}
