//! Connected game controllers for the Start page's status line: Xbox pads through XInput
//! (xinput1_4.dll loaded by its full System32 path: VISE puts its own xinput1_4.dll proxy next
//! to larp.exe), Sony, Nintendo and other pads through the HID device list. `detect` never
//! panics; anything it cannot read is left out.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Xbox,
    Dualsense,
    DualsenseEdge,
    Dualshock4,
    SwitchPro,
    Generic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Connection {
    Usb,
    Bluetooth,
    /// A wireless receiver/adapter, or an XInput pad that is not wired (XInput does not say
    /// whether that is Bluetooth or the Xbox adapter).
    Wireless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Battery {
    Wired,
    Empty,
    Low,
    Medium,
    Full,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Gamepad {
    pub kind: Kind,
    pub name: String,
    pub connection: Option<Connection>,
    pub battery: Option<Battery>,
}

const VID_MICROSOFT: u16 = 0x045E;
const VID_SONY: u16 = 0x054C;
const VID_NINTENDO: u16 = 0x057E;
/// HID usage page "Generic Desktop" and its usages joystick (4) and gamepad (5).
const PAGE_GENERIC_DESKTOP: u16 = 0x01;
const USAGE_JOYSTICK: u16 = 0x04;
const USAGE_GAMEPAD: u16 = 0x05;

/// What a HID device is, from its vendor and product id and its top-level usage (page, usage;
/// None when it could not be read). Known Sony and Nintendo pads by id; any other joystick or
/// gamepad is `Generic`. Microsoft's game controllers are None: Xbox pads come from XInput,
/// and listing their HID side too would show them twice. Anything that is no game controller
/// is None.
pub fn classify(vid: u16, pid: u16, usage: Option<(u16, u16)>) -> Option<(Kind, &'static str)> {
    let pad_usage = matches!(usage, Some((PAGE_GENERIC_DESKTOP, USAGE_JOYSTICK | USAGE_GAMEPAD)));
    // a known pad's other collections (touchpad, vendor pages) are not the pad
    let known_ok = usage.is_none() || pad_usage;
    let known = match (vid, pid) {
        (VID_SONY, 0x0CE6) => Some((Kind::Dualsense, "DualSense")),
        (VID_SONY, 0x0DF2) => Some((Kind::DualsenseEdge, "DualSense Edge")),
        (VID_SONY, 0x05C4 | 0x09CC) => Some((Kind::Dualshock4, "DualShock 4")),
        (VID_SONY, 0x0BA0) => Some((Kind::Dualshock4, "DualShock 4 (USB wireless adapter)")),
        (VID_NINTENDO, 0x2009) => Some((Kind::SwitchPro, "Switch Pro Controller")),
        _ => None,
    };
    if let Some(k) = known {
        return known_ok.then_some(k);
    }
    if vid == VID_MICROSOFT || !pad_usage {
        return None;
    }
    Some((Kind::Generic, "Gamepad"))
}

/// USB or Bluetooth from a HID device interface path: Bluetooth HID paths carry the HID
/// service class `{00001124-…}` (classic) or `{00001812-…}` (LE) and a `_vid&0002…` vendor;
/// USB ones start with `\\?\hid#vid_`. None for anything else (virtual devices).
pub fn connection_from_path(path: &str) -> Option<Connection> {
    let p = path.to_ascii_lowercase();
    if p.contains("{00001124-0000-1000-8000-00805f9b34fb}")
        || p.contains("{00001812-0000-1000-8000-00805f9b34fb}")
        || p.contains("_vid&0002")
    {
        Some(Connection::Bluetooth)
    } else if p.contains("hid#vid_") {
        Some(Connection::Usb)
    } else {
        None
    }
}

/// Vendor and product id from a HID device path (`vid_054c&pid_0ce6` for USB,
/// `_vid&0002054c_pid&0ce6` for Bluetooth); the fallback when the device cannot be opened.
pub fn ids_from_path(path: &str) -> Option<(u16, u16)> {
    let p = path.to_ascii_lowercase();
    let hex4 = |s: &str| s.get(..4).and_then(|h| u16::from_str_radix(h, 16).ok());
    let vid = if let Some(i) = p.find("vid_") {
        hex4(&p[i + 4..])?
    } else {
        // Bluetooth: `vid&` + 4 hex digits of the vendor id source + 4 of the id
        let i = p.find("vid&")?;
        hex4(p.get(i + 8..)?)?
    };
    let pid = match p.find("pid_") {
        Some(i) => hex4(&p[i + 4..])?,
        None => hex4(&p[p.find("pid&")? + 4..])?,
    };
    Some((vid, pid))
}

/// The device a HID collection belongs to: the path's hardware id without its `&colNN` part
/// and its instance id without the last (collection) number.
fn device_key(path: &str) -> String {
    let p = path.to_ascii_lowercase();
    let parts: Vec<&str> = p.split('#').collect();
    let hwid = parts.get(1).copied().unwrap_or("");
    let hwid = hwid.split('&').filter(|s| !s.starts_with("col")).collect::<Vec<_>>().join("&");
    let inst = parts.get(2).copied().unwrap_or("");
    let inst = inst.rsplit_once('&').map_or(inst, |(head, _)| head);
    format!("{hwid}#{inst}")
}

/// XInput battery information (type, level) as the status line shows it.
pub fn battery_from_xinput(kind: u8, level: u8) -> Option<Battery> {
    match kind {
        1 => Some(Battery::Wired),
        2 | 3 => Some(match level {
            0 => Battery::Empty,
            1 => Battery::Low,
            2 => Battery::Medium,
            _ => Battery::Full,
        }),
        _ => None,
    }
}

/// One HID top-level collection: interface path, vendor and product id, (usage page, usage).
pub struct HidDevice {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub usage: Option<(u16, u16)>,
}

/// The pads among the HID collections (`classify`), one per device. A generic joystick or
/// gamepad collection of a device that is also a keyboard or mouse (some keyboard receivers
/// carry one) is no pad.
pub fn pick_hid(devices: &[HidDevice]) -> Vec<Gamepad> {
    let kbm: std::collections::BTreeSet<(u16, u16)> =
        devices.iter().filter(|d| matches!(d.usage, Some((PAGE_GENERIC_DESKTOP, 0x02 | 0x06)))).map(|d| (d.vid, d.pid)).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for d in devices {
        let Some((kind, name)) = classify(d.vid, d.pid, d.usage) else { continue };
        if kind == Kind::Generic && kbm.contains(&(d.vid, d.pid)) {
            continue;
        }
        if !seen.insert(device_key(&d.path)) {
            continue;
        }
        let connection = if (d.vid, d.pid) == (VID_SONY, 0x0BA0) { Some(Connection::Wireless) } else { connection_from_path(&d.path) };
        out.push(Gamepad { kind, name: name.into(), connection, battery: None });
    }
    out
}

/// The connected controllers: XInput pads first (slot order), then HID pads.
pub fn detect() -> Vec<Gamepad> {
    #[cfg(windows)]
    {
        let mut out = win::xinput_pads();
        out.extend(win::hid_pads());
        out
    }
    #[cfg(not(windows))]
    {
        crate::linux::gamepads()
    }
}

#[tauri::command]
pub async fn list_gamepads() -> Vec<Gamepad> {
    tauri::async_runtime::spawn_blocking(detect).await.unwrap_or_default()
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::OnceLock;

    type Handle = isize;
    /// (vendor id, product id) and (usage page, usage)
    type Ids = (u16, u16);
    type Usage = (u16, u16);
    const INVALID_HANDLE: Handle = -1;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    #[derive(Default)]
    struct XInputState {
        packet: u32,
        buttons: u16,
        left_trigger: u8,
        right_trigger: u8,
        thumbs: [i16; 4],
    }

    #[repr(C)]
    #[derive(Default)]
    struct XInputBattery {
        kind: u8,
        level: u8,
    }

    #[repr(C)]
    struct DeviceInterfaceData {
        size: u32,
        class: Guid,
        flags: u32,
        reserved: usize,
    }

    #[repr(C)]
    #[derive(Default)]
    struct HidAttributes {
        size: u32,
        vendor: u16,
        product: u16,
        version: u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
        fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> Handle;
        fn GetProcAddress(module: Handle, name: *const u8) -> *const c_void;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *const c_void,
            disposition: u32,
            flags: u32,
            template: Handle,
        ) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
    }

    #[link(name = "setupapi")]
    extern "system" {
        fn SetupDiGetClassDevsW(class: *const Guid, enumerator: *const u16, parent: Handle, flags: u32) -> Handle;
        fn SetupDiEnumDeviceInterfaces(
            set: Handle,
            info: *const c_void,
            class: *const Guid,
            index: u32,
            data: *mut DeviceInterfaceData,
        ) -> i32;
        fn SetupDiGetDeviceInterfaceDetailW(
            set: Handle,
            data: *const DeviceInterfaceData,
            detail: *mut c_void,
            size: u32,
            required: *mut u32,
            info: *mut c_void,
        ) -> i32;
        fn SetupDiDestroyDeviceInfoList(set: Handle) -> i32;
    }

    #[link(name = "hid")]
    extern "system" {
        fn HidD_GetHidGuid(guid: *mut Guid);
        fn HidD_GetAttributes(device: Handle, attributes: *mut HidAttributes) -> u8;
        fn HidD_GetPreparsedData(device: Handle, data: *mut isize) -> u8;
        fn HidD_FreePreparsedData(data: isize) -> u8;
        fn HidP_GetCaps(data: isize, caps: *mut [u16; 32]) -> i32;
    }

    type GetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
    type GetBattery = unsafe extern "system" fn(u32, u8, *mut XInputBattery) -> u32;

    struct XInput {
        get_state: GetState,
        get_battery: Option<GetBattery>,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// System32\xinput1_4.dll, loaded once by its full path (never a copy next to the exe).
    fn xinput() -> Option<&'static XInput> {
        static LIB: OnceLock<Option<XInput>> = OnceLock::new();
        LIB.get_or_init(|| unsafe {
            let mut buf = [0u16; 260];
            let n = GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) as usize;
            if n == 0 || n >= buf.len() {
                return None;
            }
            let dir = String::from_utf16_lossy(&buf[..n]);
            let path = wide(&format!("{}\\xinput1_4.dll", dir.trim_end_matches('\\')));
            let module = LoadLibraryExW(path.as_ptr(), 0, 0);
            if module == 0 {
                return None;
            }
            let state = GetProcAddress(module, c"XInputGetState".as_ptr().cast());
            if state.is_null() {
                return None;
            }
            let battery = GetProcAddress(module, c"XInputGetBatteryInformation".as_ptr().cast());
            Some(XInput {
                get_state: std::mem::transmute::<*const c_void, GetState>(state),
                get_battery: (!battery.is_null()).then(|| std::mem::transmute::<*const c_void, GetBattery>(battery)),
            })
        })
        .as_ref()
    }

    pub fn xinput_pads() -> Vec<Gamepad> {
        let Some(x) = xinput() else { return Vec::new() };
        let mut out = Vec::new();
        for slot in 0..4u32 {
            let mut st = XInputState::default();
            // ERROR_SUCCESS: a pad is in this slot
            if unsafe { (x.get_state)(slot, &mut st) } != 0 {
                continue;
            }
            let battery = x.get_battery.and_then(|f| {
                let mut b = XInputBattery::default();
                // BATTERY_DEVTYPE_GAMEPAD
                (unsafe { f(slot, 0, &mut b) } == 0).then(|| battery_from_xinput(b.kind, b.level)).flatten()
            });
            let connection = battery.map(|b| if b == Battery::Wired { Connection::Usb } else { Connection::Wireless });
            out.push(Gamepad { kind: Kind::Xbox, name: "Xbox controller".into(), connection, battery });
        }
        out
    }

    /// Vendor/product id and top-level usage of a HID device, read without access rights
    /// (query only); None when it cannot be opened.
    fn hid_info(path: &[u16]) -> Option<(Ids, Option<Usage>)> {
        unsafe {
            // access 0, share read+write, OPEN_EXISTING
            let h = CreateFileW(path.as_ptr(), 0, 3, std::ptr::null(), 3, 0, 0);
            if h == INVALID_HANDLE || h == 0 {
                return None;
            }
            let mut attr = HidAttributes { size: std::mem::size_of::<HidAttributes>() as u32, ..Default::default() };
            let ids = (HidD_GetAttributes(h, &mut attr) != 0).then_some((attr.vendor, attr.product));
            let mut usage = None;
            let mut pre = 0isize;
            if HidD_GetPreparsedData(h, &mut pre) != 0 {
                let mut caps = [0u16; 32];
                // HIDP_STATUS_SUCCESS
                if HidP_GetCaps(pre, &mut caps) == 0x0011_0000 {
                    usage = Some((caps[1], caps[0]));
                }
                HidD_FreePreparsedData(pre);
            }
            CloseHandle(h);
            ids.map(|i| (i, usage))
        }
    }

    pub fn hid_pads() -> Vec<Gamepad> {
        let mut found = Vec::new();
        unsafe {
            let mut guid = Guid::default();
            HidD_GetHidGuid(&mut guid);
            // DIGCF_PRESENT | DIGCF_DEVICEINTERFACE
            let set = SetupDiGetClassDevsW(&guid, std::ptr::null(), 0, 0x02 | 0x10);
            if set == INVALID_HANDLE || set == 0 {
                return Vec::new();
            }
            for index in 0..256u32 {
                let mut data = DeviceInterfaceData {
                    size: std::mem::size_of::<DeviceInterfaceData>() as u32,
                    class: Guid::default(),
                    flags: 0,
                    reserved: 0,
                };
                if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &guid, index, &mut data) == 0 {
                    break;
                }
                let mut need = 0u32;
                SetupDiGetDeviceInterfaceDetailW(set, &data, std::ptr::null_mut(), 0, &mut need, std::ptr::null_mut());
                if !(8..=64 * 1024).contains(&need) {
                    continue;
                }
                // SP_DEVICE_INTERFACE_DETAIL_DATA_W: cbSize (8 on 64-bit, 6 on 32-bit), then the path
                let mut buf = vec![0u32; (need as usize).div_ceil(4)];
                buf[0] = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
                if SetupDiGetDeviceInterfaceDetailW(set, &data, buf.as_mut_ptr().cast(), need, std::ptr::null_mut(), std::ptr::null_mut())
                    == 0
                {
                    continue;
                }
                let words = std::slice::from_raw_parts(buf.as_ptr().cast::<u16>().add(2), (need as usize - 4) / 2);
                let len = words.iter().position(|&c| c == 0).unwrap_or(words.len());
                let path = String::from_utf16_lossy(&words[..len]);
                let mut wpath = words[..len].to_vec();
                wpath.push(0);
                let (ids, usage) = match hid_info(&wpath) {
                    Some((ids, usage)) => (Some(ids), usage),
                    None => (ids_from_path(&path), None),
                };
                let Some((vid, pid)) = ids else { continue };
                found.push(HidDevice { path, vid, pid, usage });
            }
            SetupDiDestroyDeviceInfoList(set);
        }
        pick_hid(&found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAD: Option<(u16, u16)> = Some((0x01, 0x05));
    const STICK: Option<(u16, u16)> = Some((0x01, 0x04));

    #[test]
    fn classify_known_pads() {
        assert_eq!(classify(0x054C, 0x0CE6, PAD), Some((Kind::Dualsense, "DualSense")));
        assert_eq!(classify(0x054C, 0x0DF2, PAD), Some((Kind::DualsenseEdge, "DualSense Edge")));
        assert_eq!(classify(0x054C, 0x05C4, PAD), Some((Kind::Dualshock4, "DualShock 4")));
        assert_eq!(classify(0x054C, 0x09CC, PAD), Some((Kind::Dualshock4, "DualShock 4")));
        assert_eq!(classify(0x054C, 0x0BA0, PAD).map(|k| k.0), Some(Kind::Dualshock4));
        assert_eq!(classify(0x057E, 0x2009, STICK), Some((Kind::SwitchPro, "Switch Pro Controller")));
        // usage unknown (device could not be opened): the id is enough
        assert_eq!(classify(0x054C, 0x0CE6, None).map(|k| k.0), Some(Kind::Dualsense));
        // a known pad's non-pad collection is left out
        assert_eq!(classify(0x054C, 0x0CE6, Some((0xFF00, 0x01))), None);
    }

    #[test]
    fn classify_unknown_and_microsoft() {
        assert_eq!(classify(0x2DC8, 0x6001, PAD), Some((Kind::Generic, "Gamepad")));
        assert_eq!(classify(0x1234, 0x5678, STICK), Some((Kind::Generic, "Gamepad")));
        // keyboard, mouse, unknown usage
        assert_eq!(classify(0x1234, 0x5678, Some((0x01, 0x06))), None);
        assert_eq!(classify(0x1234, 0x5678, Some((0x01, 0x02))), None);
        assert_eq!(classify(0x1234, 0x5678, None), None);
        // Xbox pads via XInput only
        assert_eq!(classify(0x045E, 0x0B13, PAD), None);
        assert_eq!(classify(0x045E, 0x02FF, STICK), None);
        // other Sony / Nintendo devices are generic only if they are pads
        assert_eq!(classify(0x054C, 0x0268, PAD).map(|k| k.0), Some(Kind::Generic));
        assert_eq!(classify(0x057E, 0x0306, Some((0x01, 0x02))), None);
    }

    #[test]
    fn paths() {
        let usb = r"\\?\hid#vid_054c&pid_0ce6&mi_03#8&2a1b3c4d&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        let bt = r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0ce6#9&1234abcd&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(connection_from_path(usb), Some(Connection::Usb));
        assert_eq!(connection_from_path(bt), Some(Connection::Bluetooth));
        assert_eq!(connection_from_path(r"\\?\hid#virtualpad#1"), None);
        assert_eq!(ids_from_path(usb), Some((0x054C, 0x0CE6)));
        assert_eq!(ids_from_path(bt), Some((0x054C, 0x0CE6)));
        assert_eq!(ids_from_path(r"\\?\hid#virtualpad#1"), None);
        assert_eq!(
            device_key(r"\\?\hid#vid_1234&pid_5678&col01#7&1a2b&0&0000#{x}"),
            device_key(r"\\?\HID#VID_1234&PID_5678&Col02#7&1A2B&0&0001#{x}")
        );
        // two pads of the same model stay two
        assert_ne!(device_key(r"\\?\hid#vid_1234&pid_5678#7&1a2b&0&0000#{x}"), device_key(r"\\?\hid#vid_1234&pid_5678#7&3c4d&0&0000#{x}"));
    }

    #[test]
    fn pick_hid_skips_keyboard_pads_and_duplicates() {
        let dev = |path: &str, vid, pid, usage| HidDevice { path: path.into(), vid, pid, usage: Some(usage) };
        let found = vec![
            // a keyboard receiver with a game controller collection
            dev(r"\\?\hid#vid_3434&pid_d030&mi_00#a&1&0&0000#{x}", 0x3434, 0xD030, (0x01, 0x06)),
            dev(r"\\?\hid#vid_3434&pid_d030&mi_01&col02#a&2&0&0001#{x}", 0x3434, 0xD030, (0x01, 0x05)),
            dev(r"\\?\hid#vid_054c&pid_0ce6&mi_03#8&3&0&0000#{x}", 0x054C, 0x0CE6, (0x01, 0x05)),
            dev(r"\\?\hid#vid_2dc8&pid_6001&col01#7&4&0&0000#{x}", 0x2DC8, 0x6001, (0x01, 0x05)),
            dev(r"\\?\hid#vid_2dc8&pid_6001&col02#7&4&0&0001#{x}", 0x2DC8, 0x6001, (0x01, 0x04)),
        ];
        let pads = pick_hid(&found);
        let kinds: Vec<_> = pads.iter().map(|p| (p.kind, p.connection)).collect();
        assert_eq!(kinds, vec![(Kind::Dualsense, Some(Connection::Usb)), (Kind::Generic, Some(Connection::Usb))]);
    }

    #[test]
    fn battery_levels() {
        assert_eq!(battery_from_xinput(1, 0), Some(Battery::Wired));
        assert_eq!(battery_from_xinput(2, 0), Some(Battery::Empty));
        assert_eq!(battery_from_xinput(3, 1), Some(Battery::Low));
        assert_eq!(battery_from_xinput(2, 2), Some(Battery::Medium));
        assert_eq!(battery_from_xinput(2, 3), Some(Battery::Full));
        assert_eq!(battery_from_xinput(0, 3), None);
        assert_eq!(battery_from_xinput(0xFF, 3), None);
    }

    #[test]
    fn serialized_shape() {
        let p =
            Gamepad { kind: Kind::DualsenseEdge, name: "DualSense Edge".into(), connection: Some(Connection::Bluetooth), battery: None };
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            r#"{"kind":"dualsense_edge","name":"DualSense Edge","connection":"bluetooth","battery":null}"#
        );
        assert_eq!(serde_json::to_string(&Kind::SwitchPro).unwrap(), r#""switch_pro""#);
        assert_eq!(serde_json::to_string(&Kind::Dualshock4).unwrap(), r#""dualshock4""#);
    }

    /// Runs the real detection on this PC: `cargo test detect_on_this_pc -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn detect_on_this_pc() {
        let t = std::time::Instant::now();
        let pads = detect();
        let first = t.elapsed();
        let t = std::time::Instant::now();
        let again = detect();
        println!("first {first:?}, again {:?}: {pads:#?}", t.elapsed());
        assert_eq!(pads, again);
    }
}
