//! The screen the game opens on (Start page). larp has no such option: its window opens on the
//! main screen, and borderless covers the screen the window is on. So the launcher moves the
//! window right after it appears (`place`), gives larp an output size that fits that screen for
//! this run (`resolution_for`) and leaves HDR out when the screen does not show it. Windows
//! only: a Wayland client cannot place another program's window.

use serde::{Deserialize, Serialize};

/// The chosen screen in launcher.json.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// Windows' device path of the monitor: the same after a restart and on any `\\.\DISPLAYn`.
    pub id: String,
    /// Its name, to show while it is not connected.
    pub name: String,
    /// The output size the user picked for it, one of `sizes_for`; None: the launcher's own pick.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<String>,
}

/// A connected screen; place and size in real pixels.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub id: String,
    /// The monitor's own name; "" when it reports none.
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
    pub hdr_on: bool,
}

/// The chosen screen when it is connected.
pub fn chosen<'a>(choice: Option<&Choice>, screens: &'a [Screen]) -> Option<&'a Screen> {
    let c = choice?;
    screens.iter().find(|s| s.id.eq_ignore_ascii_case(&c.id))
}

fn size_of(value: &str) -> Option<(u32, u32)> {
    let (w, h) = value.trim().split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

/// Whether a size suits `screen`: another shape would be stretched, a larger one is wasted.
fn fits(screen: &Screen, (w, h): (u32, u32)) -> bool {
    let (sw, sh, w, h) = (u64::from(screen.width), u64::from(screen.height), u64::from(w), u64::from(h));
    // the same shape within 3 %: 1366x768 is not exactly 16:9
    w <= sw && h <= sh && (w * sh).abs_diff(h * sw) * 100 <= 3 * h * sw
}

/// larp's output sizes (`all`) that suit `screen`, the largest first. Empty when larp has none of
/// its shape (5:4).
pub fn sizes_for(screen: &Screen, all: &[String]) -> Vec<String> {
    let mut sizes: Vec<(u32, u32)> = all.iter().filter_map(|s| size_of(s)).filter(|s| fits(screen, *s)).collect();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    sizes.into_iter().map(|(w, h)| format!("{w}x{h}")).collect()
}

/// The output size for this run (`LARP_RESOLUTION`): the user's `picked` one for this screen, else
/// the largest that suits it when the one in settings.ini (`current`) does not, or is none the
/// installed larp takes (`all`). None keeps
/// `current`, also when larp has no size of that screen's shape.
pub fn resolution_for(screen: &Screen, picked: Option<&str>, current: &str, all: &[String]) -> Option<String> {
    let sizes = sizes_for(screen, all);
    if let Some(p) = picked.filter(|p| sizes.iter().any(|s| s == p)) {
        return Some(p.to_string());
    }
    if all.iter().any(|a| a == current) && size_of(current).is_some_and(|s| fits(screen, s)) {
        return None;
    }
    sizes.into_iter().next()
}

/// Where a window goes: (x, y, size). `size` None keeps the window's own. A borderless window
/// covers the screen; one with a frame keeps its size unless it is larger than the screen, as it
/// would then count as being on the neighbour.
#[cfg_attr(not(windows), allow(dead_code))]
fn target(screen: &Screen, window: (u32, u32), borderless: bool) -> (i32, i32, Option<(u32, u32)>) {
    let size = if borderless {
        Some((screen.width, screen.height))
    } else if window.0 > screen.width || window.1 > screen.height {
        Some((window.0.min(screen.width), window.1.min(screen.height)))
    } else {
        None
    };
    (screen.x, screen.y, size)
}

#[cfg(not(windows))]
pub fn list() -> Vec<Screen> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn numbered() -> Vec<Screen> {
    Vec::new()
}

#[cfg(windows)]
pub use win::{list, numbered, place};

#[cfg(windows)]
mod win {
    use super::{target, Screen};
    use std::time::{Duration, Instant};
    use windows::core::{BOOL, PCWSTR};
    use windows::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
        DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    };
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WAIT_TIMEOUT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromWindow, DEVMODEW, ENUM_CURRENT_SETTINGS, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    use windows::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetWindowPos,
        GWL_STYLE, GW_OWNER, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION,
    };

    fn text(w: &[u16]) -> String {
        let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
        String::from_utf16_lossy(&w[..end]).trim().to_string()
    }

    fn paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
        let (mut np, mut nm) = (0u32, 0u32);
        // SAFETY: the counts are written, then buffers of those sizes are filled.
        unsafe {
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
                return Vec::new();
            }
            let mut p = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut m = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, p.as_mut_ptr(), &mut nm, m.as_mut_ptr(), None).is_err() {
                return Vec::new();
            }
            p.truncate(np as usize);
            p
        }
    }

    /// The connected screens, the main one first, then from left to right. Screens that show the
    /// same picture count once.
    pub fn list() -> Vec<Screen> {
        let mut out: Vec<Screen> = with_devices().into_iter().map(|(_, s)| s).collect();
        out.sort_by_key(|s| (!s.primary, s.x, s.y));
        out
    }

    /// The same screens in the order larp-more-better numbers them: the main one, then by Windows'
    /// name (`\\.\DISPLAYn`).
    pub fn numbered() -> Vec<Screen> {
        let mut out = with_devices();
        out.sort_by_key(|(device, s)| (!s.primary, device.to_ascii_lowercase()));
        out.into_iter().map(|(_, s)| s).collect()
    }

    fn with_devices() -> Vec<(String, Screen)> {
        let hdr = crate::hardware::hdr_outputs();
        let mut out: Vec<(String, Screen)> = Vec::new();
        for p in paths() {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: p.sourceInfo.adapterId,
                    id: p.sourceInfo.id,
                },
                ..Default::default()
            };
            let mut monitor = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: p.targetInfo.adapterId,
                    id: p.targetInfo.id,
                },
                ..Default::default()
            };
            let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
            // SAFETY: each header names its struct's type and size; the device name Windows
            // filled in is NUL-terminated.
            let place = unsafe {
                if DisplayConfigGetDeviceInfo(&mut source.header) != 0 || DisplayConfigGetDeviceInfo(&mut monitor.header) != 0 {
                    continue;
                }
                if !EnumDisplaySettingsW(PCWSTR(source.viewGdiDeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode).as_bool() {
                    continue;
                }
                mode.Anonymous1.Anonymous2.dmPosition
            };
            let id = text(&monitor.monitorDevicePath);
            if id.is_empty() || out.iter().any(|(_, s)| (s.x, s.y) == (place.x, place.y)) {
                continue;
            }
            let device = text(&source.viewGdiDeviceName);
            let hdr_on = hdr.contains(&device);
            let screen = Screen {
                id,
                name: text(&monitor.monitorFriendlyDeviceName),
                x: place.x,
                y: place.y,
                width: mode.dmPelsWidth,
                height: mode.dmPelsHeight,
                primary: (place.x, place.y) == (0, 0),
                hdr_on,
            };
            out.push((device, screen));
        }
        out
    }

    struct Search {
        pid: u32,
        best: Option<(HWND, i64)>,
    }

    /// The largest visible window of its own (no dialog of another window) of the process.
    unsafe extern "system" fn look(hwnd: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `search` is the `Search` `window_of` passes to EnumWindows, alive meanwhile.
        unsafe {
            let s = &mut *(search.0 as *mut Search);
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let mut r = RECT::default();
            if pid == s.pid
                && IsWindowVisible(hwnd).as_bool()
                && GetWindow(hwnd, GW_OWNER).map_or(true, |o| o.is_invalid())
                && GetWindowRect(hwnd, &mut r).is_ok()
            {
                let (w, h) = (i64::from(r.right - r.left), i64::from(r.bottom - r.top));
                // a minimized window counts too, so that no other one is taken for the game's
                if ((w >= 320 && h >= 200) || IsIconic(hwnd).as_bool()) && s.best.is_none_or(|(_, area)| w * h > area) {
                    s.best = Some((hwnd, w * h));
                }
            }
        }
        true.into()
    }

    fn window_of(pid: u32) -> Option<HWND> {
        let mut s = Search { pid, best: None };
        // SAFETY: `s` outlives the call, which runs the callback on this thread.
        let _ = unsafe { EnumWindows(Some(look), LPARAM(&mut s as *mut Search as isize)) };
        s.best.map(|(h, _)| h)
    }

    /// Moves `hwnd` to `screen` unless it is there. True when it already was.
    fn put(hwnd: HWND, screen: &Screen) -> bool {
        // SAFETY: plain calls on a window handle; one that is gone makes them fail. The move is
        // posted to the window's thread, so a busy game does not hold this one up.
        unsafe {
            if IsIconic(hwnd).as_bool() {
                return false;
            }
            let (mut r, mut mi) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
            if GetWindowRect(hwnd, &mut r).is_err()
                || !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool()
            {
                return false;
            }
            if (mi.rcMonitor.left, mi.rcMonitor.top) == (screen.x, screen.y) {
                return true;
            }
            let frame = WS_CAPTION.0 as isize;
            let borderless = GetWindowLongPtrW(hwnd, GWL_STYLE) & frame != frame;
            let window = ((r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32);
            let (x, y, size) = target(screen, window, borderless);
            let mut flags = SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
            if size.is_none() {
                flags |= SWP_NOSIZE;
            }
            let (w, h) = size.unwrap_or_default();
            let _ = SetWindowPos(hwnd, None, x, y, w as i32, h as i32, flags);
        }
        false
    }

    /// Puts the window of the process `pid` on `screen`, on a thread of its own: waits until it
    /// appears, and looks after it for some seconds, as larp goes borderless a moment later.
    /// After that the window is the user's (Win+Shift+arrow).
    pub fn place(pid: u32, screen: Screen) {
        const APPEARS: Duration = Duration::from_secs(180);
        const CARE: Duration = Duration::from_secs(12);
        std::thread::spawn(move || {
            // SAFETY: the handle is ours and closed below; it also keeps the pid from being reused.
            let Ok(process) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }) else { return };
            // SAFETY: real pixels on every screen, for this thread only.
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            let mut until = Instant::now() + APPEARS;
            let mut seen = false;
            // SAFETY: waits 0 ms on our handle.
            while Instant::now() < until && unsafe { WaitForSingleObject(process, 0) } == WAIT_TIMEOUT {
                if let Some(hwnd) = window_of(pid) {
                    if !seen {
                        seen = true;
                        until = Instant::now() + CARE;
                    }
                    put(hwnd, &screen);
                }
                std::thread::sleep(Duration::from_millis(if seen { 100 } else { 25 }));
            }
            // SAFETY: opened above, closed once.
            let _ = unsafe { CloseHandle(process) };
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(id: &str, x: i32, width: u32, height: u32) -> Screen {
        Screen { id: id.into(), name: id.into(), x, y: 0, width, height, primary: x == 0, hdr_on: false }
    }

    #[test]
    fn the_chosen_screen_must_be_connected() {
        let list = [screen(r"\\?\DISPLAY#A", 0, 2560, 1440), screen(r"\\?\DISPLAY#B", 2560, 1920, 1080)];
        let c = |id: &str| Choice { id: id.into(), name: "TV".into(), resolution: None };
        assert_eq!(chosen(None, &list), None);
        assert_eq!(chosen(Some(&c(r"\\?\display#b")), &list), Some(&list[1]));
        assert_eq!(chosen(Some(&c(r"\\?\DISPLAY#C")), &list), None);
    }

    #[test]
    fn the_output_size_follows_the_screens_shape() {
        let sizes = crate::gamekeys::resolution_choices();
        let res = |w, h, current: &str| resolution_for(&screen("s", 0, w, h), None, current, &sizes);
        // an ultrawide setting on a TV
        assert_eq!(res(1920, 1080, "5120x1440").as_deref(), Some("1920x1080"));
        assert_eq!(res(3840, 2160, "5120x1440").as_deref(), Some("3840x2160"));
        assert_eq!(res(1280, 720, "3840x2160").as_deref(), Some("1280x720"));
        // a TV mode of 1366x768: the largest 16:9 size below it
        assert_eq!(res(1366, 768, "default").as_deref(), Some("1280x720"));
        assert_eq!(res(3840, 2160, "default").as_deref(), Some("3840x2160"));
        // it suits: the user's own value stays, also a smaller one of the same shape
        assert_eq!(res(5120, 1440, "5120x1440"), None);
        assert_eq!(res(3840, 2160, "2560x1440"), None);
        // 16:10, and the nearly equal shape of 3840x1600 and 3440x1440
        assert_eq!(res(1920, 1200, "1920x1080").as_deref(), Some("1920x1200"));
        assert_eq!(res(3840, 1600, "1920x1080").as_deref(), Some("3440x1440"));
        assert_eq!(res(3840, 1200, "5120x1440").as_deref(), Some("3840x1200"));
        // an older larp without 16:10 sizes: the file's value stays
        let base = crate::gamekeys::BASE_SIZES.map(String::from);
        assert_eq!(resolution_for(&screen("s", 0, 1920, 1200), None, "1920x1080", &base), None);
    }

    #[test]
    fn a_picked_size_wins_while_it_suits_the_screen() {
        let all = crate::gamekeys::resolution_choices();
        let tv = screen("tv", 2560, 1920, 1080);
        assert_eq!(sizes_for(&tv, &all), ["1920x1080", "1664x936", "1280x720"]);
        assert_eq!(sizes_for(&screen("uw", 0, 5120, 1440), &all), ["5120x1440"]);
        assert_eq!(sizes_for(&screen("s", 0, 1920, 1200), &all), ["1920x1200", "1280x800"]);
        assert!(sizes_for(&screen("s", 0, 1280, 1024), &all).is_empty());
        assert_eq!(resolution_for(&tv, Some("1280x720"), "1920x1080", &all).as_deref(), Some("1280x720"));
        // picked before Windows' own resolution of the TV went down, or edited by hand
        assert_eq!(resolution_for(&tv, Some("3840x2160"), "5120x1440", &all).as_deref(), Some("1920x1080"));
        assert_eq!(resolution_for(&tv, Some("x"), "1920x1080", &all), None);
    }

    #[test]
    fn a_window_goes_to_the_screens_corner() {
        let tv = screen("tv", 7040, 1920, 1080);
        assert_eq!(target(&tv, (1280, 720), false), (7040, 0, None));
        assert_eq!(target(&tv, (5136, 1479), false), (7040, 0, Some((1920, 1080))));
        assert_eq!(target(&tv, (5120, 1440), true), (7040, 0, Some((1920, 1080))));
    }

    #[cfg(windows)]
    #[test]
    fn the_list_names_each_screen_once() {
        // none on a build machine without a screen
        let l = list();
        assert!(l.iter().filter(|s| s.primary).count() <= 1);
        for (i, s) in l.iter().enumerate() {
            assert!(!s.id.is_empty() && s.width > 0 && s.height > 0, "{s:?}");
            assert!(l[..i].iter().all(|o| o.id != s.id));
        }
    }
}
