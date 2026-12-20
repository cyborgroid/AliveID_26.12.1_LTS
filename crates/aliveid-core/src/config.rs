//! User settings: ~/.config/aliveid/settings.json

use crate::display::Target;
use crate::power::Mode;
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Switch mode automatically when the charger is plugged or unplugged.
    pub auto_power: bool,
    pub battery_mode: Mode,
    pub ac_mode: Mode,
    /// Lower the panel refresh rate on battery.
    pub auto_refresh: bool,
    /// "60" or "max"
    pub battery_refresh: String,
    pub ac_refresh: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            auto_power: true,
            battery_mode: Mode::Quiet,
            ac_mode: Mode::Balanced,
            auto_refresh: true,
            battery_refresh: "60".into(),
            ac_refresh: "max".into(),
        }
    }
}

impl Settings {
    pub fn battery_target(&self) -> Target {
        self.battery_refresh.parse().unwrap_or(Target::Hz(60))
    }
    pub fn ac_target(&self) -> Target {
        self.ac_refresh.parse().unwrap_or(Target::Max)
    }

    /// Set one key from strings (used by `aliveid config set` and the C# app).
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        let b = || match value {
            "true" | "on" | "1" => Ok(true),
            "false" | "off" | "0" => Ok(false),
            _ => Err(anyhow!("true/false 값이어야 해요: {value}")),
        };
        match key {
            "auto_power" => self.auto_power = b()?,
            "auto_refresh" => self.auto_refresh = b()?,
            "battery_mode" => self.battery_mode = value.parse()?,
            "ac_mode" => self.ac_mode = value.parse()?,
            "battery_refresh" | "ac_refresh" => {
                value.parse::<Target>()?;
                let v = value.trim_end_matches("Hz").to_string();
                if key == "battery_refresh" {
                    self.battery_refresh = v
                } else {
                    self.ac_refresh = v
                }
            }
            _ => return Err(anyhow!("알 수 없는 설정: {key}")),
        }
        Ok(())
    }
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
    base.join("aliveid/settings.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(s: &Settings) -> Result<()> {
    let p = path();
    std::fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(s)? + "\n")?;
    std::fs::rename(tmp, p)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_and_partial_json() {
        let mut s = Settings::default();
        s.set("battery_mode", "balanced").unwrap();
        s.set("battery_refresh", "120Hz").unwrap();
        s.set("auto_power", "off").unwrap();
        assert_eq!(s.battery_mode, Mode::Balanced);
        assert_eq!(s.battery_target(), Target::Hz(120));
        assert!(!s.auto_power);
        assert!(s.set("battery_refresh", "fast").is_err());
        assert!(s.set("nope", "1").is_err());

        let partial: Settings = serde_json::from_str(r#"{"ac_mode":"performance"}"#).unwrap();
        assert_eq!(partial.ac_mode, Mode::Performance);
        assert_eq!(partial.battery_mode, Mode::Quiet);
    }
}
