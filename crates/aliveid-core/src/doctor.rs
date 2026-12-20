//! Hardware check (`aliveid doctor`). Read-only.

use crate::{display, hw, nvidia};
use serde::Serialize;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub level: Level,
    pub item: String,
    pub detail: String,
    /// What to run or do about it, if anything.
    pub fix: Option<String>,
}

fn c(level: Level, item: &str, detail: impl Into<String>) -> Check {
    Check {
        level,
        item: item.into(),
        detail: detail.into(),
        fix: None,
    }
}

fn cmd_out(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn run() -> Vec<Check> {
    use Level::*;
    let mut v = Vec::new();

    let model = hw::device_model();
    v.push(if hw::is_supported_device() {
        c(Ok, "기기", format!("{model} ({})", hw::product_name()))
    } else {
        c(Warn, "기기", format!("공식 지원 기기가 아니에요: {model}"))
    });
    v.push(c(
        Ok,
        "OS / 커널",
        format!("{} / {}", hw::os_pretty_name(), hw::kernel_release()),
    ));

    // graphics
    let gpus = hw::gpus();
    let igpu = gpus.iter().find(|g| g.vendor == "0x8086");
    v.push(match igpu.and_then(|g| g.driver.clone()) {
        Some(d) => c(Ok, "내장 그래픽 (Intel)", format!("{d} 드라이버")),
        None => c(Fail, "내장 그래픽 (Intel)", "드라이버 없음"),
    });
    let nv = nvidia::health();
    if nv.present {
        let mut chk = c(
            if nv.ok { Ok } else { Fail },
            "외장 그래픽 (NVIDIA)",
            nv.message.clone(),
        );
        if !nv.ok {
            chk.fix = Some(match &nv.fix_package {
                Some(p) => format!("aliveid nvidia-fix  (설치할 패키지: {p}), 그다음 재부팅"),
                None => "재부팅 후 다시 확인".into(),
            });
        }
        v.push(chk);
    }
    if let Some(q) = cmd_out("prime-select", &["query"]) {
        v.push(c(Ok, "그래픽 전환 모드", format!("prime-select: {q}")));
    }

    // display
    v.push(match display::builtin_panel() {
        Result::Ok(Some(p)) => {
            let cur = p
                .current()
                .map(|m| format!("{}x{}@{}Hz", m.width, m.height, m.refresh.round()))
                .unwrap_or_default();
            let rates: Vec<String> = p.rates().iter().map(|r| format!("{r}Hz")).collect();
            c(
                Ok,
                "내장 화면",
                format!("현재 {cur} / 지원 주사율: {}", rates.join(" ")),
            )
        }
        Result::Ok(None) => c(Fail, "내장 화면", "내장 화면을 찾지 못했어요"),
        Err(_) => c(Warn, "내장 화면", "GNOME 세션 밖이라 확인할 수 없어요"),
    });

    // network
    let wifi = cmd_out("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE", "dev"]).and_then(|s| {
        s.lines().find_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            (f.len() >= 3 && f[1] == "wifi").then(|| (f[0].to_string(), f[2].to_string()))
        })
    });
    v.push(match wifi {
        Some((dev, st)) if st == "connected" => c(Ok, "Wi-Fi", format!("{dev} 연결됨")),
        Some((dev, st)) => c(Warn, "Wi-Fi", format!("{dev} {st}")),
        None => c(Fail, "Wi-Fi", "장치 없음"),
    });
    v.push(match hw::bluetooth_soft_blocked() {
        Some(false) => c(Ok, "블루투스", "켜짐"),
        Some(true) => c(
            Warn,
            "블루투스",
            "장치는 정상, 소프트웨어로 꺼져 있어요 (설정에서 켜면 돼요)",
        ),
        None => c(Fail, "블루투스", "장치 없음"),
    });

    // audio
    let sink = cmd_out("wpctl", &["inspect", "@DEFAULT_AUDIO_SINK@"]).and_then(|s| {
        s.lines().find_map(|l| {
            l.trim()
                .trim_start_matches("* ")
                .strip_prefix("node.description = ")
                .map(|d| d.trim_matches('"').to_string())
        })
    });
    v.push(match sink {
        Some(s) => c(Ok, "사운드 출력", s),
        None => c(Fail, "사운드 출력", "기본 출력 장치 없음"),
    });

    // Legion specifics
    let (prof, choices) = hw::platform_profile();
    v.push(match prof {
        Some(p) => c(
            Ok,
            "성능 모드 (펌웨어)",
            format!("현재 {p} / 선택지: {}", choices.join(" ")),
        ),
        None => c(Fail, "성능 모드 (펌웨어)", "platform_profile 없음"),
    });
    let pl = hw::cpu_power_limits();
    if !pl.is_empty() {
        let s: Vec<String> = pl.iter().map(|(k, v)| format!("{k}={v}W")).collect();
        v.push(c(Ok, "CPU 전력 한도", s.join(" ")));
    }
    let fans = hw::fans();
    v.push(if fans.is_empty() {
        c(Fail, "팬", "팬 센서 없음")
    } else {
        c(
            Ok,
            "팬",
            fans.iter()
                .map(|(k, v)| format!("{k}={v}rpm"))
                .collect::<Vec<_>>()
                .join(" "),
        )
    });
    v.push(match hw::cpu_temp_c() {
        Some(t) => c(Ok, "CPU 온도", format!("{t}°C")),
        None => c(Warn, "CPU 온도", "coretemp 없음"),
    });
    v.push(match hw::charge_limit_enabled() {
        Some(true) => c(Ok, "배터리 충전 한도", "보호 모드 켜짐 (약 80%)"),
        Some(false) => Check {
            fix: Some("aliveid charge-limit on".into()),
            ..c(Warn, "배터리 충전 한도", "보호 모드 꺼짐")
        },
        None => c(Fail, "배터리 충전 한도", "조절 장치 없음"),
    });
    v.push(
        if hw::usb_device_present(hw::RGB_USB_ID.0, hw::RGB_USB_ID.1) {
            c(
                Warn,
                "키보드 RGB",
                "ITE 8258 (048d:c195) 인식됨, 제어 기능은 다음 단계",
            )
        } else {
            c(Fail, "키보드 RGB", "RGB 컨트롤러를 찾지 못했어요")
        },
    );
    v.push(match hw::battery() {
        Some(b) => c(
            Ok,
            "배터리",
            format!(
                "{}% {}, 건강도 {}%, 충전 {}회",
                b.capacity.unwrap_or(0),
                b.status.unwrap_or_default(),
                b.health.map_or("?".into(), |h| h.to_string()),
                b.cycle_count.map_or("?".into(), |n| n.to_string())
            ),
        ),
        None => c(Fail, "배터리", "배터리 없음"),
    });

    // stage 3 prerequisites
    v.push(if hw::virtualization_supported() {
        c(Ok, "가상화 (VT-x)", "지원")
    } else {
        c(Fail, "가상화 (VT-x)", "BIOS에서 켜야 해요")
    });
    for t in [
        "steam",
        "wine",
        "qemu-system-x86_64",
        "virt-manager",
        "cubic",
    ] {
        v.push(if hw::in_path(t) {
            c(Ok, &format!("도구: {t}"), "설치됨")
        } else {
            c(Warn, &format!("도구: {t}"), "미설치")
        });
    }
    v
}
