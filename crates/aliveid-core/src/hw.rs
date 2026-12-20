//! Read-only hardware state from sysfs. No root, no D-Bus.

use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const SUPPORTED_DEVICE: &str = "Legion Pro 5 16IAX10H";
pub const NVIDIA_PCI_VENDOR: &str = "0x10de";
/// ITE 8258 keyboard RGB controller in this laptop (USB 048d:c195).
pub const RGB_USB_ID: (&str, &str) = ("048d", "c195");

/// `/sys`, or `$ALIVEID_SYSFS_ROOT/sys` for tests against a fake tree.
fn sys() -> PathBuf {
    match std::env::var_os("ALIVEID_SYSFS_ROOT") {
        Some(root) => PathBuf::from(root).join("sys"),
        None => PathBuf::from("/sys"),
    }
}

pub fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

pub fn read_int(path: impl AsRef<Path>) -> Option<i64> {
    read(path)?.parse().ok()
}

/// Sorted entries of a directory (empty when missing).
pub fn entries(dir: impl AsRef<Path>) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    v.sort_by_key(|a| natural_key(a));
    v
}

fn natural_key(p: &Path) -> (String, u64) {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let digits: String = name
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let stem = name[..name.len() - digits.len()].to_string();
    (stem, digits.parse().unwrap_or(0))
}

/// Parse sysfs choice lists like `Fast [Standard] Long_Life` → (all, current).
pub fn parse_choice_list(text: &str) -> (Vec<String>, Option<String>) {
    let mut items = Vec::new();
    let mut current = None;
    for tok in text.split_whitespace() {
        if let Some(inner) = tok.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
            current = Some(inner.to_string());
            items.push(inner.to_string());
        } else {
            items.push(tok.to_string());
        }
    }
    (items, current)
}

pub fn device_model() -> String {
    read(sys().join("class/dmi/id/product_version")).unwrap_or_default()
}

pub fn product_name() -> String {
    read(sys().join("class/dmi/id/product_name")).unwrap_or_default()
}

pub fn is_supported_device() -> bool {
    device_model().contains(SUPPORTED_DEVICE)
}

pub fn kernel_release() -> String {
    read("/proc/sys/kernel/osrelease").unwrap_or_default()
}

pub fn os_pretty_name() -> String {
    read("/etc/os-release")
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix("PRETTY_NAME=")
                    .map(|v| v.trim_matches('"').to_string())
            })
        })
        .unwrap_or_default()
}

// --- power supply --------------------------------------------------------------

fn supplies(kind: &str) -> Vec<PathBuf> {
    entries(sys().join("class/power_supply"))
        .into_iter()
        .filter(|p| read(p.join("type")).as_deref() == Some(kind))
        .collect()
}

/// true on AC power, false on battery, None when unknown.
pub fn on_ac() -> Option<bool> {
    let mains = supplies("Mains");
    if mains.is_empty() {
        return None;
    }
    Some(
        mains
            .iter()
            .any(|m| read(m.join("online")).as_deref() == Some("1")),
    )
}

#[derive(Debug, Clone, Serialize)]
pub struct Battery {
    pub capacity: Option<i64>,
    pub status: Option<String>,
    /// energy_full / energy_full_design, percent
    pub health: Option<i64>,
    pub power_w: Option<f64>,
    pub cycle_count: Option<i64>,
    pub charge_types: Vec<String>,
    pub charge_type: Option<String>,
}

pub fn battery() -> Option<Battery> {
    let b = supplies("Battery").into_iter().next()?;
    let full = read_int(b.join("energy_full"));
    let design = read_int(b.join("energy_full_design"));
    let (charge_types, charge_type) = read(b.join("charge_types"))
        .map(|t| parse_choice_list(&t))
        .unwrap_or_default();
    Some(Battery {
        capacity: read_int(b.join("capacity")),
        status: read(b.join("status")),
        health: match (full, design) {
            (Some(f), Some(d)) if d > 0 => Some((f * 100 + d / 2) / d),
            _ => None,
        },
        power_w: read_int(b.join("power_now")).map(|p| (p as f64 / 100_000.0).round() / 10.0),
        cycle_count: read_int(b.join("cycle_count")),
        charge_types,
        charge_type,
    })
}

/// Battery conservation mode (charge stops near 80%).
/// Newer kernels expose it as charge_types=Long_Life, older ones via ideapad_acpi.
pub fn charge_limit_enabled() -> Option<bool> {
    if let Some(ct) = supplies("Battery")
        .into_iter()
        .next()
        .and_then(|b| read(b.join("charge_types")))
        && let (_, Some(cur)) = parse_choice_list(&ct)
    {
        return Some(cur == "Long_Life");
    }
    entries(sys().join("bus/platform/drivers/ideapad_acpi"))
        .into_iter()
        .find_map(|d| read(d.join("conservation_mode")))
        .map(|v| v == "1")
}

// --- platform profile, CPU, fans -------------------------------------------------

pub fn platform_profile() -> (Option<String>, Vec<String>) {
    let cur = read(sys().join("firmware/acpi/platform_profile"));
    let choices = read(sys().join("firmware/acpi/platform_profile_choices"))
        .map(|s| s.split_whitespace().map(String::from).collect())
        .unwrap_or_default();
    (cur, choices)
}

/// Lenovo firmware CPU power limits (watts), e.g. ppt_pl1_spl / ppt_pl2_sppt.
pub fn cpu_power_limits() -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for fw in entries(sys().join("class/firmware-attributes")) {
        if !fw
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("lenovo-wmi-other"))
        {
            continue;
        }
        for a in entries(fw.join("attributes")) {
            let name = a.file_name().unwrap().to_string_lossy().into_owned();
            if name.starts_with("ppt_")
                && let Some(v) = read_int(a.join("current_value"))
            {
                out.insert(name, v);
            }
        }
    }
    out
}

pub fn fans() -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for h in entries(sys().join("class/hwmon")) {
        for f in entries(&h) {
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            if let Some(fan) = name
                .strip_prefix("fan")
                .and_then(|n| n.strip_suffix("_input"))
                && let Some(v) = read_int(&f)
            {
                out.insert(format!("fan{fan}"), v);
            }
        }
    }
    out
}

pub fn cpu_temp_c() -> Option<i64> {
    entries(sys().join("class/hwmon"))
        .into_iter()
        .find(|h| read(h.join("name")).as_deref() == Some("coretemp"))
        .and_then(|h| read_int(h.join("temp1_input")))
        .map(|v| v / 1000)
}

// --- GPU, USB, CPU flags ------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct Gpu {
    pub pci: String,
    pub vendor: String,
    pub driver: Option<String>,
    /// "active" or "suspended" (runtime PM; suspended = powered off)
    pub runtime_status: Option<String>,
}

pub fn gpus() -> Vec<Gpu> {
    entries(sys().join("bus/pci/devices"))
        .into_iter()
        .filter(|d| read(d.join("class")).is_some_and(|c| c.starts_with("0x03")))
        .map(|d| Gpu {
            pci: d.file_name().unwrap().to_string_lossy().into_owned(),
            vendor: read(d.join("vendor")).unwrap_or_default(),
            driver: fs::read_link(d.join("driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())),
            runtime_status: read(d.join("power/runtime_status")),
        })
        .collect()
}

pub fn usb_device_present(vendor: &str, product: &str) -> bool {
    entries(sys().join("bus/usb/devices")).into_iter().any(|d| {
        read(d.join("idVendor")).as_deref() == Some(vendor)
            && read(d.join("idProduct")).as_deref() == Some(product)
    })
}

pub fn bluetooth_soft_blocked() -> Option<bool> {
    let radios: Vec<_> = entries(sys().join("class/rfkill"))
        .into_iter()
        .filter(|r| read(r.join("type")).as_deref() == Some("bluetooth"))
        .collect();
    if radios.is_empty() {
        return None;
    }
    Some(
        radios
            .iter()
            .any(|r| read(r.join("soft")).as_deref() == Some("1")),
    )
}

pub fn virtualization_supported() -> bool {
    read("/proc/cpuinfo").is_some_and(|c| {
        c.lines()
            .filter(|l| l.starts_with("flags"))
            .any(|l| l.split_whitespace().any(|f| f == "vmx" || f == "svm"))
    })
}

pub fn in_path(cmd: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file()))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_list() {
        let (all, cur) = parse_choice_list("Fast [Standard] Long_Life");
        assert_eq!(all, ["Fast", "Standard", "Long_Life"]);
        assert_eq!(cur.as_deref(), Some("Standard"));
        assert_eq!(
            parse_choice_list("a b"),
            (vec!["a".into(), "b".into()], None)
        );
    }

    #[test]
    fn natural_sort() {
        let mut v = vec![
            PathBuf::from("hwmon10"),
            PathBuf::from("hwmon2"),
            PathBuf::from("hwmon1"),
        ];
        v.sort_by_key(|a| natural_key(a));
        assert_eq!(
            v,
            [
                PathBuf::from("hwmon1"),
                PathBuf::from("hwmon2"),
                PathBuf::from("hwmon10")
            ]
        );
    }
}
