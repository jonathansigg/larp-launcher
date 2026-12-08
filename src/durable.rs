//! Writes that survive a power loss: data is flushed to disk (`sync_all`) before a file counts
//! as written, and a live file is replaced by a rename, never rewritten in place.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// `<path><suffix>` next to `path`.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// Flushes the file at `path` to disk.
pub fn sync_file(path: &Path) -> io::Result<()> {
    fs::OpenOptions::new().write(true).open(path)?.sync_all()
}

/// Copies `src` to `dst` (overwriting it), clears the copy's read-only flag (so it can be
/// flushed, and a backup folder can always be removed) and flushes it.
pub fn copy_synced(src: &Path, dst: &Path) -> io::Result<()> {
    fs::copy(src, dst)?;
    let mut perm = fs::metadata(dst)?.permissions();
    if perm.readonly() {
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        fs::set_permissions(dst, perm)?;
    }
    sync_file(dst)
}

/// Renames `tmp` over `dst`; on failure `tmp` is removed.
fn rename_into(tmp: &Path, dst: &Path) -> io::Result<()> {
    fs::rename(tmp, dst).inspect_err(|_| {
        let _ = fs::remove_file(tmp);
    })
}

/// Writes `bytes` to `<dst>.tmp`, flushes it and renames it over `dst`: `dst` holds either the
/// old or the new content, never a part.
pub fn write_atomic(dst: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = with_suffix(dst, ".tmp");
    let written = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    rename_into(&tmp, dst)
}

/// Copies `src` to `<dst>.new`, flushes it and renames it over `dst`.
pub fn replace_with_copy(src: &Path, dst: &Path) -> io::Result<()> {
    let tmp = with_suffix(dst, ".new");
    if let Err(e) = copy_synced(src, &tmp) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    rename_into(&tmp, dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("larp-launcher-durable-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn write_atomic_replaces_and_leaves_no_tmp() {
        let d = tmp_dir("atomic");
        let f = d.join("launcher.json");
        write_atomic(&f, b"one").unwrap();
        write_atomic(&f, b"two").unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"two");
        assert!(!d.join("launcher.json.tmp").exists());
        // a failed write keeps the old content: the target is a folder, so the rename fails
        let dir_target = d.join("sub");
        fs::create_dir_all(dir_target.join("x")).unwrap();
        assert!(write_atomic(&dir_target, b"three").is_err());
        assert!(!d.join("sub.tmp").exists());
        assert!(dir_target.is_dir());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn replace_with_copy_goes_through_new() {
        let d = tmp_dir("replace");
        let (src, dst) = (d.join("build.exe"), d.join("larp.exe"));
        fs::write(&src, b"new exe").unwrap();
        fs::write(&dst, b"old exe").unwrap();
        replace_with_copy(&src, &dst).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), b"new exe");
        assert!(!d.join("larp.exe.new").exists());
        // a missing source leaves the target alone and no `.new`
        assert!(replace_with_copy(&d.join("missing"), &dst).is_err());
        assert_eq!(fs::read(&dst).unwrap(), b"new exe");
        assert!(!d.join("larp.exe.new").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn copy_synced_copies() {
        let d = tmp_dir("copy");
        fs::write(d.join("a"), b"abc").unwrap();
        copy_synced(&d.join("a"), &d.join("b")).unwrap();
        assert_eq!(fs::read(d.join("b")).unwrap(), b"abc");
        let _ = fs::remove_dir_all(&d);
    }
}
