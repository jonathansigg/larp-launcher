//! Small helpers that many modules need and that need none of them: links, safe relative names, the
//! entries of a zip, terminal colours, the time.

use crate::i18n::trf;
use std::fs;
use std::io::{Read, Seek};
use std::path::Path;
use zip::ZipArchive;

/// Whether `p` is a symlink, junction or mount point: a reparse point whose tag is a name
/// surrogate, which is what `is_symlink` reports on Windows. Other reparse points (OneDrive
/// Files-On-Demand, dedup, containers) are ordinary folders here.
pub(crate) fn is_link(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// Whether a zip entry or manifest path is a plain relative path that stays inside the larp
/// folder and names the same file on every Windows file system: no `..`, no absolute path, no
/// drive letter or stream (`:`), no backslash, no empty part, no part ending in a dot or space,
/// no device name and no 8.3 alias (`NAME~1`), which could all point at a protected file.
pub(crate) fn safe_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') {
        return false;
    }
    if rel.chars().any(|c| c.is_control() || "\\:*?\"<>|".contains(c)) {
        return false;
    }
    rel.split('/').all(|part| {
        let lower = part.to_ascii_lowercase();
        // `NUL .txt` and `COM¹` are device names too
        let stem = lower.split('.').next().unwrap_or("").trim_end_matches(' ');
        let device = matches!(stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
            || ((stem.starts_with("com") || stem.starts_with("lpt"))
                && matches!(&stem[3..], "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"));
        // 8 characters at most before the dot: a save's folder is `<name>~<16 hex digits>`
        let short_alias = part.split('.').next().unwrap_or("").chars().count() <= 8
            && part.as_bytes().windows(2).any(|w| w[0] == b'~' && w[1].is_ascii_digit());
        !part.is_empty() && part != "." && part != ".." && !part.ends_with('.') && !part.ends_with(' ') && !device && !short_alias
    })
}

/// The zip's file entries as (index, name, size), checked: Err `err.zip_unsafe` for a symlink
/// or a path that is not `safe_rel`. Folder entries are checked and left out.
pub(crate) fn checked_files<R: Read + Seek>(lang: &str, archive: &mut ZipArchive<R>) -> Result<Vec<(usize, String, u64)>, String> {
    let mut files = Vec::new();
    for i in 0..archive.len() {
        let f = archive.by_index_raw(i).map_err(|e| trf(lang, "err.zip_invalid", &[("e", &e.to_string())]))?;
        let name = f.name().to_string();
        let symlink = f.is_symlink() || f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000);
        let is_dir = f.is_dir();
        let path = if is_dir { name.strip_suffix('/').unwrap_or(&name) } else { name.as_str() };
        if symlink || !safe_rel(path) {
            return Err(trf(lang, "err.zip_unsafe", &[("name", &name)]));
        }
        if !is_dir {
            files.push((i, name, f.size()));
        }
    }
    Ok(files)
}

/// `s` without ANSI escape sequences (larp's tracing lines are coloured: `ESC[2m` … `ESC[0m`).
pub fn strip_ansi(s: &str) -> String {
    if !s.contains('\u{1b}') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match it.peek() {
            // CSI: parameters up to a final byte in @..~
            Some('[') => {
                it.next();
                for n in it.by_ref() {
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            }
            // OSC: up to BEL or ESC \
            Some(']') => {
                it.next();
                while let Some(n) = it.next() {
                    if n == '\u{7}' {
                        break;
                    }
                    if n == '\u{1b}' {
                        it.next();
                        break;
                    }
                }
            }
            Some(_) => {
                it.next();
            }
            None => {}
        }
    }
    out
}

/// Seconds since 1970 (0 if the clock is before it). Every module takes the time from here, so that
/// the comparison tool (`compare`) can stop the clock.
pub fn unix_now() -> u64 {
    #[cfg(test)]
    if let Some(t) = crate::compare::stopped_clock() {
        return t;
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Local time as (year, month, day, hour, minute, second).
pub fn local_time() -> [u16; 6] {
    #[cfg(windows)]
    {
        #[cfg(test)]
        if crate::compare::stopped_clock().is_some() {
            return crate::compare::CLOCK_LOCAL;
        }
        // SAFETY: plain call without arguments.
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond]
    }
    #[cfg(not(windows))]
    {
        let t = unix_now() as libc::time_t;
        // SAFETY: `tm` is plain data that localtime_r fills; both pointers outlive the call.
        let tm = unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&t, &mut tm);
            tm
        };
        [tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec].map(|v| v as u16)
    }
}
