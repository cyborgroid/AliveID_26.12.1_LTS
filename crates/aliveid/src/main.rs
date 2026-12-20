//! `aliveid` — AliveID OS command line. Every command takes --json for the C# settings app.

use aliveid_core::{config, display, doctor, games, nvidia, power, privileged, status};
use anyhow::Result;
use clap::{Parser, Subcommand};
use serde_json::json;

#[derive(Parser)]
#[command(
    name = "aliveid",
    version,
    about = "AliveID OS: Legion Pro 5 16IAX10H 통합 도구"
)]
struct Cli {
    /// Machine-readable output (used by the AliveID Settings app)
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// 기기 상태 한눈에 보기
    Status,
    /// 하드웨어 점검
    Doctor,
    /// 성능 모드 보기/바꾸기: quiet(조용함) | balanced(균형) | performance(성능)
    Mode { mode: Option<power::Mode> },
    /// 내장 화면 주사율 보기/바꾸기: 60 | 240 | max
    Refresh {
        target: Option<String>,
        /// 바꾸지 않고 GNOME에 가능한지만 물어봐요
        #[arg(long)]
        verify: bool,
    },
    /// 배터리 충전 한도(약 80%) 보기/켜기/끄기
    ChargeLimit { state: Option<OnOff> },
    /// 사용자 설정 보기/바꾸기
    Config {
        #[command(subcommand)]
        action: Option<ConfigCmd>,
    },
    /// 게임이 AliveID OS에서 돌아가는지 확인 (이름 또는 Steam 앱 ID)
    GameCheck {
        query: Vec<String>,
        #[arg(long, default_value_t = 3)]
        limit: usize,
    },
    /// 현재 커널에 맞는 NVIDIA 모듈 설치 (관리자 암호 필요)
    NvidiaFix,
}

#[derive(Subcommand)]
enum ConfigCmd {
    /// 설정 하나 바꾸기, 예: aliveid config set battery_mode quiet
    Set { key: String, value: String },
    /// 기본값으로 되돌리기
    Reset,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum OnOff {
    On,
    Off,
}

fn print_json(v: impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&v)?);
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(&cli) {
        if cli.json {
            println!("{}", json!({ "error": format!("{e:#}") }));
        } else {
            eprintln!("오류: {e:#}");
        }
        std::process::exit(1);
    }
}

fn run(cli: &Cli) -> Result<()> {
    let j = cli.json;
    match &cli.cmd {
        Cmd::Status => {
            let s = status::collect();
            if j {
                return print_json(&s);
            }
            println!("AliveID OS {}  ·  {}", s.version, s.device);
            println!("{} / {}", s.os, s.kernel);
            println!();
            let power_src = match s.on_ac {
                Some(true) => "전원 어댑터",
                Some(false) => "배터리",
                None => "?",
            };
            if let Some(b) = &s.battery {
                println!(
                    "전원      {power_src} · 배터리 {}% {} · 건강도 {}%",
                    b.capacity.unwrap_or(0),
                    b.status.clone().unwrap_or_default(),
                    b.health.unwrap_or(0)
                );
            }
            println!(
                "충전 한도  {}",
                match s.charge_limit {
                    Some(true) => "켜짐 (약 80%)",
                    Some(false) => "꺼짐",
                    None => "지원 안 됨",
                }
            );
            println!(
                "성능 모드  {} (펌웨어: {})",
                s.mode_label.unwrap_or("?"),
                s.platform_profile.unwrap_or_default()
            );
            if let Some(d) = &s.display {
                println!("화면      {}x{} @ {}Hz", d.width, d.height, d.current_hz);
            }
            println!("NVIDIA    {}", s.nvidia.message);
            let fans: Vec<String> = s.fans.iter().map(|(k, v)| format!("{k} {v}rpm")).collect();
            println!(
                "온도/팬    CPU {}°C · {}",
                s.cpu_temp_c.unwrap_or(0),
                fans.join(" · ")
            );
            println!(
                "자동 전환  {}",
                if s.settings.auto_power {
                    format!(
                        "켜짐 (배터리: {} {}Hz / 어댑터: {} {})",
                        s.settings.battery_mode.label(),
                        s.settings.battery_refresh,
                        s.settings.ac_mode.label(),
                        s.settings.ac_refresh
                    )
                } else {
                    "꺼짐".into()
                }
            );
        }
        Cmd::Doctor => {
            let checks = doctor::run();
            if j {
                return print_json(&checks);
            }
            for c in &checks {
                let tag = match c.level {
                    doctor::Level::Ok => " OK ",
                    doctor::Level::Warn => "WARN",
                    doctor::Level::Fail => "FAIL",
                };
                println!("[{tag}] {:<20} {}", c.item, c.detail);
                if let Some(f) = &c.fix {
                    println!("       → {f}");
                }
            }
            let n = |l| checks.iter().filter(|c| c.level == l).count();
            println!(
                "\n합계: OK {} · WARN {} · FAIL {}",
                n(doctor::Level::Ok),
                n(doctor::Level::Warn),
                n(doctor::Level::Fail)
            );
            if n(doctor::Level::Fail) > 0 {
                std::process::exit(2);
            }
        }
        Cmd::Mode { mode } => {
            if let Some(m) = mode {
                power::set_mode(*m)?;
            }
            let cur = power::get_mode()?;
            if j {
                return print_json(json!({ "mode": cur, "label": cur.map(|m| m.label()) }));
            }
            println!("성능 모드: {}", cur.map_or("?", |m| m.label()));
        }
        Cmd::Refresh { target, verify } => {
            let applied = match target {
                Some(t) => {
                    let method = if *verify {
                        display::Method::Verify
                    } else {
                        display::Method::Temporary
                    };
                    display::set_refresh(t.parse()?, method)?
                }
                None => None,
            };
            let panel = display::builtin_panel()?
                .ok_or_else(|| anyhow::anyhow!("내장 화면을 찾지 못했어요"))?;
            let cur = panel.current().map(|m| m.refresh.round() as u32);
            if j {
                return print_json(json!({ "current_hz": cur, "rates": panel.rates(),
                    "applied": applied.map(|m| m.id), "verified_only": verify }));
            }
            match (verify, applied) {
                (true, Some(m)) => println!("확인됨: {}로 바꿀 수 있어요 (바꾸지 않았어요)", m.id),
                (false, Some(m)) => println!("바꿨어요: {}", m.id),
                _ => {}
            }
            println!("현재 {}Hz, 지원: {:?}", cur.unwrap_or(0), panel.rates());
        }
        Cmd::ChargeLimit { state } => {
            if let Some(s) = state {
                privileged::set_charge_limit(matches!(s, OnOff::On))?;
            }
            let on = aliveid_core::hw::charge_limit_enabled();
            if j {
                return print_json(json!({ "charge_limit": on }));
            }
            println!(
                "충전 한도: {}",
                match on {
                    Some(true) => "켜짐 (약 80%에서 멈춰요)",
                    Some(false) => "꺼짐 (100%까지 충전)",
                    None => "이 기기에서 지원 안 됨",
                }
            );
        }
        Cmd::Config { action } => {
            let mut s = config::load();
            match action {
                Some(ConfigCmd::Set { key, value }) => {
                    s.set(key, value)?;
                    config::save(&s)?;
                }
                Some(ConfigCmd::Reset) => {
                    s = config::Settings::default();
                    config::save(&s)?;
                }
                None => {}
            }
            if j {
                return print_json(&s);
            }
            println!("{}", serde_json::to_string_pretty(&s)?);
            println!("({})", config::path().display());
        }
        Cmd::GameCheck { query, limit } => {
            let q = query.join(" ");
            anyhow::ensure!(
                !q.trim().is_empty(),
                "게임 이름이나 Steam 앱 ID를 넣어 주세요"
            );
            let reports = games::check(&q, *limit)?;
            if j {
                return print_json(&reports);
            }
            if reports.is_empty() {
                println!("'{q}'에 맞는 게임을 찾지 못했어요");
            }
            for r in reports {
                println!("{} (Steam {})", r.name, r.app_id);
                println!("  → {}", r.verdict_label);
                if let Some(t) = &r.protondb_tier {
                    println!("  ProtonDB: {t} ({}건)", r.protondb_reports.unwrap_or(0));
                }
                if let Some(a) = &r.anticheat_status {
                    println!("  안티치트: {a} ({})", r.anticheats.join(", "));
                }
                println!("  {}", r.protondb_url);
            }
        }
        Cmd::NvidiaFix => {
            let h = nvidia::health();
            if h.ok {
                if j {
                    return print_json(json!({ "changed": false, "message": h.message }));
                }
                println!("NVIDIA는 이미 정상이에요: {}", h.message);
                return Ok(());
            }
            let out = privileged::nvidia_fix()?;
            if j {
                return print_json(json!({ "changed": true, "message": out.trim() }));
            }
            print!("{out}");
        }
    }
    Ok(())
}
