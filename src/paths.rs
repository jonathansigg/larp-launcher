use crate::i18n;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const STORE_PACKAGE: &str = "Claude_pzs8sxrjxfjjc";
const LARP_DIR_NAME: &str = "CNF-Larp-v1.2.3";
const STATE_FILE: &str = "launcher.json";

/// Default larp install dir: the Store-package (virtualized) location if it exists,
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

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct LauncherState {
    pub larp_dir: Option<String>,
    /// "x" or "s"
    pub series: String,
    /// UI language (one of `i18n::LANGS`); None until the UI has picked one.
    pub lang: Option<String>,
}

impl Default for LauncherState {
    fn default() -> Self {
        LauncherState { larp_dir: None, series: "x".into(), lang: None }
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

fn state_path() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(STATE_FILE))
}

/// Loads `launcher.json` next to the exe; default on a missing or broken file.
pub fn load_state() -> LauncherState {
    state_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| LauncherState::parse(t.trim_start_matches('\u{feff}')))
        .unwrap_or_default()
}

pub fn save_state(state: &LauncherState) -> std::io::Result<()> {
    let path = state_path().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, i18n::tr(state.lang(), "err.exe_path"))
    })?;
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path, json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_src_reads_line() {
        let script = "# comment\n$src = 'C:\\Users\\Jonat\\source\\larp-daily'\n$x = 1\n";
        assert_eq!(
            build_src(script).as_deref(),
            Some(r"C:\Users\Jonat\source\larp-daily")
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
        }.normalized();
        assert_eq!(s.series, "x");
        let s = LauncherState {
            larp_dir: None,
            series: "".into(),
            lang: None,
        }.normalized();
        assert_eq!(s.series, "x");
        let s = LauncherState {
            larp_dir: None,
            series: "s".into(),
            lang: None,
        }.normalized();
        assert_eq!(s.series, "s");
    }

    #[test]
    fn state_roundtrip_json() {
        let st = LauncherState {
            larp_dir: Some(r"D:\x".into()),
            series: "s".into(),
            lang: Some("pt-BR".into()),
        };
        let json = serde_json::to_string(&st).unwrap();
        let back: LauncherState = serde_json::from_str(&json).unwrap();
        assert_eq!(st, back);
    }

    #[test]
    fn parse_state_broken_gives_default() {
        assert_eq!(LauncherState::parse("not json"), LauncherState::default());
        assert_eq!(LauncherState::parse(""), LauncherState::default());
    }
}
