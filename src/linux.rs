//! What the launcher does differently on Linux, in one place.
//!
//! larp itself is a Windows program there too: its release brings `linux/run.sh`, which starts
//! `larp.exe` inside Proton (umu-launcher) and knows the GPU, DLSS/FSR and prefix setup. The
//! launcher starts that script instead of rebuilding it, so it follows larp's own fixes.
//! run.sh refuses a data or cache folder inside the larp folder, so both live where it puts them
//! (`data_root`, `cache_root`), shared by every larp folder on this PC.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[cfg(test)]
pub(crate) mod hooks {
    thread_local! {
        /// The data root of this test, never the PC's own.
        pub static DATA_ROOT: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn home() -> Option<PathBuf> {
    env_path("HOME")
}

fn xdg(var: &str, below_home: &str) -> Option<PathBuf> {
    // the XDG rules: a relative value counts as unset
    env_path(var).filter(|p| p.is_absolute()).or_else(|| home().map(|h| h.join(below_home)))
}

pub fn config_home() -> Option<PathBuf> {
    xdg("XDG_CONFIG_HOME", ".config")
}

pub fn data_home() -> Option<PathBuf> {
    xdg("XDG_DATA_HOME", ".local/share")
}

pub fn cache_home() -> Option<PathBuf> {
    xdg("XDG_CACHE_HOME", ".cache")
}

// ---------------------------------------------------------------- larp's folders

/// The value of `name` in larp's `linux.env` (shell assignments): the last one wins; quotes and
/// `$HOME` are resolved, any other expansion makes it unknown (None).
pub fn env_file_value(text: &str, name: &str, home: &str) -> Option<String> {
    text.lines()
        .rev()
        .find_map(|l| {
            let l = l.trim();
            let l = l.strip_prefix("export ").unwrap_or(l).trim_start();
            let v = l.strip_prefix(name)?.strip_prefix('=')?.trim();
            let (v, literal) = match v.chars().next() {
                Some(q @ ('"' | '\'')) => (v[1..].split(q).next().unwrap_or(""), q == '\''),
                _ => (v.split_whitespace().next().unwrap_or(""), false),
            };
            Some(if literal {
                v.to_string()
            } else {
                let v = v.replace("${HOME}", home).replace("$HOME", home);
                v.strip_prefix("~/").map_or(v.clone(), |r| format!("{home}/{r}"))
            })
        })
        .filter(|v| !v.is_empty() && !v.contains(['$', '`']))
}

fn larp_setting(name: &str) -> Option<PathBuf> {
    if let Some(v) = env_path(name) {
        return Some(v);
    }
    config_value(name).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// The value of `name` in larp's `linux.env` on this PC.
fn config_value(name: &str) -> Option<String> {
    let file = env_path("LARP_LINUX_CONFIG").or_else(|| Some(config_home()?.join("larp").join("linux.env")))?;
    let text = std::fs::read_to_string(file).ok()?;
    env_file_value(&text, name, &home()?.to_string_lossy())
}

// ---------------------------------------------------------------- larp's Proton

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
    let roots = home().map(|h| steam_roots(&h)).unwrap_or_default();
    choose_lmb_proton(own, config_value("PROTONPATH").map(Into::into), &roots, nvidia)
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

/// run.sh's LARP_LINUX_DATA: the Proton prefix, the DLSS links and `data/` with the saves.
pub fn data_root() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(d) = hooks::DATA_ROOT.with(|c| c.borrow().clone()) {
        return Some(d);
    }
    larp_setting("LARP_LINUX_DATA").or_else(|| larp_setting("LARP_HOME")).or_else(|| data_home().map(|d| d.join("larp")))
}

/// run.sh's LARP_LINUX_CACHE: the shader and pipeline cache.
pub fn cache_root() -> Option<PathBuf> {
    larp_setting("LARP_LINUX_CACHE")
        .or_else(|| larp_setting("LARP_HOME").map(|h| h.join("cache")))
        .or_else(|| cache_home().map(|d| d.join("larp")))
}

/// larp's start script in the larp folder `install`.
pub fn run_script(install: &Path) -> PathBuf {
    install.join("linux").join("run.sh")
}

/// Whether the Proton prefix still has to be made (run.sh's own test).
pub fn needs_setup(data_root: &Path) -> bool {
    !data_root.join("pfx").join("pfx").join("system.reg").is_file()
}

/// Makes larp's scripts executable: the zip brings them without the bit.
pub fn make_scripts_executable(install: &Path) {
    use std::os::unix::fs::PermissionsExt;
    for e in std::fs::read_dir(install.join("linux")).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_type().is_ok_and(|t| t.is_file()) && p.extension().is_some_and(|x| x == "sh") {
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
        }
    }
}

/// The settings run.sh sets its own default for when the variable is not there, and which then
/// win over settings.ini: (key in settings.ini's `[picture]`, variable).
const RUN_SH_DEFAULTS: [(&str, &str); 6] = [
    ("frame_rate", "LARP_FRAME_RATE"),
    ("upscaler", "LARP_UPSCALER"),
    ("upscaler_mode", "LARP_UPSCALER_SCALE"),
    ("frame_generation", "LARP_FRAME_GENERATION"),
    ("frame_generator", "LARP_FRAME_GENERATOR"),
    ("reflex", "LARP_REFLEX"),
];

/// The variables that keep what the user chose in settings.ini (`text`) from being overruled by
/// run.sh's defaults. A value left at `default` stays run.sh's.
pub fn chosen_settings(text: &str) -> Vec<(String, String)> {
    let all = crate::ini::parse(text);
    RUN_SH_DEFAULTS
        .iter()
        .filter_map(|(key, var)| {
            let v = all.iter().find(|s| s.section == "picture" && s.key == *key)?.value.trim();
            (!v.is_empty() && v != "default").then(|| (var.to_string(), v.to_string()))
        })
        .collect()
}

/// Proton's switch to show the game through Wayland instead of X11. Only there Windows programs
/// are told that a screen is in HDR mode; through X11 larp sees SDR and falls back to it.
pub const PROTON_WAYLAND: &str = "PROTON_ENABLE_WAYLAND";

/// Whether HDR is on in settings.ini (`text`): larp's F10 menu sets it there.
pub fn hdr_chosen(text: &str) -> bool {
    crate::ini::parse(text).iter().any(|s| s.section == "picture" && s.key == "hdr" && s.value.trim() == "on")
}

/// Whether `PROTON_WAYLAND` gives HDR here: a Wayland desktop whose main screen is in HDR mode
/// (only KDE tells). What the user has set themself stays.
pub fn wayland_for_hdr() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        && std::env::var_os(PROTON_WAYLAND).is_none()
        && output_of("kscreen-doctor", &["-j"]).and_then(|j| parse_kscreen(&j)).is_some_and(|m| m.hdr_on)
}

/// System libraries a mod beside larp.exe stands in for (VISE: xinput1_4).
const PROXY_DLLS: [&str; 8] = ["xinput1_4", "xinput1_3", "xinput9_1_0", "winmm", "version", "dinput8", "dsound", "winhttp"];

/// WINEDLLOVERRIDES for the mods beside larp.exe in `bin`, added to what the user has set
/// (`own`): Wine loads its own library of that name unless told to. None: nothing to tell.
pub fn dll_overrides(bin: &Path, own: Option<&str>) -> Option<String> {
    let mut names: Vec<String> = std::fs::read_dir(bin)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().to_ascii_lowercase().strip_suffix(".dll").map(str::to_string))
        .filter(|n| PROXY_DLLS.contains(&n.as_str()))
        .collect();
    if names.is_empty() {
        return None;
    }
    names.sort();
    let mods = format!("{}=n,b", names.join(","));
    // the last one counts in Wine: the user's own
    Some(match own.map(str::trim).filter(|o| !o.is_empty()) {
        Some(o) => format!("{mods};{o}"),
        None => mods,
    })
}

/// Whether the LARP_ variable `name` of the launcher's own environment is passed on to run.sh:
/// where larp's Linux folders are, not what the game starts with.
pub fn keep_env(name: &str) -> bool {
    name.starts_with("LARP_LINUX_") || name == "LARP_HOME"
}

// ---------------------------------------------------------------- larp's process

/// Whether a process with this command line (`/proc/<pid>/cmdline`, NUL-separated) is larp in
/// Wine, or its run.sh on the way there. Wine shows a Windows program with its Windows path.
pub fn is_larp_cmdline(cmdline: &[u8], images: &[&str]) -> bool {
    let args: Vec<String> = cmdline.split(|b| *b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
    let base = |a: &str| a.rsplit(['/', '\\']).next().unwrap_or("").to_string();
    let Some(first) = args.first() else { return false };
    let first = base(first);
    if images.iter().any(|i| first.eq_ignore_ascii_case(i)) {
        return true;
    }
    first == "bash" && args.get(1).is_some_and(|a| a.ends_with("/linux/run.sh"))
}

/// The processes of larp and its run.sh, with whether it is larp itself.
fn larp_processes(images: &[&str]) -> std::io::Result<Vec<(i32, bool)>> {
    let mut found = Vec::new();
    for e in std::fs::read_dir("/proc")?.flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() else { continue };
        // a process that just ended has no cmdline any more
        let Ok(c) = std::fs::read(e.path().join("cmdline")) else { continue };
        if is_larp_cmdline(&c, images) {
            found.push((pid, !c.starts_with(b"bash") && !c.starts_with(b"/usr/bin/bash") && !c.starts_with(b"/bin/bash")));
        }
    }
    Ok(found)
}

/// Whether larp runs; Err when /proc cannot be read.
pub fn larp_running(images: &[&str]) -> std::io::Result<bool> {
    Ok(!larp_processes(images)?.is_empty())
}

/// `/proc/<pid>/status`: the parent, and whether the main thread has ended while others still
/// run. Such a process is "defunct" and has no command line any more.
fn parent_and_hung(status: &str) -> Option<(i32, bool)> {
    let field = |name: &str| status.lines().find_map(|l| l.strip_prefix(name)).map(str::trim);
    let threads: u32 = field("Threads:")?.parse().ok()?;
    Some((field("PPid:")?.parse().ok()?, field("State:")?.starts_with('Z') && threads > 1))
}

/// The processes below `root` whose main thread has ended while others still run.
fn hung_below(root: i32) -> Vec<i32> {
    let all: std::collections::HashMap<i32, (i32, bool)> = std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let pid = e.file_name().to_string_lossy().parse().ok()?;
            Some((pid, parent_and_hung(&std::fs::read_to_string(e.path().join("status")).ok()?)?))
        })
        .collect();
    let below = |mut pid: i32| {
        // bounded: the list is no snapshot, so it could hold a circle
        for _ in 0..64 {
            match all.get(&pid) {
                Some((parent, _)) if *parent == root => return true,
                Some((parent, _)) => pid = *parent,
                None => return false,
            }
        }
        false
    };
    all.iter().filter(|(pid, (_, hung))| *hung && below(**pid)).map(|(pid, _)| *pid).collect()
}

/// Ends larp.exe itself, which `run` (its run.sh) started; run.sh then sees it gone and ends as
/// after a game. Also finds a larp that hangs while ending. False when there is none.
pub fn kill_larp(run: u32, images: &[&str]) -> bool {
    let all = larp_processes(images).unwrap_or_default();
    let mut larp: Vec<i32> = all.into_iter().filter(|(_, itself)| *itself).map(|(pid, _)| pid).collect();
    larp.extend(i32::try_from(run).map(hung_below).unwrap_or_default());
    for pid in &larp {
        // SAFETY: plain system call; a process that is gone only gives an error.
        unsafe { libc::kill(*pid, libc::SIGKILL) };
    }
    !larp.is_empty()
}

/// Runs run.sh on a screen nobody sees (the shader preparation).
pub const HIDDEN_RUN: &str = include_str!("hidden_run.sh");

/// Whether `HIDDEN_RUN` can work here: KWin (KDE Plasma) with its X server.
pub fn can_hide() -> bool {
    ["kwin_wayland", "Xwayland", "dbus-run-session"].iter().all(|n| on_path(n))
}

fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
}

/// Kills the process group `pid` leads (a command started with `process_group(0)`).
pub fn kill_group(pid: u32) {
    if let Ok(pid) = i32::try_from(pid) {
        // SAFETY: plain system call; a group that is gone only gives an error.
        unsafe { libc::kill(-pid, libc::SIGKILL) };
    }
}

// ---------------------------------------------------------------- system facts

/// Local time as (year, month, day, hour, minute, second).
pub fn local_time() -> [u16; 6] {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let t = now as libc::time_t;
    // SAFETY: `tm` is plain data that localtime_r fills; both pointers outlive the call.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    };
    [tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec].map(|v| v as u16)
}

/// The free bytes for this user on the file system of `dir`.
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    // SAFETY: `c` is NUL-terminated, `s` a valid out pointer; both outlive the call.
    let s = unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut s) != 0 {
            return None;
        }
        s
    };
    Some((s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

/// The file system `p` lies on.
pub fn volume_of(p: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    p.ancestors().find_map(|a| std::fs::metadata(a).ok()).map(|m| m.dev().to_string())
}

/// The computer's name.
pub fn host_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().to_string()
}

/// A folder of `user-dirs.dirs` (`DOCUMENTS`, `PICTURES`, ...), else `fallback` in the home.
pub fn user_dir(name: &str, fallback: &str) -> Option<PathBuf> {
    let home = home()?;
    let text = config_home().and_then(|c| std::fs::read_to_string(c.join("user-dirs.dirs")).ok()).unwrap_or_default();
    Some(
        env_file_value(&text, &format!("XDG_{name}_DIR"), &home.to_string_lossy())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(fallback)),
    )
}

/// `cmd`'s output, None when it is missing, fails or takes longer than 5 seconds.
fn output_of(cmd: &str, args: &[&str]) -> Option<String> {
    use std::process::{Command, Stdio};
    let mut child = Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut pipe = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut pipe, &mut s);
        let _ = tx.send(s);
    });
    let out = rx.recv_timeout(std::time::Duration::from_secs(5));
    if out.is_err() {
        let _ = child.kill();
    }
    let ok = child.wait().is_ok_and(|s| s.success());
    out.ok().filter(|_| ok)
}

// ---------------------------------------------------------------- the keyring

/// How long a keyring call may take: the desktop may ask the user to unlock it.
const KEYRING_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// Runs libsecret's `secret-tool`, with `input` on its stdin: the desktop's keyring (KWallet,
/// GNOME Keyring) through the Secret Service. A secret goes through the pipes only, never into
/// the arguments, which every process can read. Err: what went wrong, without the output.
fn secret_tool(tool: &str, args: &[&str], input: Option<&str>) -> Result<String, String> {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let mut child = Command::new(tool)
        .args(args)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("secret-tool (libsecret): {e}"))?;
    if let (Some(text), Some(mut pipe)) = (input, child.stdin.take()) {
        // a failed write shows in the exit status
        let _ = pipe.write_all(text.as_bytes());
    }
    let read = |p: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(mut p) = p {
                let _ = p.read_to_end(&mut s);
            }
            String::from_utf8_lossy(&s).trim().to_string()
        })
    };
    let out = read(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = read(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let end = std::time::Instant::now() + KEYRING_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(10)),
            r => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(r.err().map_or("secret-tool: timeout".to_string(), |e| e.to_string()));
            }
        }
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    match status.success() {
        true => Ok(out),
        false if err.is_empty() => Err(format!("secret-tool: {status}")),
        false => Err(err),
    }
}

/// The secret kept under `name`, None when there is none or the keyring stays locked.
pub fn secret_read(tool: &str, name: &str) -> Option<String> {
    secret_tool(tool, &["lookup", "application", name], None).ok().filter(|s| !s.is_empty())
}

pub fn secret_write(tool: &str, name: &str, secret: &str) -> Result<(), String> {
    secret_tool(tool, &["store", "--label", "larp Launcher", "application", name], Some(secret)).map(|_| ())
}

pub fn secret_delete(tool: &str, name: &str) {
    let _ = secret_tool(tool, &["clear", "application", name], None);
}

/// A graphics card.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gpu {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub vram_bytes: u64,
    pub driver: String,
}

/// `nvidia-smi --query-gpu=name,memory.total,driver_version,pci.device_id` in CSV without units:
/// `NVIDIA GeForce RTX 5080, 16303, 620.85.02, 0x2C0210DE`.
pub fn parse_nvidia_smi(out: &str) -> Vec<Gpu> {
    out.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            let [name, mib, driver, id] = f.as_slice() else { return None };
            let mib: u64 = mib.parse().ok()?;
            let id = u32::from_str_radix(id.trim_start_matches("0x"), 16).unwrap_or(0);
            Some(Gpu {
                name: name.to_string(),
                vendor_id: 0x10DE,
                device_id: id >> 16,
                vram_bytes: mib * 1024 * 1024,
                driver: driver.to_string(),
            })
        })
        .collect()
}

/// The device name in `lspci -mm` output: its third quoted field, the part in [brackets] when
/// there is one (`"Navi 48 [Radeon RX 9070/9070 XT]"`).
pub fn parse_lspci_name(out: &str) -> Option<String> {
    let device = out.lines().next()?.split('"').nth(5)?;
    let name = device.rsplit_once('[').and_then(|(_, r)| r.strip_suffix(']')).unwrap_or(device).trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The cards the kernel lists (AMD and Intel; NVIDIA's driver gives no memory size there).
fn sysfs_gpus() -> Vec<Gpu> {
    let hex = |p: PathBuf| {
        let s = std::fs::read_to_string(p).ok()?;
        u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()
    };
    let mut out = Vec::new();
    for e in std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(n) = name.strip_prefix("card") else { continue };
        if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let dev = e.path().join("device");
        let (Some(vendor_id), Some(device_id)) = (hex(dev.join("vendor")), hex(dev.join("device"))) else { continue };
        if vendor_id == 0x10DE {
            continue;
        }
        let vram = std::fs::read_to_string(dev.join("mem_info_vram_total")).ok().and_then(|s| s.trim().parse().ok());
        let slot = std::fs::canonicalize(&dev).ok().and_then(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()));
        let label = match vendor_id {
            0x1002 => "AMD",
            0x8086 => "Intel",
            _ => "GPU",
        };
        let name = slot
            .and_then(|s| output_of("lspci", &["-mm", "-s", &s]))
            .and_then(|o| parse_lspci_name(&o))
            .map_or(label.to_string(), |n| if n.starts_with(label) { n } else { format!("{label} {n}") });
        out.push(Gpu { name, vendor_id, device_id, vram_bytes: vram.unwrap_or(0), driver: String::new() });
    }
    out
}

/// The card with the most memory.
pub fn main_gpu() -> Option<Gpu> {
    let query = ["--query-gpu=name,memory.total,driver_version,pci.device_id", "--format=csv,noheader,nounits"];
    let mut all = output_of("nvidia-smi", &query).map(|o| parse_nvidia_smi(&o)).unwrap_or_default();
    all.extend(sysfs_gpus());
    all.into_iter().fold(None, |best: Option<Gpu>, g| match best {
        Some(b) if b.vram_bytes >= g.vram_bytes => Some(b),
        _ => Some(g),
    })
}

/// The primary monitor in KDE's `kscreen-doctor -j`.
pub fn parse_kscreen(json: &str) -> Option<crate::hardware::Monitor> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let out = v["outputs"]
        .as_array()?
        .iter()
        .filter(|o| o["enabled"] == true && o["connected"] == true)
        // 1 is the first; 0 is none
        .min_by_key(|o| o["priority"].as_u64().filter(|p| *p > 0).unwrap_or(u64::MAX))?;
    let mode = out["modes"].as_array()?.iter().find(|m| m["id"] == out["currentModeId"])?;
    Some(crate::hardware::Monitor {
        width: mode["size"]["width"].as_u64()? as u32,
        height: mode["size"]["height"].as_u64()? as u32,
        refresh_hz: mode["refreshRate"].as_f64()?.round() as u32,
        hdr_on: out["hdr"] == true,
    })
}

/// The preferred mode of the first connected monitor; its refresh rate is not known there (0).
fn sysfs_monitor() -> Option<crate::hardware::Monitor> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir("/sys/class/drm").ok()?.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.iter().find_map(|d| {
        let status = std::fs::read_to_string(d.join("status")).ok()?;
        if status.trim() != "connected" {
            return None;
        }
        let modes = std::fs::read_to_string(d.join("modes")).ok()?;
        let (w, h) = modes.lines().next()?.split_once('x')?;
        Some(crate::hardware::Monitor { width: w.parse().ok()?, height: h.parse().ok()?, refresh_hz: 0, hdr_on: false })
    })
}

/// `KEY="value"` or `KEY: value kB` of a system file.
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(key)).map(|v| v.trim_start_matches(['=', ':']).trim().trim_matches('"'))
}

pub fn fill_hardware(hw: &mut crate::hardware::Hardware) {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    if let Some(g) = main_gpu() {
        hw.vendor = crate::hardware::Vendor::from_id(g.vendor_id);
        hw.vram_gib = g.vram_bytes as f64 / GIB;
        hw.gpu_name = g.name;
    }
    if let Some(kb) = field(&read("/proc/meminfo"), "MemTotal").and_then(|v| v.split_whitespace().next()?.parse::<f64>().ok()) {
        hw.ram_gib = kb * 1024.0 / GIB;
    }
    let os = read("/etc/os-release");
    let name = field(&os, "PRETTY_NAME").unwrap_or("Linux");
    let kernel = read("/proc/sys/kernel/osrelease");
    hw.windows = format!("{name} (Linux {})", kernel.trim());
    hw.monitor = output_of("kscreen-doctor", &["-j"]).and_then(|j| parse_kscreen(&j)).or_else(sysfs_monitor);
}

pub fn cpu_name() -> Option<String> {
    let text = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("model name"))?;
    line.split_once(':').map(|(_, v)| v.trim().to_string())
}

// ---------------------------------------------------------------- controllers

/// The kernel's BTN_GAMEPAD (the south button): every gamepad has it, a joystick has not.
const BTN_GAMEPAD: usize = 0x130;

/// Whether `bits` (a `B: KEY=` line: 64-bit hex words, the highest first) has `key`.
fn has_key(bits: &str, key: usize) -> bool {
    let word = bits.split_whitespace().rev().nth(key / 64).and_then(|w| u64::from_str_radix(w, 16).ok());
    word.is_some_and(|w| w >> (key % 64) & 1 == 1)
}

/// The gamepads in `/proc/bus/input/devices`.
pub fn parse_input_devices(text: &str) -> Vec<crate::gamepads::Gamepad> {
    use crate::gamepads::{classify, Connection, Gamepad, Kind};
    let mut out = Vec::new();
    for block in text.split("\n\n") {
        let line = |p: &str| block.lines().find_map(|l| l.strip_prefix(p)).unwrap_or("");
        let (id, name, handlers) = (line("I: "), line("N: Name=").trim_matches('"'), line("H: Handlers="));
        let joystick = handlers.split_whitespace().any(|h| h.strip_prefix("js").is_some_and(|n| n.parse::<u32>().is_ok()));
        // A keyboard's receiver may have a joystick of its own: it has no gamepad buttons. The
        // handlers do not tell: an Xbox pad's Share button makes it a "kbd" over Bluetooth.
        // A DualSense's motion sensors and touchpad are devices of their own.
        if !joystick
            || !has_key(line("B: KEY="), BTN_GAMEPAD)
            || name.ends_with("Motion Sensors")
            || name.ends_with("Touchpad")
            || name.contains("Keyboard")
        {
            continue;
        }
        let hex = |k: &str| id.split_whitespace().find_map(|f| f.strip_prefix(k)).and_then(|v| u16::from_str_radix(v, 16).ok());
        let (Some(vid), Some(pid)) = (hex("Vendor="), hex("Product=")) else { continue };
        let (kind, name) = match classify(vid, pid, Some((1, 5))) {
            Some((Kind::Generic, _)) if !name.is_empty() => (Kind::Generic, name.to_string()),
            Some((kind, n)) => (kind, n.to_string()),
            // Microsoft's: XInput's part on Windows
            None => (Kind::Xbox, name.to_string()),
        };
        let connection = match hex("Bus=") {
            Some(0x0003) => Some(Connection::Usb),
            Some(0x0005) => Some(Connection::Bluetooth),
            _ => None,
        };
        out.push(Gamepad { kind, name, connection, battery: None });
    }
    out
}

pub fn gamepads() -> Vec<crate::gamepads::Gamepad> {
    parse_input_devices(&std::fs::read_to_string("/proc/bus/input/devices").unwrap_or_default())
}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
