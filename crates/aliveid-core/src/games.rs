//! "Will this game run on AliveID OS?" — the pre-install check from the design doc.
//!
//! Sources (public, no account, no personal data sent):
//!   Steam store search   → app id, native Linux flag
//!   ProtonDB summaries   → community rating under Proton
//!   AreWeAntiCheatYet    → anti-cheat status on Linux (cached for a day)

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const UA: &str = concat!("AliveID-OS/", env!("CARGO_PKG_VERSION"));
const AWACY_URL: &str =
    "https://raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/HEAD/games.json";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Runs natively on Linux.
    Native,
    /// Works well under Proton.
    Works,
    /// Runs with issues.
    Partial,
    /// Blocked on Linux (anti-cheat) or broken: use Windows game mode.
    UseWindows,
    Unknown,
}

impl Verdict {
    pub fn label(&self) -> &'static str {
        match self {
            Verdict::Native => "리눅스용 정식 버전이 있어요",
            Verdict::Works => "AliveID OS에서 잘 돌아가요",
            Verdict::Partial => "돌아가지만 문제가 있을 수 있어요",
            Verdict::UseWindows => "리눅스에서 막혀 있어요. 게임 모드(윈도우)를 쓰세요",
            Verdict::Unknown => "정보가 부족해요",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct GameReport {
    pub app_id: u64,
    pub name: String,
    pub native_linux: bool,
    pub protondb_tier: Option<String>,
    pub protondb_reports: Option<u64>,
    pub anticheat_status: Option<String>,
    pub anticheats: Vec<String>,
    pub verdict: Verdict,
    pub verdict_label: String,
    pub protondb_url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct StoreSearch {
    items: Vec<StoreItem>,
}

#[derive(Debug, Clone, Deserialize)]
struct StoreItem {
    id: u64,
    name: String,
    #[serde(default)]
    platforms: Platforms,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct Platforms {
    #[serde(default)]
    linux: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct ProtonSummary {
    tier: Option<String>,
    total: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AntiCheatEntry {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub anticheats: Vec<String>,
    #[serde(default, rename = "storeIds")]
    pub store_ids: serde_json::Value,
}

impl AntiCheatEntry {
    fn steam_id(&self) -> Option<u64> {
        self.store_ids.get("steam")?.as_str()?.parse().ok()
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(UA)
        .build()
}

fn search(query: &str) -> Result<Vec<StoreItem>> {
    let r: StoreSearch = agent()
        .get("https://store.steampowered.com/api/storesearch/")
        .query("term", query)
        .query("l", "koreana")
        .query("cc", "KR")
        .call()
        .context("Steam 검색에 실패했어요")?
        .into_json()?;
    Ok(r.items)
}

fn protondb(app_id: u64) -> Option<ProtonSummary> {
    agent()
        .get(&format!(
            "https://www.protondb.com/api/v1/reports/summaries/{app_id}.json"
        ))
        .call()
        .ok()?
        .into_json()
        .ok()
}

fn cache_path() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")
        });
    base.join("aliveid/anticheat.json")
}

pub fn anticheat_db() -> Result<Vec<AntiCheatEntry>> {
    let p = cache_path();
    let fresh = std::fs::metadata(&p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < Duration::from_secs(24 * 3600));
    if !fresh && let Ok(resp) = agent().get(AWACY_URL).call() {
        let body = resp.into_string()?;
        if serde_json::from_str::<Vec<AntiCheatEntry>>(&body).is_ok() {
            std::fs::create_dir_all(p.parent().unwrap())?;
            std::fs::write(&p, &body)?;
        }
    }
    let body = std::fs::read_to_string(&p).context("안티치트 정보를 받지 못했어요")?;
    Ok(serde_json::from_str(&body)?)
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn find_anticheat<'a>(
    db: &'a [AntiCheatEntry],
    app_id: u64,
    name: &str,
) -> Option<&'a AntiCheatEntry> {
    db.iter()
        .find(|e| e.steam_id() == Some(app_id))
        .or_else(|| db.iter().find(|e| norm(&e.name) == norm(name)))
}

pub fn verdict(native: bool, tier: Option<&str>, anticheat: Option<&str>) -> Verdict {
    if native {
        return Verdict::Native;
    }
    match anticheat {
        Some("Denied") | Some("Broken") => return Verdict::UseWindows,
        Some("Supported") | Some("Running") if tier.is_none() => return Verdict::Works,
        _ => {}
    }
    match tier {
        Some("platinum") | Some("gold") | Some("native") => Verdict::Works,
        Some("silver") | Some("bronze") => Verdict::Partial,
        Some("borked") => Verdict::UseWindows,
        _ => Verdict::Unknown,
    }
}

/// Check up to `limit` Steam matches for a name or app id.
pub fn check(query: &str, limit: usize) -> Result<Vec<GameReport>> {
    let db = anticheat_db().unwrap_or_default();
    let items: Vec<StoreItem> = match query.trim().parse::<u64>() {
        Ok(id) => vec![StoreItem {
            id,
            name: query.to_string(),
            platforms: Platforms::default(),
        }],
        Err(_) => search(query)?.into_iter().take(limit).collect(),
    };
    Ok(items
        .into_iter()
        .map(|it| {
            let pdb = protondb(it.id);
            let ac = find_anticheat(&db, it.id, &it.name);
            let name = ac
                .filter(|_| it.name.chars().all(|c| c.is_ascii_digit()))
                .map_or(it.name.clone(), |a| a.name.clone());
            let tier = pdb.as_ref().and_then(|p| p.tier.clone());
            let v = verdict(
                it.platforms.linux,
                tier.as_deref(),
                ac.map(|a| a.status.as_str()),
            );
            GameReport {
                app_id: it.id,
                name,
                native_linux: it.platforms.linux,
                protondb_reports: pdb.and_then(|p| p.total),
                protondb_tier: tier,
                anticheat_status: ac.map(|a| a.status.clone()),
                anticheats: ac.map(|a| a.anticheats.clone()).unwrap_or_default(),
                verdict_label: v.label().to_string(),
                verdict: v,
                protondb_url: format!("https://www.protondb.com/app/{}", it.id),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdicts() {
        assert_eq!(
            verdict(true, Some("borked"), Some("Denied")),
            Verdict::Native
        );
        assert_eq!(
            verdict(false, Some("gold"), Some("Broken")),
            Verdict::UseWindows
        );
        assert_eq!(verdict(false, Some("platinum"), None), Verdict::Works);
        assert_eq!(verdict(false, Some("bronze"), None), Verdict::Partial);
        assert_eq!(verdict(false, None, Some("Running")), Verdict::Works);
        assert_eq!(verdict(false, None, None), Verdict::Unknown);
    }

    #[test]
    fn anticheat_match() {
        let db: Vec<AntiCheatEntry> = serde_json::from_str(r#"[
            {"name":"PUBG: Battlegrounds","status":"Broken","anticheats":["BattlEye"],"storeIds":{"steam":"578080"}},
            {"name":"Valorant","status":"Denied","anticheats":["Vanguard"],"storeIds":{}}
        ]"#).unwrap();
        assert_eq!(find_anticheat(&db, 578080, "x").unwrap().status, "Broken");
        assert_eq!(find_anticheat(&db, 1, "VALORANT").unwrap().status, "Denied");
        assert!(find_anticheat(&db, 1, "Tetris").is_none());
    }
}
