//! Weak hardware (`performance.hardware`, #602): what one core can do, measured at startup
//! with a short calibration, together with the cores, the CPU quota, the steal time and the
//! memory, gives the hardware class. On weak hardware the defaults the operator did not set
//! are lowered ([`Hardware::adapt`]) in every profile but `vanilla` and `technical`.
//!
//! The core score is cached in `cache/hardware.toml` (the best of the first [`RUNS`]
//! measurements) and measured again when the CPU, the cores or the CPU limit change.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use soulshale_config::{Config, HardwareClass, Profile, toml};

use crate::budget::{Budget, Limits};

/// Measurements cached per hardware before the best one is kept for good.
const RUNS: i64 = 3;
/// The calibration stops after this long.
const CALIBRATION: Duration = Duration::from_millis(30);
/// Most batches of the calibration.
const MAX_BATCHES: u32 = 16;
/// Units of work in one timed batch.
const BATCH_UNITS: usize = 4;
/// Nanoseconds of the fastest batch on a current desktop core (score 100).
const REFERENCE_NANOS: u128 = 400_000;
/// Version of the workload: a new one invalidates cached scores.
const WORKLOAD: &str = "w1";
/// Words of the buffer the calibration reads (4 MiB: larger than the caches of small CPUs).
const BUFFER_WORDS: usize = 1 << 19;
/// Below this core score the hardware is weak whatever the cores.
const WEAK_SCORE: u32 = 30;
/// Below this many reference cores (score × cores) the hardware is weak.
const WEAK_CAPACITY: f64 = 2.0;
/// Below this much memory the hardware is weak.
const WEAK_MEMORY: u64 = 3 << 29;
/// From this many reference cores, a core score of at least 60 and 8 GiB the hardware is
/// strong.
const STRONG_CAPACITY: f64 = 8.0;

/// What the server knows about its hardware.
#[derive(Clone, Debug)]
pub(crate) struct Hardware {
    /// The class in force.
    pub(crate) class: HardwareClass,
    /// Speed of one core, 100 = a current desktop core; `None` when not measured.
    score: Option<u32>,
    /// Cores the server may use, less the steal time.
    cores: f64,
    /// Share of the CPU time the hypervisor took (since boot).
    steal: f64,
    /// Memory the server may use: the limit, else the machine's.
    memory: Option<u64>,
    /// Where the class comes from.
    source: String,
}

impl Hardware {
    /// Measures or reads the hardware class and lowers the defaults on weak hardware; logs
    /// one line. Without the network (tests) the core score is not measured.
    /// Returns the budget of the limits the server runs under.
    pub(crate) fn setup(dir: &Path, config: &mut Config, measure: bool) -> (Arc<Budget>, Hardware) {
        let limits = Limits::detect(config.server.budget.cpu, config.server.budget.memory);
        let hardware = Hardware::detect(dir, &limits, config.server.hardware.class, measure);
        let changes = hardware.adapt(config);
        hardware.log(config, &changes);
        let budget = Budget::new(limits, config.server.threads.compute_nice);
        (Arc::new(budget), hardware)
    }

    fn detect(dir: &Path, limits: &Limits, class: HardwareClass, measure: bool) -> Hardware {
        let steal = steal_share();
        let memory = limits.memory.or_else(total_memory);
        let mut hardware = Hardware {
            class,
            score: None,
            cores: limits.cpu * (1.0 - steal),
            steal,
            memory,
            source: "performance.hardware.class".to_owned(),
        };
        if class != HardwareClass::Auto {
            return hardware;
        }
        if !measure {
            hardware.class = HardwareClass::Normal;
            "not measured".clone_into(&mut hardware.source);
            return hardware;
        }
        let (score, source) = cached_score(dir, limits);
        hardware.score = Some(score);
        hardware.source = source;
        hardware.class = classify(score, hardware.cores, memory);
        hardware
    }

    /// Lowers the defaults the operator did not set when the hardware is weak and the profile
    /// adapts (`performance.hardware.auto-adapt`). Returns the changes for the log.
    pub(crate) fn adapt(&self, config: &mut Config) -> Vec<String> {
        if self.class != HardwareClass::Weak || !adapts(config) {
            return Vec::new();
        }
        let mut changes = Vec::new();
        for (key, change) in weak_changes() {
            match config.adapt_default(key, change) {
                Ok(Some((old, new))) => changes.push(format!("{key} {old} -> {new}")),
                Ok(None) => {}
                Err(e) => log::warn!("Adapting to weak hardware: {e}"),
            }
        }
        changes
    }

    fn log(&self, config: &Config, changes: &[String]) {
        let mut what = format!("{}", self.class);
        let _ = write!(what, " (");
        if let Some(score) = self.score {
            let _ = write!(what, "core score {score}, ");
        }
        let _ = write!(what, "{:.2} cores", self.cores);
        if self.steal >= 0.01 {
            let _ = write!(what, ", {:.0} % steal time", self.steal * 100.0);
        }
        if let Some(memory) = self.memory {
            let _ = write!(what, ", {} MiB", memory >> 20);
        }
        let _ = write!(what, "; {})", self.source);
        if self.class != HardwareClass::Weak {
            log::info!("Hardware: {what}");
        } else if !config.server.hardware.auto_adapt && !vanilla_like(config.profile) {
            log::info!("Hardware: {what} - not adapting (performance.hardware.auto-adapt = false)");
        } else if !adapts(config) {
            log::info!(
                "Hardware: {what} - profile {} keeps Vanilla's settings; the profiles paper, \
                 spigot, performance and crowd adapt them to weak hardware",
                config.profile
            );
        } else if changes.is_empty() {
            log::info!("Hardware: {what} - adapting: nothing, every key is set explicitly");
        } else {
            log::info!("Hardware: {what} - adapting: {}", changes.join(", "));
        }
    }
}

fn vanilla_like(profile: Profile) -> bool {
    matches!(profile, Profile::Vanilla | Profile::Technical)
}

fn adapts(config: &Config) -> bool {
    config.server.hardware.auto_adapt && !vanilla_like(config.profile)
}

/// The class of a core score, the cores and the memory.
fn classify(score: u32, cores: f64, memory: Option<u64>) -> HardwareClass {
    let capacity = f64::from(score) / 100.0 * cores;
    if score < WEAK_SCORE || capacity < WEAK_CAPACITY || memory.is_some_and(|m| m < WEAK_MEMORY) {
        HardwareClass::Weak
    } else if capacity >= STRONG_CAPACITY && score >= 60 && memory.is_none_or(|m| m >= 8 << 30) {
        HardwareClass::Strong
    } else {
        HardwareClass::Normal
    }
}

/// A change of one default: the current value to the new one (`None` keeps it).
type Change = Box<dyn Fn(&toml::Value) -> Option<toml::Value>>;

/// The defaults weak hardware changes. Nothing is capped while the server has headroom: only
/// the cheaper packet compression is static, the rest turns on the load-based regulator
/// (`performance.overload`), which sheds work only while ticks are slow or memory is short and
/// gives it back once they are not.
fn weak_changes() -> Vec<(&'static str, Change)> {
    vec![
        ("network.compression-level", or_cap(4, 2)),
        ("performance.overload.tick-millis", or_set(45)),
        ("performance.overload.memory-percent", or_set(85)),
    ]
}

/// At most `max`; a word (`"vanilla"`, `"disabled"`, `"auto"`) stands for `word`.
fn or_cap(word: i64, max: i64) -> Change {
    Box::new(move |v| {
        let n = v.as_integer().unwrap_or(word);
        (n > max).then_some(toml::Value::Integer(max))
    })
}

/// `value` where the rule is off (`"disabled"`); a number stays.
fn or_set(value: i64) -> Change {
    Box::new(move |v| v.is_str().then_some(toml::Value::Integer(value)))
}

/// The cached core score for this hardware, or a new measurement; with where it comes from.
fn cached_score(dir: &Path, limits: &Limits) -> (u32, String) {
    let path = dir.join("cache").join("hardware.toml");
    let fingerprint = fingerprint(limits);
    let cached: Option<toml::Table> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| text.parse().ok())
        .filter(|t: &toml::Table| {
            t.get("fingerprint").and_then(toml::Value::as_str) == Some(fingerprint.as_str())
        });
    let field = |name: &str| cached.as_ref().and_then(|t| t.get(name)?.as_integer());
    let old = field("score").and_then(|s| u32::try_from(s).ok());
    let runs = field("runs").unwrap_or(0);
    if let Some(score) = old
        && runs >= RUNS
    {
        return (score, "cached".to_owned());
    }
    let started = Instant::now();
    let measured = calibrate();
    let took = started.elapsed();
    let score = old.map_or(measured, |old| old.max(measured));
    let mut table = toml::Table::new();
    table.insert("fingerprint".to_owned(), fingerprint.into());
    table.insert("score".to_owned(), i64::from(score).into());
    table.insert("runs".to_owned(), (runs + 1).into());
    let written = std::fs::create_dir_all(path.parent().unwrap_or(dir))
        .and_then(|()| std::fs::write(&path, table.to_string()));
    if let Err(e) = written {
        log::debug!("Cannot cache the hardware score in {}: {e}", path.display());
    }
    (score, format!("measured in {} ms", took.as_millis()))
}

/// What identifies the hardware: CPU model, architecture, cores and CPU limit.
fn fingerprint(limits: &Limits) -> String {
    let model = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|info| {
            ["model name", "Model", "Hardware", "CPU part"]
                .iter()
                .find_map(|field| {
                    info.lines()
                        .find(|l| l.starts_with(field))
                        .and_then(|l| l.split_once(':'))
                        .map(|(_, v)| v.trim().to_owned())
                })
        })
        .unwrap_or_default();
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    format!(
        "{WORKLOAD} {} {model} {cores} {:.2}",
        std::env::consts::ARCH,
        limits.cpu
    )
}

/// Share of the CPU time the hypervisor took since boot (`steal` of `/proc/stat`).
fn steal_share() -> f64 {
    let Ok(stat) = std::fs::read_to_string("/proc/stat") else {
        return 0.0;
    };
    let Some(line) = stat.lines().find(|l| l.starts_with("cpu ")) else {
        return 0.0;
    };
    // user nice system idle iowait irq softirq steal
    let fields: Vec<f64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|f| f.parse().ok())
        .collect();
    let total: f64 = fields.iter().sum();
    match fields.get(7) {
        Some(steal) if total > 0.0 => (steal / total).clamp(0.0, 0.9),
        _ => 0.0,
    }
}

/// The machine's memory (`MemTotal` of `/proc/meminfo`).
fn total_memory() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kib: u64 = info
        .lines()
        .find_map(|l| l.strip_prefix("MemTotal:"))?
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .ok()?;
    Some(kib << 10)
}

/// The core score: the fastest of timed batches of a fixed workload like world generation
/// (gradient noise from a permutation table, a stream through a buffer larger than small
/// caches and random reads in it), against the time of a current desktop core.
fn calibrate() -> u32 {
    let buffer: Vec<u64> = (0..BUFFER_WORDS as u64)
        .map(|i| i.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 7)
        .collect();
    let mut perm = [0u8; 512];
    for (i, p) in (0..=u8::MAX).cycle().zip(perm.iter_mut()) {
        *p = i.wrapping_mul(151) ^ (i >> 3);
    }
    let started = Instant::now();
    let mut best = u128::MAX;
    let mut seed = 1u64;
    for batch in 0..=MAX_BATCHES {
        let start = Instant::now();
        for _ in 0..BATCH_UNITS {
            seed = std::hint::black_box(unit(&perm, &buffer, seed));
        }
        // The first batch warms the caches up.
        if batch > 0 {
            best = best.min(start.elapsed().as_nanos());
        }
        if batch > 1 && started.elapsed() >= CALIBRATION {
            break;
        }
    }
    let score = (REFERENCE_NANOS * 100 / best.max(1)).clamp(1, 1000);
    u32::try_from(score).unwrap_or(1000)
}

/// One unit of the calibration workload.
fn unit(perm: &[u8; 512], buffer: &[u64], seed: u64) -> u64 {
    let mut acc = 0.0f64;
    let base = f64::from(u32::try_from(seed % 1024).unwrap_or(0)) * 0.37;
    for i in 0..2048 {
        let x = base + f64::from(i) * 0.173;
        acc += noise(perm, x, x * 0.71 + 3.1, x * 1.37 - 7.9);
    }
    let words = buffer.len() as u64;
    let index = |at: u64| usize::try_from(at % words).unwrap_or(0);
    let start = index(seed.wrapping_mul(4096));
    let mut sum = 0u64;
    for &w in buffer.iter().cycle().skip(start).take(8192) {
        sum = sum.wrapping_add(w);
    }
    let mut at = seed % words;
    for _ in 0..1024 {
        let w = buffer[index(at)];
        sum ^= w;
        at = (w ^ at.wrapping_mul(31)) % words;
    }
    seed.wrapping_add(sum) ^ acc.to_bits()
}

/// Improved gradient noise at one point.
#[allow(
    clippy::many_single_char_names,
    clippy::cast_possible_truncation,
    reason = "the names of the noise formula; the cell of a coordinate is a whole number far \
              inside i64"
)]
fn noise(perm: &[u8; 512], x: f64, y: f64, z: f64) -> f64 {
    let (fx, fy, fz) = (x.floor(), y.floor(), z.floor());
    let cell = |f: f64| usize::try_from((f as i64).rem_euclid(256)).unwrap_or(0);
    let (xi, yi, zi) = (cell(fx), cell(fy), cell(fz));
    let (x, y, z) = (x - fx, y - fy, z - fz);
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v, w) = (fade(x), fade(y), fade(z));
    let grad = |hash: u8, x: f64, y: f64, z: f64| {
        let h = hash & 15;
        let a = if h < 8 { x } else { y };
        let b = if h < 4 {
            y
        } else if h == 12 || h == 14 {
            x
        } else {
            z
        };
        (if h & 1 == 0 { a } else { -a }) + (if h & 2 == 0 { b } else { -b })
    };
    let lerp = |t: f64, a: f64, b: f64| a + t * (b - a);
    let a = usize::from(perm[xi]) + yi;
    let (aa, ab) = (usize::from(perm[a]) + zi, usize::from(perm[a + 1]) + zi);
    let b = usize::from(perm[xi + 1]) + yi;
    let (ba, bb) = (usize::from(perm[b]) + zi, usize::from(perm[b + 1]) + zi);
    lerp(
        w,
        lerp(
            v,
            lerp(u, grad(perm[aa], x, y, z), grad(perm[ba], x - 1.0, y, z)),
            lerp(
                u,
                grad(perm[ab], x, y - 1.0, z),
                grad(perm[bb], x - 1.0, y - 1.0, z),
            ),
        ),
        lerp(
            v,
            lerp(
                u,
                grad(perm[aa + 1], x, y, z - 1.0),
                grad(perm[ba + 1], x - 1.0, y, z - 1.0),
            ),
            lerp(
                u,
                grad(perm[ab + 1], x, y - 1.0, z - 1.0),
                grad(perm[bb + 1], x - 1.0, y - 1.0, z - 1.0),
            ),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes() {
        // A Raspberry Pi 4: slow cores.
        assert_eq!(classify(18, 4.0, Some(4 << 30)), HardwareClass::Weak);
        // One fast core.
        assert_eq!(classify(100, 1.0, None), HardwareClass::Weak);
        // A small memory limit.
        assert_eq!(classify(100, 4.0, Some(1 << 30)), HardwareClass::Weak);
        assert_eq!(classify(90, 4.0, Some(4 << 30)), HardwareClass::Normal);
        assert_eq!(classify(100, 16.0, None), HardwareClass::Strong);
    }
}
