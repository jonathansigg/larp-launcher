//! The Resizable BAR check of the System page: whether ReBAR is on (NVIDIA: nvidia-smi's BAR1
//! size; others: D3D12's GPU upload heaps), the mainboard and firmware from the registry, and a
//! pure `assess` that says whether it can be turned on and how (the BIOS menu path of the board
//! maker). Everything is read locally and read-only: no admin, no network, nothing is sent.
//! The UI texts are `rebar.*` keys of ui/i18n.js.

use crate::hardware::Vendor;
use serde::Serialize;

/// Whether Resizable BAR is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    On,
    Off,
    Unknown,
}

/// How Windows was booted: UEFI, or legacy BIOS (CSM). ReBAR needs UEFI with CSM off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Firmware {
    Uefi,
    Legacy,
    Unknown,
}

/// The verdict, also for the GPU and CPU on their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Possible {
    // worst first: the overall verdict is the minimum of the parts
    No,
    Unknown,
    Likely,
    Yes,
}

/// The mainboard and BIOS as Windows records them (HKLM\HARDWARE\DESCRIPTION\System\BIOS).
/// OEM placeholders ("To be filled by O.E.M.", "Default string") are left empty.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Board {
    pub manufacturer: String,
    pub product: String,
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub system_manufacturer: String,
    pub system_product: String,
}

/// What `detect` read on this PC.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Detected {
    pub status: Status,
    /// nvidia-smi's BAR1 total in MiB (the largest of several NVIDIA GPUs).
    pub bar1_mib: Option<u64>,
    /// Where the status comes from: "nvidia-smi", "d3d12" or "" (nothing could tell).
    pub method: &'static str,
    pub gpu: String,
    pub vendor: Vendor,
    pub cpu: String,
    pub board: Board,
    pub firmware: Firmware,
}

/// The board maker, for the BIOS menu path and the support link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BoardVendor {
    Asus,
    Msi,
    Gigabyte,
    Asrock,
    Biostar,
    Evga,
    Nzxt,
    Dell,
    Hp,
    Lenovo,
    Acer,
    Medion,
    Fujitsu,
    Other,
}

impl BoardVendor {
    /// A complete PC or laptop of a brand: its BIOS often lacks the options or hides them.
    pub fn is_oem(self) -> bool {
        matches!(self, Self::Dell | Self::Hp | Self::Lenovo | Self::Acer | Self::Medion | Self::Fujitsu)
    }

    /// The step with the BIOS menu path of this maker.
    fn step(self) -> &'static str {
        match self {
            Self::Asus => "rebar.step.asus",
            Self::Msi => "rebar.step.msi",
            Self::Gigabyte => "rebar.step.gigabyte",
            Self::Asrock => "rebar.step.asrock",
            v if v.is_oem() => "rebar.step.oem",
            _ => "rebar.step.generic",
        }
    }
}

/// The verdict with the reasons and the steps, as `rebar.*` text keys.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Assessment {
    pub possible: Possible,
    pub gpu: Possible,
    pub cpu: Possible,
    pub reasons: Vec<&'static str>,
    /// Empty when ReBAR is on or cannot be turned on.
    pub steps: Vec<&'static str>,
    /// A BIOS update is probably needed (complete PC, BIOS from before 2021, Ryzen 3000/4000).
    pub bios_update_hint: bool,
}

/// What the UI gets: the facts, the verdict, the board maker and the support link's host.
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub detected: Detected,
    pub assessment: Assessment,
    pub board_vendor: BoardVendor,
    /// The host the "BIOS-Update / Anleitung" link opens (www.asus.com, www.google.com, …);
    /// None when no board is known. The URL itself is built again when it is opened.
    pub link_host: Option<String>,
}

/// BAR1 is 256 MiB without ReBAR; with it, about the VRAM.
const BAR1_OFF_MIB: u64 = 256;

/// The "BAR1 Memory Usage → Total : N MiB" values of `nvidia-smi -q -d MEMORY`, one per GPU.
pub fn parse_bar1(text: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let mut in_bar1 = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with("BAR1 Memory Usage") {
            in_bar1 = true;
            continue;
        }
        if !in_bar1 {
            continue;
        }
        // a new section without a Total ends this one
        if !line.starts_with(char::is_whitespace) || l.ends_with("Memory Usage") {
            in_bar1 = false;
            continue;
        }
        let Some((name, value)) = l.split_once(':') else { continue };
        if name.trim() != "Total" {
            continue;
        }
        in_bar1 = false;
        let mut words = value.split_whitespace();
        if let (Some(n), Some("MiB")) = (words.next().and_then(|n| n.parse().ok()), words.next()) {
            out.push(n);
        }
    }
    out
}

/// On when a GPU's BAR1 is above 256 MiB, Off when all are 256 MiB or less, Unknown without
/// values. The largest value is returned with it.
pub fn bar1_status(totals: &[u64]) -> (Status, Option<u64>) {
    match totals.iter().max() {
        None => (Status::Unknown, None),
        Some(&m) if m > BAR1_OFF_MIB => (Status::On, Some(m)),
        Some(&m) => (Status::Off, Some(m)),
    }
}

/// `s` without control characters and runs of spaces, at most 100 characters; OEM placeholders
/// give "".
pub fn clean_dmi(s: &str) -> String {
    let words: Vec<&str> = s.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    let s: String = words.join(" ").chars().take(100).collect();
    let lower = s.to_ascii_lowercase();
    const PLACEHOLDERS: [&str; 8] = [
        "to be filled by o.e.m.",
        "default string",
        "system product name",
        "system manufacturer",
        "base board product name",
        "not applicable",
        "none",
        "o.e.m.",
    ];
    if PLACEHOLDERS.contains(&lower.as_str()) {
        String::new()
    } else {
        s
    }
}

fn words_lower(s: &str) -> Vec<String> {
    s.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// The maker of a board from its manufacturer string ("ASUSTeK COMPUTER INC.",
/// "Micro-Star International Co., Ltd.", "Gigabyte Technology Co., Ltd.", "HP", …), case
/// ignored; `system` (the PC's maker) when the board has none.
pub fn board_vendor(manufacturer: &str, system: &str) -> BoardVendor {
    let m = if clean_dmi(manufacturer).is_empty() { system } else { manufacturer };
    let lower = m.to_ascii_lowercase();
    let words = words_lower(m);
    let word = |w: &str| words.iter().any(|x| x == w);
    if lower.contains("asustek") || word("asus") {
        BoardVendor::Asus
    } else if lower.contains("micro-star") || lower.contains("micro star") || word("msi") {
        BoardVendor::Msi
    } else if lower.contains("gigabyte") || word("aorus") {
        BoardVendor::Gigabyte
    } else if lower.contains("asrock") {
        BoardVendor::Asrock
    } else if lower.contains("biostar") {
        BoardVendor::Biostar
    } else if word("evga") {
        BoardVendor::Evga
    } else if word("nzxt") {
        BoardVendor::Nzxt
    } else if word("dell") || word("alienware") {
        BoardVendor::Dell
    } else if word("hp") || lower.contains("hewlett") {
        BoardVendor::Hp
    } else if lower.contains("lenovo") {
        BoardVendor::Lenovo
    } else if word("acer") {
        BoardVendor::Acer
    } else if lower.contains("medion") {
        BoardVendor::Medion
    } else if lower.contains("fujitsu") {
        BoardVendor::Fujitsu
    } else {
        BoardVendor::Other
    }
}

/// The digits right after `at` in `s`.
fn digits_after(s: &str, at: usize) -> String {
    s[at..].chars().take_while(|c| c.is_ascii_digit()).collect()
}

/// Whether the GPU supports Resizable BAR: GeForce RTX 30/40/50, Radeon RX 6000/7000/9000 and
/// Intel Arc yes; GeForce GTX/RTX 20 and older, Radeon RX 5000 and older and integrated Intel
/// graphics no; anything else unknown.
pub fn gpu_support(vendor: Vendor, name: &str) -> Possible {
    let upper = name.to_ascii_uppercase();
    match vendor {
        Vendor::Nvidia => match crate::hardware::rtx_gen(name) {
            Some(g) if g >= 30 => Possible::Yes,
            Some(_) => Possible::No,
            None if upper.contains("GTX") || upper.contains("GT ") || upper.contains("TITAN") => Possible::No,
            None => Possible::Unknown,
        },
        Vendor::Amd => {
            let Some(i) = upper.find("RX ") else {
                return if upper.contains("VEGA") || upper.contains("R9 ") || upper.contains("R7 ") {
                    Possible::No
                } else {
                    Possible::Unknown
                };
            };
            let d = digits_after(&upper, i + 3);
            match (d.len(), d.chars().next()) {
                (4, Some('6' | '7' | '9')) => Possible::Yes,
                (4, Some(_)) | (3, Some(_)) => Possible::No,
                _ if upper[i..].starts_with("RX VEGA") => Possible::No,
                _ => Possible::Unknown,
            }
        }
        Vendor::Intel => {
            if upper.contains("ARC") {
                Possible::Yes
            } else {
                Possible::No
            }
        }
        Vendor::Other => Possible::Unknown,
    }
}

/// Whether the CPU (with a fitting board) supports Resizable BAR: Intel Core 10th gen and later
/// and Core Ultra yes; AMD Ryzen 5000 and later yes, Ryzen 3000/4000 (Zen 2) likely (it depends
/// on the board), older ones no; anything else unknown.
pub fn cpu_support(name: &str) -> Possible {
    let upper = name.to_ascii_uppercase();
    if upper.contains("INTEL") {
        if upper.contains("CORE(TM) ULTRA") || upper.contains("CORE ULTRA") {
            return Possible::Yes;
        }
        for tier in ["I3-", "I5-", "I7-", "I9-"] {
            let Some(i) = upper.find(tier) else { continue };
            let d = digits_after(&upper, i + 3);
            let gen: u32 = match d.len() {
                5 => d[..2].parse().unwrap_or(0),
                4 if d.starts_with('1') => d[..2].parse().unwrap_or(0),
                4 => d[..1].parse().unwrap_or(0),
                3 => 1,
                _ => return Possible::Unknown,
            };
            return if gen >= 10 { Possible::Yes } else { Possible::No };
        }
        // Core 3/5/7 (Series 1 and 2, "Intel(R) Core(TM) 7 150U"): 13th gen cores
        for p in ["CORE(TM) ", "CORE "] {
            if let Some(i) = upper.find(p) {
                let rest = &upper[i + p.len()..];
                let mut c = rest.chars();
                if matches!(c.next(), Some('3' | '5' | '7' | '9')) && c.next() == Some(' ') {
                    return Possible::Yes;
                }
            }
        }
        return Possible::Unknown;
    }
    if upper.contains("RYZEN") {
        if upper.contains("THREADRIPPER") {
            return Possible::Unknown;
        }
        if upper.contains("RYZEN AI") || upper.contains("RYZEN Z") {
            return Possible::Yes;
        }
        // "AMD Ryzen 7 PRO 5850U", "AMD Ryzen 5 3600 6-Core Processor": the model after the tier
        let words: Vec<&str> = upper.split_whitespace().collect();
        let Some(r) = words.iter().position(|w| *w == "RYZEN") else { return Possible::Unknown };
        let Some(model) = words[r + 1..].iter().skip(1).find(|w| **w != "PRO") else { return Possible::Unknown };
        let d: String = model.chars().take_while(|c| c.is_ascii_digit()).collect();
        let suffix = &model[d.len()..];
        if d.len() != 4 {
            return Possible::Unknown;
        }
        return match d.as_bytes()[0] {
            b'1' | b'2' => Possible::No,
            // 3200G/3400G and the 3000 laptop chips are Zen+; 3600/3700X/3900X are Zen 2
            b'3' if suffix.contains('G') || suffix.contains('U') || suffix.contains('H') => Possible::No,
            b'3' | b'4' => Possible::Likely,
            _ => Possible::Yes,
        };
    }
    Possible::Unknown
}

/// The year of a BIOS date such as "05/17/2023" (or "2023-05-17").
pub fn bios_year(date: &str) -> Option<u32> {
    date.split(|c: char| !c.is_ascii_digit()).filter(|w| w.len() == 4).filter_map(|w| w.parse().ok()).find(|y| (1990..2100).contains(y))
}

/// Whether ReBAR can be turned on, why (not) and how. Pure: everything comes in.
pub fn assess(gpu_vendor: Vendor, gpu: &str, cpu: &str, board: &Board, firmware: Firmware, status: Status) -> Assessment {
    let g = gpu_support(gpu_vendor, gpu);
    let c = cpu_support(cpu);
    let vendor = board_vendor(&board.manufacturer, &board.system_manufacturer);
    if status == Status::On {
        return Assessment {
            possible: Possible::Yes,
            gpu: g,
            cpu: c,
            reasons: vec!["rebar.reason.active"],
            steps: Vec::new(),
            bios_update_hint: false,
        };
    }
    let mut reasons = Vec::new();
    match g {
        Possible::No => reasons.push("rebar.reason.gpu_old"),
        Possible::Unknown => reasons.push("rebar.reason.gpu_unknown"),
        _ => {}
    }
    match c {
        Possible::No => reasons.push("rebar.reason.cpu_old"),
        Possible::Unknown => reasons.push("rebar.reason.cpu_unknown"),
        Possible::Likely => reasons.push("rebar.reason.cpu_board"),
        Possible::Yes => {}
    }
    let possible = g.min(c);
    if possible == Possible::No {
        return Assessment { possible, gpu: g, cpu: c, reasons, steps: Vec::new(), bios_update_hint: false };
    }
    let old_bios = bios_year(&board.bios_date).is_some_and(|y| y < 2021);
    if firmware == Firmware::Legacy {
        reasons.push("rebar.reason.legacy");
    }
    if vendor.is_oem() {
        reasons.push("rebar.reason.oem");
    }
    if old_bios {
        reasons.push("rebar.reason.bios_old");
    }
    let mut steps = vec!["rebar.step.enter_bios"];
    if firmware == Firmware::Legacy {
        steps.push("rebar.step.mbr_check");
        steps.push("rebar.step.csm");
    }
    steps.push(vendor.step());
    if gpu_vendor == Vendor::Nvidia && crate::hardware::rtx_gen(gpu) == Some(30) {
        steps.push("rebar.step.vbios");
    }
    steps.push("rebar.step.save");
    steps.push("rebar.step.check");
    Assessment { possible, gpu: g, cpu: c, reasons, steps, bios_update_hint: vendor.is_oem() || old_bios || c == Possible::Likely }
}

/// The hosts a support link may open.
const LINK_HOSTS: [&str; 4] = ["www.asus.com", "www.msi.com", "www.gigabyte.com", "www.google.com"];

/// `s` percent-encoded: everything but A-Z, a-z, 0-9 and `-_.~` (a space is %20).
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The support page for `board`: the maker's own search (ASUS, MSI, Gigabyte) with the model,
/// else a Google search "<maker> <model> resizable bar bios". None without a known model or PC.
pub fn support_link(board: &Board) -> Option<String> {
    let vendor = board_vendor(&board.manufacturer, &board.system_manufacturer);
    let (maker, model) = if !clean_dmi(&board.product).is_empty() {
        (clean_dmi(&board.manufacturer), clean_dmi(&board.product))
    } else {
        (clean_dmi(&board.system_manufacturer), clean_dmi(&board.system_product))
    };
    if model.is_empty() {
        return None;
    }
    let url = match vendor {
        BoardVendor::Asus => format!("https://www.asus.com/searchresult?searchType=support&searchKey={}", encode(&model)),
        BoardVendor::Msi => format!("https://www.msi.com/search/{}", encode(&model)),
        BoardVendor::Gigabyte => format!("https://www.gigabyte.com/Search?kw={}", encode(&model)),
        _ => {
            let q = format!("{maker} {model} resizable bar bios");
            format!("https://www.google.com/search?q={}", encode(q.trim()))
        }
    };
    link_allowed(&url).then_some(url)
}

/// The host of an https URL, if it is one of `LINK_HOSTS`.
pub fn link_allowed_host(url: &str) -> Option<&'static str> {
    let rest = url.strip_prefix("https://")?;
    let host = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    LINK_HOSTS.iter().copied().find(|h| *h == host)
}

/// Whether `url` is https to one of `LINK_HOSTS`, without spaces, quotes or control characters.
pub fn link_allowed(url: &str) -> bool {
    link_allowed_host(url).is_some() && url.bytes().all(|b| b.is_ascii_graphic() && !b"\"'<>\\`{}|^".contains(&b))
}

/// Reads this PC: the status (nvidia-smi for NVIDIA, else D3D12), board, firmware and CPU.
/// The GPU comes from the hardware detection. Never panics.
pub fn detect(gpu: &str, vendor: Vendor) -> Detected {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut d = Detected {
        status: Status::Unknown,
        bar1_mib: None,
        method: "",
        gpu: gpu.to_string(),
        vendor,
        cpu: String::new(),
        board: Board::default(),
        firmware: Firmware::Unknown,
    };
    #[cfg(windows)]
    win::fill(&mut d);
    d
}

/// Detection and assessment together.
pub fn report(gpu: &str, vendor: Vendor) -> Report {
    let detected = detect(gpu, vendor);
    let assessment = assess(vendor, gpu, &detected.cpu, &detected.board, detected.firmware, detected.status);
    let board_vendor = board_vendor(&detected.board.manufacturer, &detected.board.system_manufacturer);
    let link_host = support_link(&detected.board).and_then(|u| link_allowed_host(&u)).map(String::from);
    Report { detected, assessment, board_vendor, link_host }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::io::Read;
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
    use windows::Win32::Graphics::Direct3D12::{
        D3D12CreateDevice, ID3D12Device, D3D12_FEATURE_D3D12_OPTIONS16, D3D12_FEATURE_DATA_D3D12_OPTIONS16,
    };
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    use windows::Win32::System::SystemInformation::{FirmwareTypeBios, FirmwareTypeUefi, GetFirmwareType, FIRMWARE_TYPE};

    pub fn fill(d: &mut Detected) {
        if d.vendor == Vendor::Nvidia {
            if let Some(text) = nvidia_smi() {
                let (status, mib) = bar1_status(&parse_bar1(&text));
                if status != Status::Unknown {
                    d.status = status;
                    d.bar1_mib = mib;
                    d.method = "nvidia-smi";
                }
            }
        }
        if d.status == Status::Unknown {
            if let Some(on) = gpu_upload_heaps() {
                d.status = if on { Status::On } else { Status::Off };
                d.method = "d3d12";
            }
        }
        const BIOS: &str = "HARDWARE\\DESCRIPTION\\System\\BIOS";
        let r = |v: &str| clean_dmi(&reg_sz(BIOS, v).unwrap_or_default());
        d.board = Board {
            manufacturer: r("BaseBoardManufacturer"),
            product: r("BaseBoardProduct"),
            bios_vendor: r("BIOSVendor"),
            bios_version: r("BIOSVersion"),
            bios_date: r("BIOSReleaseDate"),
            system_manufacturer: r("SystemManufacturer"),
            system_product: r("SystemProductName"),
        };
        d.cpu = clean_dmi(&reg_sz("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString").unwrap_or_default());
        d.firmware = firmware();
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn reg_sz(key: &str, value: &str) -> Option<String> {
        let (key, value) = (wide(key), wide(value));
        let mut buf = [0u16; 512];
        let mut size = std::mem::size_of_val(&buf) as u32;
        // SAFETY: `buf` holds `size` bytes; the strings are NUL-terminated.
        let err = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if err.is_err() {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]).trim().to_string())
    }

    fn firmware() -> Firmware {
        let mut t = FIRMWARE_TYPE::default();
        // SAFETY: writes one FIRMWARE_TYPE.
        if unsafe { GetFirmwareType(&mut t) }.is_err() {
            return Firmware::Unknown;
        }
        if t == FirmwareTypeUefi {
            Firmware::Uefi
        } else if t == FirmwareTypeBios {
            Firmware::Legacy
        } else {
            Firmware::Unknown
        }
    }

    /// nvidia-smi from System32 or NVSMI (never from PATH), without a console window, at most
    /// 5 s.
    fn nvidia_smi() -> Option<String> {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let pf =
            std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles")).unwrap_or_else(|| "C:\\Program Files".into());
        let candidates = [
            std::path::Path::new(&root).join("System32").join("nvidia-smi.exe"),
            std::path::Path::new(&pf).join("NVIDIA Corporation").join("NVSMI").join("nvidia-smi.exe"),
        ];
        let exe = candidates.iter().find(|p| p.is_file())?;
        let mut child = crate::procs::command(&exe.to_string_lossy())
            .args(["-q", "-d", "MEMORY"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut out = child.stdout.take()?;
        let reader = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = out.read_to_string(&mut s);
            s
        });
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }
        reader.join().ok()
    }

    /// D3D12 GPU upload heaps on the main adapter (the non-software one with the most VRAM):
    /// they need Resizable BAR. None when the query is not available (Windows before 11 24H2,
    /// an old driver).
    pub fn gpu_upload_heaps() -> Option<bool> {
        // SAFETY: plain COM calls on interfaces DXGI/D3D12 hand out; `data` is the struct the
        // feature query expects, with its size.
        unsafe {
            let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
            let mut best: Option<(u64, IDXGIAdapter1)> = None;
            let mut i = 0;
            while let Ok(a) = factory.EnumAdapters1(i) {
                i += 1;
                let Ok(desc) = a.GetDesc1() else { continue };
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                let vram = desc.DedicatedVideoMemory as u64;
                if best.as_ref().is_none_or(|(v, _)| vram > *v) {
                    best = Some((vram, a));
                }
            }
            let (_, adapter) = best?;
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).ok()?;
            let device = device?;
            let mut data = D3D12_FEATURE_DATA_D3D12_OPTIONS16::default();
            device
                .CheckFeatureSupport(
                    D3D12_FEATURE_D3D12_OPTIONS16,
                    (&mut data as *mut D3D12_FEATURE_DATA_D3D12_OPTIONS16).cast(),
                    std::mem::size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS16>() as u32,
                )
                .ok()?;
            Some(data.GPUUploadHeapSupported.as_bool())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMI_ON: &str = "\n==============NVSMI LOG==============\n\nTimestamp                                 : Tue Dec  9 10:00:00 2026\nDriver Version                            : 591.44\nCUDA Version                              : 13.1\n\nAttached GPUs                             : 1\nGPU 00000000:01:00.0\n    FB Memory Usage\n        Total                             : 16303 MiB\n        Reserved                          : 263 MiB\n        Used                              : 1500 MiB\n        Free                              : 14540 MiB\n    BAR1 Memory Usage\n        Total                             : 16384 MiB\n        Used                              : 12 MiB\n        Free                              : 16372 MiB\n    Conf Compute Protected Memory Usage\n        Total                             : 0 MiB\n        Used                              : 0 MiB\n        Free                              : 0 MiB\n\n";

    #[test]
    fn bar1_on() {
        assert_eq!(parse_bar1(SMI_ON), vec![16384]);
        assert_eq!(bar1_status(&parse_bar1(SMI_ON)), (Status::On, Some(16384)));
    }

    #[test]
    fn bar1_off() {
        let off = SMI_ON.replace("Total                             : 16384 MiB", "Total                             : 256 MiB");
        assert_eq!(parse_bar1(&off), vec![256]);
        assert_eq!(bar1_status(&parse_bar1(&off)), (Status::Off, Some(256)));
    }

    #[test]
    fn bar1_garbage() {
        for text in [
            "",
            "NVIDIA-SMI has failed because it couldn't communicate with the NVIDIA driver.",
            "    BAR1 Memory Usage\n        Total : N/A\n",
            "    BAR1 Memory Usage\n        Total : 256 GiB\n",
            // a Total of another section is not BAR1's
            "    FB Memory Usage\n        Total : 8192 MiB\n",
        ] {
            assert_eq!(parse_bar1(text), Vec::<u64>::new(), "{text}");
            assert_eq!(bar1_status(&parse_bar1(text)).0, Status::Unknown);
        }
        // BAR1 without a Total, then another section's Total
        let t = "    BAR1 Memory Usage\n        Used : 1 MiB\n    Conf Compute Protected Memory Usage\n        Total : 0 MiB\n";
        assert_eq!(parse_bar1(t), Vec::<u64>::new());
    }

    #[test]
    fn bar1_multi_gpu() {
        let off = SMI_ON.replace("16384 MiB", "256 MiB");
        let two = format!("{off}GPU 00000000:02:00.0\n    BAR1 Memory Usage\n        Total                             : 24576 MiB\n");
        assert_eq!(parse_bar1(&two), vec![256, 24576]);
        assert_eq!(bar1_status(&parse_bar1(&two)), (Status::On, Some(24576)));
        assert_eq!(bar1_status(&[256, 128]), (Status::Off, Some(256)));
        // Windows line ends
        assert_eq!(parse_bar1(&SMI_ON.replace('\n', "\r\n")), vec![16384]);
    }

    fn board(maker: &str, product: &str, date: &str) -> Board {
        Board { manufacturer: maker.into(), product: product.into(), bios_date: date.into(), ..Board::default() }
    }

    #[test]
    fn vendors_match() {
        for (m, v) in [
            ("ASUSTeK COMPUTER INC.", BoardVendor::Asus),
            ("asus", BoardVendor::Asus),
            ("Micro-Star International Co., Ltd.", BoardVendor::Msi),
            ("MSI", BoardVendor::Msi),
            ("Gigabyte Technology Co., Ltd.", BoardVendor::Gigabyte),
            ("ASRock", BoardVendor::Asrock),
            ("BIOSTAR Group", BoardVendor::Biostar),
            ("EVGA", BoardVendor::Evga),
            ("NZXT", BoardVendor::Nzxt),
            ("Dell Inc.", BoardVendor::Dell),
            ("Alienware", BoardVendor::Dell),
            ("HP", BoardVendor::Hp),
            ("Hewlett-Packard", BoardVendor::Hp),
            ("LENOVO", BoardVendor::Lenovo),
            ("Acer", BoardVendor::Acer),
            ("MEDION", BoardVendor::Medion),
            ("FUJITSU", BoardVendor::Fujitsu),
            ("Supermicro", BoardVendor::Other),
            ("", BoardVendor::Other),
            // "hp" and "msi" only as words
            ("Champion", BoardVendor::Other),
            ("Mosimo", BoardVendor::Other),
        ] {
            assert_eq!(board_vendor(m, ""), v, "{m}");
        }
        // a placeholder board maker: the PC's maker counts
        assert_eq!(board_vendor("To be filled by O.E.M.", "LENOVO"), BoardVendor::Lenovo);
        assert_eq!(board_vendor("", "Dell Inc."), BoardVendor::Dell);
        assert!(BoardVendor::Hp.is_oem() && !BoardVendor::Asus.is_oem() && !BoardVendor::Other.is_oem());
    }

    #[test]
    fn gpu_generations() {
        use Possible::*;
        for (v, n, want) in [
            (Vendor::Nvidia, "NVIDIA GeForce RTX 5080", Yes),
            (Vendor::Nvidia, "NVIDIA GeForce RTX 4060 Laptop GPU", Yes),
            (Vendor::Nvidia, "NVIDIA GeForce RTX 3060 Ti", Yes),
            (Vendor::Nvidia, "NVIDIA GeForce RTX 2080 SUPER", No),
            (Vendor::Nvidia, "NVIDIA GeForce GTX 1080 Ti", No),
            (Vendor::Nvidia, "NVIDIA GeForce GTX 1660 SUPER", No),
            (Vendor::Nvidia, "NVIDIA TITAN RTX", No),
            (Vendor::Nvidia, "NVIDIA RTX A4000", Unknown),
            (Vendor::Amd, "AMD Radeon RX 7900 XTX", Yes),
            (Vendor::Amd, "AMD Radeon RX 6600", Yes),
            (Vendor::Amd, "AMD Radeon RX 9070 XT", Yes),
            (Vendor::Amd, "AMD Radeon RX 5700 XT", No),
            (Vendor::Amd, "Radeon RX 580 Series", No),
            (Vendor::Amd, "Radeon RX Vega", No),
            (Vendor::Amd, "AMD Radeon(TM) 780M", Unknown),
            (Vendor::Intel, "Intel(R) Arc(TM) A770 Graphics", Yes),
            (Vendor::Intel, "Intel(R) Arc(TM) B580 Graphics", Yes),
            (Vendor::Intel, "Intel(R) UHD Graphics 770", No),
            (Vendor::Other, "Microsoft Basic Render Driver", Unknown),
            (Vendor::Other, "", Unknown),
        ] {
            assert_eq!(gpu_support(v, n), want, "{n}");
        }
    }

    #[test]
    fn cpu_generations() {
        use Possible::*;
        for (n, want) in [
            ("Intel(R) Core(TM) i7-10700K CPU @ 3.80GHz", Yes),
            ("11th Gen Intel(R) Core(TM) i5-11400F @ 2.60GHz", Yes),
            ("12th Gen Intel(R) Core(TM) i7-12700K", Yes),
            ("13th Gen Intel(R) Core(TM) i9-13900K", Yes),
            ("Intel(R) Core(TM) i5-14600KF", Yes),
            ("Intel(R) Core(TM) i7-1065G7 CPU @ 1.30GHz", Yes),
            ("11th Gen Intel(R) Core(TM) i7-1165G7 @ 2.80GHz", Yes),
            ("Intel(R) Core(TM) Ultra 9 285K", Yes),
            ("Intel(R) Core(TM) Ultra 7 155H", Yes),
            ("Intel(R) Core(TM) 7 150U", Yes),
            ("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz", No),
            ("Intel(R) Core(TM) i5-8400 CPU @ 2.80GHz", No),
            ("Intel(R) Core(TM) i7-4790K CPU @ 4.00GHz", No),
            ("Intel(R) Core(TM) i7-920 CPU @ 2.67GHz", No),
            ("Intel(R) Xeon(R) CPU E5-2680 v4", Unknown),
            ("Intel(R) Pentium(R) Gold G6400", Unknown),
            ("AMD Ryzen 7 7800X3D 8-Core Processor", Yes),
            ("AMD Ryzen 9 9950X 16-Core Processor", Yes),
            ("AMD Ryzen 5 5600X 6-Core Processor", Yes),
            ("AMD Ryzen 5 5600G with Radeon Graphics", Yes),
            ("AMD Ryzen 7 8700G w/ Radeon 780M Graphics", Yes),
            ("AMD Ryzen 7 PRO 5850U with Radeon Graphics", Yes),
            ("AMD Ryzen 9 7940HS w/ Radeon 780M Graphics", Yes),
            ("AMD Ryzen AI 9 HX 370 w/ Radeon 890M", Yes),
            ("AMD Ryzen 5 3600 6-Core Processor", Likely),
            ("AMD Ryzen 9 3900X 12-Core Processor", Likely),
            ("AMD Ryzen 5 4600G with Radeon Graphics", Likely),
            ("AMD Ryzen 5 3400G with Radeon Vega Graphics", No),
            ("AMD Ryzen 7 3750H with Radeon Vega Mobile Gfx", No),
            ("AMD Ryzen 7 2700X Eight-Core Processor", No),
            ("AMD Ryzen 7 1700 Eight-Core Processor", No),
            ("AMD Ryzen Threadripper 3970X 32-Core Processor", Unknown),
            ("AMD FX(tm)-8350 Eight-Core Processor", Unknown),
            ("", Unknown),
        ] {
            assert_eq!(cpu_support(n), want, "{n}");
        }
    }

    const RTX5080: &str = "NVIDIA GeForce RTX 5080";
    const R7800: &str = "AMD Ryzen 7 7800X3D 8-Core Processor";

    #[test]
    fn assess_on_has_no_steps() {
        let a = assess(
            Vendor::Nvidia,
            RTX5080,
            R7800,
            &board("ASUSTeK COMPUTER INC.", "ROG STRIX X670E-F", "01/01/2024"),
            Firmware::Uefi,
            Status::On,
        );
        assert_eq!(a.possible, Possible::Yes);
        assert_eq!(a.reasons, vec!["rebar.reason.active"]);
        assert!(a.steps.is_empty());
        assert!(!a.bios_update_hint);
        // on beats anything the names say
        let a = assess(Vendor::Other, "", "", &Board::default(), Firmware::Unknown, Status::On);
        assert_eq!(a.possible, Possible::Yes);
    }

    #[test]
    fn assess_off_modern_asus() {
        let a = assess(
            Vendor::Nvidia,
            RTX5080,
            R7800,
            &board("ASUSTeK COMPUTER INC.", "ROG STRIX X670E-F", "01/01/2024"),
            Firmware::Uefi,
            Status::Off,
        );
        assert_eq!(a.possible, Possible::Yes);
        assert!(a.reasons.is_empty(), "{:?}", a.reasons);
        assert_eq!(a.steps, vec!["rebar.step.enter_bios", "rebar.step.asus", "rebar.step.save", "rebar.step.check"]);
        assert!(!a.bios_update_hint);
    }

    #[test]
    fn assess_old_gpu_or_cpu_is_no() {
        let b = board("Micro-Star International Co., Ltd.", "MAG B550 TOMAHAWK", "03/01/2023");
        let a = assess(Vendor::Nvidia, "NVIDIA GeForce RTX 2070", R7800, &b, Firmware::Uefi, Status::Off);
        assert_eq!(a.possible, Possible::No);
        assert_eq!(a.reasons, vec!["rebar.reason.gpu_old"]);
        assert!(a.steps.is_empty());
        let a = assess(Vendor::Amd, "AMD Radeon RX 5700 XT", R7800, &b, Firmware::Uefi, Status::Unknown);
        assert_eq!(a.possible, Possible::No);
        let a = assess(Vendor::Nvidia, RTX5080, "Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz", &b, Firmware::Uefi, Status::Off);
        assert_eq!(a.possible, Possible::No);
        assert_eq!(a.reasons, vec!["rebar.reason.cpu_old"]);
        let a = assess(Vendor::Nvidia, "NVIDIA GeForce GTX 1080", "AMD Ryzen 7 2700X", &b, Firmware::Legacy, Status::Off);
        assert_eq!(a.reasons, vec!["rebar.reason.gpu_old", "rebar.reason.cpu_old"]);
        assert!(a.steps.is_empty());
    }

    #[test]
    fn assess_ryzen_3000_is_likely_with_bios_hint() {
        let b = board("Gigabyte Technology Co., Ltd.", "B450 AORUS ELITE", "05/01/2022");
        let a = assess(Vendor::Amd, "AMD Radeon RX 6700 XT", "AMD Ryzen 5 3600 6-Core Processor", &b, Firmware::Uefi, Status::Off);
        assert_eq!(a.possible, Possible::Likely);
        assert_eq!(a.reasons, vec!["rebar.reason.cpu_board"]);
        assert!(a.steps.contains(&"rebar.step.gigabyte"));
        assert!(a.bios_update_hint);
    }

    #[test]
    fn assess_legacy_firmware_adds_csm_steps() {
        let b = board("ASRock", "B560M Pro4", "02/01/2021");
        let a = assess(
            Vendor::Intel,
            "Intel(R) Arc(TM) A770 Graphics",
            "11th Gen Intel(R) Core(TM) i5-11400F",
            &b,
            Firmware::Legacy,
            Status::Off,
        );
        assert_eq!(a.possible, Possible::Yes);
        assert_eq!(a.reasons, vec!["rebar.reason.legacy"]);
        assert_eq!(
            a.steps,
            vec![
                "rebar.step.enter_bios",
                "rebar.step.mbr_check",
                "rebar.step.csm",
                "rebar.step.asrock",
                "rebar.step.save",
                "rebar.step.check"
            ]
        );
    }

    #[test]
    fn assess_oem_old_bios_rtx30_unknown_cpu() {
        let b = Board {
            system_manufacturer: "HP".into(),
            system_product: "OMEN 25L".into(),
            bios_date: "11/20/2020".into(),
            ..Board::default()
        };
        let a = assess(Vendor::Nvidia, "NVIDIA GeForce RTX 3070", "Intel(R) Xeon(R) W-2245", &b, Firmware::Uefi, Status::Unknown);
        assert_eq!(a.possible, Possible::Unknown);
        assert_eq!(a.reasons, vec!["rebar.reason.cpu_unknown", "rebar.reason.oem", "rebar.reason.bios_old"]);
        assert_eq!(a.steps, vec!["rebar.step.enter_bios", "rebar.step.oem", "rebar.step.vbios", "rebar.step.save", "rebar.step.check"]);
        assert!(a.bios_update_hint);
        // an unknown GPU and a known-good CPU: unknown, steps still shown
        let a = assess(Vendor::Other, "", R7800, &board("NZXT", "N7 B650E", "2023-06-01"), Firmware::Uefi, Status::Unknown);
        assert_eq!(a.possible, Possible::Unknown);
        assert_eq!(a.reasons, vec!["rebar.reason.gpu_unknown"]);
        assert!(a.steps.contains(&"rebar.step.generic"));
    }

    #[test]
    fn bios_years() {
        assert_eq!(bios_year("05/17/2023"), Some(2023));
        assert_eq!(bios_year("2019-01-02"), Some(2019));
        assert_eq!(bios_year(""), None);
        assert_eq!(bios_year("garbage 12"), None);
    }

    #[test]
    fn dmi_placeholders_are_empty() {
        assert_eq!(clean_dmi("To be filled by O.E.M."), "");
        assert_eq!(clean_dmi("  Default string "), "");
        assert_eq!(clean_dmi("ROG  STRIX\tB550-F\u{7}"), "ROG STRIX B550-F");
        assert_eq!(clean_dmi(&"x".repeat(300)).len(), 100);
    }

    #[test]
    fn support_links_are_safe() {
        assert_eq!(
            support_link(&board("ASUSTeK COMPUTER INC.", "ROG STRIX B550-F GAMING (WI-FI)", "")).unwrap(),
            "https://www.asus.com/searchresult?searchType=support&searchKey=ROG%20STRIX%20B550-F%20GAMING%20%28WI-FI%29"
        );
        assert_eq!(
            support_link(&board("Micro-Star International Co., Ltd.", "MAG B550 TOMAHAWK (MS-7C91)", "")).unwrap(),
            "https://www.msi.com/search/MAG%20B550%20TOMAHAWK%20%28MS-7C91%29"
        );
        assert_eq!(
            support_link(&board("Gigabyte Technology Co., Ltd.", "X570 AORUS ELITE", "")).unwrap(),
            "https://www.gigabyte.com/Search?kw=X570%20AORUS%20ELITE"
        );
        assert_eq!(
            support_link(&board("ASRock", "B650M Pro RS", "")).unwrap(),
            "https://www.google.com/search?q=ASRock%20B650M%20Pro%20RS%20resizable%20bar%20bios"
        );
        // no board model: the PC's
        let pc = Board {
            system_manufacturer: "LENOVO".into(),
            system_product: "90RC00EGGE".into(),
            product: "Default string".into(),
            ..Board::default()
        };
        assert_eq!(support_link(&pc).unwrap(), "https://www.google.com/search?q=LENOVO%2090RC00EGGE%20resizable%20bar%20bios");
        assert_eq!(support_link(&Board::default()), None);
        // hostile names stay inside the query
        let evil = board("ASRock", "x\" onclick=\"&q=1#/../@evil.com <b>", "");
        let url = support_link(&evil).unwrap();
        assert!(
            url.starts_with("https://www.google.com/search?q=ASRock%20x%22%20onclick%3D%22%26q%3D1%23%2F..%2F%40evil.com%20%3Cb%3E"),
            "{url}"
        );
        assert!(link_allowed(&url));
        let url = support_link(&board("ASUS", "a/../../evil?x=1", "")).unwrap();
        assert_eq!(link_allowed_host(&url), Some("www.asus.com"));
        assert!(!url.contains("/../"));
        let umlaut = support_link(&board("MEDION", "MS-7C95 Ä", "")).unwrap();
        assert!(umlaut.ends_with("MEDION%20MS-7C95%20%C3%84%20resizable%20bar%20bios"), "{umlaut}");
    }

    #[test]
    fn link_whitelist() {
        assert!(link_allowed("https://www.google.com/search?q=x"));
        assert!(link_allowed("https://www.msi.com/search/B550"));
        for bad in [
            "http://www.google.com/search?q=x",
            "https://www.google.com.evil.com/search",
            "https://evil.com/?https://www.google.com",
            "https://www.google.com@evil.com/",
            "file:///C:/Windows",
            "https://www.google.com/search?q=a b",
            "https://www.google.com/search?q=\"x\"",
            "",
        ] {
            assert!(!link_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn report_serializes() {
        let a = assess(Vendor::Nvidia, RTX5080, R7800, &Board::default(), Firmware::Uefi, Status::Off);
        let json = serde_json::to_value(&a).unwrap();
        assert_eq!(json["possible"], "yes");
        assert_eq!(serde_json::to_value(Status::Unknown).unwrap(), "unknown");
        assert_eq!(serde_json::to_value(Firmware::Legacy).unwrap(), "legacy");
        assert_eq!(serde_json::to_value(BoardVendor::Asrock).unwrap(), "asrock");
    }

    /// Every key `assess` can give exists in all six UI languages.
    #[test]
    fn keys_exist_in_ui() {
        let ui = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join("i18n.js")).unwrap();
        let src = include_str!("rebar.rs");
        let keys: std::collections::BTreeSet<&str> = src
            .match_indices("\"rebar.")
            .map(|(i, _)| {
                let rest = &src[i + 1..];
                &rest[..rest.find('"').unwrap()]
            })
            .filter(|k| (k.starts_with("rebar.reason.") || k.starts_with("rebar.step.")) && !k.ends_with('.'))
            .collect();
        assert!(keys.len() >= 20, "{keys:?}");
        for k in keys {
            assert_eq!(ui.matches(&format!("\"{k}\":")).count(), crate::i18n::LANGS.len(), "{k} not in all six languages");
        }
    }

    /// Reads this PC and prints it: `cargo test rebar::tests::detect_here -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn detect_here() {
        let hw = crate::hardware::detect();
        let t = std::time::Instant::now();
        let r = report(&hw.gpu_name, hw.vendor);
        println!("took {:?}\n{}", t.elapsed(), serde_json::to_string_pretty(&r).unwrap());
        println!("link: {:?}", support_link(&r.detected.board));
        #[cfg(windows)]
        println!("d3d12 GPU upload heaps: {:?}", win::gpu_upload_heaps());
    }
}
