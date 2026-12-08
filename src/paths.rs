use crate::i18n;
use crate::source::Source;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const STORE_PACKAGE: &str = "Claude_pzs8sxrjxfjjc";
const LARP_DIR_NAME: &str = "CNF-Larp-v1.2.3";
const STATE_FILE: &str = "launcher.json";
/// The launcher's folder under `%APPDATA%`.
const STATE_DIR: &str = "larp-launcher";
/// An environment variable that, when set and not empty, forces the larp folder (over
/// launcher.json and the default). For development: point it at a temp copy so the
/// launcher never migrates or writes a real install.
pub const LARP_DIR_ENV: &str = "LARP_LAUNCHER_DIR";

/// The larp folder `LARP_LAUNCHER_DIR` forces, if set.
pub fn larp_dir_override() -> Option<PathBuf> {
    let v = std::env::var_os(LARP_DIR_ENV)?;
    let s = v.to_string_lossy();
    let s = s.trim().trim_matches('"').trim();
    (!s.is_empty()).then(|| PathBuf::from(s))
}

/// A larp folder has `bin\larp.exe`.
pub fn is_larp_dir(p: &Path) -> bool {
    p.join("bin").join("larp.exe").is_file()
}

/// One part of a complete larp package, for the system check.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct PackageItem {
    /// The path inside the larp folder, as shown (e.g. `bin\larp.exe`).
    pub item: String,
    pub ok: bool,
}

/// What a larp package needs: `bin\larp.exe` (a file) and the shader-replace, DLSS and FSR
/// folders beside it.
const PACKAGE_PARTS: &[(&str, bool)] =
    &[("larp.exe", true), ("shader-replace", false), ("dlss", false), ("fsr", false)];

/// Which parts of a larp package `install` has.
pub fn package_check(install: &Path) -> Vec<PackageItem> {
    let bin = install.join("bin");
    PACKAGE_PARTS
        .iter()
        .map(|&(name, file)| {
            let p = bin.join(name);
            PackageItem { item: format!("bin\\{name}"), ok: if file { p.is_file() } else { p.is_dir() } }
        })
        .collect()
}

/// Default larp install dir: a known packaged-app redirect location, checked only if it exists,
/// otherwise the plain `%LOCALAPPDATA%` location.
pub fn default_larp_dir() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let packaged = local
        .join("Packages")
        .join(STORE_PACKAGE)
        .join("LocalCache")
        .join("Local")
        .join(LARP_DIR_NAME);
    if packaged.exists() {
        packaged
    } else {
        local.join(LARP_DIR_NAME)
    }
}

/// Reads the `$src = '...'` line of update-from-git.ps1.
pub fn build_src(update_script: &str) -> Option<String> {
    update_script.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("$src")?.trim_start();
        let rest = rest.strip_prefix('=')?.trim_start();
        let rest = rest.strip_prefix('\'')?;
        let end = rest.find('\'')?;
        Some(rest[..end].to_string())
    })
}

/// Keeps the `sources` entries that parse; a bad one (or a bad map) must not cost the rest of
/// launcher.json.
fn lenient_sources<'de, D>(d: D) -> Result<BTreeMap<String, Source>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = serde_json::Value::deserialize(d)?;
    let serde_json::Value::Object(map) = raw else { return Ok(BTreeMap::new()) };
    Ok(map
        .into_iter()
        .filter_map(|(k, v)| serde_json::from_value::<Source>(v).ok().map(|s| (k, s)))
        .collect())
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct LauncherState {
    pub larp_dir: Option<String>,
    /// "x" or "s"
    pub series: String,
    /// UI language (one of `i18n::LANGS`); None until the UI has picked one.
    pub lang: Option<String>,
    /// The install source per larp folder, keyed by `source::install_key`.
    #[serde(default, deserialize_with = "lenient_sources")]
    pub sources: BTreeMap<String, Source>,
}

impl Default for LauncherState {
    fn default() -> Self {
        LauncherState { larp_dir: None, series: "x".into(), lang: None, sources: BTreeMap::new() }
    }
}

impl LauncherState {
    /// Series falls back to "x" unless it is "x" or "s"; an unknown language becomes None.
    fn normalized(mut self) -> Self {
        if self.series != "x" && self.series != "s" {
            self.series = "x".into();
        }
        if self.lang.as_deref().and_then(i18n::supported).is_none() {
            self.lang = None;
        }
        self
    }

    /// The language for backend messages: the stored one, else `i18n::FALLBACK`.
    pub fn lang(&self) -> &str {
        self.lang.as_deref().unwrap_or(i18n::FALLBACK)
    }

    fn parse(text: &str) -> Self {
        serde_json::from_str::<LauncherState>(text)
            .map(LauncherState::normalized)
            .unwrap_or_default()
    }
}

/// The source stored for the larp folder `install`, if any.
pub fn source_for(state: &LauncherState, install: &Path) -> Option<Source> {
    state.sources.get(&crate::source::install_key(install)).cloned()
}

/// Stores `s` as the source of the larp folder `install`.
pub fn set_source(state: &mut LauncherState, install: &Path, s: Source) {
    state.sources.insert(crate::source::install_key(install), s);
}

/// `%APPDATA%\larp-launcher\launcher.json`, so the exe may sit in a folder it cannot write.
fn state_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA").filter(|v| !v.is_empty())?;
    Some(state_path_in(Path::new(&appdata)))
}

/// `%APPDATA%\larp-launcher\cache\`, for the release-list cache.
pub fn cache_dir() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA").filter(|v| !v.is_empty())?;
    Some(Path::new(&appdata).join(STATE_DIR).join("cache"))
}

fn state_path_in(appdata: &Path) -> PathBuf {
    appdata.join(STATE_DIR).join(STATE_FILE)
}

/// Where v1 kept the state: beside the exe.
fn exe_state_path() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(STATE_FILE))
}

/// Copies the state beside the exe (`old`) to `new` once: only while `new` does not exist.
/// The old file stays (the exe's folder may not be writable). True when it copied.
fn migrate_state(old: &Path, new: &Path) -> std::io::Result<bool> {
    if new.exists() || !old.is_file() {
        return Ok(false);
    }
    if let Some(dir) = new.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::copy(old, new)?;
    Ok(true)
}

/// Loads `%APPDATA%\larp-launcher\launcher.json`, after taking over v1's file beside the exe
/// once; default on a missing or broken file.
pub fn load_state() -> LauncherState {
    let path = state_path();
    if let (Some(new), Some(old)) = (&path, exe_state_path()) {
        let _ = migrate_state(&old, new);
    }
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| LauncherState::parse(t.trim_start_matches('\u{feff}')))
        .unwrap_or_default()
}

/// Saves launcher.json atomically (`save_state_to`). The caller holds main's `STATE_LOCK` around
/// its load-modify-save.
pub fn save_state(state: &LauncherState) -> std::io::Result<()> {
    let path = state_path().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, i18n::tr(state.lang(), "err.state_path"))
    })?;
    save_state_to(&path, state)
}

/// Writes `launcher.json.tmp`, flushes it and renames it over `path`: a full disk or a crash
/// leaves the old file whole, never an empty or half one.
fn save_state_to(path: &Path, state: &LauncherState) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::durable::write_atomic(path, json.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_is_saved_atomically() {
        let d = std::env::temp_dir().join(format!("larp-launcher-atomic-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let path = d.join("larp-launcher").join("launcher.json");
        let mut st = LauncherState { lang: Some("de".into()), ..Default::default() };
        save_state_to(&path, &st).unwrap();
        st.lang = Some("fr".into());
        save_state_to(&path, &st).unwrap();
        let back = LauncherState::parse(&std::fs::read_to_string(&path).unwrap());
        assert_eq!(back.lang.as_deref(), Some("fr"));
        assert!(!d.join("larp-launcher").join("launcher.json.tmp").exists());
        // a write that cannot finish keeps the old file whole
        let blocked = d.join("blocked.json");
        std::fs::create_dir_all(blocked.join("x")).unwrap();
        assert!(save_state_to(&blocked, &st).is_err());
        assert_eq!(LauncherState::parse(&std::fs::read_to_string(&path).unwrap()).lang.as_deref(), Some("fr"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn package_check_lists_each_part() {
        let d = std::env::temp_dir().join(format!("larp-launcher-pkg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("bin").join("dlss")).unwrap();
        // a file where a folder belongs does not count
        std::fs::write(d.join("bin").join("fsr"), "").unwrap();
        let ok = |items: &[PackageItem]| items.iter().map(|i| (i.item.clone(), i.ok)).collect::<Vec<_>>();
        assert_eq!(
            ok(&package_check(&d)),
            [
                ("bin\\larp.exe".to_string(), false),
                ("bin\\shader-replace".to_string(), false),
                ("bin\\dlss".to_string(), true),
                ("bin\\fsr".to_string(), false),
            ]
        );
        std::fs::write(d.join("bin").join("larp.exe"), "").unwrap();
        std::fs::create_dir_all(d.join("bin").join("shader-replace")).unwrap();
        std::fs::remove_file(d.join("bin").join("fsr")).unwrap();
        std::fs::create_dir_all(d.join("bin").join("fsr")).unwrap();
        assert!(package_check(&d).iter().all(|i| i.ok));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn build_src_reads_line() {
        let script = "# comment\n$src = 'C:\\Users\\example\\source\\larp-daily'\n$x = 1\n";
        assert_eq!(
            build_src(script).as_deref(),
            Some(r"C:\Users\example\source\larp-daily")
        );
    }

    #[test]
    fn build_src_reads_crlf() {
        let script = "$src = 'C:\\a b'\r\nfoo\r\n";
        assert_eq!(build_src(script).as_deref(), Some(r"C:\a b"));
    }

    #[test]
    fn build_src_none() {
        assert_eq!(build_src("# $src mentioned in comment\n$x = 1\n"), None);
        assert_eq!(build_src(""), None);
    }

    #[test]
    fn state_defaults_to_series_x() {
        assert_eq!(LauncherState::default().series, "x");
        let s: LauncherState = serde_json::from_str("{}").unwrap();
        assert_eq!(s.series, "x");
        assert_eq!(s.larp_dir, None);
        assert_eq!(s.lang, None);
        assert_eq!(s.lang(), "en");
    }

    #[test]
    fn state_lang_kept_if_supported() {
        let s = LauncherState::parse(r#"{"series":"s","lang":"fr"}"#);
        assert_eq!(s.lang.as_deref(), Some("fr"));
        assert_eq!(s.lang(), "fr");
        let s = LauncherState::parse(r#"{"series":"s","lang":"klingon"}"#);
        assert_eq!(s.lang, None);
        assert_eq!(s.series, "s");
        // a launcher.json written before languages existed
        let s = LauncherState::parse(r#"{"larp_dir":null,"series":"x"}"#);
        assert_eq!(s.lang, None);
    }

    #[test]
    fn state_invalid_series_becomes_x() {
        let s = LauncherState {
            larp_dir: None,
            series: "q".into(),
            lang: None,
            sources: BTreeMap::new(),
        }.normalized();
        assert_eq!(s.series, "x");
        let s = LauncherState {
            larp_dir: None,
            series: "".into(),
            lang: None,
            sources: BTreeMap::new(),
        }.normalized();
        assert_eq!(s.series, "x");
        let s = LauncherState {
            larp_dir: None,
            series: "s".into(),
            lang: None,
            sources: BTreeMap::new(),
        }.normalized();
        assert_eq!(s.series, "s");
    }

    #[test]
    fn state_roundtrip_json() {
        let st = LauncherState {
            larp_dir: Some(r"D:\x".into()),
            series: "s".into(),
            lang: Some("pt-BR".into()),
            sources: BTreeMap::new(),
        };
        let json = serde_json::to_string(&st).unwrap();
        let back: LauncherState = serde_json::from_str(&json).unwrap();
        assert_eq!(st, back);
    }

    #[test]
    fn state_migrates_from_exe_dir() {
        let root = std::env::temp_dir().join(format!("larp-launcher-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let exe_dir = root.join("exe");
        std::fs::create_dir_all(&exe_dir).unwrap();
        let old = exe_dir.join(STATE_FILE);
        let new = state_path_in(&root.join("appdata"));
        assert!(new.ends_with(r"larp-launcher\launcher.json"));
        // nothing to take over
        assert!(!migrate_state(&old, &new).unwrap());
        assert!(!new.exists());
        let v1 = r#"{"larp_dir":"D:\\larp","series":"s","lang":"fr"}"#;
        std::fs::write(&old, v1).unwrap();
        assert!(migrate_state(&old, &new).unwrap());
        assert_eq!(std::fs::read_to_string(&new).unwrap(), v1);
        let st = LauncherState::parse(&std::fs::read_to_string(&new).unwrap());
        assert_eq!((st.lang(), st.larp_dir.as_deref()), ("fr", Some(r"D:\larp")));
        assert!(old.exists(), "the old file stays");
        // once only: a later change beside the exe does not overwrite the new state
        std::fs::write(&old, "{}").unwrap();
        assert!(!migrate_state(&old, &new).unwrap());
        assert_eq!(std::fs::read_to_string(&new).unwrap(), v1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn larp_dir_needs_larp_exe() {
        let d = std::env::temp_dir().join(format!("larp-launcher-isdir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("bin")).unwrap();
        std::fs::write(d.join("bin").join("launch.ps1"), "").unwrap();
        assert!(!is_larp_dir(&d));
        std::fs::write(d.join("bin").join("larp.exe"), "").unwrap();
        assert!(is_larp_dir(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bad_source_entry_keeps_the_rest_of_the_state() {
        let st = LauncherState::parse(
            r#"{"larp_dir":"D:\\larp","series":"s","lang":"fr","sources":{
                "d:\\bad":{"mode":"foo"},"d:\\good":{"mode":"branch","branch":"dev"},"d:\\worse":7}}"#,
        );
        assert_eq!((st.series.as_str(), st.lang(), st.larp_dir.as_deref()), ("s", "fr", Some(r"D:\larp")));
        assert_eq!(st.sources.len(), 1);
        assert_eq!(st.sources[r"d:\good"].branch, "dev");
        let st = LauncherState::parse(r#"{"series":"s","sources":[1,2]}"#);
        assert_eq!((st.series.as_str(), st.sources.len()), ("s", 0));
    }

    #[test]
    fn parse_state_broken_gives_default() {
        assert_eq!(LauncherState::parse("not json"), LauncherState::default());
        assert_eq!(LauncherState::parse(""), LauncherState::default());
    }
}
