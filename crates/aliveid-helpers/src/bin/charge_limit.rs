//! aliveid-charge-limit — root helper (pkexec / systemd), std only.
//!
//!   aliveid-charge-limit on|off   set now and remember
//!   aliveid-charge-limit apply    apply the remembered state at boot (default: on)
//!
//! Writes only the battery conservation control. Accepts nothing else.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::exit;

const STATE: &str = "/var/lib/aliveid/charge-limit";

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    exit(1)
}

fn read(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

/// (path, value for on, value for off)
fn target() -> Option<(PathBuf, &'static str, &'static str)> {
    for e in fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let p = e.path();
        if read(&p.join("type")).as_deref() == Some("Battery") && p.join("charge_types").exists() {
            return Some((p.join("charge_types"), "Long_Life", "Standard"));
        }
    }
    for e in fs::read_dir("/sys/bus/platform/drivers/ideapad_acpi")
        .ok()?
        .flatten()
    {
        let p = e.path().join("conservation_mode");
        if p.exists() {
            return Some((p, "1", "0"));
        }
    }
    None
}

fn is_root() -> bool {
    read(Path::new("/proc/self/status"))
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .map(|l| l.split_whitespace().nth(2) == Some("0"))
        })
        .unwrap_or(false)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = match args.as_slice() {
        [a] if matches!(a.as_str(), "on" | "off" | "apply") => a.as_str(),
        _ => fail("사용법: aliveid-charge-limit on|off|apply"),
    };
    if !is_root() {
        fail("root 권한이 필요해요");
    }
    let on = match arg {
        "apply" => read(Path::new(STATE)).as_deref() != Some("off"),
        a => a == "on",
    };
    let Some((path, v_on, v_off)) = target() else {
        fail("이 기기에서는 충전 한도를 조절할 수 없어요")
    };
    if let Err(e) = fs::write(&path, if on { v_on } else { v_off }) {
        fail(&format!("{} 쓰기 실패: {e}", path.display()));
    }
    if arg != "apply" {
        let _ = fs::create_dir_all("/var/lib/aliveid");
        if let Err(e) = fs::write(STATE, if on { "on\n" } else { "off\n" }) {
            fail(&format!("상태 저장 실패: {e}"));
        }
    }
    println!("{}", if on { "on" } else { "off" });
}
