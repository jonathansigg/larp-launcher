//! The mod directory of PortWatch (a community site) for the Mods page's "Discover mods".
//! Asked only when the user opens it. Its entries only name Git projects: installing one goes
//! the way of every own mod (`custom_mods`), with the same checks. Names and descriptions are
//! other people's text: cut to length here, shown as plain text by the UI.

use crate::i18n::trf;
use crate::modhost;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::time::Duration;

const HOST: &str = "portwatch-vi.xyz";
const LIST_URL: &str = "https://portwatch-vi.xyz/api/lab/mods";
pub const PAGE: &str = "https://portwatch-vi.xyz/mods/";
const CACHE: &str = "catalog-portwatch.json";

/// The directory's categories in the order the UI shows them; any other is the last.
const CATEGORIES: [&str; 7] = ["menus", "fun", "graphics", "hooks", "multiplayer", "launchers", "other"];
/// Programs of their own, nothing to put into larp's folder: only their page is offered.
const PROGRAMS: [&str; 2] = ["launchers", "multiplayer"];

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// The project as `modhost` writes it.
    pub repo: String,
    pub url: String,
    pub category: String,
    pub summary: String,
    /// "Install" is offered.
    pub installable: bool,
    /// One of the launcher's own mods (or VISE), which has its place above.
    pub curated: bool,
}

#[derive(Deserialize)]
struct RawList {
    mods: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEntry {
    name: String,
    repo_url: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    summary: Option<String>,
}

/// `s` on one line, at most `max` characters.
fn plain(s: &str, max: usize) -> String {
    let line = s.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    line.chars().take(max - 1).collect::<String>().trim_end().to_string() + "…"
}

/// The directory's answer as entries: only listed ones at an address the launcher could use,
/// each project once.
fn parse(json: &str) -> Result<Vec<Entry>, String> {
    let list: RawList = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut out: Vec<Entry> = Vec::new();
    for raw in list.mods {
        let Ok(r) = serde_json::from_value::<RawEntry>(raw) else { continue };
        if r.status.as_deref().is_some_and(|s| s != "listed") {
            continue;
        }
        let Ok(repo) = modhost::parse_input("en", &r.repo_url) else { continue };
        let name = plain(&r.name, 80);
        if name.is_empty() || out.iter().any(|e| e.repo.eq_ignore_ascii_case(&repo)) {
            continue;
        }
        let category = if CATEGORIES.contains(&r.category.as_str()) { r.category } else { "other".to_string() };
        out.push(Entry {
            name,
            url: modhost::Repo::from_key(&repo).url(),
            installable: !PROGRAMS.contains(&category.as_str()),
            curated: crate::custom_mods::curated_conflict(&repo).is_some(),
            category,
            summary: plain(r.summary.as_deref().unwrap_or_default(), 260),
            repo,
        });
    }
    out.sort_by_key(|e| (CATEGORIES.iter().position(|c| *c == e.category), e.name.to_lowercase()));
    Ok(out)
}

fn download() -> Result<String, String> {
    let resp = modhost::agent(HOST).timeout(Duration::from_secs(20)).build().get(LIST_URL).set("Accept", "application/json").call();
    match resp {
        // a redirect is not followed
        Ok(r) if r.status() == 200 => r.into_string().map_err(|e| e.to_string()),
        Ok(r) | Err(ureq::Error::Status(_, r)) => Err(format!("HTTP {}", r.status())),
        Err(ureq::Error::Transport(t)) => Err(t.to_string()),
    }
}

/// The directory, through the release cache; an old copy when the site does not answer.
pub fn list(lang: &str, refresh: bool) -> Result<Vec<Entry>, String> {
    let why = RefCell::new(String::new());
    let get = || -> Result<String, String> {
        let entries = download().and_then(|j| parse(&j));
        entries.and_then(|l| serde_json::to_string_pretty(&l).map_err(|e| e.to_string())).inspect_err(|e| *why.borrow_mut() = e.clone())
    };
    let fail = |e: &str| trf(lang, "err.catalog", &[("e", e)]);
    let json = crate::releases::fetch_list(lang, "PortWatch", CACHE, refresh, &get).map_err(|_| fail(&why.borrow()))?;
    serde_json::from_str(&json).map_err(|e| fail(&e.to_string()))
}

#[cfg(test)]
#[path = "catalog_tests.rs"]
mod tests;
