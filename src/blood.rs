//! The way to the functions that are ported to Blood (`blood/`, docs/blood-migration.md). Only with
//! the feature `blood`, which `blood/build.sh` turns on; no other build has it.
//!
//! A ported function asks Blood first (`ini_parse` and so on here) and goes on in Rust when this
//! gives None: without a Blood `main`, inside `in_rust`, or when Blood refused the arguments. The
//! Rust version stays in its module until the pilot is accepted.
//!
//! Blood's `main` hands over its door with `larp_connect`: a function's name and its arguments as
//! JSON in, the result as JSON out. Test builds have no Blood `main`; there the door is the library
//! named in `LARP_BLOOD_LIB` (Linux only).

use crate::ini::{Change, Setting};
use crate::nvheap::HeapAdvice;
use crate::stuck::{Ending, Id, Presence, Probe, Seen, Stop, Tracker};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// `larp_blood` in `blood/launcher/main.blood`: name, arguments and room for the answer, each as
/// pointer and length; returns the answer's length, or -1 when Blood refuses the call.
type Door = unsafe extern "C" fn(*const u8, usize, *const u8, usize, *mut u8, usize) -> i64;

static DOOR: OnceLock<Option<Door>> = OnceLock::new();
/// Calls that Blood answered, and those it did not although it should have.
static ANSWERED: AtomicUsize = AtomicUsize::new(0);
static REFUSED: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static IN_RUST: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` without Blood, to compare.
pub fn in_rust<T>(f: impl FnOnce() -> T) -> T {
    /// Also after a panic in `f`.
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            IN_RUST.set(self.0);
        }
    }
    let _back = Back(IN_RUST.replace(true));
    f()
}

/// How many calls Blood answered and how many it refused, so far.
pub fn counts() -> (usize, usize) {
    (ANSWERED.load(Ordering::SeqCst), REFUSED.load(Ordering::SeqCst))
}

/// Blood's answer; None when it gave none.
fn call<T: DeserializeOwned>(name: &str, args: &Value) -> Option<T> {
    let door = if IN_RUST.get() { None } else { door() }?;
    let input = args.to_string();
    // most answers fit at once; a longer one says how long it is
    let mut out = vec![0u8; input.len() * 2 + 1024];
    let mut answer = None;
    for _ in 0..2 {
        // SAFETY: `door` is `larp_blood`; the pointers and lengths are those of live buffers that do
        // not overlap, and Blood keeps none of them.
        let n = unsafe { door(name.as_ptr(), name.len(), input.as_ptr(), input.len(), out.as_mut_ptr(), out.len()) };
        match usize::try_from(n) {
            Ok(n) if n > out.len() => out.resize(n, 0),
            Ok(n) => {
                answer = serde_json::from_slice(&out[..n]).ok();
                break;
            }
            Err(_) => break,
        }
    }
    let count = if answer.is_some() { &ANSWERED } else { &REFUSED };
    count.fetch_add(1, Ordering::SeqCst);
    if answer.is_none() {
        eprintln!("Blood gave no answer for {name}; the Rust version is used");
        #[cfg(test)]
        panic!("Blood gave no answer for {name}: {input}");
    }
    answer
}

#[cfg(not(test))]
fn door() -> Option<Door> {
    *DOOR.get()?
}

#[cfg(test)]
pub const LIB_ENV: &str = "LARP_BLOOD_LIB";

/// The library of `blood/build.sh test`; `off` for Rust alone. Not set is an error, so that no test
/// run seems to test Blood and does not.
#[cfg(test)]
fn door() -> Option<Door> {
    *DOOR.get_or_init(|| {
        let lib = std::env::var(LIB_ENV).unwrap_or_else(|_| panic!("{LIB_ENV} is not set; run blood/build.sh test"));
        if lib == "off" {
            return None;
        }
        #[cfg(target_os = "linux")]
        {
            let path = std::ffi::CString::new(lib.as_str()).unwrap();
            // SAFETY: plain calls with C strings that live long enough; the library is our own build
            // and stays loaded, and its `larp_blood` has the type `Door`.
            unsafe {
                let handle = libc::dlopen(path.as_ptr(), libc::RTLD_NOW);
                assert!(!handle.is_null(), "{lib} cannot be loaded");
                let symbol = libc::dlsym(handle, c"larp_blood".as_ptr());
                assert!(!symbol.is_null(), "{lib} has no larp_blood");
                Some(std::mem::transmute::<*mut libc::c_void, Door>(symbol))
            }
        }
        #[cfg(not(target_os = "linux"))]
        panic!("Blood as a library is for Linux only; use the launcher's --blood-compare")
    })
}

pub fn ini_parse(text: &str) -> Option<Vec<Setting>> {
    #[derive(Deserialize)]
    struct Answer {
        section: String,
        key: String,
        value: String,
        title: String,
        help: String,
        choices: Vec<String>,
        /// The bits of both ends, because JSON has neither NaN nor infinity; or nothing.
        range: Vec<u64>,
    }
    let list: Vec<Answer> = call("ini.parse", &json!({ "text": text }))?;
    let setting = |a: Answer| Setting {
        section: a.section,
        key: a.key,
        value: a.value,
        title: a.title,
        help: a.help,
        choices: a.choices,
        range: match a.range[..] {
            [from, to] => Some((f64::from_bits(from), f64::from_bits(to))),
            _ => None,
        },
    };
    Some(list.into_iter().map(setting).collect())
}

pub fn ini_set_values(text: &str, changes: &[Change]) -> Option<String> {
    let changes: Vec<Value> = changes.iter().map(|(s, k, v)| json!({ "section": s, "key": k, "value": v })).collect();
    call("ini.set_values", &json!({ "text": text, "changes": changes }))
}

pub fn ini_remove_keys(text: &str, section: &str, keys: &[&str]) -> Option<String> {
    call("ini.remove_keys", &json!({ "text": text, "section": section, "keys": keys }))
}

/// `drop` stays in Rust: Blood names the key lines, and gets back the ones to drop.
pub fn ini_remove_key_lines(text: &str, drop: impl Fn(&str, &str) -> bool) -> Option<String> {
    #[derive(Deserialize)]
    struct KeyLine {
        section: String,
        key: String,
    }
    let lines: Vec<KeyLine> = call("ini.key_lines", &json!({ "text": text }))?;
    let pairs: std::collections::BTreeSet<_> = lines.into_iter().map(|l| (l.section, l.key)).collect();
    let dropped: Vec<Value> = pairs.iter().filter(|(s, k)| drop(s, k)).map(|(s, k)| json!({ "section": s, "key": k })).collect();
    call("ini.remove_key_lines", &json!({ "text": text, "drop": dropped }))
}

/// `path` as Blood takes it; None leaves it to Rust: a name that is not Unicode (possible on Linux),
/// or on Windows a part ending in a dot or a space, which Blood's file calls refuse and Rust opens.
fn for_blood(path: &Path) -> Option<&str> {
    let trimmed = |c| matches!(c, std::path::Component::Normal(n) if n.to_string_lossy().ends_with(['.', ' ']));
    if cfg!(windows) && path.components().any(trimmed) {
        return None;
    }
    path.to_str()
}

/// Some(None): Blood says that there is no advice.
pub fn nvheap_advice(install: &Path, code: i32, vram_gib: f64) -> Option<Option<HeapAdvice>> {
    #[derive(Deserialize)]
    struct Answer {
        fix_key: String,
        mb: u32,
        profile: String,
        command: Option<String>,
    }
    let args = json!({ "install": for_blood(install)?, "code": code, "vram_bits": vram_gib.to_bits() });
    let Some(a): Option<Answer> = call("nvheap.advice", &args)? else { return Some(None) };
    let fix_key = crate::nvheap::FIX_KEYS.into_iter().find(|k| *k == a.fix_key)?;
    Some(Some(HeapAdvice { fix_key, mb: a.mb, profile: a.profile, command: a.command }))
}

type TitleValues = Option<BTreeMap<String, String>>;

fn title_values(name: &str, args: &Value) -> Option<TitleValues> {
    #[derive(Deserialize)]
    struct Pair {
        key: String,
        value: String,
    }
    let pairs: Option<Vec<Pair>> = call(name, args)?;
    Some(pairs.map(|list| list.into_iter().map(|p| (p.key, p.value)).collect()))
}

pub fn titlevalues_parse(log: &str) -> Option<TitleValues> {
    title_values("titlevalues.parse", &json!({ "text": log }))
}

pub fn titlevalues_from_play_log(install: &Path) -> Option<TitleValues> {
    title_values("titlevalues.from_play_log", &json!({ "install": for_blood(install)? }))
}

pub fn stuck_ending(p: Probe) -> Option<bool> {
    let args = match p {
        Probe::NoSuchProcess => json!({ "kind": "gone", "signaled": false, "deleting": false }),
        Probe::Denied => json!({ "kind": "denied", "signaled": false, "deleting": false }),
        Probe::Open { exit_code, signaled, deleting } => {
            json!({ "kind": "open", "exit_code": exit_code, "signaled": signaled, "deleting": deleting })
        }
    };
    call("stuck.ending", &args)
}

pub fn stuck_stop_result(gone: bool, taken: bool) -> Option<Stop> {
    let name: String = call("stuck.stop_result", &json!({ "gone": gone, "taken": taken }))?;
    [("Done", Stop::Done), ("Pending", Stop::Pending), ("Refused", Stop::Refused)].into_iter().find(|s| s.0 == name).map(|s| s.1)
}

/// The tracker's memory as Blood takes it; it is kept in Rust, so that no state is on both sides.
fn tracker_json(t: &Tracker) -> Value {
    let one = |(id, e): (&Id, &Ending)| json!({ "id": id_json(*id), "for_s": e.for_s, "last_look_s": e.last_look_s, "killed": e.killed });
    json!({ "ending": t.ending.iter().map(one).collect::<Vec<_>>() })
}

fn id_json(id: Id) -> Value {
    json!({ "pid": id.0, "created": id.1 })
}

#[derive(Deserialize)]
struct TrackerAnswer {
    ending: Vec<EndingAnswer>,
}

#[derive(Deserialize)]
struct EndingAnswer {
    id: IdAnswer,
    for_s: u64,
    last_look_s: u64,
    killed: bool,
}

#[derive(Deserialize)]
struct IdAnswer {
    pid: u32,
    created: u64,
}

impl TrackerAnswer {
    fn store(self, t: &mut Tracker) {
        let one = |e: EndingAnswer| ((e.id.pid, e.id.created), Ending { for_s: e.for_s, last_look_s: e.last_look_s, killed: e.killed });
        t.ending = self.ending.into_iter().map(one).collect();
    }
}

pub fn stuck_killed(t: &mut Tracker, now_s: u64, id: Id) -> Option<()> {
    let new: TrackerAnswer = call("stuck.killed", &json!({ "tracker": tracker_json(t), "now_s": now_s, "id": id_json(id) }))?;
    new.store(t);
    Some(())
}

pub fn stuck_look(t: &mut Tracker, now_s: u64, seen: &[Seen]) -> Option<Presence> {
    #[derive(Deserialize)]
    struct Answer {
        tracker: TrackerAnswer,
        presence: String,
    }
    let seen: Vec<Value> = seen.iter().map(|s| json!({ "id": id_json(s.id), "ending": s.ending })).collect();
    let a: Answer = call("stuck.look", &json!({ "tracker": tracker_json(t), "now_s": now_s, "seen": seen }))?;
    let all = [("None", Presence::None), ("Running", Presence::Running), ("Stuck", Presence::Stuck)];
    let presence = all.into_iter().find(|p| p.0 == a.presence)?.1;
    a.tracker.store(t);
    Some(presence)
}

pub fn stuck_is_stuck_pid(t: &Tracker, pid: u32) -> Option<bool> {
    call("stuck.is_stuck_pid", &json!({ "tracker": tracker_json(t), "pid": pid }))
}

pub fn stuck_is_ending_pid(t: &Tracker, pid: u32) -> Option<bool> {
    call("stuck.is_ending_pid", &json!({ "tracker": tracker_json(t), "pid": pid }))
}

/// What Blood's `main` calls, besides `larp_run` and `larp_panic_check` (the gate 1 host file).
#[cfg(not(test))]
mod host {
    extern "C" {
        fn larp_blood(name: *const u8, name_len: usize, args: *const u8, args_len: usize, out: *mut u8, out_len: usize) -> i64;
    }

    /// From here on ported functions run in Blood.
    #[no_mangle]
    pub extern "C" fn larp_connect() {
        let _ = super::DOOR.set(Some(larp_blood));
    }

    /// `blood_compare::run`; 0 when nothing differs. 101 after a panic, which must not cross into Blood.
    #[no_mangle]
    pub extern "C" fn larp_compare(seed: u64) -> u8 {
        match std::panic::catch_unwind(|| crate::blood_compare::run(seed)) {
            Ok(Ok(report)) => {
                println!("{report}");
                0
            }
            Ok(Err(e)) => {
                eprintln!("{e}");
                1
            }
            Err(_) => 101,
        }
    }
}
