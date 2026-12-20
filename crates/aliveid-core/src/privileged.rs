//! Root actions go through the dependency-free helpers in /usr/libexec/aliveid,
//! started with pkexec. Polkit policy: data/polkit/org.aliveid.policy
//!   charge limit → active local user, no password
//!   NVIDIA fix   → administrator password

use anyhow::{Result, anyhow, bail};
use std::path::PathBuf;
use std::process::Command;

fn libexec() -> PathBuf {
    std::env::var_os("ALIVEID_LIBEXEC")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/libexec/aliveid".into())
}

fn is_root() -> bool {
    crate::hw::read("/proc/self/status")
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .map(|l| l.split_whitespace().nth(2) == Some("0"))
        })
        .unwrap_or(false)
}

fn run(helper: &str, args: &[&str]) -> Result<String> {
    let exe = libexec().join(helper);
    if !exe.exists() {
        bail!(
            "{}가 없어요. aliveid-core 패키지를 설치하세요",
            exe.display()
        );
    }
    let out = if is_root() {
        Command::new(&exe).args(args).output()?
    } else {
        Command::new("pkexec").arg(&exe).args(args).output()?
    };
    match out.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        Some(126) | Some(127) if !is_root() => Err(anyhow!("권한 요청이 취소됐어요")),
        code => {
            let err = String::from_utf8_lossy(&out.stderr);
            Err(anyhow!(
                "{}",
                if err.trim().is_empty() {
                    format!("{helper} 실패 ({code:?})")
                } else {
                    err.trim().to_string()
                }
            ))
        }
    }
}

pub fn set_charge_limit(enabled: bool) -> Result<String> {
    run(
        "aliveid-charge-limit",
        &[if enabled { "on" } else { "off" }],
    )
}

pub fn nvidia_fix() -> Result<String> {
    run("aliveid-nvidia-fix", &[])
}
