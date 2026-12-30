//! The title's own values of its settings, as larp reports them once per run at the title's
//! first settings apply (one stdout line, which lands in `logs\play.log`):
//!
//! `settings       the title's own values: resolution=3840x2160, frame_rate=30, upscaler=off`
//!
//! The launcher keeps the last run's values per larp folder in launcher.json, so the settings
//! page can show what "default" means for the game's own fields.
use std::collections::BTreeMap;
use std::path::Path;

/// The text that marks the line (the prefix before it may be padded, colored or timestamped).
const MARKER: &str = "the title's own values:";
/// The same with a typographic apostrophe, in case a build prints one.
const MARKER_TYPO: &str = "the title\u{2019}s own values:";

/// `line` without ANSI escape sequences (CSI `ESC [ … final`, OSC `ESC ] … BEL/ESC \`, and
/// two-byte `ESC x`).
fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                // parameters and intermediates, then one final byte in @..~
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\u{7}' {
                        break;
                    }
                    if c == '\u{1b}' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The `key=value` pairs of one line, or None when it is not larp's title-values line.
fn parse_line(line: &str) -> Option<BTreeMap<String, String>> {
    let line = strip_ansi(line);
    let at = line.find(MARKER).map(|i| i + MARKER.len()).or_else(|| line.find(MARKER_TYPO).map(|i| i + MARKER_TYPO.len()))?;
    let mut map = BTreeMap::new();
    for pair in line[at..].split(',') {
        let Some((k, v)) = pair.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        if !k.is_empty() && !v.is_empty() {
            map.insert(k.to_string(), v.to_string());
        }
    }
    Some(map)
}

/// The title's own values from the last such line of a larp log; None when there is none.
pub fn parse_title_values(log: &str) -> Option<BTreeMap<String, String>> {
    #[cfg(feature = "blood")]
    if let Some(r) = crate::blood::titlevalues_parse(log) {
        return r;
    }
    log.lines().rev().find_map(parse_line)
}

/// `parse_title_values` of `<install>\logs\play.log` (None when it is missing or has no line).
pub fn from_play_log(install: &Path) -> Option<BTreeMap<String, String>> {
    #[cfg(feature = "blood")]
    if let Some(r) = crate::blood::titlevalues_from_play_log(install) {
        return r;
    }
    let bytes = std::fs::read(install.join("logs").join("play.log")).ok()?;
    parse_title_values(&String::from_utf8_lossy(&bytes))
}

/// The stored title values of the larp folder `install`, if any.
pub fn stored(st: &crate::paths::LauncherState, install: &Path) -> Option<BTreeMap<String, String>> {
    st.title_values.get(&crate::source::install_key(install)).cloned()
}

/// Stores the title values of `install` (replacing the older ones).
pub fn set_stored(st: &mut crate::paths::LauncherState, install: &Path, values: BTreeMap<String, String>) {
    st.title_values.insert(crate::source::install_key(install), values);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    const LINE: &str = "settings       the title's own values: resolution=3840x2160, frame_rate=30, upscaler=off, taa=1, sun_shadow_quality=high, hair_gpu_memory_budget=medium";

    fn example() -> BTreeMap<String, String> {
        map(&[
            ("resolution", "3840x2160"),
            ("frame_rate", "30"),
            ("upscaler", "off"),
            ("taa", "1"),
            ("sun_shadow_quality", "high"),
            ("hair_gpu_memory_budget", "medium"),
        ])
    }

    #[test]
    fn plain_line() {
        let log = format!("larp 1.3.0\r\nloading\r\n{LINE}\r\nrunning\r\n");
        assert_eq!(parse_title_values(&log), Some(example()));
    }

    #[test]
    fn ansi_colored_line() {
        let log = "\u{1b}[32msettings      \u{1b}[0m the title's own values: \u{1b}[1mresolution=3840x2160\u{1b}[0m, frame_rate=30, upscaler=off, taa=1, sun_shadow_quality=high, hair_gpu_memory_budget=medium\u{1b}[0m\n";
        assert_eq!(parse_title_values(log), Some(example()));
        // an OSC sequence (window title) does not get in the way either
        let osc = format!("\u{1b}]0;larp\u{7}{LINE}");
        assert_eq!(parse_title_values(&osc), Some(example()));
    }

    #[test]
    fn timestamped_line() {
        let log = format!("2026-12-09T10:11:12.345Z  INFO {LINE}\n[10:11:12] other\n");
        assert_eq!(parse_title_values(&log), Some(example()));
    }

    #[test]
    fn several_runs_take_the_last() {
        let log = format!("settings       the title's own values: resolution=1920x1080, upscaler=dlss\n{LINE}\nlater line\n");
        assert_eq!(parse_title_values(&log), Some(example()));
    }

    #[test]
    fn no_line_is_none() {
        assert_eq!(parse_title_values(""), None);
        assert_eq!(parse_title_values("settings       applied 3 keys\nthe title's own values\n"), None);
    }

    #[test]
    fn value_with_a_space() {
        let log = "settings       the title's own values: upscaler_mode=ultra performance, motion_blur_scale=0.5\r\n";
        assert_eq!(parse_title_values(log), Some(map(&[("upscaler_mode", "ultra performance"), ("motion_blur_scale", "0.5")])));
    }

    #[test]
    fn typographic_apostrophe_and_empty_pairs() {
        let log = "settings       the title\u{2019}s own values: gamma=1.0, , bad, x=\n";
        assert_eq!(parse_title_values(log), Some(map(&[("gamma", "1.0")])));
    }

    #[test]
    fn reads_play_log_of_a_folder() {
        let d = std::env::temp_dir().join(format!("larp-launcher-titlevals-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(from_play_log(&d), None);
        std::fs::create_dir_all(d.join("logs")).unwrap();
        // not UTF-8 elsewhere in the file: still read
        let mut bytes = b"\xff\xfe junk\r\n".to_vec();
        bytes.extend_from_slice(LINE.as_bytes());
        std::fs::write(d.join("logs").join("play.log"), bytes).unwrap();
        assert_eq!(from_play_log(&d), Some(example()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn launcher_json_round_trip() {
        let mut st = crate::paths::LauncherState::default();
        let a = Path::new(r"C:\larp");
        let b = Path::new(r"D:\other larp");
        set_stored(&mut st, a, example());
        set_stored(&mut st, b, map(&[("taa", "0")]));
        let json = serde_json::to_string_pretty(&st).unwrap();
        let back: crate::paths::LauncherState = serde_json::from_str(&json).unwrap();
        assert_eq!(stored(&back, a), Some(example()));
        assert_eq!(stored(&back, b), Some(map(&[("taa", "0")])));
        // a new run replaces the older values
        let mut back = back;
        set_stored(&mut back, a, map(&[("upscaler", "dlss")]));
        assert_eq!(stored(&back, a), Some(map(&[("upscaler", "dlss")])));
        // nothing stored: the key is left out, and an old file without it loads
        let plain = serde_json::to_string(&crate::paths::LauncherState::default()).unwrap();
        assert!(!plain.contains("title_values"), "{plain}");
        let old: crate::paths::LauncherState = serde_json::from_str(r#"{"larp_dir":"C:\\larp","series":"x"}"#).unwrap();
        assert_eq!(stored(&old, a), None);
        // a broken entry costs only that folder's values
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let key_b = crate::source::install_key(b);
        v["title_values"][&key_b] = serde_json::json!("nonsense");
        let back: crate::paths::LauncherState = serde_json::from_value(v).unwrap();
        assert_eq!(stored(&back, a), Some(example()));
        assert_eq!(stored(&back, b), None);
    }
}
