//! The Proton larp-more-better starts with (Linux). Apart from `linux`, which `gamedir` needs and
//! which therefore must not ask it for the Steam libraries.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The Proton larp-more-better starts with.
#[derive(Debug, PartialEq)]
pub struct LmbProton {
    /// Its PROTONPATH; None: umu-launcher's own.
    pub path: Option<OsString>,
    /// Known not to do: older than `LMB_GE_MINIMUM`, or umu-launcher's own.
    pub unfit: bool,
}

/// The one in the launcher's environment, else the one larp runs with (`linux.env`, else what
/// run.sh takes by itself), and instead of an unfit one the newest installed GE-Proton that does.
pub fn lmb_proton() -> LmbProton {
    let own = std::env::var_os("PROTONPATH").filter(|v| !v.is_empty());
    let nvidia = Path::new("/proc/driver/nvidia/version").exists();
    let roots = crate::linux::home().map(|h| steam_roots(&h)).unwrap_or_default();
    choose_lmb_proton(own, crate::linux::config_value("PROTONPATH").map(Into::into), &roots, nvidia)
}

fn choose_lmb_proton(own: Option<OsString>, larps: Option<OsString>, roots: &[PathBuf], nvidia: bool) -> LmbProton {
    let is_unfit = |p: &Option<OsString>| p.as_ref().is_none_or(|p| unfit_for_lmb(Path::new(p)));
    let set = own.is_some();
    let mut path = own.or(larps).or_else(|| default_proton(roots, nvidia).map(Into::into));
    if !set && is_unfit(&path) {
        path = newest_ge(roots, LMB_GE_MINIMUM).map(Into::into).or(path);
    }
    LmbProton { unfit: is_unfit(&path), path }
}

/// umu also takes a name such as `GE-Proton11-19`, so `proton` need not be a folder. Of others
/// (Valve's, `GE-Proton` for the newest) nothing is known against them.
fn unfit_for_lmb(proton: &Path) -> bool {
    let name = proton.file_name().unwrap_or_default().to_string_lossy();
    name.starts_with("UMU-") || ge_version(&name).is_some_and(|v| v < LMB_GE_MINIMUM)
}

fn steam_roots(home: &Path) -> Vec<PathBuf> {
    [".local/share/Steam", ".steam/root", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"]
        .iter()
        .map(|r| home.join(r))
        .collect()
}

fn usable_proton(p: &Path) -> bool {
    p.join("proton").is_file()
}

/// The newest installed GE-Proton from `minimum` on.
fn newest_ge(roots: &[PathBuf], minimum: (u32, u32)) -> Option<PathBuf> {
    let tools = roots.iter().filter_map(|r| std::fs::read_dir(r.join("compatibilitytools.d")).ok()).flatten().flatten();
    let versions = tools.filter_map(|e| Some((ge_version(&e.file_name().to_string_lossy())?, e.path())));
    versions.filter(|(v, p)| *v >= minimum && *v != GE_WITHDRAWN && usable_proton(p)).max().map(|(_, p)| p)
}

/// run.sh's choice without a PROTONPATH, as larp's release notes describe it (v1.2.3-linux.1):
/// Proton Experimental on NVIDIA; elsewhere the newest GE-Proton that brings FSR 4, if there is
/// one. The other of the two when the first is not installed.
fn default_proton(roots: &[PathBuf], nvidia: bool) -> Option<PathBuf> {
    let libraries = || crate::gamedir::steam_libraries(roots);
    let experimental = || libraries().iter().map(|l| l.join("steamapps/common/Proton - Experimental")).find(|p| usable_proton(p));
    let ge = || newest_ge(roots, GE_MINIMUM);
    if nvidia {
        experimental().or_else(ge)
    } else {
        ge().or_else(experimental)
    }
}

/// The oldest GE-Proton our installation guide names for larp.
const GE_MINIMUM: (u32, u32) = (11, 16);
/// The oldest one larp-more-better is known to run with: on an NVIDIA PC it crashed after some
/// seconds with 11-17 and with umu-launcher's own 11.0-2e, and ran with 11-19.
const LMB_GE_MINIMUM: (u32, u32) = (11, 19);
/// Withdrawn by its author.
const GE_WITHDRAWN: (u32, u32) = (11, 18);

/// `GE-Proton11-19` or `GE-Proton11-19-x86_64`: (11, 19).
fn ge_version(folder: &str) -> Option<(u32, u32)> {
    let mut parts = folder.strip_prefix("GE-Proton")?.split('-');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

#[cfg(test)]
#[path = "lmb_proton_tests.rs"]
mod tests;
