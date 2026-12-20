//! aliveid-nvidia-fix — root helper (pkexec, admin password), std only.
//! Installs the NVIDIA kernel modules for the running kernel: the fix for
//! "nvidia-smi couldn't communicate with the NVIDIA driver" after a kernel update.
//! Takes no arguments; package names come only from dpkg and uname.

use std::process::{Command, exit};

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    exit(1)
}

fn is_driver_package(pkg: &str) -> bool {
    let Some(rest) = pkg.strip_prefix("nvidia-driver-") else {
        return false;
    };
    let (num, flavor) = rest.split_once('-').unwrap_or((rest, ""));
    !num.is_empty()
        && num.chars().all(|c| c.is_ascii_digit())
        && matches!(flavor, "" | "open" | "server" | "server-open")
}

fn installed(pattern: &str) -> Vec<String> {
    let out = Command::new("/usr/bin/dpkg-query")
        .args(["-W", "-f=${Package} ${Status}\n", pattern])
        .output()
        .unwrap_or_else(|e| fail(&format!("dpkg-query 실행 실패: {e}")));
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            l.split_once(' ')
                .filter(|(_, s)| *s == "install ok installed")
                .map(|(p, _)| p.to_string())
        })
        .collect()
}

fn main() {
    if std::env::args().len() != 1 {
        fail("인자를 받지 않아요");
    }
    if euid() != 0 {
        fail("root 권한이 필요해요");
    }
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| fail("커널 버전을 읽지 못했어요"));
    let driver = installed("nvidia-driver-*")
        .into_iter()
        .find(|p| is_driver_package(p))
        .unwrap_or_else(|| fail("설치된 nvidia-driver 패키지가 없어요"));
    let branch = driver.trim_start_matches("nvidia-driver-");

    let mut pkgs = vec![
        format!("linux-modules-nvidia-{branch}-{kernel}"),
        driver.clone(),
    ];
    // keep the HWE meta package in step so the next kernel brings its module too
    let meta = format!("linux-modules-nvidia-{branch}-generic-hwe-24.04");
    if !installed(&meta).is_empty() {
        pkgs.push(meta);
    }
    println!("드라이버 {driver}, 커널 {kernel}");
    println!("설치: {}", pkgs.join(" "));

    let apt = |args: &[&str]| {
        let ok = Command::new("/usr/bin/apt-get")
            .args(args)
            .env("DEBIAN_FRONTEND", "noninteractive")
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            fail(&format!("apt-get {} 실패", args[0]));
        }
    };
    apt(&["update", "-q"]);
    let mut install = vec!["install", "-y", "-q"];
    install.extend(pkgs.iter().map(String::as_str));
    apt(&install);
    println!("완료: 재부팅하면 NVIDIA GPU가 켜져요.");
}

fn euid() -> u32 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(2)?.parse().ok())
        })
        .unwrap_or(u32::MAX)
}
