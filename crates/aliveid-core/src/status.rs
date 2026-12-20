//! One snapshot of everything the settings app shows (`aliveid status --json`).

use crate::{config, display, hw, nvidia, power};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
pub struct DisplayStatus {
    pub connector: String,
    pub width: i32,
    pub height: i32,
    pub current_hz: u32,
    pub rates: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub version: &'static str,
    pub device: String,
    pub supported_device: bool,
    pub os: String,
    pub kernel: String,
    pub on_ac: Option<bool>,
    pub battery: Option<hw::Battery>,
    pub charge_limit: Option<bool>,
    pub mode: Option<power::Mode>,
    pub mode_label: Option<&'static str>,
    pub modes: Vec<power::Mode>,
    pub platform_profile: Option<String>,
    pub cpu_power_limits: BTreeMap<String, i64>,
    pub fans: BTreeMap<String, i64>,
    pub cpu_temp_c: Option<i64>,
    pub nvidia: nvidia::NvidiaHealth,
    pub display: Option<DisplayStatus>,
    pub settings: config::Settings,
}

pub fn collect() -> Status {
    let mode = power::get_mode().ok().flatten();
    let display = display::builtin_panel().ok().flatten().and_then(|p| {
        let cur = p.current()?.clone();
        Some(DisplayStatus {
            connector: p.connector.clone(),
            width: cur.width,
            height: cur.height,
            current_hz: cur.refresh.round() as u32,
            rates: p.rates(),
        })
    });
    Status {
        version: env!("CARGO_PKG_VERSION"),
        device: hw::device_model(),
        supported_device: hw::is_supported_device(),
        os: hw::os_pretty_name(),
        kernel: hw::kernel_release(),
        on_ac: hw::on_ac(),
        battery: hw::battery(),
        charge_limit: hw::charge_limit_enabled(),
        mode,
        mode_label: mode.map(|m| m.label()),
        modes: power::available_modes().unwrap_or_default(),
        platform_profile: hw::platform_profile().0,
        cpu_power_limits: hw::cpu_power_limits(),
        fans: hw::fans(),
        cpu_temp_c: hw::cpu_temp_c(),
        nvidia: nvidia::health(),
        display,
        settings: config::load(),
    }
}
