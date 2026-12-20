//! NVIDIA guard: detect the kernel/module mismatch that left the RTX GPU dark
//! after the 7.0.0-44 kernel update (see docs/01-hardware-report.md).

use crate::hw::{self, NVIDIA_PCI_VENDOR};
use serde::Serialize;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct NvidiaHealth {
    pub present: bool,
    pub ok: bool,
    pub message: String,
    pub driver_package: Option<String>,
    /// Package that would fix the problem, when one is known.
    pub fix_package: Option<String>,
    pub powered_off: bool,
}

/// Installed `nvidia-driver-NNN[-open|-server|-server-open]` package.
pub fn installed_driver() -> Option<String> {
    let out = Command::new("dpkg-query")
        .args(["-W", "-f=${Package} ${Status}\n", "nvidia-driver-*"])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|line| {
            let (pkg, status) = line.split_once(' ')?;
            (status == "install ok installed" && is_driver_package(pkg)).then(|| pkg.to_string())
        })
}

pub fn is_driver_package(pkg: &str) -> bool {
    let Some(rest) = pkg.strip_prefix("nvidia-driver-") else {
        return false;
    };
    let (num, flavor) = rest.split_once('-').unwrap_or((rest, ""));
    !num.is_empty()
        && num.chars().all(|c| c.is_ascii_digit())
        && matches!(flavor, "" | "open" | "server" | "server-open")
}

/// nvidia-driver-595-open + 7.0.0-44-generic → linux-modules-nvidia-595-open-7.0.0-44-generic
pub fn module_package(driver_pkg: &str, kernel: &str) -> String {
    let branch = driver_pkg.trim_start_matches("nvidia-driver-");
    format!("linux-modules-nvidia-{branch}-{kernel}")
}

pub fn module_available(kernel: &str) -> bool {
    let root = Path::new("/lib/modules").join(kernel);
    // Ubuntu prebuilt modules live in kernel/nvidia-<branch>/, DKMS builds in updates/dkms/
    let prebuilt = hw::entries(root.join("kernel"))
        .into_iter()
        .filter(|d| {
            d.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("nvidia-"))
        })
        .any(|d| has_nvidia_ko(&d));
    prebuilt || has_nvidia_ko(&root.join("updates/dkms"))
}

fn has_nvidia_ko(dir: &Path) -> bool {
    hw::entries(dir).iter().any(|f| {
        f.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("nvidia.ko"))
    })
}

pub fn health() -> NvidiaHealth {
    let gpu = hw::gpus()
        .into_iter()
        .find(|g| g.vendor == NVIDIA_PCI_VENDOR);
    let Some(gpu) = gpu else {
        return NvidiaHealth {
            present: false,
            ok: true,
            message: "NVIDIA GPU 없음".into(),
            driver_package: None,
            fix_package: None,
            powered_off: false,
        };
    };
    let powered_off = gpu.runtime_status.as_deref() == Some("suspended");
    let driver = installed_driver();
    let mut h = NvidiaHealth {
        present: true,
        ok: false,
        message: String::new(),
        driver_package: driver.clone(),
        fix_package: None,
        powered_off,
    };
    let kernel = hw::kernel_release();
    match driver {
        None => h.message = "NVIDIA 드라이버가 설치되지 않았어요".into(),
        Some(drv) if gpu.driver.as_deref() == Some("nvidia") => {
            h.ok = true;
            let state = if powered_off {
                "쉬는 중, 전원 꺼짐"
            } else {
                "작동 중"
            };
            h.message = format!("정상 ({drv}, {state})");
        }
        Some(drv) if !module_available(&kernel) => {
            h.message = format!("커널 {kernel}용 NVIDIA 모듈이 없어요");
            h.fix_package = Some(module_package(&drv, &kernel));
        }
        Some(_) => h.message = "NVIDIA 모듈은 있지만 로드되지 않았어요. 재부팅해 보세요".into(),
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_names() {
        assert!(is_driver_package("nvidia-driver-595-open"));
        assert!(is_driver_package("nvidia-driver-580"));
        assert!(is_driver_package("nvidia-driver-620-server-open"));
        assert!(!is_driver_package("nvidia-driver-binary"));
        assert!(!is_driver_package("nvidia-driver-libs"));
    }

    #[test]
    fn module_name() {
        assert_eq!(
            module_package("nvidia-driver-595-open", "7.0.0-44-generic"),
            "linux-modules-nvidia-595-open-7.0.0-44-generic"
        );
    }
}
