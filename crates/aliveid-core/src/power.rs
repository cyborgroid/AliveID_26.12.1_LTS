//! Performance modes through power-profiles-daemon over D-Bus.
//! No root needed: polkit lets the active local user switch profiles.
//!
//! AliveID names follow the design doc: 조용함 / 균형 / 성능.

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Quiet,
    Balanced,
    Performance,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Quiet, Mode::Balanced, Mode::Performance];

    pub fn ppd_profile(self) -> &'static str {
        match self {
            Mode::Quiet => "power-saver",
            Mode::Balanced => "balanced",
            Mode::Performance => "performance",
        }
    }

    pub fn from_ppd(p: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.ppd_profile() == p)
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Quiet => "조용함",
            Mode::Balanced => "균형",
            Mode::Performance => "성능",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Mode::Quiet => "quiet",
            Mode::Balanced => "balanced",
            Mode::Performance => "performance",
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for Mode {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "quiet" | "조용함" | "power-saver" => Ok(Mode::Quiet),
            "balanced" | "균형" => Ok(Mode::Balanced),
            "performance" | "성능" => Ok(Mode::Performance),
            _ => Err(anyhow!(
                "알 수 없는 모드: {s} (quiet, balanced, performance)"
            )),
        }
    }
}

const BUSES: [(&str, &str); 2] = [
    (
        "org.freedesktop.UPower.PowerProfiles",
        "/org/freedesktop/UPower/PowerProfiles",
    ),
    ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles"),
];

fn proxy(conn: &Connection) -> Result<Proxy<'static>> {
    let mut last = None;
    for (name, path) in BUSES {
        match Proxy::new(conn, name, path, name) {
            Ok(p) => match p.get_property::<String>("ActiveProfile") {
                Ok(_) => return Ok(p),
                Err(e) => last = Some(anyhow!(e)),
            },
            Err(e) => last = Some(anyhow!(e)),
        }
    }
    Err(last.unwrap_or_else(|| anyhow!("unknown")))
        .context("power-profiles-daemon에 연결할 수 없어요")
}

pub fn get_mode() -> Result<Option<Mode>> {
    let conn = Connection::system()?;
    let p: String = proxy(&conn)?.get_property("ActiveProfile")?;
    Ok(Mode::from_ppd(&p))
}

pub fn available_modes() -> Result<Vec<Mode>> {
    let conn = Connection::system()?;
    let profiles: Vec<HashMap<String, OwnedValue>> = proxy(&conn)?.get_property("Profiles")?;
    let have: Vec<String> = profiles
        .iter()
        .filter_map(|p| match p.get("Profile").map(|v| &**v) {
            Some(Value::Str(s)) => Some(s.to_string()),
            _ => None,
        })
        .collect();
    Ok(Mode::ALL
        .into_iter()
        .filter(|m| have.iter().any(|h| h == m.ppd_profile()))
        .collect())
}

pub fn set_mode(mode: Mode) -> Result<()> {
    let conn = Connection::system()?;
    proxy(&conn)?
        .set_property("ActiveProfile", mode.ppd_profile())
        .map_err(|e| anyhow!("성능 모드를 바꾸지 못했어요: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_round_trip() {
        for m in Mode::ALL {
            assert_eq!(Mode::from_ppd(m.ppd_profile()), Some(m));
            assert_eq!(m.id().parse::<Mode>().unwrap(), m);
            assert_eq!(m.label().parse::<Mode>().unwrap(), m);
        }
        assert!("turbo".parse::<Mode>().is_err());
    }
}
