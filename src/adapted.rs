//! "Angepasste Empfehlungen": a second layer over the hardware recommendations (`recommend`),
//! per larp installation (launcher.json `adapted_recs`, keyed by `source::install_key`), learned
//! from the Logs page's performance analysis (`perf`, findings with solid evidence that carry an
//! "Anwenden" value) and from the validated `larp-changes` of an AI answer once it was shown
//! (`aifix`). Nothing is applied: an adapted value only moves the recommended mark (the sparkle)
//! and is listed in the AI instructions.
//!
//! An entry is dropped again when the GPU driver or the larp build it was learned on changes,
//! when its value is no longer allowed by the settings schema, when the key may not be adapted
//! (`aifix::adaptable_key`), when a newer finding or AI answer sets the key to another value
//! (the newer one replaces it), or on "Zurücksetzen". A session without a finding for the key
//! keeps it.

use crate::aifix::{self, SettingRef};
use crate::perf::{Analysis, Severity};
use crate::stores::Store;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Where an adapted recommendation comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Log,
    Ai,
}

/// What an adapted recommendation was learned on; a change of either drops it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Basis {
    /// The main GPU's driver version ("32.0.15.6614 (NVIDIA 566.14)"); empty when unknown.
    pub driver: String,
    /// The larp build (`source::build_label`); empty when unknown.
    pub larp: String,
}

impl Basis {
    /// Still the same PC state: each part equal, or unknown on either side.
    pub fn matches(&self, now: &Basis) -> bool {
        let same = |a: &str, b: &str| a.is_empty() || b.is_empty() || a == b;
        same(&self.driver, &now.driver) && same(&self.larp, &now.larp)
    }
}

/// One adapted recommendation (the map's key is the setting's key).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Adapted {
    pub store: Store,
    #[serde(default)]
    pub section: String,
    pub value: String,
    pub source: Source,
    /// The AI assistant's name (source `ai`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent: String,
    /// The perf finding's id (source `log`; the UI shows its title).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub finding: String,
    /// Why, in the user's words of the time (the AI's `why`); empty for log findings.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// The day it was learned, "YYYY-MM-DD".
    pub date: String,
    #[serde(default)]
    pub basis: Basis,
}

/// key → adapted recommendation, of one installation.
pub type AdaptedMap = BTreeMap<String, Adapted>;

/// Report windows (~5 s each) a session needs before its findings count as solid (~1 min).
pub const MIN_WINDOWS: usize = 12;
/// Findings that say nothing about the PC's steady state.
const NOT_SOLID: &[&str] = &["building"];

/// "YYYY-MM-DD" of `secs` since 1970 (UTC).
pub fn date_of(secs: u64) -> String {
    // Howard Hinnant's civil_from_days
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn today() -> String {
    date_of(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))
}

/// The adapted recommendations a play.log analysis gives: the "Anwenden" values of its warning
/// and error findings with evidence, when the session was long enough to be representative.
pub fn from_analysis(a: &Analysis, date: &str, basis: &Basis) -> Vec<(String, Adapted)> {
    let windows = a.summary.as_ref().map_or(0, |s| s.windows);
    if windows < MIN_WINDOWS {
        return Vec::new();
    }
    let mut out: Vec<(String, Adapted)> = Vec::new();
    for f in &a.findings {
        if f.severity == Severity::Info || f.evidence.is_empty() || NOT_SOLID.contains(&f.id) {
            continue;
        }
        for s in f.suggestions.iter().filter_map(|s| s.set.as_ref()) {
            if !aifix::adaptable_key(&s.key) || out.iter().any(|(k, _)| *k == s.key) {
                continue;
            }
            out.push((
                s.key.clone(),
                Adapted {
                    store: s.store,
                    section: s.section.clone(),
                    value: s.value.clone(),
                    source: Source::Log,
                    agent: String::new(),
                    finding: f.id.to_string(),
                    reason: String::new(),
                    date: date.to_string(),
                    basis: basis.clone(),
                },
            ));
        }
    }
    out
}

/// The adapted recommendations of validated AI changes (`aifix::Proposed`).
pub fn from_ai(changes: &[aifix::Proposed], agent: &str, date: &str, basis: &Basis) -> Vec<(String, Adapted)> {
    changes
        .iter()
        .filter(|c| aifix::adaptable_key(&c.key))
        .map(|c| {
            (
                c.key.clone(),
                Adapted {
                    store: c.store,
                    section: c.section.clone(),
                    value: c.value.clone(),
                    source: Source::Ai,
                    agent: agent.to_string(),
                    finding: String::new(),
                    reason: c.why.clone(),
                    date: date.to_string(),
                    basis: basis.clone(),
                },
            )
        })
        .collect()
}

/// Puts `new` into `map`: a newer entry for a key replaces the older one (also when it
/// contradicts it). True when something changed.
pub fn upsert(map: &mut AdaptedMap, new: Vec<(String, Adapted)>) -> bool {
    let mut changed = false;
    for (k, a) in new {
        if map.get(&k) != Some(&a) {
            map.insert(k, a);
            changed = true;
        }
    }
    changed
}

/// Drops the entries that no longer hold: learned on another driver or larp build, the key not
/// adaptable or not in the schema (`refs`), the value no longer allowed. The keys removed.
pub fn prune(map: &mut AdaptedMap, refs: &[SettingRef], now: &Basis) -> Vec<String> {
    let mut gone = Vec::new();
    map.retain(|k, a| {
        let ok = a.basis.matches(now)
            && aifix::check_value("en", refs, Some(a.store), Some(&a.section), k, &a.value).is_ok_and(|(_, v)| v == a.value);
        if !ok {
            gone.push(k.clone());
        }
        ok
    });
    gone
}

/// Removes `key` (None: every entry). The number removed.
pub fn reset(map: &mut AdaptedMap, key: Option<&str>) -> usize {
    match key {
        Some(k) => usize::from(map.remove(k).is_some()),
        None => {
            let n = map.len();
            map.clear();
            n
        }
    }
}

// ---------------------------------------------------------------- the PC state and launcher.json

/// The GPU driver version, read once per launcher run.
static DRIVER: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The driver and larp build now, for `install`.
pub fn basis_now(install: &Path) -> Basis {
    let driver = DRIVER.get_or_init(|| crate::debugmode::cpu_and_driver(&crate::hardware_cached().hw.gpu_name).1).clone();
    let larp = if crate::paths::is_larp_dir(install) { crate::source::build_label(install) } else { String::new() };
    Basis { driver, larp }
}

/// Changes the stored map of `install` with `f` (under the state lock) and saves when `f` says
/// it changed something; the map afterwards.
pub fn update(install: &Path, f: impl FnOnce(&mut AdaptedMap) -> bool) -> AdaptedMap {
    let _l = crate::lock(&crate::STATE_LOCK);
    let mut st = crate::paths::load_state();
    let key = crate::source::install_key(install);
    let mut map = st.adapted_recs.get(&key).cloned().unwrap_or_default();
    if f(&mut map) {
        if map.is_empty() {
            st.adapted_recs.remove(&key);
        } else {
            st.adapted_recs.insert(key, map.clone());
        }
        if let Err(e) = crate::paths::save_state(&st) {
            eprintln!("adapted recommendations: {e}");
        }
    }
    map
}

/// The adapted recommendations of `install` that still hold (stale ones are removed and saved).
pub fn current(install: &Path, refs: &[SettingRef]) -> AdaptedMap {
    let now = basis_now(install);
    update(install, |m| !prune(m, refs, &now).is_empty())
}

/// After a play.log analysis (at a session's end and on demand): its solid findings recorded.
pub fn record_analysis(install: &Path, a: &Analysis) {
    let basis = basis_now(install);
    let new = from_analysis(a, &today(), &basis);
    if !new.is_empty() {
        update(install, |m| upsert(m, new));
    }
}

#[cfg(test)]
#[path = "adapted_tests.rs"]
mod tests;
