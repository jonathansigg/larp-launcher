//! The graphics runtimes beside larp (the System page's "Runtimes" card): NVIDIA's DLSS, AMD's
//! FidelityFX and Microsoft's Direct3D 12 runtime, which larp's own packages bring along, and
//! SDL3 and NVIDIA Streamline, which larp uses when they are there. Each file is compared with the sha256 of
//! the official one; a missing or different file can be fetched again from its maker.
//!
//! The launcher ships none of these files. The sums below were taken from the makers' own
//! downloads (2026-12-15) and are the ones larp v1.3.1 and v1.4-rc.1 carry. A new version needs a
//! new entry here: never "the newest", so that a changed download is refused.
//!
//! Only runtimes larp itself loads are listed (its `docs/setup-and-quickstart.md`,
//! `docs/controls-and-input.md`). Intel XeSS is loaded by OptiScaler, not by larp; the DLSS INT8
//! accelerator by neither.

use crate::common::is_link;
use crate::hardware::Vendor;
use crate::i18n::{tr, trf};
use crate::install::{self};
use crate::mods::{free_backup, sha256_file, write_err};
use crate::releases::Asset;
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// One file of a runtime.
pub struct File {
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    /// Its path below `From::Files`, or in the archive.
    path: &'static str,
}

/// Where a runtime's files are fetched.
enum From {
    /// Each file by itself, `<base>/<path>`.
    Files { base: &'static str },
    /// One zip with all of them.
    Archive { url: &'static str, size: u64, sha256: &'static str },
}

pub struct Runtime {
    pub id: &'static str,
    /// A product name: not translated.
    pub name: &'static str,
    pub version: &'static str,
    /// Below the larp folder, with `/`.
    pub dir: &'static str,
    /// larp's packages bring it; it can be repaired but not removed.
    pub included: bool,
    /// Only for NVIDIA cards.
    nvidia: bool,
    /// The project's page.
    pub page: &'static str,
    from: From,
    pub files: &'static [File],
}

const DLSS_BASE: &str = "https://raw.githubusercontent.com/NVIDIA/DLSS/9981c6350dc58c0ce21f024fd65e31e851c31689/lib/Windows_x86_64/rel";
const DLSS_PAGE: &str = "https://github.com/NVIDIA/DLSS";
const DLSSG: File = File {
    name: "nvngx_dlssg.dll",
    size: 7_506_544,
    sha256: "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7",
    path: "nvngx_dlssg.dll",
};

pub const RUNTIMES: &[Runtime] = &[
    Runtime {
        id: "d3d12",
        name: "Direct3D 12 Agility SDK",
        version: "1.620.2",
        dir: "bin/D3D12",
        included: true,
        nvidia: false,
        page: "https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2",
        from: From::Archive {
            url: "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg",
            size: 35_006_223,
            sha256: "70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc",
        },
        files: &[File {
            name: "D3D12Core.dll",
            size: 4_874_024,
            sha256: "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0",
            path: "build/native/bin/x64/D3D12Core.dll",
        }],
    },
    Runtime {
        id: "fsr",
        name: "AMD FidelityFX",
        version: "2.4.0",
        dir: "bin/fsr",
        included: true,
        nvidia: false,
        page: "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK",
        from: From::Files {
            base: "https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX/signedbin",
        },
        files: &[
            File {
                name: "amd_fidelityfx_loader_dx12.dll",
                size: 39_184,
                sha256: "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
                path: "amd_fidelityfx_loader_dx12.dll",
            },
            File {
                name: "amd_fidelityfx_upscaler_dx12.dll",
                size: 57_664_272,
                sha256: "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
                path: "amd_fidelityfx_upscaler_dx12.dll",
            },
            File {
                name: "amd_fidelityfx_framegeneration_dx12.dll",
                size: 29_679_376,
                sha256: "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
                path: "amd_fidelityfx_framegeneration_dx12.dll",
            },
        ],
    },
    Runtime {
        id: "dlss",
        name: "NVIDIA DLSS",
        version: "310.9.16",
        dir: "bin/dlss",
        included: true,
        nvidia: true,
        page: DLSS_PAGE,
        from: From::Files { base: DLSS_BASE },
        files: &[File {
            name: "nvngx_dlss.dll",
            size: 58_956_912,
            sha256: "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e",
            path: "nvngx_dlss.dll",
        }],
    },
    Runtime {
        id: "dlss-rr",
        name: "NVIDIA DLSS Ray Reconstruction",
        version: "310.9.16",
        dir: "bin/dlss",
        included: true,
        nvidia: true,
        page: DLSS_PAGE,
        from: From::Files { base: DLSS_BASE },
        files: &[File {
            name: "nvngx_dlssd.dll",
            size: 48_343_664,
            sha256: "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee",
            path: "nvngx_dlssd.dll",
        }],
    },
    Runtime {
        id: "dlss-fg",
        name: "NVIDIA DLSS Frame Generation",
        version: "310.9.16",
        dir: "bin/dlss",
        included: true,
        nvidia: true,
        page: DLSS_PAGE,
        from: From::Files { base: DLSS_BASE },
        files: &[DLSSG],
    },
    Runtime {
        id: "sdl3",
        name: "SDL3",
        version: "3.4.20",
        // beside larp.exe
        dir: "bin",
        included: false,
        nvidia: false,
        page: "https://github.com/libsdl-org/SDL",
        from: From::Archive {
            url: "https://github.com/libsdl-org/SDL/releases/download/release-3.4.20/SDL3-3.4.20-win32-x64.zip",
            size: 1_166_032,
            sha256: "368bed8b24e44ad9ea372990814f2343fcfb9e468abb7f8f4a3bc146c7304752",
        },
        files: &[File {
            name: "SDL3.dll",
            size: 2_848_768,
            sha256: "66844f10251cc1c10619ed5d8e4e3224f564900ee6d69ba87d63de782addae40",
            path: "SDL3.dll",
        }],
    },
    Runtime {
        id: "streamline",
        name: "NVIDIA Streamline",
        version: "2.14.16",
        dir: "bin/streamline",
        included: false,
        nvidia: true,
        page: "https://github.com/NVIDIA-RTX/Streamline",
        from: From::Archive {
            url: "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip",
            size: 276_016_170,
            sha256: "32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b",
        },
        files: &[
            File {
                name: "sl.interposer.dll",
                size: 652_928,
                sha256: "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf",
                path: "bin/x64/sl.interposer.dll",
            },
            File {
                name: "sl.common.dll",
                size: 843_904,
                sha256: "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75",
                path: "bin/x64/sl.common.dll",
            },
            File {
                name: "sl.dlss_g.dll",
                size: 637_056,
                sha256: "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f",
                path: "bin/x64/sl.dlss_g.dll",
            },
            File {
                name: "sl.reflex.dll",
                size: 388_736,
                sha256: "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122",
                path: "bin/x64/sl.reflex.dll",
            },
            File {
                name: "sl.pcl.dll",
                size: 360_064,
                sha256: "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770",
                path: "bin/x64/sl.pcl.dll",
            },
            File { path: "bin/x64/nvngx_dlssg.dll", ..DLSSG },
        ],
    },
];

pub fn find(id: &str) -> Option<&'static Runtime> {
    RUNTIMES.iter().find(|r| r.id == id)
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Every file is the official one.
    Verified,
    /// All files are there, at least one is another (an older or newer version, or damaged).
    Different,
    Missing,
}

/// A row of the card.
#[derive(Serialize, Debug, Clone)]
pub struct Status {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub dir: &'static str,
    pub state: State,
    pub missing: Vec<&'static str>,
    pub different: Vec<&'static str>,
    pub included: bool,
    /// Of use on this PC's graphics card without further tools.
    pub recommended: bool,
    /// Bytes an install downloads.
    pub download: u64,
    /// At least one official file of a runtime that is not larp's own is there.
    pub removable: bool,
}

/// A runtime's folder. Err `err.mod_dir` when a folder on the way is a link, as the launcher
/// writes only inside the larp folder.
fn folder(lang: &str, install: &Path, rt: &Runtime) -> Result<PathBuf, String> {
    let mut p = install.to_path_buf();
    for part in rt.dir.split('/') {
        p.push(part);
        if is_link(&p) {
            return Err(trf(lang, "err.mod_dir", &[("p", &p.display().to_string())]));
        }
    }
    Ok(p)
}

/// Whether `p` is the official `f`. The size is compared first, so most others need no hashing.
fn official(p: &Path, f: &File) -> bool {
    fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == f.size) && sha256_file(p).is_ok_and(|h| h.eq_ignore_ascii_case(f.sha256))
}

pub fn status(install: &Path, rt: &Runtime, vendor: Option<Vendor>) -> Status {
    let dir = install.join(rt.dir);
    let (mut missing, mut different) = (Vec::new(), Vec::new());
    for f in rt.files {
        let p = dir.join(f.name);
        if !p.is_file() {
            missing.push(f.name);
        } else if !official(&p, f) {
            different.push(f.name);
        }
    }
    let state = match (missing.is_empty(), different.is_empty()) {
        (true, true) => State::Verified,
        (true, false) => State::Different,
        _ => State::Missing,
    };
    let wanted = |name: &str| missing.contains(&name) || different.contains(&name);
    let download = match rt.from {
        From::Archive { size, .. } => size,
        From::Files { .. } => rt.files.iter().filter(|f| wanted(f.name)).map(|f| f.size).sum(),
    };
    Status {
        id: rt.id,
        name: rt.name,
        version: rt.version,
        dir: rt.dir,
        state,
        included: rt.included,
        // an unknown card counts as any
        recommended: rt.included && (!rt.nvidia || vendor.is_none_or(|v| v == Vendor::Nvidia)),
        download: if state == State::Verified { 0 } else { download },
        removable: !rt.included && missing.len() + different.len() < rt.files.len(),
        missing,
        different,
    }
}

pub fn list(install: &Path, vendor: Option<Vendor>) -> Vec<Status> {
    RUNTIMES.iter().map(|r| status(install, r, vendor)).collect()
}

/// What an install reports and asks on the way.
pub struct Hooks<'a> {
    pub line: &'a dyn Fn(&str),
    pub progress: &'a dyn Fn(u64, u64),
    pub cancel: &'a AtomicBool,
    /// Called once everything is downloaded and checked, before the first write: Err stops it
    /// (larp was started meanwhile). Cancelling has no effect after it.
    pub before_write: &'a dyn Fn() -> Result<(), String>,
}

/// Fetches the files of `rt` that are missing or different and puts them into `install`. Every
/// file is checked against its sha256 before anything is written. A different file is kept as
/// `<name>.bak` (larp loads only the plain name). `dl`: the download folder; its files are
/// removed again.
pub fn install(lang: &str, install: &Path, rt: &Runtime, dl: &Path, hooks: &Hooks) -> Result<(), String> {
    install_with(lang, install, rt, dl, hooks, &|host, asset, dest| {
        install::download_from(host, lang, asset, dest, hooks.progress, hooks.cancel)
    })
}

type Fetch<'a> = &'a dyn Fn(&str, &Asset, &Path) -> Result<(), String>;

fn install_with(lang: &str, install: &Path, rt: &Runtime, dl: &Path, hooks: &Hooks, fetch: Fetch) -> Result<(), String> {
    let dir = folder(lang, install, rt)?;
    let wanted: Vec<&File> = rt.files.iter().filter(|f| !official(&dir.join(f.name), f)).collect();
    if wanted.is_empty() {
        return Ok(());
    }
    // an own folder for this download, removed whatever happens
    let staging = dl.join(format!("runtime-{}", rt.id));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| write_err(lang, &staging, &e))?;
    let _tidy = Tidy(staging.clone());
    let get = |url: &str, name: &str, size: u64, sha256: &str| -> Result<PathBuf, String> {
        let host = crate::repo::https_host(url).unwrap_or_default();
        let dest = staging.join(format!("get-{name}"));
        (hooks.line)(&trf(lang, "msg.mod_download", &[("name", name)]));
        fetch(&host, &Asset { name: name.into(), url: url.into(), size, sha256: Some(sha256.into()) }, &dest)?;
        Ok(dest)
    };
    let mut ready: Vec<(&File, PathBuf)> = Vec::new();
    match &rt.from {
        From::Files { base } => {
            for f in &wanted {
                ready.push((f, get(&format!("{base}/{}", f.path), f.name, f.size, f.sha256)?));
            }
        }
        From::Archive { url, size, sha256 } => {
            let name = url.rsplit('/').next().unwrap_or(rt.id);
            let zip = get(url, name, *size, sha256)?;
            for f in &wanted {
                let out = staging.join(f.name);
                unpack(lang, &zip, f, &out)?;
                ready.push((f, out));
            }
        }
    }
    (hooks.before_write)()?;
    fs::create_dir_all(&dir).map_err(|e| write_err(lang, &dir, &e))?;
    // next to their targets first, so that only renames are left
    let news: Vec<PathBuf> = ready.iter().map(|(f, _)| dir.join(format!("{}.new", f.name))).collect();
    for ((f, from), new) in ready.iter().zip(&news) {
        let copied = fs::copy(from, new).map_err(|e| write_err(lang, new, &e)).and_then(|_| {
            if official(new, f) {
                Ok(())
            } else {
                Err(tr(lang, "err.checksum").to_string())
            }
        });
        if let Err(e) = copied {
            news.iter().for_each(|n| drop(fs::remove_file(n)));
            return Err(e);
        }
    }
    for ((f, _), new) in ready.iter().zip(&news) {
        if let Err(e) = put(lang, new, &dir.join(f.name), hooks.line) {
            news.iter().for_each(|n| drop(fs::remove_file(n)));
            return Err(e);
        }
    }
    Ok(())
}

/// Renames `new` over `target`; a file there is kept as `.bak` and comes back when that fails.
fn put(lang: &str, new: &Path, target: &Path, line: &dyn Fn(&str)) -> Result<(), String> {
    let mut kept = None;
    if fs::symlink_metadata(target).is_ok() {
        let bak = free_backup(target).ok_or_else(|| write_err(lang, target, &"99 .bak files"))?;
        fs::rename(target, &bak).map_err(|e| write_err(lang, target, &e))?;
        kept = Some(bak);
    }
    if let Err(e) = fs::rename(new, target) {
        if let Some(bak) = &kept {
            let _ = fs::rename(bak, target);
        }
        return Err(write_err(lang, target, &e));
    }
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if let Some(bak) = kept {
        line(&trf(lang, "msg.runtime_kept", &[("file", &name(target)), ("bak", &name(&bak))]));
    }
    line(&trf(lang, "msg.runtime_file", &[("file", &name(target))]));
    Ok(())
}

/// Takes `f` out of the checked archive `zip` into `out` and checks it.
fn unpack(lang: &str, zip: &Path, f: &File, out: &Path) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| trf(lang, "err.download", &[("e", &format!("{}: {e}", f.name))]);
    let file = fs::File::open(zip).map_err(|e| failed(&e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| failed(&e))?;
    let entry = archive.by_name(f.path).map_err(|e| failed(&e))?;
    let mut to = fs::File::create(out).map_err(|e| write_err(lang, out, &e))?;
    std::io::copy(&mut entry.take(f.size + 1), &mut to).map_err(|e| failed(&e))?;
    drop(to);
    install::verify_file(lang, out, f.size, Some(f.sha256))
}

/// Removes the files of an optional runtime that are the official ones, and its folder when it
/// is empty then. Returns the names of files that were changed and therefore kept.
pub fn remove(lang: &str, install: &Path, rt: &Runtime) -> Result<Vec<&'static str>, String> {
    let dir = folder(lang, install, rt)?;
    let mut kept = Vec::new();
    for f in rt.files {
        let p = dir.join(f.name);
        if official(&p, f) {
            fs::remove_file(&p).map_err(|e| write_err(lang, &p, &e))?;
        } else if p.exists() {
            kept.push(f.name);
        }
    }
    let _ = fs::remove_dir(&dir); // only succeeds when empty
    Ok(kept)
}

struct Tidy(PathBuf);

impl Drop for Tidy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
#[path = "runtimes_tests.rs"]
mod tests;
