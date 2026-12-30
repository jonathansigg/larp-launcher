//! A larp process that has ended for Windows but does not go away: a thread of it hangs in the
//! kernel, `taskkill` finds "no running instance" while `tasklist` still lists it, and only a
//! restart of Windows removes it. Here: telling such a process from one that runs or is just
//! ending (13 GB take a moment), and ending larp with a result.
//!
//! The decisions are plain code (`ending`, `Tracker`), tested everywhere; asking Windows is in
//! `win`. Which sign a stuck process shows is not known for sure, so any of them counts, but
//! only once it has lasted `STUCK_AFTER_S`.

use std::collections::BTreeMap;

/// How long a process must have been ending before it counts as stuck.
pub const STUCK_AFTER_S: u64 = 60;

/// What the listed larp processes are, taken together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Presence {
    #[default]
    None,
    /// At least one runs, or has been ending for a short time only.
    Running,
    /// Every one is stuck.
    Stuck,
}

/// How ending larp went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Stop {
    /// It is gone (on Linux: the signals are out).
    Done,
    /// Windows is ending it, but it is still there; `Presence::Stuck` later if that stays.
    Pending,
    /// It could not be ended and runs on, say because it runs as administrator.
    Refused,
}

/// A process and its creation time (0 when unknown), so that a pid used again is another one.
pub type Id = (u32, u64);

/// One listed process: `ending` as Windows tells it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    pub id: Id,
    pub ending: bool,
}

/// What Windows says about a listed process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Probe {
    /// Listed, but there is no such process any more.
    NoSuchProcess,
    /// It may not be opened (larp as administrator): nothing is known, so it runs.
    Denied,
    Open {
        /// GetExitCodeProcess; None when it failed.
        exit_code: Option<u32>,
        /// WaitForSingleObject: the process has ended completely.
        signaled: bool,
        /// The kernel's "is being deleted" flag, set by the first accepted TerminateProcess.
        deleting: bool,
    },
}

/// GetExitCodeProcess's answer for a process that has not ended.
const STILL_ACTIVE: u32 = 259;

/// Whether the process is ending or has ended while it is still listed.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn ending(p: Probe) -> bool {
    #[cfg(feature = "blood")]
    if let Some(r) = crate::blood::stuck_ending(p) {
        return r;
    }
    match p {
        Probe::NoSuchProcess => true,
        Probe::Denied => false,
        Probe::Open { exit_code, signaled, deleting } => signaled || deleting || exit_code.is_some_and(|c| c != STILL_ACTIVE),
    }
}

/// The result of ending a process: it is gone, or Windows took the order (or answered that it is
/// ending already), or neither.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn stop_result(gone: bool, taken: bool) -> Stop {
    #[cfg(feature = "blood")]
    if let Some(r) = crate::blood::stuck_stop_result(gone, taken) {
        return r;
    }
    match (gone, taken) {
        (true, _) => Stop::Done,
        (false, true) => Stop::Pending,
        (false, false) => Stop::Refused,
    }
}

/// The most that the time between two looks counts. While the PC sleeps, nobody looks.
const MAX_GAP_S: u64 = 5;

#[derive(Debug, Clone, Copy)]
pub struct Ending {
    /// How long it has been ending, as far as somebody looked.
    pub for_s: u64,
    pub last_look_s: u64,
    /// We ended it: it counts as ending although Windows may still call it active.
    pub killed: bool,
}

/// Remembers for how long each process has been ending. Times are seconds of any steady clock.
#[derive(Debug, Default)]
pub struct Tracker {
    pub ending: BTreeMap<Id, Ending>,
}

impl Tracker {
    pub const fn new() -> Self {
        Tracker { ending: BTreeMap::new() }
    }

    /// Windows took our order to end `id`.
    pub fn killed(&mut self, now_s: u64, id: Id) {
        #[cfg(feature = "blood")]
        if crate::blood::stuck_killed(self, now_s, id).is_some() {
            return;
        }
        self.ending.entry(id).or_insert(Ending { for_s: 0, last_look_s: now_s, killed: true }).killed = true;
    }

    /// Takes in the larp processes listed now; forgets the ones that are gone or run after all.
    pub fn look(&mut self, now_s: u64, seen: &[Seen]) -> Presence {
        #[cfg(feature = "blood")]
        if let Some(r) = crate::blood::stuck_look(self, now_s, seen) {
            return r;
        }
        self.ending.retain(|id, e| seen.iter().any(|s| s.id == *id && (s.ending || e.killed)));
        for e in self.ending.values_mut() {
            e.for_s += now_s.saturating_sub(e.last_look_s).min(MAX_GAP_S);
            e.last_look_s = now_s;
        }
        for s in seen.iter().filter(|s| s.ending) {
            self.ending.entry(s.id).or_insert(Ending { for_s: 0, last_look_s: now_s, killed: false });
        }
        if seen.is_empty() {
            Presence::None
        } else if seen.iter().all(|s| self.ending.get(&s.id).is_some_and(|e| e.for_s >= STUCK_AFTER_S)) {
            Presence::Stuck
        } else {
            Presence::Running
        }
    }

    /// Whether `pid` had been ending for too long at the last `look`.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn is_stuck_pid(&self, pid: u32) -> bool {
        #[cfg(feature = "blood")]
        if let Some(r) = crate::blood::stuck_is_stuck_pid(self, pid) {
            return r;
        }
        self.ending.iter().any(|(id, e)| id.0 == pid && e.for_s >= STUCK_AFTER_S)
    }

    /// Whether `pid` was ending at the last `look`, or was ended by us since.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn is_ending_pid(&self, pid: u32) -> bool {
        #[cfg(feature = "blood")]
        if let Some(r) = crate::blood::stuck_is_ending_pid(self, pid) {
            return r;
        }
        self.ending.keys().any(|id| id.0 == pid)
    }
}

#[cfg(windows)]
pub mod win {
    use super::{ending, stop_result, Id, Probe, Seen, Stop};
    use std::time::Duration;
    use windows::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation};
    use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, FILETIME, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_ACCESS_RIGHTS,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };

    /// How long `stop` waits for the process to go.
    const STOP_WAIT: Duration = Duration::from_secs(10);

    /// A process handle of ours; while it is open its pid is not used again.
    struct Process(HANDLE);

    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: opened by `open`, closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// ntddk.h's PROCESS_EXTENDED_BASIC_INFORMATION (Windows 8 and newer).
    #[repr(C)]
    struct ExtendedBasicInfo {
        size: usize,
        /// PROCESS_BASIC_INFORMATION: six fields, each as wide as a pointer.
        basic: [usize; 6],
        flags: u32,
    }
    const IS_PROCESS_DELETING: u32 = 1 << 2;

    impl Process {
        fn open(pid: u32, rights: PROCESS_ACCESS_RIGHTS) -> windows::core::Result<Process> {
            // SAFETY: plain call; the handle is closed on drop.
            unsafe { OpenProcess(rights | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid) }.map(Process)
        }

        /// Whether the process has ended completely, waiting up to `max` for it.
        fn ended(&self, max: Duration) -> bool {
            // SAFETY: our open handle.
            unsafe { WaitForSingleObject(self.0, max.as_millis() as u32) == WAIT_OBJECT_0 }
        }

        fn created(&self) -> u64 {
            let mut t = [FILETIME::default(); 4];
            let [created, exited, kernel, user] = &mut t;
            // SAFETY: our open handle and four local structs.
            match unsafe { GetProcessTimes(self.0, created, exited, kernel, user) } {
                Ok(()) => u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime),
                Err(_) => 0,
            }
        }

        /// False when Windows (or Wine) does not say.
        fn deleting(&self) -> bool {
            let size = size_of::<ExtendedBasicInfo>();
            let mut info = ExtendedBasicInfo { size, basic: [0; 6], flags: 0 };
            // SAFETY: our open handle and a local struct with its true size.
            let status = unsafe {
                NtQueryInformationProcess(self.0, ProcessBasicInformation, (&raw mut info).cast(), size as u32, std::ptr::null_mut())
            };
            status.is_ok() && info.flags & IS_PROCESS_DELETING != 0
        }

        fn probe(&self) -> Probe {
            let mut code = 0;
            // SAFETY: our open handle and a local.
            let exit_code = unsafe { GetExitCodeProcess(self.0, &mut code) }.is_ok().then_some(code);
            Probe::Open { exit_code, signaled: self.ended(Duration::ZERO), deleting: self.deleting() }
        }
    }

    /// The listed process `pid` as Windows sees it now.
    pub fn look(pid: u32) -> Seen {
        let (created, probe) = match Process::open(pid, PROCESS_ACCESS_RIGHTS(0)) {
            Ok(p) => (p.created(), p.probe()),
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => (0, Probe::NoSuchProcess),
            Err(_) => (0, Probe::Denied),
        };
        Seen { id: (pid, created), ending: ending(probe) }
    }

    /// Ends `pid` after `taskkill` (which ends what it started, too) and waits for it to go.
    /// `killed` hears when Windows took the order; `listed` asks tasklist.
    pub fn stop(pid: u32, taskkill: impl FnOnce(), listed: impl Fn() -> bool, killed: impl FnOnce(Id)) -> Stop {
        // opened first: the pid stays this process's until we are through
        let p = Process::open(pid, PROCESS_TERMINATE);
        if let Err(e) = &p {
            eprintln!("larp cannot be opened to end it: {e}");
        }
        let Ok(p) = p else {
            taskkill();
            let gone = (0..STOP_WAIT.as_secs()).any(|_| {
                let gone = !listed();
                if !gone {
                    std::thread::sleep(Duration::from_secs(1));
                }
                gone
            });
            return stop_result(gone, look(pid).ending);
        };
        taskkill();
        if p.ended(Duration::ZERO) {
            return Stop::Done;
        }
        // taskkill's own result does not tell "ending already" from "not allowed". With the right
        // to terminate, access is denied only for a process that is ending (Microsoft's docs).
        // SAFETY: our open handle.
        let taken = match unsafe { TerminateProcess(p.0, 1) } {
            Ok(()) => true,
            Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
        };
        if taken {
            killed((pid, p.created()));
        }
        stop_result(p.ended(STOP_WAIT), taken)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::process::{Child, Command, Stdio};

        fn sleeper() -> Child {
            Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap()
        }

        #[test]
        fn a_running_process_is_not_ending_and_can_be_stopped() {
            let mut child = sleeper();
            let pid = child.id();
            let seen = look(pid);
            assert!(!seen.ending && seen.id.1 != 0);
            let marked = std::cell::Cell::new(None);
            assert_eq!(stop(pid, || {}, || true, |id| marked.set(Some(id))), Stop::Done);
            assert_eq!(marked.get(), Some(seen.id));
            // the child's handle keeps the ended process known
            assert!(look(pid).ending);
            child.wait().unwrap();
        }

        #[test]
        fn a_process_taskkill_ended_is_done() {
            let mut child = sleeper();
            let pid = child.id();
            let kill = || {
                child.kill().unwrap();
                child.wait().unwrap();
            };
            assert_eq!(stop(pid, kill, || true, |_| panic!("ended already")), Stop::Done);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(exit_code: Option<u32>, signaled: bool, deleting: bool) -> Probe {
        Probe::Open { exit_code, signaled, deleting }
    }

    const A: Id = (10, 1);
    const B: Id = (20, 2);
    fn seen(id: Id, ending: bool) -> Seen {
        Seen { id, ending }
    }

    #[test]
    fn any_sign_of_the_end_counts_and_no_access_does_not() {
        assert!(!ending(open(Some(STILL_ACTIVE), false, false)));
        assert!(!ending(open(None, false, false)));
        assert!(!ending(Probe::Denied));
        assert!(ending(open(Some(0xC000_0005), false, false)));
        assert!(ending(open(Some(0), false, false)));
        assert!(ending(open(Some(STILL_ACTIVE), false, true)));
        assert!(ending(open(Some(STILL_ACTIVE), true, false)));
        assert!(ending(Probe::NoSuchProcess));
    }

    #[test]
    fn stop_says_what_happened() {
        assert_eq!(stop_result(true, true), Stop::Done);
        assert_eq!(stop_result(true, false), Stop::Done);
        assert_eq!(stop_result(false, true), Stop::Pending);
        assert_eq!(stop_result(false, false), Stop::Refused);
    }

    #[test]
    fn a_running_larp_never_becomes_stuck() {
        let mut t = Tracker::new();
        for now in [0, 5, 5000] {
            assert_eq!(t.look(now, &[seen(A, false)]), Presence::Running);
        }
        assert_eq!(t.look(5001, &[]), Presence::None);
    }

    /// Looks at `list` every 2 s, as the UI's poll does, from `from` to `to`; the last answer.
    fn poll(t: &mut Tracker, from: u64, to: u64, list: &[Seen]) -> Presence {
        (from..=to).step_by(2).map(|now| t.look(now, list)).last().unwrap()
    }

    #[test]
    fn a_normal_exit_is_running_until_it_is_gone() {
        let mut t = Tracker::new();
        assert_eq!(poll(&mut t, 100, 98 + STUCK_AFTER_S, &[seen(A, true)]), Presence::Running);
        assert_eq!(t.look(100 + STUCK_AFTER_S, &[]), Presence::None);
        // the pid used again, by a process that ends too: its own time counts
        assert_eq!(t.look(102 + STUCK_AFTER_S, &[seen((A.0, 9), true)]), Presence::Running);
    }

    #[test]
    fn time_without_a_look_does_not_count() {
        // the PC sleeps for ten hours while larp ends
        let mut t = Tracker::new();
        t.look(0, &[seen(A, true)]);
        assert_eq!(t.look(36_000, &[seen(A, true)]), Presence::Running);
        assert!(!t.is_stuck_pid(A.0));
        // the rest of the minute has to follow
        assert_eq!(poll(&mut t, 36_002, 36_000 + STUCK_AFTER_S - MAX_GAP_S - 1, &[seen(A, true)]), Presence::Running);
        assert_eq!(poll(&mut t, 36_054, 36_056, &[seen(A, true)]), Presence::Stuck);
        // the same right after a kill
        let mut t = Tracker::new();
        t.killed(0, A);
        assert_eq!(t.look(36_000, &[seen(A, false)]), Presence::Running);
    }

    #[test]
    fn ending_for_too_long_is_stuck_and_clears_by_itself() {
        let mut t = Tracker::new();
        t.look(100, &[seen(A, true)]);
        assert!(t.is_ending_pid(A.0) && !t.is_stuck_pid(A.0));
        assert_eq!(poll(&mut t, 100, 100 + STUCK_AFTER_S, &[seen(A, true)]), Presence::Stuck);
        assert!(t.is_stuck_pid(A.0) && !t.is_stuck_pid(B.0));
        // it went after all
        assert_eq!(t.look(101 + STUCK_AFTER_S, &[]), Presence::None);
        assert!(!t.is_stuck_pid(A.0));
    }

    #[test]
    fn a_short_sign_does_not_add_up() {
        let mut t = Tracker::new();
        poll(&mut t, 0, 50, &[seen(A, true)]);
        t.look(52, &[seen(A, false)]);
        assert_eq!(poll(&mut t, 54, 80, &[seen(A, true)]), Presence::Running);
    }

    #[test]
    fn a_killed_one_that_windows_calls_active_becomes_stuck() {
        let mut t = Tracker::new();
        t.killed(100, A);
        assert!(t.is_ending_pid(A.0));
        assert_eq!(t.look(101, &[seen(A, false)]), Presence::Running);
        assert_eq!(poll(&mut t, 102, 100 + STUCK_AFTER_S, &[seen(A, false)]), Presence::Stuck);
        // a second Stop does not start the time again
        t.killed(101 + STUCK_AFTER_S, A);
        assert_eq!(t.look(102 + STUCK_AFTER_S, &[seen(A, false)]), Presence::Stuck);
    }

    #[test]
    fn a_stuck_one_beside_a_live_one_is_running() {
        let mut t = Tracker::new();
        assert_eq!(poll(&mut t, 0, STUCK_AFTER_S, &[seen(A, true), seen(B, false)]), Presence::Running);
        assert!(t.is_stuck_pid(A.0));
        assert_eq!(t.look(STUCK_AFTER_S + 1, &[seen(A, true)]), Presence::Stuck);
    }
}
