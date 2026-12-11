//! GitHub releases: the release list, which assets belong to a release, the update/full choice
//! and the shader-cache impact of a move. Parsing and choosing are pure; `fetch_releases` is the
//! only function that talks to the network.

use crate::hardware::Vendor;
use crate::i18n::trf;
use crate::source::{github_owner_repo, Line, Source};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

/// A release asset (a zip).
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lowercase hex, from the API's `"digest": "sha256:..."`.
    pub sha256: Option<String>,
}

/// What an install does to the shader cache.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CacheImpact {
    None,
    Full,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub name: String,
    pub prerelease: bool,
    /// ISO 8601 (`published_at`), so it sorts as text.
    pub published: String,
    pub notes: String,
    pub full: Option<Asset>,
    pub update: Option<Asset>,
    pub line: Line,
    /// From the notes; None when they do not say.
    pub cache_impact: Option<CacheImpact>,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Package {
    Update,
    Full,
}

#[derive(Deserialize)]
struct RawAsset {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<RawAsset>,
}

/// A tag with `-linux` (`v1.3.1-linux-rc.4`) belongs to the Linux line, one with an `-amd` suffix (`v1.2.4-amd`, `v1.2.3-amd.2`) belongs to the AMD line.
fn line_of_tag(tag: &str) -> Line {
    if tag.to_ascii_lowercase().contains("-linux") {
        Line::Linux
    } else if tag.to_ascii_lowercase().contains("-amd") {
        Line::Amd
    } else {
        Line::Nvidia
    }
}

/// The asset-name stems a release of `line` may use, from the real names of larpcity/larp:
/// - NVIDIA: `larp-<tag>-windows-FULL.zip` (tag with its `v`, e.g. `larp-v1.2.4-windows-FULL.zip`).
/// - AMD: `larp-<tag>-windows-amd-FULL.zip` (`larp-v1.2.4-amd-windows-amd-FULL.zip`). The very
///   first AMD build of a version (`v1.2.3-amd`) dropped its `-amd` from the stem
///   (`larp-v1.2.3-windows-amd-FULL.zip`), so that form is accepted too.
fn asset_names(tag: &str, line: Line, kind: &str) -> Vec<String> {
    match line {
        Line::Linux => vec![format!("larp-{tag}-linux-{kind}.zip"), format!("larp-{tag}-proton-{kind}.zip")],
        Line::Nvidia => vec![format!("larp-{tag}-windows-{kind}.zip")],
        Line::Amd => {
            let mut v = vec![format!("larp-{tag}-windows-amd-{kind}.zip")];
            if let Some(base) = tag.strip_suffix("-amd") {
                v.push(format!("larp-{base}-windows-amd-{kind}.zip"));
            }
            v
        }
    }
}

fn find_asset(raw: &[RawAsset], names: &[String]) -> Option<Asset> {
    names.iter().find_map(|n| {
        raw.iter().find(|a| a.name.eq_ignore_ascii_case(n)).map(|a| Asset {
            name: a.name.clone(),
            url: a.browser_download_url.clone(),
            size: a.size,
            sha256: sha256_of_digest(a.digest.as_deref()),
        })
    })
}

/// The lowercase hex of an API `"digest": "sha256:..."`; None for another algorithm or none.
pub(crate) fn sha256_of_digest(digest: Option<&str>) -> Option<String> {
    digest
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
}

/// The notes' `Shader cache impact: FULL` / `NONE` (case-insensitive, `**` tolerated, e.g.
/// `Shader cache impact: **NONE** vs ...`). Other forms (`vs vX: ...`, `PARTIAL`) are unknown.
fn impact_from_notes(notes: &str) -> Option<CacheImpact> {
    let lower = notes.to_ascii_lowercase();
    let label = "shader cache impact";
    let at = lower.find(label)? + label.len();
    let rest = lower[at..].trim_start_matches(|c: char| c == ':' || c == '*' || c.is_whitespace());
    // the label must be followed by `:` directly (or after `**`), not by `vs`/`from`
    let between = &lower[at..lower.len() - rest.len()];
    if !between.contains(':') {
        return None;
    }
    let word: String = rest.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    match word.as_str() {
        "full" => Some(CacheImpact::Full),
        "none" => Some(CacheImpact::None),
        _ => None,
    }
}

/// Parses the API's release list. Drafts are ignored. A release without a FULL zip of its line
/// (the old naming such as `windows-nvidia`) is dropped. Broken JSON gives an empty list.
pub fn parse_releases(json: &str) -> Vec<Release> {
    let raw: Vec<RawRelease> = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    raw.into_iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            let line = line_of_tag(&r.tag_name);
            let full = find_asset(&r.assets, &asset_names(&r.tag_name, line, "FULL"))?;
            let update = find_asset(&r.assets, &asset_names(&r.tag_name, line, "UPDATE"));
            let notes = r.body.unwrap_or_default();
            Some(Release {
                name: r.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| r.tag_name.clone()),
                tag: r.tag_name,
                prerelease: r.prerelease,
                published: r.published_at.unwrap_or_default(),
                cache_impact: impact_from_notes(&notes),
                notes,
                full: Some(full),
                update,
                line,
            })
        })
        .collect()
}

/// The releases to list for `line`, newest first. AMD and Linux: all of the line (every build of
/// theirs is a pre-release). NVIDIA: stable releases, plus pre-releases only with `show_test`.
pub fn visible(releases: &[Release], line: Line, show_test: bool) -> Vec<&Release> {
    let mut v: Vec<&Release> = releases
        .iter()
        .filter(|r| r.line == line && (line != Line::Nvidia || show_test || !r.prerelease))
        .collect();
    // by version, not date: a back-ported hotfix may be published later than a newer version.
    // Stable sort: equal versions keep the API's order.
    v.sort_by_key(|r| std::cmp::Reverse(version_key(&r.tag)));
    v
}

/// The line to follow: on Linux its own, else the source's own choice, else from the GPU vendor (AMD, otherwise NVIDIA).
pub fn effective_line(src: &Source, vendor: Vendor) -> Line {
    if cfg!(target_os = "linux") {
        return Line::Linux;
    }
    src.line.unwrap_or(if vendor == Vendor::Amd { Line::Amd } else { Line::Nvidia })
}

/// `(owner, repo)` whose releases a source lists; None when the repo is not on GitHub.
pub fn release_repo(src: &Source) -> Option<(String, String)> {
    github_owner_repo(&src.repo)
}

/// Whether two tags name the same release (`v` prefix and case ignored).
pub fn same_tag(a: &str, b: &str) -> bool {
    a.trim().trim_start_matches(['v', 'V']).eq_ignore_ascii_case(b.trim().trim_start_matches(['v', 'V']))
}

fn position(list: &[&Release], tag: &str) -> Option<usize> {
    list.iter().position(|r| same_tag(&r.tag, tag))
}

/// UPDATE only for a direct step: `installed` is the release right below `target` in `visible`
/// (newest first) and `target` has an UPDATE zip. Everything else needs the FULL zip.
pub fn choose_package(installed: Option<&str>, target: &Release, visible: &[&Release]) -> Package {
    let direct = match (installed, position(visible, &target.tag)) {
        (Some(inst), Some(t)) => visible.get(t + 1).is_some_and(|prev| same_tag(&prev.tag, inst)),
        _ => false,
    };
    if direct && target.update.is_some() {
        Package::Update
    } else {
        Package::Full
    }
}

/// The shader-cache impact of moving to `target`, and whether that is certain.
/// - direct step: the target's own impact (certain when the notes state it);
/// - several steps up: Full (certain) if any step is known Full; otherwise Full, not certain, if
///   some step is unknown; otherwise None, certain;
/// - downgrade, local build, unknown installed version, same version not in the list: `(Full, false)`.
///
/// An unknown step counts as Full (not certain), since the spec says "probably FULL" when the
/// impact is unknown.
pub fn path_cache_impact(
    installed: Option<&str>,
    target: &Release,
    all: &[&Release],
    local_build: bool,
) -> (CacheImpact, bool) {
    let unknown = (CacheImpact::Full, false);
    let Some(installed) = installed.filter(|_| !local_build) else { return unknown };
    let (Some(t), Some(i)) = (position(all, &target.tag), position(all, installed)) else { return unknown };
    match i.cmp(&t) {
        Ordering::Less => unknown, // installed is newer: a downgrade
        Ordering::Equal => (CacheImpact::None, true),
        Ordering::Greater => {
            // steps: the releases t ..= i-1 (each is the move onto that release); a single
            // step is a direct step, which is the target's own impact
            let steps = &all[t..i];
            if steps.iter().any(|s| s.cache_impact == Some(CacheImpact::Full)) {
                (CacheImpact::Full, true) // known Full, whatever else is unknown
            } else if steps.iter().any(|s| s.cache_impact.is_none()) {
                unknown
            } else {
                (CacheImpact::None, true)
            }
        }
    }
}

/// `(numeric parts of the base version, point number of the suffix)`: `v1.2.3-amd.2` is
/// `([1,2,3], 2)`, `v1.2.3-amd` and `v1.2.3` are `([1,2,3], 0)`. The `-amd`/`-linux` name is ignored.
fn version_key(tag: &str) -> (Vec<u64>, u64) {
    let t = tag.trim().trim_start_matches(['v', 'V']);
    let (base, suffix) = match t.split_once('-') {
        Some((b, s)) => (b, s),
        None => (t, ""),
    };
    let mut nums: Vec<u64> = base.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    while nums.len() > 1 && nums.last() == Some(&0) {
        nums.pop();
    }
    let point = suffix.rsplit_once('.').and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
    (nums, point)
}

fn cmp_versions(a: &str, b: &str) -> Ordering {
    version_key(a).cmp(&version_key(b))
}

/// The installed release tag: BUILD.txt's (`build_txt`) is the truth on disk; the tag the
/// launcher recorded at its last install (`recorded`) is preferred when it names the same
/// version, since it is the exact tag (`v1.2.4-amd` where BUILD.txt may say `v1.2.4`).
pub fn installed_tag(build_txt: Option<&str>, recorded: Option<&str>) -> Option<String> {
    match (build_txt, recorded) {
        (Some(b), Some(r)) if cmp_versions(b, r) == Ordering::Equal => Some(r.to_string()),
        (Some(b), _) => Some(b.to_string()),
        (None, r) => r.map(str::to_string),
    }
}

/// The newest release in `visible` that is newer than `installed` (a dotted numeric version,
/// `v` prefix and `-amd`/`-linux` suffix ignored; `-amd.N` is newer than `-amd`).
pub fn newer_than<'a>(installed: &str, visible: &[&'a Release]) -> Option<&'a Release> {
    visible
        .iter()
        .copied()
        .filter(|r| cmp_versions(&r.tag, installed) == Ordering::Greater)
        .max_by(|a, b| cmp_versions(&a.tag, &b.tag))
}

// ---------------------------------------------------------------- network and cache

const API: &str = "https://api.github.com";
const CACHE_SECS: u64 = 10 * 60;
/// A list asked for with `refresh` is still reused when it is younger than this, so a busy
/// refresh button cannot use up the API's 60 requests per hour.
const REFRESH_SECS: u64 = 30;
const TIMEOUT_SECS: u64 = 15;
const DEFAULT_OWNER_REPO: (&str, &str) = ("larpcity", "larp");

/// True when a list that came back empty from a repo other than larpcity/larp should be
/// replaced by larpcity/larp's releases.
pub fn should_fall_back(owner: &str, repo: &str, json: &str) -> bool {
    let is_default = owner.eq_ignore_ascii_case(DEFAULT_OWNER_REPO.0) && repo.eq_ignore_ascii_case(DEFAULT_OWNER_REPO.1);
    let empty = serde_json::from_str::<Vec<serde_json::Value>>(json).is_ok_and(|v| v.is_empty());
    empty && !is_default
}

#[derive(Serialize, Deserialize)]
struct CacheFile {
    fetched_at: u64,
    fallback: bool,
    json: String,
}

/// An owner or repo name: `[A-Za-z0-9._-]+`, and not `.` or `..`.
fn valid_segment(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn cache_file(dir: &Path, owner: &str, repo: &str) -> PathBuf {
    let clean = |s: &str| -> String {
        s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c.to_ascii_lowercase() } else { '_' }).collect()
    };
    dir.join(format!("releases-{}-{}.json", clean(owner), clean(repo)))
}

fn read_cache(path: &Path) -> Option<CacheFile> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn write_cache(path: &Path, c: &CacheFile) {
    // best effort: a cache that cannot be written only costs a request
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(c) {
        // write a temp file, then rename it over the target, so a crash never leaves half a cache
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
fn fetch_with(
    lang: &str,
    owner: &str,
    repo: &str,
    cache_dir: Option<&Path>,
    now: u64,
    get: &dyn Fn(&str, &str) -> Result<String, String>,
) -> Result<(String, bool), String> {
    fetch_aged(lang, owner, repo, cache_dir, now, Policy { max_age: CACHE_SECS, fallback: true }, get)
}

/// How `fetch_aged` treats a list: a cached one younger than `max_age` seconds is used without a
/// request; `fallback`: an empty list of a repo other than larpcity/larp is replaced by
/// larpcity/larp's (a larp source; never for a mod's repo).
#[derive(Clone, Copy)]
struct Policy {
    max_age: u64,
    fallback: bool,
}

/// The caching and fallback logic, with the HTTP GET injected (`get(owner, repo)` returns the
/// body or a short reason), so it runs offline in tests. A cached list younger than `max_age`
/// seconds is used without a request.
fn fetch_aged(
    lang: &str,
    owner: &str,
    repo: &str,
    cache_dir: Option<&Path>,
    now: u64,
    policy: Policy,
    get: &dyn Fn(&str, &str) -> Result<String, String>,
) -> Result<(String, bool), String> {
    let Policy { max_age, fallback: fallback_ok } = policy;
    if !valid_segment(owner) || !valid_segment(repo) {
        return Err(trf(lang, "err.releases_fetch", &[("e", "invalid owner or repository name")]));
    }
    let path = cache_dir.map(|d| cache_file(d, owner, repo));
    let get_list = |o: &str, r: &str| release_list(get(o, r)?);
    fetch_cached(lang, "GitHub", path.as_deref(), now, max_age, &|| {
        let body = get_list(owner, repo)?;
        if fallback_ok && should_fall_back(owner, repo, &body) {
            let (o, r) = DEFAULT_OWNER_REPO;
            Ok((get_list(o, r)?, true))
        } else {
            Ok((body, false))
        }
    })
}

/// `body` when it is a JSON array: only that counts as a release list, so a captive portal's
/// HTML is neither returned nor cached over a good list.
fn release_list(body: String) -> Result<String, String> {
    match serde_json::from_str::<Vec<serde_json::Value>>(&body) {
        Ok(_) => Ok(body),
        Err(_) => Err("the answer was not a release list".to_string()),
    }
}

/// The list of `host` cached at `path` while it is younger than `max_age` seconds, else a
/// `fresh` one, which is cached; when that fails, the old one.
fn fetch_cached(
    lang: &str,
    host: &str,
    path: Option<&Path>,
    now: u64,
    max_age: u64,
    fresh: &dyn Fn() -> Result<(String, bool), String>,
) -> Result<(String, bool), String> {
    let cached = path.and_then(read_cache);
    if let Some(c) = &cached {
        if now >= c.fetched_at && now - c.fetched_at < max_age {
            return Ok((c.json.clone(), c.fallback));
        }
    }
    match fresh() {
        Ok((json, fallback)) => {
            if let Some(p) = path {
                write_cache(p, &CacheFile { fetched_at: now, fallback, json: json.clone() });
            }
            Ok((json, fallback))
        }
        // the network failed: an old list is better than none
        Err(e) => match cached {
            Some(c) => Ok((c.json, c.fallback)),
            // the rate-limit text is a whole sentence of its own
            None if is_rate_limit(lang, host, &e) => Err(e),
            None => Err(trf(lang, "err.releases_fetch", &[("e", &e)])),
        },
    }
}

/// What to say when `host` takes no more requests.
pub(crate) fn rate_limit(lang: &str, host: &str, code: &str) -> String {
    trf(lang, "err.rate_limit", &[("host", host), ("code", code)])
}

/// Whether `e` is `host`'s rate-limit text.
fn is_rate_limit(lang: &str, host: &str, e: &str) -> bool {
    ["403", "429"].iter().any(|code| e == rate_limit(lang, host, code))
}

fn http_get(lang: &str, owner: &str, repo: &str) -> Result<String, String> {
    let url = format!("{API}/repos/{owner}/{repo}/releases?per_page=50");
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(TIMEOUT_SECS))
        .user_agent(concat!("larp-launcher/", env!("CARGO_PKG_VERSION")))
        .build();
    match agent.get(&url).set("Accept", "application/vnd.github+json").call() {
        Ok(resp) => resp.into_string().map_err(|e| e.to_string()),
        Err(ureq::Error::Status(code @ (403 | 429), _)) => Err(rate_limit(lang, "GitHub", &code.to_string())),
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
        Err(e) => Err(e.to_string()),
    }
}

/// The release list of `owner/repo` as the API's JSON, and whether it came from larpcity/larp
/// because that repo has no releases. Reused for 10 minutes (30 seconds with `refresh`) from
/// `%APPDATA%\larp-launcher\cache\`; when the request fails, an older cached list is used.
pub fn fetch_releases(lang: &str, owner: &str, repo: &str, refresh: bool) -> Result<(String, bool), String> {
    let dir = crate::paths::cache_dir();
    let max_age = if refresh { REFRESH_SECS } else { CACHE_SECS };
    fetch_aged(lang, owner, repo, dir.as_deref(), now_secs(), Policy { max_age, fallback: true }, &|o, r| http_get(lang, o, r))
}

/// The release list `get` fetches from another `host`, cached as the file `name` by the same
/// rules.
pub(crate) fn fetch_list(lang: &str, host: &str, name: &str, refresh: bool, get: &dyn Fn() -> Result<String, String>) -> Result<String, String> {
    let path = crate::paths::cache_dir().map(|d| d.join(name));
    let max_age = if refresh { REFRESH_SECS } else { CACHE_SECS };
    fetch_cached(lang, host, path.as_deref(), now_secs(), max_age, &|| Ok((release_list(get()?)?, false))).map(|(j, _)| j)
}

/// `fetch_releases` for a repo that is not a larp source (a mod's): the same cache and the same
/// 30-second floor with `refresh`, but an empty list stays empty (no larpcity/larp fallback).
pub fn fetch_repo_releases(lang: &str, owner: &str, repo: &str, refresh: bool) -> Result<String, String> {
    let dir = crate::paths::cache_dir();
    let max_age = if refresh { REFRESH_SECS } else { CACHE_SECS };
    fetch_aged(lang, owner, repo, dir.as_deref(), now_secs(), Policy { max_age, fallback: false }, &|o, r| http_get(lang, o, r)).map(|(j, _)| j)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::DEFAULT_REPO;
    use std::cell::Cell;

    fn fixture() -> Vec<Release> {
        parse_releases(include_str!("../tests/fixtures/releases-larpcity.json"))
    }

    fn get<'a>(rs: &'a [Release], tag: &str) -> &'a Release {
        rs.iter().find(|r| r.tag == tag).unwrap_or_else(|| panic!("{tag} missing"))
    }

    fn rel(tag: &str, published: &str, impact: Option<CacheImpact>, update: bool) -> Release {
        let asset = |k: &str| Asset { name: format!("larp-{tag}-windows-{k}.zip"), url: String::new(), size: 1, sha256: None };
        Release {
            tag: tag.into(),
            name: tag.into(),
            prerelease: false,
            published: published.into(),
            notes: String::new(),
            full: Some(asset("FULL")),
            update: update.then(|| asset("UPDATE")),
            line: Line::Nvidia,
            cache_impact: impact,
        }
    }

    #[test]
    fn parses_current_assets() {
        let rs = fixture();
        let r = get(&rs, "v1.2.4");
        assert_eq!(r.line, Line::Nvidia);
        assert!(!r.prerelease);
        let full = r.full.as_ref().unwrap();
        assert_eq!(full.name, "larp-v1.2.4-windows-FULL.zip");
        assert_eq!(full.size, 133985603);
        assert!(full.url.starts_with("https://github.com/larpcity/larp/releases/download/v1.2.4/"));
        assert_eq!(full.sha256.as_deref().map(str::len), Some(64));
        assert_eq!(r.update.as_ref().unwrap().name, "larp-v1.2.4-windows-UPDATE.zip");
        assert_eq!(r.update.as_ref().unwrap().size, 18097016);
        // AMD
        let a = get(&rs, "v1.2.4-amd");
        assert_eq!(a.line, Line::Amd);
        assert!(a.prerelease);
        assert_eq!(a.full.as_ref().unwrap().name, "larp-v1.2.4-amd-windows-amd-FULL.zip");
        assert_eq!(a.update.as_ref().unwrap().name, "larp-v1.2.4-amd-windows-amd-UPDATE.zip");
        // the first AMD build of a version drops "-amd" from the asset name
        assert_eq!(get(&rs, "v1.2.3-amd").full.as_ref().unwrap().name, "larp-v1.2.3-windows-amd-FULL.zip");
        assert_eq!(get(&rs, "v1.2.3-amd.2").full.as_ref().unwrap().name, "larp-v1.2.3-amd.2-windows-amd-FULL.zip");
        // Linux builds are a line of their own; old names (windows-nvidia) are dropped
        assert!(rs.iter().all(|r| r.tag.contains("linux") == (r.line == Line::Linux)));
        assert!(rs.iter().all(|r| r.full.as_ref().unwrap().name.contains("linux") == (r.line == Line::Linux)));
        assert!(rs.iter().all(|r| !["v1.1.12", "v1.1.3", "v1.1.7"].contains(&r.tag.as_str())));
        // v1.2.1 bundles AMD and Linux zips inside the NVIDIA release: only the NVIDIA one counts
        let old = get(&rs, "v1.2.1");
        assert_eq!(old.line, Line::Nvidia);
        assert_eq!(old.full.as_ref().unwrap().name, "larp-v1.2.1-windows-FULL.zip");
        // every asset belongs to its own release
        for r in &rs {
            for a in [&r.full, &r.update].into_iter().flatten() {
                assert!(a.url.contains(&format!("/download/{}/", r.tag)), "{} vs {}", a.url, r.tag);
            }
        }
    }

    #[test]
    fn drafts_and_broken_json_are_ignored() {
        let json = r#"[{"tag_name":"v9.9.9","draft":true,"prerelease":false,"published_at":"2026-01-01T00:00:00Z",
          "assets":[{"name":"larp-v9.9.9-windows-FULL.zip","size":1,"browser_download_url":"https://x/download/v9.9.9/a"}]}]"#;
        assert!(parse_releases(json).is_empty());
        assert!(parse_releases("not json").is_empty());
    }

    #[test]
    fn cache_impact_from_notes() {
        let rs = fixture();
        assert_eq!(get(&rs, "v1.2.4").cache_impact, Some(CacheImpact::Full));
        assert_eq!(get(&rs, "v1.2.3").cache_impact, None);
        assert_eq!(impact_from_notes("**Shader cache impact: NONE**"), Some(CacheImpact::None));
        assert_eq!(impact_from_notes("shader CACHE impact:  full"), Some(CacheImpact::Full));
        assert_eq!(impact_from_notes("Shader cache impact: **NONE** vs `v1`, **FULL** vs `v0`"), Some(CacheImpact::None));
        // the "vs vX" form is not needed here
        assert_eq!(impact_from_notes("Shader cache impact vs `v1.2.3-amd`: **FULL**"), None);
        assert_eq!(impact_from_notes("Shader Cache Impact: PARTIAL"), None);
        assert_eq!(impact_from_notes("nothing"), None);
    }

    #[test]
    fn amd_line_ignores_test_switch() {
        let rs = fixture();
        let amd = visible(&rs, Line::Amd, false);
        assert_eq!(amd.first().map(|r| r.tag.as_str()), Some("v1.2.4-amd"));
        assert!(amd.iter().all(|r| r.line == Line::Amd));
        assert_eq!(amd.len(), visible(&rs, Line::Amd, true).len());
        let nv = visible(&rs, Line::Nvidia, false);
        assert!(!nv.is_empty() && nv.iter().all(|r| !r.prerelease && r.line == Line::Nvidia));
        assert_eq!(nv.first().map(|r| r.tag.as_str()), Some("v1.2.4"));
        // newest first
        assert!(nv.windows(2).all(|w| cmp_versions(&w[0].tag, &w[1].tag) != Ordering::Less));
        assert!(amd.windows(2).all(|w| cmp_versions(&w[0].tag, &w[1].tag) != Ordering::Less));
        // amd.2 before amd.1 before amd
        let tags: Vec<&str> = amd.iter().map(|r| r.tag.as_str()).collect();
        assert_eq!(&tags[..4], ["v1.2.4-amd", "v1.2.3-amd.2", "v1.2.3-amd.1", "v1.2.3-amd"]);
    }

    #[test]
    fn linux_line_lists_its_test_builds_newest_first() {
        let rel = |tag: &str, asset: &str| {
            format!(
                r#"{{"tag_name":"{tag}","prerelease":true,"assets":[{{"name":"{asset}-FULL.zip","size":1,"browser_download_url":"u"}},{{"name":"{asset}-UPDATE.zip","size":1,"browser_download_url":"u"}}]}}"#
            )
        };
        let json = format!(
            "[{},{},{},{}]",
            rel("v1.3.0-linux-rc.1", "larp-v1.3.0-linux-rc.1-linux"),
            rel("v1.3.1-linux-rc.3", "larp-v1.3.1-linux-rc.3-linux"),
            rel("v1.3.1-linux-rc.4", "larp-v1.3.1-linux-rc.4-linux"),
            rel("v1.3.1", "larp-v1.3.1-windows"),
        );
        let rs = parse_releases(&json);
        let l = visible(&rs, Line::Linux, false);
        let tags: Vec<&str> = l.iter().map(|r| r.tag.as_str()).collect();
        assert_eq!(tags, ["v1.3.1-linux-rc.4", "v1.3.1-linux-rc.3", "v1.3.0-linux-rc.1"]);
        assert_eq!(choose_package(Some("v1.3.1-linux-rc.3"), l[0], &l), Package::Update);
        assert!(visible(&rs, Line::Nvidia, true).iter().all(|r| r.tag == "v1.3.1"));
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn effective_line_follows_source_then_vendor() {
        let mut s = Source::default_for(Vendor::Other);
        assert_eq!(effective_line(&s, Vendor::Amd), Line::Amd);
        assert_eq!(effective_line(&s, Vendor::Nvidia), Line::Nvidia);
        assert_eq!(effective_line(&s, Vendor::Intel), Line::Nvidia);
        s.line = Some(Line::Nvidia);
        assert_eq!(effective_line(&s, Vendor::Amd), Line::Nvidia);
        assert_eq!(release_repo(&s), Some(("larpcity".into(), "larp".into())));
    }

    #[test]
    fn update_only_for_direct_step() {
        let rs = fixture();
        let vis = visible(&rs, Line::Nvidia, false);
        let v124 = get(&rs, "v1.2.4");
        assert_eq!(choose_package(Some("v1.2.3"), v124, &vis), Package::Update);
        assert_eq!(choose_package(Some("1.2.3"), v124, &vis), Package::Update);
        assert_eq!(choose_package(Some("v1.2.2"), v124, &vis), Package::Full); // a skip
        assert_eq!(choose_package(Some("v1.2.4"), get(&rs, "v1.2.3"), &vis), Package::Full); // downgrade
        assert_eq!(choose_package(None, v124, &vis), Package::Full);
        assert_eq!(choose_package(Some("v1.2.3"), v124, &[]), Package::Full);
        // no UPDATE zip: Full even for a direct step
        let mut no_update = v124.clone();
        no_update.update = None;
        let vis2: Vec<&Release> = std::iter::once(&no_update).chain(vis[1..].iter().copied()).collect();
        assert_eq!(choose_package(Some("v1.2.3"), &no_update, &vis2), Package::Full);
        // AMD line direct step
        let amd = visible(&rs, Line::Amd, false);
        assert_eq!(choose_package(Some("v1.2.3-amd.2"), get(&rs, "v1.2.4-amd"), &amd), Package::Update);
    }

    #[test]
    fn path_impact_rules() {
        use CacheImpact::{Full, None as No};
        let a = rel("v1.0.4", "2026-04", Some(Full), true);
        let b = rel("v1.0.3", "2026-03", Some(No), true);
        let c = rel("v1.0.2", "2026-02", Some(No), true);
        let d = rel("v1.0.1", "2026-01", None, true);
        let all = [&a, &b, &c, &d];
        // direct step: the target's own impact, certain
        assert_eq!(path_cache_impact(Some("v1.0.3"), &a, &all, false), (Full, true));
        assert_eq!(path_cache_impact(Some("v1.0.2"), &b, &all, false), (No, true));
        // a direct step the notes are silent on (unknown, not certain)
        let c_silent = rel("v1.0.2", "2026-02", None, true);
        assert_eq!(path_cache_impact(Some("v1.0.1"), &c_silent, &[&a, &b, &c_silent, &d], false), (Full, false));
        // several steps: Full if any is Full; certain when every step is known
        assert_eq!(path_cache_impact(Some("v1.0.2"), &a, &all, false), (Full, true));
        assert_eq!(path_cache_impact(Some("v1.0.2"), &c.clone(), &[&b, &c, &d], false), (No, true));
        assert_eq!(path_cache_impact(Some("v1.0.1"), &b, &[&b, &c, &d], false), (No, true));
        // an unknown step on the way, no known Full: Full, not certain
        let c_unknown = rel("v1.0.2", "2026-02", None, true);
        assert_eq!(path_cache_impact(Some("v1.0.1"), &b, &[&b, &c_unknown, &d], false), (Full, false));
        // a known Full step is certain, even with an unknown one
        assert_eq!(path_cache_impact(Some("v1.0.1"), &a, &[&a, &b, &c_unknown, &d], false), (Full, true));
        let e = rel("v1.0.5", "2026-05", Some(No), true);
        assert_eq!(path_cache_impact(Some("v1.0.2"), &e, &[&e, &a, &b, &c], false), (Full, true));
        assert_eq!(path_cache_impact(Some("v1.0.3"), &e, &[&e, &b, &c], false), (No, true));
        // downgrade, local build, unknown installed version
        assert_eq!(path_cache_impact(Some("v1.0.4"), &b, &all, false), (Full, false));
        assert_eq!(path_cache_impact(Some("v1.0.3"), &a, &all, true), (Full, false));
        assert_eq!(path_cache_impact(None, &a, &all, false), (Full, false));
        assert_eq!(path_cache_impact(Some("v7.7.7"), &a, &all, false), (Full, false));
    }

    #[test]
    fn version_compare() {
        let rs = [rel("v1.2.9", "1", None, false), rel("v1.2.10", "2", None, false)];
        let vis: Vec<&Release> = rs.iter().collect();
        assert_eq!(newer_than("v1.2.9", &vis).map(|r| r.tag.as_str()), Some("v1.2.10"));
        assert!(newer_than("v1.2.10", &vis).is_none());
        assert!(newer_than("1.2.11", &vis).is_none());
        assert_eq!(cmp_versions("v1.2.10", "v1.2.9"), Ordering::Greater);
        assert_eq!(cmp_versions("v1.2.3-amd.2", "v1.2.3-amd"), Ordering::Greater);
        assert_eq!(cmp_versions("v1.2.3-amd.2", "v1.2.3-amd.1"), Ordering::Greater);
        assert_eq!(cmp_versions("v1.2.4-amd", "v1.2.3-amd.2"), Ordering::Greater);
        assert_eq!(cmp_versions("v1.2.3-amd", "v1.2.3"), Ordering::Equal);
        assert_eq!(cmp_versions("v1.2.3-linux", "1.2.3"), Ordering::Equal);
        let r = fixture();
        let amd = visible(&r, Line::Amd, false);
        assert_eq!(newer_than("v1.2.3-amd", &amd).map(|r| r.tag.as_str()), Some("v1.2.4-amd"));
        assert_eq!(newer_than("v1.2.4-amd", &amd).map(|r| r.tag.as_str()), None);
        let nv = visible(&r, Line::Nvidia, false);
        assert_eq!(newer_than("v1.2.3", &nv).map(|r| r.tag.as_str()), Some("v1.2.4"));
    }

    #[test]
    fn visible_sorts_by_version_not_date() {
        // a hotfix for 1.0.3 was published after 1.0.4
        let rs = [
            rel("v1.0.3", "2026-05-03", None, true),
            rel("v1.0.4", "2026-04-01", None, true),
            rel("v1.0.2", "2026-02-01", None, true),
        ];
        let vis = visible(&rs, Line::Nvidia, false);
        let tags: Vec<&str> = vis.iter().map(|r| r.tag.as_str()).collect();
        assert_eq!(tags, ["v1.0.4", "v1.0.3", "v1.0.2"]);
        assert_eq!(choose_package(Some("v1.0.3"), vis[0], &vis), Package::Update);
    }

    #[test]
    fn refresh_still_reuses_a_list_younger_than_30_seconds() {
        let dir = temp_dir("refresh");
        let calls = Cell::new(0);
        let ok = |_: &str, _: &str| {
            calls.set(calls.get() + 1);
            Ok("[1]".to_string())
        };
        fetch_aged("en", "o", "r", Some(&dir), 1000, Policy { max_age: REFRESH_SECS, fallback: true }, &ok).unwrap();
        fetch_aged("en", "o", "r", Some(&dir), 1029, Policy { max_age: REFRESH_SECS, fallback: true }, &ok).unwrap();
        assert_eq!(calls.get(), 1);
        fetch_aged("en", "o", "r", Some(&dir), 1030, Policy { max_age: REFRESH_SECS, fallback: true }, &ok).unwrap();
        assert_eq!(calls.get(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_mod_repo_without_releases_never_falls_back_to_larp() {
        let asked = std::cell::RefCell::new(Vec::new());
        let empty = |o: &str, r: &str| {
            asked.borrow_mut().push(format!("{o}/{r}"));
            Ok("[]".to_string())
        };
        let (json, fallback) = fetch_aged("en", "someone", "mod", None, 1000, Policy { max_age: CACHE_SECS, fallback: false }, &empty).unwrap();
        assert_eq!((json.as_str(), fallback), ("[]", false));
        assert_eq!(*asked.borrow(), ["someone/mod"]);
        // a larp source does fall back
        let (_, fallback) = fetch_aged("en", "someone", "larp", None, 1000, Policy { max_age: CACHE_SECS, fallback: true }, &empty).unwrap();
        assert!(fallback);
    }

    #[test]
    fn rate_limit_text_is_not_wrapped_twice() {
        let limited = |_: &str, _: &str| Err(rate_limit("de", "GitHub", "403"));
        assert_eq!(fetch_with("de", "o", "r", None, 1000, &limited).unwrap_err(), rate_limit("de", "GitHub", "403"));
        let down = |_: &str, _: &str| Err("timeout".to_string());
        assert_eq!(fetch_with("de", "o", "r", None, 1000, &down).unwrap_err(), trf("de", "err.releases_fetch", &[("e", "timeout")]));
    }

    #[test]
    fn installed_tag_prefers_the_exact_recorded_tag() {
        assert_eq!(installed_tag(Some("v1.2.4"), Some("v1.2.4-amd")).as_deref(), Some("v1.2.4-amd"));
        // BUILD.txt changed since (a restore, a manual update): it wins
        assert_eq!(installed_tag(Some("v1.2.3"), Some("v1.2.4")).as_deref(), Some("v1.2.3"));
        assert_eq!(installed_tag(None, Some("v1.2.4")).as_deref(), Some("v1.2.4"));
        assert_eq!(installed_tag(Some("v1.2.3"), None).as_deref(), Some("v1.2.3"));
        assert_eq!(installed_tag(None, None), None);
    }

    #[test]
    fn fork_fallback_flag() {
        assert!(should_fall_back("someone", "larp", "[]"));
        assert!(should_fall_back("someone", "larp", " [ ] "));
        assert!(!should_fall_back("larpcity", "larp", "[]"));
        assert!(!should_fall_back("LarpCity", "LARP", "[]"));
        assert!(!should_fall_back("someone", "larp", "[{\"tag_name\":\"v1\"}]"));
        assert!(!should_fall_back("someone", "larp", "not json"));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-releases-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn fetch_caches_for_ten_minutes_and_falls_back_to_stale() {
        let dir = temp_dir("cache");
        let calls = Cell::new(0);
        let ok = |_: &str, _: &str| {
            calls.set(calls.get() + 1);
            Ok("[1]".to_string())
        };
        assert_eq!(fetch_with("en", "o", "r", Some(&dir), 1000, &ok), Ok(("[1]".into(), false)));
        assert_eq!(calls.get(), 1);
        // fresh: no request
        assert_eq!(fetch_with("en", "o", "r", Some(&dir), 1000 + 599, &ok), Ok(("[1]".into(), false)));
        assert_eq!(calls.get(), 1);
        // stale: a new request
        assert_eq!(fetch_with("en", "o", "r", Some(&dir), 1000 + 600, &ok), Ok(("[1]".into(), false)));
        assert_eq!(calls.get(), 2);
        // stale and the request fails: the old list
        let fail = |_: &str, _: &str| Err("HTTP 403 (rate limit?)".to_string());
        assert_eq!(fetch_with("en", "o", "r", Some(&dir), 5000, &fail), Ok(("[1]".into(), false)));
        // no cache and the request fails: the translated error with the reason
        let e = fetch_with("en", "x", "y", Some(&dir), 5000, &fail).unwrap_err();
        assert!(e.contains("release list") && e.contains("HTTP 403"), "{e}");
        let e = fetch_with("de", "x", "y", None, 5000, &fail).unwrap_err();
        assert!(e.contains("Release-Liste") && e.contains("HTTP 403"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fetch_falls_back_to_larpcity_for_a_fork_without_releases() {
        let dir = temp_dir("fork");
        let seen = std::cell::RefCell::new(Vec::new());
        let get = |o: &str, r: &str| {
            seen.borrow_mut().push(format!("{o}/{r}"));
            Ok(if o == "larpcity" { "[{\"tag_name\":\"v1\"}]".to_string() } else { "[]".to_string() })
        };
        let (json, fb) = fetch_with("en", "fork", "larp", Some(&dir), 10, &get).unwrap();
        assert!(fb && json.contains("v1"));
        assert_eq!(*seen.borrow(), ["fork/larp", "larpcity/larp"]);
        // the flag survives the cache
        let (_, fb) = fetch_with("en", "fork", "larp", Some(&dir), 11, &get).unwrap();
        assert!(fb);
        assert_eq!(seen.borrow().len(), 2);
        // larpcity/larp itself never falls back
        let (_, fb) = fetch_with("en", "larpcity", "larp", None, 10, &|_: &str, _: &str| Ok("[]".to_string())).unwrap();
        assert!(!fb);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_json_answer_is_an_error_and_never_cached() {
        let dir = temp_dir("html");
        let good = |_: &str, _: &str| Ok("[1]".to_string());
        fetch_with("en", "o", "r", Some(&dir), 1000, &good).unwrap();
        let html = |_: &str, _: &str| Ok("<html>Please log in</html>".to_string());
        // stale cache: the old list is kept, the HTML is not written
        assert_eq!(fetch_with("en", "o", "r", Some(&dir), 5000, &html), Ok(("[1]".into(), false)));
        let c = read_cache(&cache_file(&dir, "o", "r")).unwrap();
        assert_eq!((c.json.as_str(), c.fetched_at), ("[1]", 1000));
        // no cache: an error, and no cache file
        let e = fetch_with("en", "x", "y", Some(&dir), 5000, &html).unwrap_err();
        assert!(e.contains("release list"), "{e}");
        assert!(!cache_file(&dir, "x", "y").exists());
        // a JSON object (an API error body) is not a list either
        let obj = |_: &str, _: &str| Ok("{\"message\":\"Not Found\"}".to_string());
        assert!(fetch_with("en", "x", "y", None, 5000, &obj).is_err());
        // no temp file is left behind
        assert!(!dir.join("releases-o-r.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bad_owner_or_repo_is_refused_before_any_request() {
        let calls = Cell::new(0);
        let get = |_: &str, _: &str| {
            calls.set(calls.get() + 1);
            Ok("[]".to_string())
        };
        for (o, r) in [("..", "larp"), ("a", "."), ("a/b", "c"), ("a", "b/../c"), ("", "r"), ("a b", "r"), ("a", "r?x=1"), ("a\\b", "r")] {
            assert!(fetch_with("en", o, r, None, 1, &get).is_err(), "{o}/{r}");
        }
        assert_eq!(calls.get(), 0);
        assert!(fetch_with("en", "larp-city_1.x", "larp.git-2", None, 1, &get).is_ok());
    }

    #[test]
    fn a_failing_fork_does_not_trigger_the_larpcity_fallback() {
        let seen = std::cell::RefCell::new(Vec::new());
        let get = |o: &str, r: &str| {
            seen.borrow_mut().push(format!("{o}/{r}"));
            Err::<String, String>("HTTP 404".into())
        };
        let e = fetch_with("en", "fork", "larp", None, 1, &get).unwrap_err();
        assert!(e.contains("HTTP 404"));
        assert_eq!(*seen.borrow(), ["fork/larp"]);
    }

    #[test]
    fn cache_file_stays_inside_the_cache_dir() {
        let dir = Path::new("cache");
        for (o, r) in [("..", ".."), ("a/b", "c\\d"), ("../x", "y/../z")] {
            let p = cache_file(dir, o, r);
            assert_eq!(p.parent(), Some(dir), "{p:?}");
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            assert!(!name.contains('/') && !name.contains('\\'), "{name}");
        }
    }

    #[test]
    fn default_repo_matches_fallback() {
        assert_eq!(github_owner_repo(DEFAULT_REPO), Some((DEFAULT_OWNER_REPO.0.into(), DEFAULT_OWNER_REPO.1.into())));
    }
}
