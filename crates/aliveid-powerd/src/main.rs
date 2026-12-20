//! aliveid-powerd — runs in the user session (systemd --user).
//!
//! • Charger unplugged → battery mode (default 조용함) + 60Hz panel
//! • Charger plugged   → AC mode (default 균형) + highest refresh rate
//! • Settings file changes are picked up within a few seconds.
//! • At login, warns if the NVIDIA module doesn't match the running kernel.
//!
//! It only acts at transitions (and at startup), so a mode the user picks by
//! hand stays until the next plug/unplug, like on a Mac.

use aliveid_core::{config, display, hw, notify, nvidia, power};
use anyhow::Result;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime};
use zbus::blocking::{Connection, Proxy};

#[derive(Debug)]
enum Event {
    PowerSource(bool),
    SettingsChanged,
}

fn log(msg: &str) {
    // stderr goes to the journal: journalctl --user -u aliveid-powerd
    eprintln!("{msg}");
}

fn apply(on_ac: bool, why: &str) {
    let s = config::load();
    if !s.auto_power {
        log(&format!("{why}: 자동 전환 꺼짐, 그대로 둠"));
        return;
    }
    let (mode, target) = if on_ac {
        (s.ac_mode, s.ac_target())
    } else {
        (s.battery_mode, s.battery_target())
    };
    let src = if on_ac {
        "전원 어댑터"
    } else {
        "배터리"
    };

    match power::set_mode(mode) {
        Ok(()) => log(&format!("{why}: {src} → 성능 모드 {}", mode.label())),
        Err(e) => log(&format!("{why}: 성능 모드 실패: {e:#}")),
    }
    if s.auto_refresh {
        match display::set_refresh(target, display::Method::Temporary) {
            Ok(Some(m)) => log(&format!("{why}: 화면 → {}", m.id)),
            Ok(None) => {}
            Err(e) => log(&format!("{why}: 화면 주사율 실패: {e:#}")),
        }
    }
}

fn watch_upower(tx: mpsc::Sender<Event>) -> Result<()> {
    let conn = Connection::system()?;
    let upower = Proxy::new(
        &conn,
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower",
        "org.freedesktop.UPower",
    )?;
    for change in upower.receive_property_changed::<bool>("OnBattery") {
        if let Ok(on_battery) = change.get()
            && tx.send(Event::PowerSource(!on_battery)).is_err()
        {
            break;
        }
    }
    Ok(())
}

fn watch_settings(tx: mpsc::Sender<Event>) {
    let mtime = || {
        std::fs::metadata(config::path())
            .and_then(|m| m.modified())
            .ok()
    };
    let mut last: Option<SystemTime> = mtime();
    loop {
        thread::sleep(Duration::from_secs(2));
        let now = mtime();
        if now != last {
            last = now;
            if tx.send(Event::SettingsChanged).is_err() {
                return;
            }
        }
    }
}

fn check_nvidia() {
    let h = nvidia::health();
    if h.present && !h.ok {
        log(&format!("NVIDIA 경고: {}", h.message));
        let body = match &h.fix_package {
            Some(p) => format!(
                "{}.\n터미널에서 'aliveid nvidia-fix'를 실행한 뒤 재부팅하세요.\n(설치할 패키지: {p})",
                h.message
            ),
            None => h.message.clone(),
        };
        let _ = notify::send("외장 그래픽(RTX)이 꺼져 있어요", &body, "dialog-warning");
    }
}

fn main() -> Result<()> {
    log(&format!("aliveid-powerd {} 시작", aliveid_core::VERSION));
    if !hw::is_supported_device() {
        log(&format!(
            "경고: 공식 지원 기기가 아니에요 ({})",
            hw::device_model()
        ));
    }
    check_nvidia();

    let mut on_ac = hw::on_ac().unwrap_or(true);
    apply(on_ac, "시작");

    let (tx, rx) = mpsc::channel();
    let tx2 = tx.clone();
    thread::spawn(move || {
        if let Err(e) = watch_upower(tx2) {
            log(&format!("UPower 감시 실패: {e:#}"));
        }
    });
    thread::spawn(move || watch_settings(tx));

    for ev in rx {
        match ev {
            Event::PowerSource(ac) if ac != on_ac => {
                on_ac = ac;
                // let the EC and Mutter settle after the plug event
                thread::sleep(Duration::from_millis(800));
                apply(
                    on_ac,
                    if ac {
                        "어댑터 연결"
                    } else {
                        "어댑터 분리"
                    },
                );
            }
            Event::PowerSource(_) => {}
            Event::SettingsChanged => apply(hw::on_ac().unwrap_or(on_ac), "설정 변경"),
        }
    }
    Ok(())
}
