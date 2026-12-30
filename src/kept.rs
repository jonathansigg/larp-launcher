//! The files of mods in `bin\` that a larp release update must not write (`install::install_zip`).

use crate::bundle::{script_off_rel, BIN, PROXY, PROXY_BAK, PROXY_BAK_OLD, PROXY_OFF};
use std::collections::HashSet;
use std::path::Path;

/// The paths (relative to the larp folder, lowercase, `/`) a larp release update must not
/// write in `install`: every recorded bundle file, and the proxy's `.off`, `.pre-vise.bak` and `.vise-bak`; also the files of own VISE plugins.
pub fn kept_paths_in(st: &crate::paths::LauncherState, install: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    for rec in st.bundles.get(&crate::source::install_key(install)).into_iter().flat_map(|m| m.values()) {
        out.extend(rec.files.iter().map(|f| format!("{BIN}/{}", f.path).to_ascii_lowercase()));
        out.extend(rec.files.iter().filter_map(|f| script_off_rel(&f.path)).map(|off| format!("{BIN}/{off}").to_ascii_lowercase()));
        out.insert(format!("{BIN}/{PROXY}"));
        out.insert(format!("{BIN}/{PROXY_OFF}"));
        out.insert(format!("{BIN}/{PROXY_BAK}"));
        out.insert(format!("{BIN}/{PROXY_BAK_OLD}"));
    }
    // the files of own VISE plugins (custom_mods.rs) under bin\plugins\
    for c in st.custom_mods.get(&crate::source::install_key(install)).into_iter().flatten() {
        out.extend(crate::custom_mods::kept_paths(c));
    }
    out
}

/// `kept_paths_in` for launcher.json (tests: what `hooks::KEPT` holds, else nothing, so a test
/// never reads the real launcher.json).
pub fn kept_paths(install: &Path) -> HashSet<String> {
    #[cfg(test)]
    {
        let _ = install;
        hooks::KEPT.with(|k| k.borrow().clone()).unwrap_or_default()
    }
    #[cfg(not(test))]
    {
        kept_paths_in(&crate::paths::load_state(), install)
    }
}

#[cfg(test)]
pub(crate) mod hooks {
    use std::cell::RefCell;
    use std::collections::HashSet;
    thread_local! {
        /// What `kept_paths` answers in tests.
        pub static KEPT: RefCell<Option<HashSet<String>>> = const { RefCell::new(None) };
    }
}
