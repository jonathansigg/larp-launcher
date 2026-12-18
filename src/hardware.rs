//! Hardware facts for the recommendations, the X/S badge and the crash help: the main GPU
//! (DXGI: the non-software adapter with the most dedicated memory), system RAM, logical cores,
//! the Windows version and the primary monitor. `detect` never panics; a fact it cannot read
//! keeps a neutral default (0, empty, None).

use serde::Serialize;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

/// The monitor the game will most likely run on (see `detect`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Monitor {
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
    pub hdr_on: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hardware {
    pub gpu_name: String,
    pub vendor: Vendor,
    /// Dedicated video memory in GiB (DXGI reports a 16 GB card as about 15.9).
    pub vram_gib: f64,
    /// NVIDIA RTX series (20, 30, 40, 50) from the name; None for anything else.
    pub gpu_gen: Option<u32>,
    /// Installed physical memory in GiB (the modules' size; what Windows can use when that is
    /// unknown).
    pub ram_gib: f64,
    /// Logical processors.
    pub cores: u32,
    /// e.g. "Windows 11 Pro 10.0.26300"
    pub windows: String,
    /// A 64-bit x86 Windows.
    pub x64: bool,
    /// Windows' major version: 10 for Windows 10 and 11, 6 for Vista to 8.1; 0 when unknown.
    pub windows_major: u32,
    pub monitor: Option<Monitor>,
}

impl Default for Hardware {
    fn default() -> Self {
        Hardware {
            gpu_name: String::new(),
            vendor: Vendor::Other,
            vram_gib: 0.0,
            gpu_gen: None,
            ram_gib: 0.0,
            cores: 1,
            windows: "Windows".into(),
            x64: cfg!(target_arch = "x86_64"),
            windows_major: 0,
            monitor: None,
        }
    }
}

impl Vendor {
    /// From a PCI vendor id.
    pub fn from_id(id: u32) -> Vendor {
        match id {
            0x10DE => Vendor::Nvidia,
            0x1002 => Vendor::Amd,
            0x8086 => Vendor::Intel,
            _ => Vendor::Other,
        }
    }
}

/// The VRAM tiers of larp's table (docs/setup-and-quickstart.md): 16 GB and more, 12 GB,
/// 8 to 10 GB, less. The X/S badge and `recommend()` share them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VramTier {
    X,
    Twelve,
    Eight,
    Low,
}

/// The tier of `gib` GiB of dedicated VRAM, rounded to the nearest whole GiB: 15 and more X,
/// 11 to 14 Twelve, 7 to 10 Eight, less (or not a number) Low.
pub fn vram_tier(gib: f64) -> VramTier {
    let g = gib.round();
    if g >= 15.0 {
        VramTier::X
    } else if g >= 11.0 {
        VramTier::Twelve
    } else if g >= 7.0 {
        VramTier::Eight
    } else {
        VramTier::Low
    }
}

/// The GeForce RTX series of an NVIDIA GPU name: "RTX 5080" gives 50, "RTX 3060 Ti" 30,
/// "TITAN RTX" 20. Only consumer models count: "RTX " and four digits of the 20, 30, 40 or 50
/// series ending in x050 to x090. Workstation cards give None (Quadro RTX 4000-8000 are Turing,
/// "RTX 5000 Ada Generation", "RTX A4000", "RTX PRO 6000"), as their numbers do not tell
/// the generation.
pub fn rtx_gen(name: &str) -> Option<u32> {
    let upper = name.to_ascii_uppercase();
    if upper.contains("QUADRO") {
        return None;
    }
    if upper.contains("TITAN RTX") {
        return Some(20);
    }
    let rest = &upper[upper.find("RTX ")? + 4..];
    let digits: Vec<u32> = rest.chars().map_while(|c| c.to_digit(10)).collect();
    let [a, b, tier, 0] = digits[..] else { return None };
    let gen = a * 10 + b;
    ([20, 30, 40, 50].contains(&gen) && tier >= 5).then_some(gen)
}

/// The hardware of this PC. Never panics: what cannot be read stays at its default.
pub fn detect() -> Hardware {
    let mut hw = Hardware { cores: logical_cores(), ..Hardware::default() };
    #[cfg(windows)]
    win::fill(&mut hw);
    #[cfg(target_os = "linux")]
    crate::linux::fill_hardware(&mut hw);
    hw.gpu_gen = if hw.vendor == Vendor::Nvidia { rtx_gen(&hw.gpu_name) } else { None };
    hw
}

fn logical_cores() -> u32 {
    std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1)
}

/// One DXGI adapter as `detect` sees it.
#[derive(Clone, Debug, PartialEq)]
struct Adapter {
    name: String,
    vendor_id: u32,
    vram: u64,
    software: bool,
    /// Its outputs that are part of the desktop.
    outputs: Vec<Output>,
}

#[derive(Clone, Debug, PartialEq)]
struct Output {
    /// Desktop rectangle: left, top, right, bottom.
    rect: (i32, i32, i32, i32),
    /// Windows HDR is on (the output's colour space is HDR10's).
    hdr_on: bool,
    /// The GDI device name (such as `\\.\DISPLAY1`), for its refresh rate.
    device: Vec<u16>,
}

impl Output {
    fn is_primary(&self) -> bool {
        let (l, t, r, b) = self.rect;
        l <= 0 && t <= 0 && r > 0 && b > 0
    }
}

/// The non-software adapter with the most dedicated memory (the first of equals).
fn main_adapter(adapters: &[Adapter]) -> Option<&Adapter> {
    adapters.iter().filter(|a| !a.software).fold(None, |best: Option<&Adapter>, a| match best {
        Some(b) if b.vram >= a.vram => Some(b),
        _ => Some(a),
    })
}

/// The output for the monitor facts: the main adapter's primary output (its desktop holds
/// (0,0)), else its first; an adapter without outputs (a laptop's dGPU) takes any adapter's
/// primary output, else the first output of any adapter.
fn monitor_output<'a>(adapters: &'a [Adapter], main: Option<&'a Adapter>) -> Option<&'a Output> {
    let own = main.and_then(|a| a.outputs.iter().find(|o| o.is_primary()).or(a.outputs.first()));
    own.or_else(|| adapters.iter().flat_map(|a| &a.outputs).find(|o| o.is_primary()))
        .or_else(|| adapters.iter().flat_map(|a| &a.outputs).next())
}

/// Windows' major version from the registry: `CurrentMajorVersionNumber` (Windows 10 and
/// later), else the major part of `CurrentVersion` ("6.1" on Windows 7, "6.3" on 8.1; Windows 10
/// and 11 also keep "6.3" there, but they have the first value). 0 when neither is readable.
fn windows_major(major_number: Option<u32>, current_version: Option<&str>) -> u32 {
    major_number.or_else(|| current_version?.split('.').next()?.trim().parse().ok()).unwrap_or(0)
}

/// "Windows 11 Pro 10.0.26300" from the registry's ProductName, version numbers and build.
/// ProductName still says "Windows 10" on Windows 11 (build 22000 and later).
fn windows_name(product: &str, major: u32, minor: u32, build: u32) -> String {
    let product = if product.is_empty() { "Windows" } else { product };
    let product = if build >= 22000 && product.starts_with("Windows 10") {
        product.replacen("Windows 10", "Windows 11", 1)
    } else {
        product.to_string()
    };
    if build == 0 {
        product
    } else {
        format!("{product} {major}.{minor}.{build}")
    }
}

/// The device names (`\\\\.\\DISPLAY1`) of the screens Windows shows in HDR.
#[cfg(windows)]
pub fn hdr_outputs() -> Vec<String> {
    win::hdr_outputs()
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput6, DXGI_ADAPTER_FLAG_SOFTWARE};
    use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
    use windows::Win32::System::SystemInformation::{
        GetNativeSystemInfo, GetPhysicallyInstalledSystemMemory, GlobalMemoryStatusEx, MEMORYSTATUSEX, PROCESSOR_ARCHITECTURE_AMD64,
        SYSTEM_INFO,
    };

    pub fn fill(hw: &mut Hardware) {
        let adapters = adapters();
        let main = main_adapter(&adapters);
        if let Some(a) = main {
            hw.gpu_name = a.name.clone();
            hw.vendor = Vendor::from_id(a.vendor_id);
            hw.vram_gib = a.vram as f64 / GIB;
        }
        hw.monitor = monitor_output(&adapters, main).and_then(monitor);
        hw.ram_gib = ram_gib();
        hw.windows = windows_version();
        hw.windows_major = super::windows_major(reg_dword("CurrentMajorVersionNumber"), reg_string("CurrentVersion").as_deref());
        hw.x64 = x64();
    }

    fn wide_to_string(w: &[u16]) -> String {
        let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
        String::from_utf16_lossy(&w[..end]).trim().to_string()
    }

    pub fn hdr_outputs() -> Vec<String> {
        adapters().iter().flat_map(|a| &a.outputs).filter(|o| o.hdr_on).map(|o| wide_to_string(&o.device)).collect()
    }

    fn adapters() -> Vec<Adapter> {
        let mut out = Vec::new();
        // SAFETY: plain COM calls on interfaces DXGI hands out; failures end the loop.
        unsafe {
            let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return out };
            let mut i = 0;
            while let Ok(adapter) = factory.EnumAdapters1(i) {
                i += 1;
                if let Some(a) = adapter_facts(&adapter) {
                    out.push(a);
                }
            }
        }
        out
    }

    unsafe fn adapter_facts(adapter: &IDXGIAdapter1) -> Option<Adapter> {
        let desc = unsafe { adapter.GetDesc1() }.ok()?;
        let mut outputs = Vec::new();
        let mut j = 0;
        while let Ok(output) = unsafe { adapter.EnumOutputs(j) } {
            j += 1;
            let Ok(o6) = output.cast::<IDXGIOutput6>() else { continue };
            let Ok(d) = (unsafe { o6.GetDesc1() }) else { continue };
            if !d.AttachedToDesktop.as_bool() {
                continue;
            }
            let r = d.DesktopCoordinates;
            outputs.push(Output {
                rect: (r.left, r.top, r.right, r.bottom),
                hdr_on: d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,
                device: d.DeviceName.to_vec(),
            });
        }
        Some(Adapter {
            name: wide_to_string(&desc.Description),
            vendor_id: desc.VendorId,
            vram: desc.DedicatedVideoMemory as u64,
            software: desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0,
            outputs,
        })
    }

    fn monitor(o: &Output) -> Option<Monitor> {
        let (l, t, r, b) = o.rect;
        let (width, height) = (r.checked_sub(l)?, b.checked_sub(t)?);
        if width <= 0 || height <= 0 {
            return None;
        }
        let mut name = o.device.clone();
        if name.last() != Some(&0) {
            name.push(0);
        }
        let mut mode = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
        // SAFETY: `name` is NUL-terminated and `mode` sized as the call expects.
        let ok = unsafe { EnumDisplaySettingsW(PCWSTR(name.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode) };
        let refresh_hz = if ok.as_bool() { mode.dmDisplayFrequency } else { 0 };
        Some(Monitor { width: width as u32, height: height as u32, refresh_hz, hdr_on: o.hdr_on })
    }

    /// Installed RAM: `GetPhysicallyInstalledSystemMemory` (the modules, so 64 GB gives 64),
    /// else `GlobalMemoryStatusEx` (what Windows can use, a little less).
    fn ram_gib() -> f64 {
        let mut kb = 0u64;
        // SAFETY: writes one u64.
        if unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) }.is_ok() && kb > 0 {
            return kb as f64 / (1024.0 * 1024.0);
        }
        let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: `m` is a MEMORYSTATUSEX with its length set.
        match unsafe { GlobalMemoryStatusEx(&mut m) } {
            Ok(()) => m.ullTotalPhys as f64 / GIB,
            Err(_) => 0.0,
        }
    }

    fn x64() -> bool {
        let mut info = SYSTEM_INFO::default();
        // SAFETY: fills the given SYSTEM_INFO.
        unsafe { GetNativeSystemInfo(&mut info) };
        // SAFETY: the union's processor-architecture view, as GetNativeSystemInfo fills it.
        unsafe { info.Anonymous.Anonymous.wProcessorArchitecture == PROCESSOR_ARCHITECTURE_AMD64 }
    }

    const CURRENT_VERSION: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn reg_string(value: &str) -> Option<String> {
        let (key, value) = (wide(CURRENT_VERSION), wide(value));
        let mut buf = [0u16; 256];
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
        err.is_ok().then(|| wide_to_string(&buf))
    }

    fn reg_dword(value: &str) -> Option<u32> {
        let (key, value) = (wide(CURRENT_VERSION), wide(value));
        let mut data = 0u32;
        let mut size = 4u32;
        // SAFETY: `data` holds the 4 bytes of a DWORD; the strings are NUL-terminated.
        let err = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some((&mut data as *mut u32).cast()),
                Some(&mut size),
            )
        };
        err.is_ok().then_some(data)
    }

    fn windows_version() -> String {
        let product = reg_string("ProductName").unwrap_or_default();
        let major = super::windows_major(reg_dword("CurrentMajorVersionNumber"), reg_string("CurrentVersion").as_deref());
        let minor = reg_dword("CurrentMinorVersionNumber").unwrap_or(0);
        let build = reg_string("CurrentBuildNumber").or_else(|| reg_string("CurrentBuild")).and_then(|b| b.parse().ok()).unwrap_or(0);
        windows_name(&product, major, minor, build)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_15_9_is_x() {
        assert_eq!(vram_tier(15.9), VramTier::X);
        assert_eq!(vram_tier(14.5), VramTier::X);
        assert_eq!(vram_tier(24.0), VramTier::X);
    }

    #[test]
    fn tier_12_is_twelve() {
        assert_eq!(vram_tier(12.0), VramTier::Twelve);
        assert_eq!(vram_tier(11.0), VramTier::Twelve);
        assert_eq!(vram_tier(10.5), VramTier::Twelve);
    }

    #[test]
    fn tier_10_is_eight() {
        assert_eq!(vram_tier(10.0), VramTier::Eight);
        assert_eq!(vram_tier(7.8), VramTier::Eight);
        assert_eq!(vram_tier(6.5), VramTier::Eight);
    }

    #[test]
    fn tier_6_is_low() {
        assert_eq!(vram_tier(6.0), VramTier::Low);
        assert_eq!(vram_tier(6.4), VramTier::Low);
        assert_eq!(vram_tier(0.0), VramTier::Low);
        assert_eq!(vram_tier(f64::NAN), VramTier::Low);
    }

    #[test]
    fn tier_14_4_is_twelve() {
        assert_eq!(vram_tier(14.4), VramTier::Twelve);
    }

    #[test]
    fn rtx_gen_parses() {
        assert_eq!(rtx_gen("NVIDIA GeForce RTX 5080"), Some(50));
        assert_eq!(rtx_gen("RTX 3060 Ti"), Some(30));
        assert_eq!(rtx_gen("NVIDIA GeForce RTX 4070 Laptop GPU"), Some(40));
        assert_eq!(rtx_gen("NVIDIA GeForce RTX 2080 SUPER"), Some(20));
        assert_eq!(rtx_gen("NVIDIA GeForce GTX 1080"), None);
        assert_eq!(rtx_gen("GTX 1080"), None);
        assert_eq!(rtx_gen("AMD Radeon RX 7900 XTX"), None);
        assert_eq!(rtx_gen("NVIDIA RTX A4000"), None);
        assert_eq!(rtx_gen(""), None);
        // Turing workstation cards: no DLSS frame generation
        for name in ["Quadro RTX 4000", "Quadro RTX 5000", "NVIDIA Quadro RTX 6000", "Quadro RTX 8000"] {
            assert_eq!(rtx_gen(name), None, "{name}");
        }
        // Ada / Blackwell workstation cards
        for name in [
            "NVIDIA RTX 5000 Ada Generation",
            "NVIDIA RTX 2000 Ada Generation",
            "NVIDIA RTX 4500 Ada Generation",
            "NVIDIA RTX 5880 Ada Generation",
            "NVIDIA RTX PRO 6000 Blackwell Workstation Edition",
        ] {
            assert_eq!(rtx_gen(name), None, "{name}");
        }
        assert_eq!(rtx_gen("NVIDIA TITAN RTX"), Some(20));
        assert_eq!(rtx_gen("NVIDIA GeForce RTX 3050"), Some(30));
        assert_eq!(rtx_gen("NVIDIA GeForce RTX 5090"), Some(50));
    }

    fn adapter(name: &str, vram_gib: u64, software: bool, outputs: Vec<Output>) -> Adapter {
        Adapter { name: name.into(), vendor_id: 0, vram: vram_gib << 30, software, outputs }
    }

    fn output(left: i32, top: i32, w: i32, h: i32, hdr_on: bool) -> Output {
        Output { rect: (left, top, left + w, top + h), hdr_on, device: Vec::new() }
    }

    /// Review focus: an iGPU plus a dGPU, and a software adapter, pick the biggest real one.
    #[test]
    fn biggest_non_software_adapter_wins() {
        let list = vec![
            adapter("Intel UHD", 1, false, vec![output(0, 0, 1920, 1080, false)]),
            adapter("Microsoft Basic Render Driver", 64, true, vec![]),
            adapter("RTX 5080", 16, false, vec![]),
        ];
        assert_eq!(main_adapter(&list).unwrap().name, "RTX 5080");
        assert_eq!(main_adapter(&[adapter("soft", 8, true, vec![])]), None);
        assert_eq!(main_adapter(&[]), None);
    }

    #[test]
    fn monitor_prefers_main_adapters_primary_output() {
        let second = output(-2560, 0, 2560, 1440, false);
        let primary = output(0, 0, 5120, 1440, true);
        let main = adapter("dGPU", 16, false, vec![second.clone(), primary.clone()]);
        let list = vec![main.clone()];
        assert_eq!(monitor_output(&list, Some(&list[0])), Some(&primary));
        // no primary among its outputs: the first
        let lone = vec![adapter("dGPU", 16, false, vec![second.clone()])];
        assert_eq!(monitor_output(&lone, Some(&lone[0])), Some(&second));
        // laptop: the dGPU has no outputs, the iGPU drives the primary panel
        let laptop = vec![
            adapter("iGPU", 1, false, vec![output(1920, 0, 1920, 1080, false), output(0, 0, 1920, 1080, true)]),
            adapter("dGPU", 8, false, vec![]),
        ];
        assert_eq!(monitor_output(&laptop, main_adapter(&laptop)).unwrap().rect, (0, 0, 1920, 1080));
        assert_eq!(monitor_output(&[], None), None);
    }

    #[test]
    fn windows_name_fixes_product_name_on_11() {
        assert_eq!(windows_name("Windows 10 Pro", 10, 0, 26300), "Windows 11 Pro 10.0.26300");
        assert_eq!(windows_name("Windows 10 Home", 10, 0, 19045), "Windows 10 Home 10.0.19045");
        assert_eq!(windows_name("", 10, 0, 0), "Windows");
    }

    #[test]
    fn windows_major_from_registry() {
        // Windows 10 and 11 have CurrentMajorVersionNumber (CurrentVersion stays "6.3")
        assert_eq!(windows_major(Some(10), Some("6.3")), 10);
        // Windows 7 and 8.1 only have CurrentVersion
        assert_eq!(windows_major(None, Some("6.1")), 6);
        assert_eq!(windows_major(None, Some("6.3")), 6);
        assert_eq!(windows_major(None, None), 0);
        assert_eq!(windows_major(None, Some("")), 0);
    }

    #[test]
    fn hardware_serializes() {
        let json = serde_json::to_value(Hardware::default()).unwrap();
        assert_eq!(json["vendor"], "other");
        assert!(json["monitor"].is_null());
        assert_eq!(serde_json::to_value(VramTier::Twelve).unwrap(), "twelve");
    }

    #[test]
    fn detect_does_not_panic() {
        let hw = detect();
        println!("{hw:#?}");
        // A CI runner has no real GPU (software adapter only): skip the GPU-dependent check there.
        if std::env::var_os("CI").is_none() {
            assert!(hw.vram_gib > 0.0 || hw.vendor == Vendor::Other, "{hw:?}");
        }
        assert!(hw.cores >= 1);
        assert!(!hw.windows.is_empty());
        #[cfg(windows)]
        assert!(hw.windows_major >= 6, "{hw:?}");
    }
}
