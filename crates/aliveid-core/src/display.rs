//! Built-in panel refresh rate through GNOME Mutter's DisplayConfig D-Bus API.
//! Runs in the user session. Only the built-in panel's mode changes; every other
//! monitor, the layout, scale and rotation are passed back unchanged.

use anyhow::{Context, Result, anyhow};
use serde::Serialize;
use std::collections::HashMap;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

const BUS: &str = "org.gnome.Mutter.DisplayConfig";
const PATH: &str = "/org/gnome/Mutter/DisplayConfig";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Method {
    /// Ask Mutter whether the config is valid without applying it.
    Verify = 0,
    /// Apply without saving to monitors.xml (AliveID default: the daemon re-applies on change).
    Temporary = 1,
    Persistent = 2,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Mode {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub refresh: f64,
    pub current: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Panel {
    pub connector: String,
    pub modes: Vec<Mode>,
}

impl Panel {
    pub fn current(&self) -> Option<&Mode> {
        self.modes.iter().find(|m| m.current)
    }

    /// Distinct rounded refresh rates at the current resolution.
    pub fn rates(&self) -> Vec<u32> {
        let Some(cur) = self.current() else {
            return vec![];
        };
        let mut r: Vec<u32> = self
            .modes
            .iter()
            .filter(|m| (m.width, m.height) == (cur.width, cur.height))
            .map(|m| m.refresh.round() as u32)
            .collect();
        r.sort_unstable();
        r.dedup();
        r
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Max,
    Hz(u32),
}

impl std::str::FromStr for Target {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        if s == "max" {
            return Ok(Target::Max);
        }
        s.trim_end_matches("Hz")
            .parse()
            .map(Target::Hz)
            .map_err(|_| anyhow!("주사율은 숫자나 max여야 해요: {s}"))
    }
}

/// Mode at the current resolution closest to the target (ties go to the higher rate).
pub fn pick_mode(panel: &Panel, target: Target) -> Option<&Mode> {
    let cur = panel.current()?;
    let same = panel
        .modes
        .iter()
        .filter(|m| (m.width, m.height) == (cur.width, cur.height));
    match target {
        Target::Max => same.max_by(|a, b| a.refresh.total_cmp(&b.refresh)),
        Target::Hz(hz) => same.min_by(|a, b| {
            let (da, db) = ((a.refresh - hz as f64).abs(), (b.refresh - hz as f64).abs());
            da.total_cmp(&db).then(b.refresh.total_cmp(&a.refresh))
        }),
    }
}

// Wire types for GetCurrentState:
// (u, a((ssss)a(siiddada{sv})a{sv}), a(iiduba(ssss)a{sv}), a{sv})
type Props = HashMap<String, OwnedValue>;
type MonitorSpec = (String, String, String, String);
type WireMode = (String, i32, i32, f64, f64, Vec<f64>, Props);
type WireMonitor = (MonitorSpec, Vec<WireMode>, Props);
type WireLogical = (i32, i32, f64, u32, bool, Vec<MonitorSpec>, Props);
type State = (u32, Vec<WireMonitor>, Vec<WireLogical>, Props);

fn is_true(p: &Props, key: &str) -> bool {
    matches!(p.get(key).map(|v| &**v), Some(Value::Bool(true)))
}

fn state(conn: &Connection) -> Result<State> {
    let msg = conn
        .call_method(Some(BUS), PATH, Some(BUS), "GetCurrentState", &())
        .context("GNOME 화면 설정에 연결할 수 없어요 (GNOME 세션에서 실행하세요)")?;
    Ok(msg.body().deserialize()?)
}

fn panel_from(state: &State) -> Option<Panel> {
    state.1.iter().find_map(|((connector, ..), modes, props)| {
        (is_true(props, "is-builtin") || connector.starts_with("eDP")).then(|| Panel {
            connector: connector.clone(),
            modes: modes
                .iter()
                .map(|(id, w, h, r, _, _, mp)| Mode {
                    id: id.clone(),
                    width: *w,
                    height: *h,
                    refresh: *r,
                    current: is_true(mp, "is-current"),
                })
                .collect(),
        })
    })
}

pub fn builtin_panel() -> Result<Option<Panel>> {
    let conn = Connection::session()?;
    Ok(panel_from(&state(&conn)?))
}

/// Switch the built-in panel to the rate closest to `target`.
/// Returns the mode applied, or None if it was already current (Verify always checks).
pub fn set_refresh(target: Target, method: Method) -> Result<Option<Mode>> {
    let conn = Connection::session()?;
    let st = state(&conn)?;
    let panel = panel_from(&st).ok_or_else(|| anyhow!("내장 화면을 찾지 못했어요"))?;
    let want = pick_mode(&panel, target)
        .ok_or_else(|| anyhow!("현재 해상도의 모드가 없어요"))?
        .clone();
    if want.current && method != Method::Verify {
        return Ok(None);
    }

    let mut current_mode: HashMap<&str, &str> = HashMap::new();
    for ((connector, ..), modes, _) in &st.1 {
        if let Some((id, ..)) = modes.iter().find(|m| is_true(&m.6, "is-current")) {
            current_mode.insert(connector, id);
        }
    }

    let mut logical = Vec::new();
    for (x, y, scale, transform, primary, specs, _) in &st.2 {
        let mut mons = Vec::new();
        for (connector, ..) in specs {
            let id = if *connector == panel.connector {
                want.id.as_str()
            } else {
                current_mode
                    .get(connector.as_str())
                    .copied()
                    .ok_or_else(|| anyhow!("{connector}의 현재 모드를 알 수 없어요"))?
            };
            mons.push((connector.as_str(), id, HashMap::<&str, Value>::new()));
        }
        logical.push((*x, *y, *scale, *transform, *primary, mons));
    }

    let mut props: HashMap<&str, Value> = HashMap::new();
    if is_true(&st.3, "supports-changing-layout-mode")
        && let Some(Value::U32(lm)) = st.3.get("layout-mode").map(|v| &**v)
    {
        props.insert("layout-mode", Value::U32(*lm));
    }

    conn.call_method(
        Some(BUS),
        PATH,
        Some(BUS),
        "ApplyMonitorsConfig",
        &(st.0, method as u32, logical, props),
    )
    .context("화면 주사율을 바꾸지 못했어요")?;
    Ok(Some(want))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, w: i32, h: i32, r: f64, cur: bool) -> Mode {
        Mode {
            id: id.into(),
            width: w,
            height: h,
            refresh: r,
            current: cur,
        }
    }

    fn legion() -> Panel {
        Panel {
            connector: "eDP-1".into(),
            modes: vec![
                m("2560x1600@240.000", 2560, 1600, 240.0002, true),
                m("2560x1600@60.000", 2560, 1600, 60.00005, false),
                m("2560x1600@59.987", 2560, 1600, 59.987, false),
                m("1920x1200@239.9", 1920, 1200, 239.9, false),
            ],
        }
    }

    #[test]
    fn picks() {
        let p = legion();
        assert_eq!(
            pick_mode(&p, Target::Hz(60)).unwrap().id,
            "2560x1600@60.000"
        );
        assert_eq!(pick_mode(&p, Target::Max).unwrap().id, "2560x1600@240.000");
        assert_eq!(
            pick_mode(&p, Target::Hz(144)).unwrap().id,
            "2560x1600@60.000"
        );
        assert_eq!(p.rates(), [60, 240]);
    }

    #[test]
    fn targets() {
        assert_eq!("max".parse::<Target>().unwrap(), Target::Max);
        assert_eq!("60Hz".parse::<Target>().unwrap(), Target::Hz(60));
        assert!("fast".parse::<Target>().is_err());
    }
}
