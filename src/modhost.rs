//! Where mods come from: any site that hosts Git projects. The launcher reads the releases of GitHub, GitLab (gitlab.com or self-hosted) and Gitea/Forgejo (codeberg.org and
//! many others); of every other site, and of a project without releases, the files in the
//! repository (`modgit`). What an unknown site runs is found out once (`detect`) and kept with the mod.
//!
//! A project is written as a key in launcher.json, in the mod ids and in the UI: `owner/repo` is
//! GitHub (as launchers before this module wrote it), every other one has its host in front:
//! `gitlab.com/<group>[/<subgroup>...]/<project>`. GitHub owners never hold a dot and every
//! other host does, so `owner/repo` on two hosts cannot be confused.
//!
//! The release lists of the other sites are brought into the form of GitHub's API
//! (`github_shape`), which `mods`, `custom_mods` and `bundle` read. Another kind of site needs a
//! `Forge` variant, its API address, a way to detect it and such a conversion.
//!
//! The host is the user's to type, so: https only, public names and addresses only (`host_ok`,
//! `public_ip`, checked at every connection), no redirects of an API, a limit on time and size.
//! No credential is ever sent anywhere.

use crate::i18n::{tr, trf};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::time::Duration;

pub const GITHUB: &str = "github.com";

/// The software of a site other than GitHub.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Forge {
    GitLab,
    /// Gitea, Forgejo.
    Gitea,
    /// Any other Git host: the files in the repository (`modgit`).
    Git,
}

/// A mod's project: its host and its path there (`owner/repo`, `group/subgroup/project`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub host: String,
    pub path: String,
}

impl Repo {
    /// The project a key names. Not checked (`releases` does).
    pub fn from_key(key: &str) -> Repo {
        match key.split_once('/') {
            Some((host, path)) if host.contains('.') => Repo { host: host.to_ascii_lowercase(), path: path.to_string() },
            _ => Repo { host: GITHUB.to_string(), path: key.to_string() },
        }
    }

    pub fn key(&self) -> String {
        if self.host == GITHUB {
            self.path.clone()
        } else {
            format!("{}/{}", self.host, self.path)
        }
    }

    /// The project's page.
    pub fn url(&self) -> String {
        format!("https://{}/{}", self.host, self.path)
    }

    /// The host as the UI names it: the well-known ones by their name, others by their address.
    pub fn label(&self) -> &str {
        match self.host.as_str() {
            GITHUB => "GitHub",
            "gitlab.com" => "GitLab",
            "codeberg.org" => "Codeberg",
            h => h,
        }
    }

    /// The software of a host known by name.
    fn known_forge(&self) -> Option<Forge> {
        match self.host.as_str() {
            "gitlab.com" => Some(Forge::GitLab),
            "codeberg.org" | "git.larpcity.xyz" | "git.gtahub.st" => Some(Forge::Gitea),
            _ => None,
        }
    }

    /// Whether host and path can be a project's.
    pub(crate) fn ok(&self) -> bool {
        let segs: Vec<&str> = self.path.split('/').collect();
        let chars = |s: &str, more: &[u8]| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || more.contains(&b));
        if self.host == GITHUB {
            // owners: letters, digits and `-`; repos also `.` and `_`
            return matches!(segs.as_slice(), [owner, repo] if chars(owner, b"-") && chars(repo, b"-._") && *repo != "." && *repo != "..");
        }
        // GitLab: a group, up to 20 subgroups, the project; Gitea: owner and repo; others: any path
        let least = if self.known_forge().is_some() { 2 } else { 1 };
        host_ok(&self.host)
            && (least..=22).contains(&segs.len())
            && segs
                .iter()
                .all(|s| chars(s, b"-._~") && !s.starts_with(['-', '.']) && !s.ends_with('.') && !s.to_ascii_lowercase().ends_with(".git"))
    }
}

/// The key of the project the user typed: an `https://` address (optional `.git`, trailing `/`,
/// or a GitLab page of the project below `/-/`), the same without `https://`, the address for
/// SSH (`git@host:path`, read over https), or `owner/repo` (GitHub). Err with a translated message. Nothing is asked over the network.
pub fn parse_input(lang: &str, input: &str) -> Result<String, String> {
    let input = input.trim();
    let refused = || tr(lang, "err.mod_repo").to_string();
    let ssh = input
        .strip_prefix("git@")
        .and_then(|r| r.split_once(':'))
        .or_else(|| input.strip_prefix("ssh://git@").and_then(|r| r.split_once('/')));
    let https = ssh.map(|(host, path)| format!("https://{host}/{path}"));
    let input = https.as_deref().unwrap_or(input);
    let first = input.split('/').next().unwrap_or("");
    let parts = input.trim_end_matches('/').split('/').count();
    let url = if input.contains("://") || first.to_ascii_lowercase().starts_with("http") {
        input.to_string()
    } else if parts >= 2 && first.contains('.') {
        format!("https://{input}")
    } else if parts == 2 && !input.contains(char::is_whitespace) {
        format!("https://{GITHUB}/{input}")
    } else {
        return Err(refused());
    };
    let (host, path) = crate::source::split_https(&url).map_err(|k| tr(lang, k).to_string())?;
    let host = host.strip_suffix(":443").unwrap_or(&host).to_string();
    let path = if host == GITHUB { path.as_str() } else { path.split("/-/").next().unwrap_or_default() };
    let repo = Repo { host, path: path.to_string() };
    if repo.ok() {
        Ok(repo.key())
    } else {
        Err(refused())
    }
}

// ---------------------------------------------------------------- safe connections

/// Whether `host` can be the public name of a site: at least two labels, not an IP address, not
/// a name of the local network.
pub fn host_ok(host: &str) -> bool {
    const LOCAL: [&str; 14] = [
        "local",
        "localhost",
        "localdomain",
        "internal",
        "intranet",
        "private",
        "lan",
        "home",
        "corp",
        "test",
        "invalid",
        "example",
        "onion",
        "arpa",
    ];
    let labels: Vec<&str> = host.split('.').collect();
    host.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        // a top-level domain begins with a letter; an IPv4 address in any spelling does not
        && labels.last().is_some_and(|l| l.starts_with(|c: char| c.is_ascii_alphabetic()) && !LOCAL.contains(l))
}

/// Whether `ip` is an address of the public internet.
pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => public_v4(a),
        IpAddr::V6(a) => public_v6(a),
    }
}

fn public_v4(a: Ipv4Addr) -> bool {
    let [x, y, z, _] = a.octets();
    !(a.is_private()
        || a.is_loopback()
        || a.is_link_local()
        || a.is_documentation()
        || x == 0
        || x >= 224 // multicast, reserved, broadcast
        || (x == 100 && (64..128).contains(&y)) // a provider's own network
        || (x == 198 && (y == 18 || y == 19)) // benchmarks
        || (x == 192 && y == 0 && z == 0))
}

fn public_v6(a: Ipv6Addr) -> bool {
    let s = a.segments();
    // NAT64: an IPv4 address inside
    if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return public_v4(Ipv4Addr::from(((s[6] as u32) << 16) | s[7] as u32));
    }
    // global addresses only; not 2001::/23 (Teredo and others), documentation, 6to4
    (s[0] & 0xe000) == 0x2000 && !(s[0] == 0x2001 && s[1] < 0x200) && !(s[0] == 0x2001 && s[1] == 0xdb8) && s[0] != 0x2002
}

/// Name resolution that refuses a name with an address outside the public internet. ureq asks
/// it for every connection and connects to exactly these addresses.
pub(crate) fn resolve_public(netloc: &str) -> std::io::Result<Vec<SocketAddr>> {
    let found: Vec<SocketAddr> = netloc.to_socket_addrs()?.collect();
    if found.is_empty() || !found.iter().all(|a| public_ip(a.ip())) {
        return Err(std::io::Error::other("the site's address is not on the public internet"));
    }
    Ok(found)
}

/// What every connection for a mod is made with: https only, redirects left to the caller, and,
/// for any host but GitHub, public addresses only.
pub fn agent(host: &str) -> ureq::AgentBuilder {
    let b = ureq::AgentBuilder::new()
        .redirects(0)
        .https_only(true)
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(60))
        .user_agent(concat!("larp-launcher/", env!("CARGO_PKG_VERSION")));
    if host == GITHUB {
        b
    } else {
        b.resolver(resolve_public)
    }
}

/// The hosts a download of a project on `host` may be redirected to (the first address must be
/// on `host` itself).
pub fn download_hosts(host: &str) -> Vec<&str> {
    match host {
        GITHUB => vec![GITHUB, "objects.githubusercontent.com", "release-assets.githubusercontent.com"],
        h => vec![h],
    }
}

/// Where else the files of a project on `host` are kept: GTA HUB (copies of larp's and other
/// repositories) sends every download to a server of its own with another name. Only for a file
/// whose sha256 the release list on `host` itself gives, so that server cannot swap it.
pub fn storage_host(host: &str) -> Option<&'static str> {
    (host == "git.gtahub.st").then_some("lucia.st")
}

/// An API's answer.
struct Answer {
    status: u16,
    content_type: String,
    body: String,
}

/// Asks `url` on `host`; Err with a short reason when no answer came. At most 15 seconds and
/// 10 MB (ureq's limit for a text); a redirect is an answer like any other, not followed.
fn ask(host: &str, url: &str) -> Result<Answer, String> {
    let resp = match agent(host).timeout(Duration::from_secs(15)).build().get(url).set("Accept", "application/json, */*").call() {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(ureq::Error::Transport(t)) => return Err(t.to_string()),
    };
    let (status, content_type) = (resp.status(), resp.content_type().to_string());
    // only a list or an object is read
    let body = if status == 200 && content_type.contains("json") { resp.into_string().map_err(|e| e.to_string())? } else { String::new() };
    Ok(Answer { status, content_type, body })
}

// ---------------------------------------------------------------- what a site runs

#[derive(Debug, PartialEq, Eq)]
enum Found {
    Forge(Forge),
    /// A Git repository whose site has no release API the launcher knows: `Forge::Git`.
    GitOnly,
    Nothing,
}

/// Finds out what the project's site runs: the API that names exactly this project decides.
fn detect_with(repo: &Repo, ask: &dyn Fn(&str) -> Result<Answer, String>) -> Result<Found, String> {
    let names_it = |url: &str, field: &str| -> Result<bool, String> {
        let a = ask(url)?;
        let json: serde_json::Value = serde_json::from_str(&a.body).unwrap_or_default();
        Ok(a.status == 200 && json[field].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&repo.path)))
    };
    let Repo { host, path } = repo;
    if path.split('/').count() == 2 && names_it(&format!("https://{host}/api/v1/repos/{path}"), "full_name")? {
        return Ok(Found::Forge(Forge::Gitea));
    }
    if names_it(&format!("https://{host}/api/v4/projects/{}", path.replace('/', "%2F")), "path_with_namespace")? {
        return Ok(Found::Forge(Forge::GitLab));
    }
    for suffix in ["", ".git"] {
        let a = ask(&format!("https://{host}/{path}{suffix}/info/refs?service=git-upload-pack"))?;
        if a.status == 200 && a.content_type == "application/x-git-upload-pack-advertisement" {
            return Ok(Found::GitOnly);
        }
    }
    Ok(Found::Nothing)
}

/// The software of the project `key`'s site, to be kept with the mod: None for GitHub. Asks the
/// site when it is not known by name. Err (translated) when it is no public Git repository.
pub fn detect(lang: &str, key: &str) -> Result<Option<Forge>, String> {
    let repo = Repo::from_key(key);
    if !repo.ok() {
        return Err(tr(lang, "err.mod_repo").to_string());
    }
    if repo.host == GITHUB {
        return Ok(None);
    }
    if let Some(f) = repo.known_forge() {
        return Ok(Some(f));
    }
    match detect_with(&repo, &|url| ask(&repo.host, url)).map_err(|e| trf(lang, "err.releases_fetch", &[("e", &e)]))? {
        Found::Forge(f) => Ok(Some(f)),
        Found::GitOnly => Ok(Some(Forge::Git)),
        Found::Nothing => Err(trf(lang, "err.mod_not_git", &[("repo", key)])),
    }
}

// ---------------------------------------------------------------- release lists

/// The release list of the project `key` in the form of GitHub's API, through the release cache
/// (`releases::fetch_repo_releases`). `forge`: what `detect` found, kept with the mod; asked
/// again without it.
pub fn releases(lang: &str, key: &str, forge: Option<Forge>, refresh: bool) -> Result<String, String> {
    let repo = Repo::from_key(key);
    if repo.host == GITHUB {
        let (owner, name) = repo.path.split_once('/').unwrap_or((&repo.path, ""));
        return crate::releases::fetch_repo_releases(lang, owner, name, refresh);
    }
    if !repo.ok() {
        return Err(tr(lang, "err.mod_repo").to_string());
    }
    let forge = match repo.known_forge().or(forge) {
        Some(f) => f,
        None => detect(lang, key)?.ok_or_else(|| tr(lang, "err.mod_repo").to_string())?,
    };
    let Some(url) = api_url(&repo, forge) else { return files(lang, &repo, refresh) };
    let json = crate::releases::fetch_list(lang, repo.label(), &cache_name(&repo), refresh, &|| {
        let a = ask(&repo.host, &url)?;
        match a.status {
            200 => Ok(a.body),
            // the project has its releases switched off
            404 => Ok("[]".to_string()),
            429 => Err(crate::releases::rate_limit(lang, repo.label(), "429")),
            s => Err(format!("HTTP {s}")),
        }
    })?;
    github_shape(forge, &repo.host, &json).map_err(|e| trf(lang, "err.releases_fetch", &[("e", &e)]))
}

/// The release list of a larp source `url` in the form of GitHub's API, and whether it is
/// larpcity/larp's because the project has none. Cached in that form, so a site whose software
/// must be found out first is asked only when the list is.
pub fn source_releases(lang: &str, url: &str, refresh: bool) -> Result<(String, bool), String> {
    with_fallback(url, &|url| {
        let (host, path) = crate::source::split_https(url).map_err(|k| tr(lang, k).to_string())?;
        let repo = Repo { host, path };
        if !repo.ok() {
            return Err(tr(lang, "err.repo_github").to_string());
        }
        if let (GITHUB, Some((owner, name))) = (repo.host.as_str(), repo.path.split_once('/')) {
            return crate::releases::fetch_repo_releases(lang, owner, name, refresh);
        }
        crate::releases::fetch_list(lang, repo.label(), &format!("source-{}", cache_name(&repo)), refresh, &|| {
            source_list(lang, &repo, &|url| ask(&repo.host, url))
        })
    })
}

/// The list `get` gives for `url`; when it is empty and `url` is not larpcity/larp itself,
/// larpcity/larp's, with true. A list that cannot be read stays an error.
fn with_fallback(url: &str, get: &dyn Fn(&str) -> Result<String, String>) -> Result<(String, bool), String> {
    let url = crate::source::moved(url.to_string());
    let json = get(&url)?;
    let empty = serde_json::from_str::<Vec<serde::de::IgnoredAny>>(&json).is_ok_and(|v| v.is_empty());
    if empty && !crate::source::is_official_repo(&url) {
        return get(crate::source::DEFAULT_REPO).map(|j| (j, true));
    }
    Ok((json, false))
}

/// The list `source_releases` caches, with the request injected. Err with a short reason.
fn source_list(lang: &str, repo: &Repo, ask: &dyn Fn(&str) -> Result<Answer, String>) -> Result<String, String> {
    let forge = match repo.known_forge() {
        Some(f) => f,
        None => match detect_with(repo, ask)? {
            Found::Forge(f) => f,
            Found::GitOnly => Forge::Git,
            Found::Nothing => return Err(trf(lang, "err.mod_not_git", &[("repo", &repo.key())])),
        },
    };
    // a site without a release API the launcher knows
    let Some(url) = api_url(repo, forge) else { return Ok("[]".to_string()) };
    let a = ask(&url)?;
    match a.status {
        200 => github_shape(forge, &repo.host, &a.body),
        404 => Ok("[]".to_string()),
        429 => Err(crate::releases::rate_limit(lang, repo.label(), "429")),
        s => Err(format!("HTTP {s}")),
    }
}

/// `releases` for an own mod: of a project that has no release with a mod file, the files in its
/// repository.
pub fn releases_or_files(lang: &str, key: &str, forge: Option<Forge>, refresh: bool) -> Result<String, String> {
    let json = releases(lang, key, forge, refresh)?;
    if forge == Some(Forge::Git) || crate::custom_mods::parse_releases(&json).iter().any(|r| !r.assets.is_empty()) {
        return Ok(json);
    }
    files(lang, &Repo::from_key(key), refresh)
}

/// `modgit::files`, through the release cache.
fn files(lang: &str, repo: &Repo, refresh: bool) -> Result<String, String> {
    let name = cache_name(repo).replacen("releases-", "files-", 1);
    // its own error is kept whole: "the releases cannot be read" would be wrong
    let why = std::cell::RefCell::new(None);
    let list = crate::releases::fetch_list(lang, repo.label(), &name, refresh, &|| {
        crate::modgit::files(lang, repo).inspect_err(|e| *why.borrow_mut() = Some(e.clone()))
    });
    list.map_err(|e| why.into_inner().unwrap_or(e))
}

fn api_url(repo: &Repo, forge: Forge) -> Option<String> {
    let Repo { host, path } = repo;
    match forge {
        Forge::GitLab => Some(format!("https://{host}/api/v4/projects/{}/releases?per_page=50", path.replace('/', "%2F"))),
        Forge::Gitea => Some(format!("https://{host}/api/v1/repos/{path}/releases?limit=50")),
        Forge::Git => None,
    }
}

/// The list's file in the release cache. `+` is in no host and no project path, so no two
/// projects share a file (a GitHub one's holds none).
fn cache_name(repo: &Repo) -> String {
    format!("releases-{}+{}.json", repo.host, repo.path.replace('/', "+").to_ascii_lowercase())
}

#[derive(Deserialize)]
struct LabRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    released_at: Option<String>,
    #[serde(default)]
    upcoming_release: bool,
    #[serde(default)]
    assets: LabAssets,
}

#[derive(Deserialize, Default)]
struct LabAssets {
    #[serde(default)]
    links: Vec<LabLink>,
}

#[derive(Deserialize)]
struct LabLink {
    name: String,
    url: String,
}

#[derive(Deserialize)]
struct TeaRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<TeaAsset>,
}

#[derive(Deserialize)]
struct TeaAsset {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    browser_download_url: String,
}

/// The release list `json` of a site on `host` as GitHub's. A file whose address is not on
/// `host` is left out. Neither kind of site gives a file's sha256; one the release notes state
/// (`notes_sums`) is taken as the digest. GitLab: a release's links are its files (their size, 0
/// here, is not given), an upcoming release is a draft; the archives of the source code are no
/// mod files.
pub fn github_shape(forge: Forge, host: &str, json: &str) -> Result<String, String> {
    let file = |sums: &BTreeMap<String, String>, name: &str, size: u64, url: &str| {
        let digest = sums.get(&name.to_ascii_lowercase()).map(|h| format!("sha256:{h}"));
        serde_json::json!({ "name": name, "size": size, "browser_download_url": url, "digest": digest })
    };
    let here = |url: &str| crate::install::https_host(url).is_some_and(|h| h == host);
    let out: Vec<serde_json::Value> = match forge {
        Forge::GitLab => {
            let list: Vec<LabRelease> = serde_json::from_str(json).map_err(|e| e.to_string())?;
            list.iter()
                .map(|r| {
                    let sums = notes_sums(r.description.as_deref().unwrap_or_default());
                    let assets: Vec<_> = r.assets.links.iter().filter(|l| here(&l.url)).map(|l| file(&sums, link_name(l), 0, &l.url)).collect();
                    serde_json::json!({ "tag_name": r.tag_name, "name": r.name, "body": r.description, "draft": r.upcoming_release, "prerelease": false, "published_at": r.released_at, "assets": assets })
                })
                .collect()
        }
        Forge::Git => return Ok(json.to_string()),
        Forge::Gitea => {
            let list: Vec<TeaRelease> = serde_json::from_str(json).map_err(|e| e.to_string())?;
            list.iter()
                .map(|r| {
                    let sums = notes_sums(r.body.as_deref().unwrap_or_default());
                    let assets: Vec<_> = r.assets.iter().filter(|a| here(&a.browser_download_url)).map(|a| file(&sums, &a.name, a.size, &a.browser_download_url)).collect();
                    serde_json::json!({ "tag_name": r.tag_name, "name": r.name, "body": r.body, "draft": r.draft, "prerelease": r.prerelease, "published_at": r.published_at, "assets": assets })
                })
                .collect()
        }
    };
    serde_json::to_string(&out).map_err(|e| e.to_string())
}

/// A link's file name: its name, or, when that is a title ("Windows build"), the last part of
/// its address.
fn link_name(l: &LabLink) -> &str {
    let file = |n: &&str| n.to_ascii_lowercase().starts_with("sha256sums") || is_file_name(n);
    let last = l.url.split(['?', '#']).next().unwrap_or_default().rsplit('/').next().unwrap_or_default();
    [l.name.as_str(), last].into_iter().find(file).unwrap_or(&l.name)
}

fn is_file_name(n: &str) -> bool {
    let lower = n.to_ascii_lowercase();
    n.len() > 4 && [".dll", ".asi", ".zip"].iter().any(|e| lower.ends_with(e))
}

/// The sha256 sums a release's notes state for its files, as `lowercase name -> lowercase hex`:
/// a checksum belongs to the file named last before it (at most 200 bytes away, with no other
/// checksum between), or to the file after it on a line that holds only the two. A file with two
/// different sums gets none. A wrong guess only makes the download's check fail.
pub fn notes_sums(notes: &str) -> BTreeMap<String, String> {
    const NEAR: usize = 200;
    let is_hash = |w: &str| w.len() == 64 && w.bytes().all(|b| b.is_ascii_hexdigit());
    let mut found: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut add = |name: &str, hash: &str| {
        let hash = hash.to_ascii_lowercase();
        let slot = found.entry(name.to_ascii_lowercase()).or_insert_with(|| Some(hash.clone()));
        if slot.as_ref() != Some(&hash) {
            *slot = None;
        }
    };
    // the file named last, and where
    let mut last: Option<(&str, usize)> = None;
    for line in notes.lines() {
        let words: Vec<(&str, usize)> = line
            .split(|c: char| !(c.is_ascii_alphanumeric() || "._-+".contains(c)))
            .map(|w| (w.trim_end_matches('.'), w.as_ptr() as usize - notes.as_ptr() as usize))
            .filter(|(w, _)| !w.is_empty())
            .collect();
        // `<sum>  <file>` and nothing else, as in a SHA256SUMS file (maybe after a list's dash)
        let plain: Vec<&str> = words.iter().map(|(w, _)| *w).filter(|w| *w != "-").collect();
        if let [hash, name] = plain.as_slice() {
            if is_hash(hash) && is_file_name(name) {
                add(name, hash);
                last = None;
                continue;
            }
        }
        for (word, pos) in words {
            if is_hash(word) {
                if let Some((name, p)) = last.take() {
                    if pos - p <= NEAR {
                        add(name, word);
                    }
                }
            } else if is_file_name(word) {
                last = Some((word, pos));
            }
        }
    }
    found.into_iter().filter_map(|(n, h)| Some((n, h?))).collect()
}

#[cfg(test)]
#[path = "modhost_tests.rs"]
mod tests;
