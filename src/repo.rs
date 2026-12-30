//! A project on a site that hosts Git projects, its key and which hosts are allowed. Used by the
//! larp source (`source`) and by the mods (`modhost`), which is where the rules are explained.

use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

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
    pub(crate) fn known_forge(&self) -> Option<Forge> {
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

/// The lowercase host of an `https://` URL, or None when it is not a plain one: no
/// credentials, no port but 443, no backslash, space or control character.
pub(crate) fn https_host(url: &str) -> Option<String> {
    let scheme = "https://";
    if url.len() < scheme.len() || !url[..scheme.len()].eq_ignore_ascii_case(scheme) {
        return None;
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
        return None;
    }
    let rest = &url[scheme.len()..];
    let auth = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if auth.contains('@') {
        return None;
    }
    let host = match auth.rsplit_once(':') {
        Some((h, "443")) => h,
        Some(_) => return None,
        None => auth,
    };
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return None;
    }
    Some(host.to_ascii_lowercase())
}
