//! One launcher job per larp folder, across processes: a job holds `.larp-launcher.lock` in the
//! larp folder open with no sharing, so a second launcher window cannot open it. Windows closes
//! the handle when the process ends, also when it is killed, so a crash never leaves the folder
//! locked; the file itself may stay and means nothing then.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The lock file's name in the larp folder.
pub const LOCK_FILE: &str = ".larp-launcher.lock";

/// ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION: another handle holds the file. While the
/// owner deletes it, an open gets ERROR_ACCESS_DENIED for a moment, which is retried too.
const SHARING_VIOLATION: i32 = 32;
const LOCK_VIOLATION: i32 = 33;
const ACCESS_DENIED: i32 = 5;

/// The held lock; dropping it closes the handle and removes the file as far as it goes.
#[derive(Debug)]
pub struct FolderLock {
    file: Option<fs::File>,
    path: PathBuf,
}

impl Drop for FolderLock {
    fn drop(&mut self) {
        // Linux deletes an open file too: while the lock is still held, or it would be the next
        // holder's
        #[cfg(not(windows))]
        let _ = fs::remove_file(&self.path);
        drop(self.file.take());
        // fails harmlessly when another window opened it right after the close
        #[cfg(windows)]
        let _ = fs::remove_file(&self.path);
    }
}

/// Why the lock was not taken.
#[derive(Debug)]
pub enum LockError {
    /// Another process (another launcher window) holds it.
    Busy,
    /// The file could not be created (a read-only folder, ...).
    Io(io::Error),
}

fn busy_code(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(SHARING_VIOLATION | LOCK_VIOLATION | ACCESS_DENIED))
}

#[cfg(windows)]
fn open_exclusive(path: &Path) -> io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    // share mode 0: no other open of the file succeeds while this handle lives
    fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(path)
}

#[cfg(not(windows))]
fn open_exclusive(path: &Path) -> io::Result<fs::File> {
    // an flock: the kernel lets go of it when the process ends, like Windows does of the handle
    let f = fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
    match f.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => return Err(io::Error::from_raw_os_error(SHARING_VIOLATION)),
        Err(fs::TryLockError::Error(e)) => return Err(e),
    }
    // the holder before may have deleted the file between the open and the lock: a lock on a
    // deleted file keeps nobody out
    use std::os::unix::fs::MetadataExt;
    match (f.metadata(), fs::metadata(path)) {
        (Ok(a), Ok(b)) if a.ino() == b.ino() && a.dev() == b.dev() => Ok(f),
        _ => Err(io::Error::from_raw_os_error(SHARING_VIOLATION)),
    }
}

/// Takes the lock of the larp folder `dir`, waiting up to about half a second for a holder
/// that is about to let go (a window that only probes it, see `held_elsewhere`).
pub fn acquire(dir: &Path) -> Result<FolderLock, LockError> {
    let path = dir.join(LOCK_FILE);
    let mut tries = 0;
    loop {
        match open_exclusive(&path) {
            Ok(file) => return Ok(FolderLock { file: Some(file), path }),
            Err(e) if busy_code(&e) => {
                tries += 1;
                if tries >= 10 {
                    // access denied that lasts is a permission problem, not a holder
                    return Err(if e.raw_os_error() == Some(ACCESS_DENIED) { LockError::Io(e) } else { LockError::Busy });
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(LockError::Io(e)),
        }
    }
}

/// Whether another process holds the lock of `dir` right now (a job runs in another launcher
/// window). Probes by taking it for a moment; false when the folder cannot hold the file.
pub fn held_elsewhere(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    match open_exclusive(&dir.join(LOCK_FILE)) {
        Ok(f) => {
            #[cfg(not(windows))]
            let _ = fs::remove_file(dir.join(LOCK_FILE));
            drop(f);
            #[cfg(windows)]
            let _ = fs::remove_file(dir.join(LOCK_FILE));
            false
        }
        Err(e) => matches!(e.raw_os_error(), Some(SHARING_VIOLATION | LOCK_VIOLATION)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-lock-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_second_holder_is_refused_until_the_first_lets_go() {
        let d = tmp_dir("two");
        let first = acquire(&d).unwrap();
        assert!(d.join(LOCK_FILE).is_file());
        // a second handle (another window) is refused, in this process as in any other
        assert!(matches!(acquire(&d), Err(LockError::Busy)));
        assert!(held_elsewhere(&d));
        drop(first);
        assert!(!d.join(LOCK_FILE).exists(), "the file goes with the lock");
        assert!(!held_elsewhere(&d));
        let again = acquire(&d).unwrap();
        drop(again);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_leftover_file_does_not_lock() {
        let d = tmp_dir("stale");
        // what a killed launcher leaves: the file, but no open handle
        fs::write(d.join(LOCK_FILE), b"").unwrap();
        assert!(!held_elsewhere(&d));
        drop(acquire(&d).unwrap());
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn a_held_lock_survives_only_its_process() {
        // a child process holds the lock; once it is killed, the lock is free again
        let d = tmp_dir("proc");
        let path = d.join(LOCK_FILE);
        let script =
            format!("$f = [System.IO.File]::Open('{}', 'OpenOrCreate', 'ReadWrite', 'None'); Start-Sleep -Seconds 120", path.display());
        let mut child = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("powershell");
        let mut held = false;
        // PowerShell alone took over 10 s to start on a slow CI runner
        for _ in 0..600 {
            if held_elsewhere(&d) {
                held = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(held, "the other process took the lock");
        assert!(matches!(acquire(&d), Err(LockError::Busy)));
        let _ = child.kill();
        let _ = child.wait();
        let mut free = false;
        for _ in 0..50 {
            if acquire(&d).is_ok() {
                free = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(free, "a killed holder releases the lock");
        let _ = fs::remove_dir_all(&d);
    }
}
