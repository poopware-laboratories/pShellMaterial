// SPDX-License-Identifier: AGPL-3.0-or-later
//! Facts for Settings > About this device, from sysfs, procfs and a few standard tools.

use crate::native::storage::{bytes, home, space};
use std::path::Path;
use std::process::{Command, Stdio};

pub struct Fact {
    pub name: &'static str,
    pub value: String,
    /// Shown only when tapped.
    pub private: bool,
}
pub type Group = (&'static str, Vec<Fact>);

pub fn read(p: impl AsRef<Path>) -> String {
    std::fs::read(p)
        .map(|b| {
            String::from_utf8_lossy(&b)
                .trim_matches(|c: char| c == '\0' || c.is_whitespace())
                .to_owned()
        })
        .unwrap_or_default()
}
pub fn run(argv: &[&str]) -> String {
    let o = Command::new(argv[0])
        .args(&argv[1..])
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    o.ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}
/// The value after `key` and `sep` at the start of a line.
fn field(text: &str, key: &str, sep: char) -> String {
    text.lines()
        .find_map(|l| l.split_once(sep).filter(|(k, _)| k.trim() == key))
        .map(|(_, v)| v.trim().trim_matches('"').to_owned())
        .unwrap_or_default()
}
fn names(folder: &str) -> Vec<std::path::PathBuf> {
    let mut all: Vec<_> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    all.sort();
    all
}

pub fn model() -> String {
    let tree = [
        read("/sys/firmware/devicetree/base/model"),
        read("/proc/device-tree/model"),
    ]
    .into_iter()
    .find(|t| !t.is_empty());
    if let Some(t) = tree {
        return if t == "linux,dummy-virt" {
            "Virtual machine".into()
        } else {
            t
        };
    }
    let (vendor, name) = (
        read("/sys/class/dmi/id/sys_vendor"),
        read("/sys/class/dmi/id/product_name"),
    );
    let first = vendor.split(' ').next().unwrap_or("").to_lowercase();
    let both = if !first.is_empty() && name.to_lowercase().starts_with(&first) {
        name
    } else {
        format!("{vendor} {name}").trim().to_owned()
    };
    if both.is_empty() {
        "This device".into()
    } else {
        both
    }
}

/// The large figures at the top of the page.
#[derive(Clone, Default)]
pub struct Overview {
    pub model: String,
    pub name: String,
    pub kernel: String,
    pub system: String,
    pub processor: String,
    pub cores: usize,
    /// Used and total bytes.
    pub storage: (u64, u64),
    pub memory: (u64, u64),
    /// The panel's own resolution, such as "1280 × 800", where the kernel says.
    pub screen: String,
}

pub fn overview() -> Overview {
    let m = read("/proc/meminfo");
    let kb = |k| {
        field(&m, k, ':')
            .trim_end_matches(" kB")
            .parse::<u64>()
            .unwrap_or(0)
            * 1024
    };
    let os = read("/etc/os-release");
    let storage = space(&home()).map_or((0, 0), |(free, total)| (total - free, total));
    Overview {
        model: model(),
        name: read("/proc/sys/kernel/hostname"),
        kernel: read("/proc/sys/kernel/osrelease"),
        system: [field(&os, "PRETTY_NAME", '='), field(&os, "NAME", '=')]
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or_else(|| std::env::consts::OS.into()),
        processor: processor(),
        cores: std::thread::available_parallelism().map_or(1, |n| n.get()),
        storage,
        memory: (
            kb("MemTotal").saturating_sub(kb("MemAvailable")),
            kb("MemTotal"),
        ),
        screen: names("/sys/class/drm")
            .iter()
            .filter(|p| read(p.join("status")) == "connected")
            .find_map(|p| {
                read(p.join("modes"))
                    .lines()
                    .next()
                    .map(|m| m.replace('x', " × "))
            })
            .unwrap_or_default(),
    }
}

fn processor() -> String {
    let cpu = read("/proc/cpuinfo");
    let named = [field(&cpu, "model name", ':'), field(&cpu, "Hardware", ':')]
        .into_iter()
        .find(|n| !n.is_empty());
    // Device trees list the board and then the chip, such as "google,sargo\0qcom,sdm670".
    let tree = || {
        read("/sys/firmware/devicetree/base/compatible")
            .split('\0')
            .rfind(|c| !c.is_empty())
            .map(|c| c.replace(',', " "))
    };
    named
        .or_else(tree)
        .unwrap_or_else(|| std::env::consts::ARCH.into())
}
fn memory() -> String {
    let m = read("/proc/meminfo");
    let kb = |k| {
        field(&m, k, ':')
            .trim_end_matches(" kB")
            .parse::<u64>()
            .ok()
            .map(|n| bytes(n * 1024))
    };
    kb("MemTotal")
        .zip(kb("MemAvailable"))
        .map(|(t, a)| format!("{t}, {a} free"))
        .unwrap_or_default()
}
fn battery() -> Vec<(&'static str, String)> {
    let Some(p) = names("/sys/class/power_supply")
        .into_iter()
        .find(|p| read(p.join("type")) == "Battery" && read(p.join("scope")) != "Device")
    else {
        return vec![];
    };
    let num = |a: &str, b: &str| {
        read(p.join(a))
            .parse::<f64>()
            .or_else(|_| read(p.join(b)).parse())
            .ok()
    };
    let full = num("charge_full", "energy_full")
        .zip(num("charge_full_design", "energy_full_design"))
        .filter(|f| f.1 > 0.0);
    vec![
        (
            "Charge",
            format!(
                "{}%, {}",
                read(p.join("capacity")),
                read(p.join("status")).to_lowercase()
            ),
        ),
        (
            "Health",
            full.map(|(f, d)| {
                format!(
                    "{}% of original capacity",
                    (100.0 * f / d).round().min(100.0)
                )
            })
            .unwrap_or_default(),
        ),
        (
            "Capacity",
            num("charge_full_design", "")
                .map(|m| format!("{} mAh", (m / 1000.0) as i64))
                .unwrap_or_default(),
        ),
        (
            "Charge cycles",
            num("cycle_count", "")
                .filter(|n| *n > 0.0)
                .map(|n| n.to_string())
                .unwrap_or_default(),
        ),
        (
            "Temperature",
            num("temp", "")
                .map(|t| format!("{:.1} °C", t / 10.0))
                .unwrap_or_default(),
        ),
        (
            "Voltage",
            num("voltage_now", "")
                .filter(|v| *v > 0.0)
                .map(|v| format!("{:.2} V", v / 1e6))
                .unwrap_or_default(),
        ),
        ("Type", read(p.join("technology"))),
    ]
}
fn span(s: u64) -> String {
    let (d, h, m) = (s / 86400, s / 3600 % 24, s / 60 % 60);
    [(d, "d"), (h, "h"), (m, "min")]
        .iter()
        .filter(|(v, n)| *v > 0 || *n == "min")
        .map(|(v, n)| format!("{v} {n}"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn all() -> Vec<Group> {
    let os = read("/etc/os-release");
    let system = [field(&os, "PRETTY_NAME", '='), field(&os, "NAME", '=')]
        .into_iter()
        .find(|n| !n.is_empty())
        .unwrap_or_else(|| std::env::consts::OS.into());
    let up = read("/proc/uptime")
        .split('.')
        .next()
        .and_then(|s| s.parse().ok())
        .map(span)
        .unwrap_or_default();
    let gpu = names("/sys/class/drm")
        .iter()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("renderD"))
        })
        .map(|p| field(&read(p.join("device/uevent")), "DRIVER", '='))
        .find(|d| !d.is_empty())
        .unwrap_or_default();
    let modem: serde_json::Value =
        serde_json::from_str(&run(&["mmcli", "-m", "any", "-J"])).unwrap_or_default();
    let modem = |a: &str| {
        modem
            .pointer(a)
            .and_then(|v| v.as_str())
            .filter(|v| *v != "--")
            .unwrap_or_default()
            .to_owned()
    };
    let mut net = vec![];
    for p in names("/sys/class/net") {
        if p.join("device").exists() {
            net.push((
                if p.join("phy80211").exists() {
                    "Wi-Fi MAC address"
                } else {
                    "MAC address"
                },
                read(p.join("address")),
            ));
        }
    }
    let ips = run(&["ip", "-o", "addr", "show", "scope", "global"]);
    net.push((
        "IP addresses",
        ips.lines()
            .filter_map(|l| l.split_whitespace().nth(3)?.split('/').next())
            .collect::<Vec<_>>()
            .join("\n"),
    ));

    let groups = [
        (
            "Device",
            vec![
                ("Model", model()),
                ("Name", read("/proc/sys/kernel/hostname")),
                (
                    "Serial number",
                    read("/sys/firmware/devicetree/base/serial-number"),
                ),
            ],
        ),
        (
            "Software",
            vec![
                ("System", system),
                ("pShellMaterial", env!("CARGO_PKG_VERSION").into()),
                ("Kernel", read("/proc/sys/kernel/osrelease")),
                ("Running for", up),
            ],
        ),
        (
            "Hardware",
            vec![
                ("Processor", processor()),
                (
                    "Cores",
                    std::thread::available_parallelism()
                        .map(|n| n.to_string())
                        .unwrap_or_default(),
                ),
                ("Architecture", std::env::consts::ARCH.into()),
                ("Graphics driver", gpu),
                ("Memory", memory()),
                (
                    "Storage",
                    space(&home())
                        .map(|(free, total)| format!("{}, {} free", bytes(total), bytes(free)))
                        .unwrap_or_default(),
                ),
            ],
        ),
        ("Battery", battery()),
        (
            "Mobile",
            vec![
                ("Modem", modem("/modem/generic/model")),
                ("Modem firmware", modem("/modem/generic/revision")),
                ("Phone number", modem("/modem/generic/own-numbers/0")),
                ("IMEI", modem("/modem/3gpp/imei")),
            ],
        ),
        ("Network", net),
    ];
    const PRIVATE: [&str; 6] = [
        "Serial number",
        "Phone number",
        "IMEI",
        "MAC address",
        "Wi-Fi MAC address",
        "IP addresses",
    ];
    let facts = |l: Vec<(&'static str, String)>| {
        l.into_iter()
            .filter(|f| !f.1.is_empty())
            .map(|(name, value)| Fact {
                name,
                value,
                private: PRIVATE.contains(&name),
            })
            .collect::<Vec<_>>()
    };
    groups
        .into_iter()
        .map(|(t, l)| (t, facts(l)))
        .filter(|g| !g.1.is_empty())
        .collect()
}
