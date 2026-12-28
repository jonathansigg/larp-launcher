//! Everything runs in temporary folders with made-up files. The tools are shell scripts that keep
//! the parts of the real tools' behaviour this module relies on (from `tools/lmb-linux/setup`).

use super::*;
use std::cell::RefCell;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::sync::RwLock;

/// Held for reading while fake tools run: their names are those `is_busy` looks for.
pub(crate) static TOOLS_AT_WORK: RwLock<()> = RwLock::new(());

const FAKE_CONVERT: &str = r#"#!/bin/sh
# Fake larp-convert: the same arguments, files, manifest layout and checks, with made-up contents.
set -eu
echo "$@" >> "$0.log"
action=$1; shift
dry=
while [ $# -gt 0 ]; do
    case $1 in
        --out-dir) out=$2; shift ;;
        --game-dir) game=$2; shift ;;
        --title-exe) title=$2; shift ;;
        --tools-dir) tools=$2; shift ;;
        --runtime-dll) runtime=$2; shift ;;
        --pe-gut) gut=$2; shift ;;
        --tls-mode) shift ;;
        --dry-run) dry=1 ;;
    esac
    shift
done
sum() { sha256sum "$1" | cut -d' ' -f1; }
if [ "$action" = verify ]; then
    [ ! -e "$0.fail-verify" ] || { echo "ERROR: made to fail" >&2; exit 1; }
    cd "$out"
    [ "$(sum larp-manifest.json)" = "$(cat larp-manifest.sha256)" ]
    sed -n 's/^    "\(.*\)": "\(.*\)",*$/\2  \1/p' larp-manifest.json | sha256sum -c --quiet
    echo "PASS"
    exit
fi
[ -x "$gut" ] && [ -f "$tools/larp_hal.dll" ] && [ -f "$title" ] && [ -f "$runtime" ]
[ ! -e "$out" ]
[ -z "$dry" ] || { echo "DRY RUN: output $out"; exit 0; }
mkdir "$out"
cp "$title" "$out/larp.exe"
cp "$tools/larp_hal.dll" "$runtime" "$out/"
for name in static_byte_patches.json launch-larp.ps1 Launch-Larp.cmd; do echo "$name" > "$out/$name"; done
echo "$game" > "$out/larp-game-dir.txt"
[ ! -e "$0.extra" ] || echo x > "$out/lmb.toml"
cd "$out"
{
    printf '{\n  "schema_version": 1,\n  "output_sha256": {\n'
    sep=
    for name in Launch-Larp.cmd larp-game-dir.txt larp.exe larp_hal.dll launch-larp.ps1 static_byte_patches.json larp_runtime.dll; do
        printf '%s    "%s": "%s"' "$sep" "$name" "$(sum "$name")"
        sep=',
'
    done
    printf '\n  }\n}'
} > larp-manifest.json
sum larp-manifest.json > larp-manifest.sha256
"#;

const FAKE_BAKER: &str = r#"#!/bin/bash
# Fake larp-baker: packs are a header the real one would accept and no texture data.
set -eu
echo "$@" >> "$0.log"
if [ "$1" = verify-pack ]; then
    ! grep -q BAD "$3" || { echo "bad pack" >&2; exit 1; }
    exit 0
fi
game=$3; out=$5; level=$7
le() { local n=$1 i; for i in 1 2 3 4 5 6 7 8; do printf "\\x$(printf %02x $((n & 255)))"; n=$((n >> 8)); done; }
cd "$game"
find . -name '*.ttpf' | sed 's,^\./,,' | sort | while read -r rel; do
    pack="$out/${rel%.ttpf}.txp"
    if [ -e "$pack" ]; then echo "kept $rel"; continue; fi
    [ ! -e "$0.fail-$(basename "$rel")" ] || exit 3
    mkdir -p "$(dirname "$pack")"
    secs=$(stat -c %Y "$rel")
    {
        printf 'NVTXP001\x01\0\0\0'; le 0
        printf "\\x$(printf %02x "$level")\\0\\0\\0"
        le "$(stat -c %s "$rel")"; le $((secs * 10000000 + 116444736000000000))
        for i in 1 2 3 4 5; do le 0; done
        le 128; le 0
        for i in 1 2 3 4; do le 7; done
    } > "$pack"
    echo "baked $rel"
done
"#;

/// A release folder, a game folder, a tools folder and a `/proc` below one temporary folder.
struct Bench {
    base: PathBuf,
    cancel: AtomicBool,
    /// The job log, with what `cancellable` was told as `cancel: ...`.
    log: RefCell<Vec<String>>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(&self.base);
        }
    }
}

pub(crate) fn put_program(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

impl Bench {
    fn new(name: &str) -> Bench {
        let base = std::env::temp_dir().join(format!("larp-launcher-lmb-linux-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let b = Bench { base: fs::canonicalize(base).unwrap(), cancel: AtomicBool::new(false), log: RefCell::default() };
        for name in ["game_scarlett_master.exe", "MicrosoftGame.config", "shaders.rpf", "x64a.rpf", "tex/a.ttpf", "tex/deep/b.ttpf"] {
            b.put(&format!("My Game/{name}"), &format!("game {name}"));
        }
        for name in ["a.ttpf", "deep/b.ttpf"] {
            let f = fs::File::options().write(true).open(b.at("My Game/tex").join(name)).unwrap();
            f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000)).unwrap();
        }
        for name in RELEASE_TOOLS {
            b.put(&format!("lmb/tools/{name}"), &format!("release {name}"));
        }
        for (name, text) in [("larp-launcher.exe", "launcher"), ("lmb.toml", "my"), ("mods/mine.txt", "my mod"), ("data/save", "my save")] {
            b.put(&format!("lmb/{name}"), text);
        }
        put_program(&b.at("tools/larp-convert"), FAKE_CONVERT);
        put_program(&b.at("tools/scarlett-gut"), "#!/bin/sh\n");
        put_program(&b.at("tools/larp-baker"), FAKE_BAKER);
        b.put("proc/self/comm", "x");
        b.put("proc/42/comm", "bash\n");
        b.put("proc/42/cmdline", "bash\0larp.exe\0");
        b
    }

    fn at(&self, name: &str) -> PathBuf {
        self.base.join(name)
    }

    fn put(&self, name: &str, text: &str) {
        fs::create_dir_all(self.at(name).parent().unwrap()).unwrap();
        fs::write(self.at(name), text).unwrap();
    }

    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.at(name)).unwrap_or_else(|_| "<none>".into())
    }

    /// Every file below `name` with its hash.
    fn picture(&self, name: &str) -> Vec<String> {
        let dir = self.at(name);
        let files = files_below("en", &dir).unwrap();
        let mut all: Vec<_> = files.iter().map(|f| format!("{} {}", f.display(), sha256_file(&dir.join(f)).unwrap())).collect();
        all.sort();
        all
    }

    fn check(&self) -> Result<Plan, String> {
        check("en", &self.at("lmb"), &self.at("My Game"))
    }

    fn setup(&self) -> Result<(), String> {
        let _tools = TOOLS_AT_WORK.read().unwrap_or_else(|e| e.into_inner());
        self.log.borrow_mut().clear();
        let run = Run {
            lang: "en",
            cancel: &self.cancel,
            on_line: &|l| self.log.borrow_mut().push(l.to_string()),
            cancellable: &|on| self.log.borrow_mut().push(format!("cancel: {on}")),
            proc: &self.at("proc"),
        };
        setup(&run, &self.check()?, &self.at("tools"), "0.9.1", &self.at("My Game"))
    }

    fn set_up(&self) -> bool {
        set_up(&self.at("lmb"), "0.9.1", &self.at("My Game"))
    }

    fn backups(&self) -> Vec<PathBuf> {
        fs::read_dir(self.at("lmb").join(BACKUPS)).into_iter().flatten().flatten().map(|e| e.path()).collect()
    }

    fn publish(&self) -> PathBuf {
        let root = self.at("lmb");
        publish("en", &root, &changed_outputs("en", &root, &root.join(STATE).join("new")).unwrap()).unwrap().unwrap()
    }

    fn stage_all(&self) {
        for name in OUTPUTS {
            self.put(&format!("lmb/{STATE}/new/{name}"), &format!("new {name}"));
        }
    }
}

#[test]
fn paths_become_windows_paths_on_drive_z() {
    let of = |p: &str| windows_path(Path::new(p));
    assert_eq!(of("/home/me/My Game").as_deref(), Some(r"Z:\home\me\My Game"));
    assert_eq!(of("/mnt/Spiele/Größe").as_deref(), Some(r"Z:\mnt\Spiele\Größe"));
    for bad in ["relative/x", "/a\\b", "/a:b", "/a\nb", "/what?", "/a./b", "/a /b"] {
        assert_eq!(of(bad), None, "{bad}");
    }
}

#[test]
fn running_programs_are_recognised() {
    let busy = |argv0: &str, comm: &str| is_busy(argv0, comm, Path::new("/r/Lmb"));
    assert!(busy(r"Z:\x\Larp.exe", ""));
    assert!(busy("/opt/larp-convert", ""));
    assert!(busy("", "game_scarlett_m\n"));
    assert!(busy("", "larp-launcher.e\n"));
    assert!(busy(r"Z:\r\lmb\Old Name.exe", ""));
    // our own launcher, an editor, a folder beside it
    assert!(!busy("/usr/bin/larp-launcher", "larp-launcher"));
    assert!(!busy("vim", "vim"));
    assert!(!busy("/r/lmb2/x", ""));
    assert!(running_in(Path::new("/no/such/proc"), Path::new("/r")), "not known counts as running");
}

#[test]
fn the_game_folder_is_checked() {
    let b = Bench::new("source");
    let game = b.at("My Game");
    let s = find_source("en", &game).unwrap();
    assert_eq!((&s.dir, &s.exe), (&game, &game.join("game_scarlett_master.exe")));
    assert_eq!(s.textures.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["tex/a.ttpf", "tex/deep/b.ttpf"]);
    // one folder further down, in other letter case
    let outer = b.at("outer");
    let content = outer.join("Content");
    fs::create_dir(&outer).unwrap();
    fs::rename(&game, &content).unwrap();
    fs::rename(content.join("shaders.rpf"), content.join("Shaders.RPF")).unwrap();
    assert_eq!(find_source("en", &outer).unwrap().dir, content);
    b.put("outer/Content/tex/A.TTPF", "x");
    assert!(find_source("en", &outer).is_err_and(|e| e.contains("only in upper and lower case")));
    fs::remove_file(content.join("tex/A.TTPF")).unwrap();
    fs::remove_file(content.join("MicrosoftGame.config")).unwrap();
    fs::remove_file(content.join("x64a.rpf")).unwrap();
    let args = [("p", &*content.display().to_string()), ("files", "MicrosoftGame.config, *.rpf")];
    assert_eq!(find_source("en", &content).err(), Some(trf("en", "err.lmb_game_dir", &args)));
    assert!(find_source("en", &b.at("nowhere")).is_err() && find_source("en", Path::new("relative")).is_err());
}

#[test]
fn undo_restores_even_when_it_is_interrupted_itself() {
    let b = Bench::new("publish");
    let root = b.at("lmb");
    b.stage_all();
    b.put("lmb/larp.exe", "old exe");
    b.put("lmb/larp_hal.dll", "new larp_hal.dll");
    b.put("lmb/moonshot-setup.json", "{}");
    let before = b.picture("lmb");
    let changed = changed_outputs("en", &root, &root.join(STATE).join("new")).unwrap();
    assert!(changed.len() == OUTPUTS.len() - 1 && !changed.contains(&"larp_hal.dll"));
    let backup = b.publish();
    assert_eq!(fs::read_to_string(backup.join("larp.exe")).unwrap(), "old exe");
    assert_eq!(b.text("lmb/larp.exe"), "new larp.exe");
    assert!(backup.join(LAUNCHER_RECORD).is_file() && !root.join(LAUNCHER_RECORD).exists());
    let plan = b.text(&format!("lmb/{STATE}/plan"));
    undo("en", &root).unwrap();
    let staged = format!("{STATE}/new/larp.exe ");
    assert_eq!(b.picture("lmb"), before.into_iter().filter(|l| !l.starts_with(&staged)).collect::<Vec<_>>());
    // the same undo again, as after a stop just before the plan was removed
    b.put(&format!("lmb/{STATE}/plan"), &plan);
    undo("en", &root).unwrap();
    assert_eq!((b.text("lmb/larp.exe"), b.text("lmb/moonshot-setup.json")), ("old exe".into(), "{}".into()));
    assert!(b.backups().is_empty() && !root.join(MANIFEST).exists());
    // interrupted, then the folder is moved before the next run
    b.stage_all();
    b.publish();
    assert_eq!(b.text("lmb/larp.exe"), "new larp.exe");
    let moved = b.at("moved");
    fs::rename(&root, &moved).unwrap();
    undo("en", &moved).unwrap();
    assert_eq!((b.text("moved/larp.exe"), b.text("moved/moonshot-setup.json")), ("old exe".into(), "{}".into()));
    // stopped before the plan was written: nothing was moved, so there is nothing to undo
    undo("en", &moved).unwrap();
    assert_eq!(b.text("moved/larp.exe"), "old exe");
    // a plan that names anything else moves nothing
    for plan in ["larp-lmb-setup-backup/../x\nnew larp.exe", "larp-lmb-setup-backup/1\nnew larp.exe\nnew lmb.toml", ""] {
        b.put(&format!("moved/{STATE}/plan"), plan);
        assert!(undo("en", &moved).is_err() && b.text("moved/larp.exe") == "old exe", "{plan}");
    }
}

#[test]
fn a_linked_file_is_replaced_and_what_it_points_to_stays() {
    let b = Bench::new("link");
    b.put("elsewhere/larp.exe", "game game_scarlett_master.exe");
    symlink(b.at("elsewhere/larp.exe"), b.at("lmb/larp.exe")).unwrap();
    b.setup().unwrap();
    assert!(!is_link(&b.at("lmb/larp.exe")));
    assert_eq!(b.text("lmb/larp.exe"), "game game_scarlett_master.exe");
    assert_eq!(b.text("elsewhere/larp.exe"), "game game_scarlett_master.exe");
}

#[test]
fn nothing_is_written_through_a_link_into_the_game_folder() {
    let b = Bench::new("linkgame");
    let game = b.picture("My Game");
    let refused = |p: &str| {
        let e = b.setup().unwrap_err();
        assert_eq!(e, trf("en", "err.lmb_link_game", &[("p", &b.at("lmb").join(p).display().to_string())]));
    };
    symlink(b.at("My Game"), b.at("lmb/packs")).unwrap();
    assert!(b.setup().unwrap_err().contains("linked into the game folder"));
    fs::remove_file(b.at("lmb/packs")).unwrap();
    fs::create_dir(b.at("lmb/packs")).unwrap();
    symlink(b.at("My Game/tex"), b.at("lmb/packs/tex")).unwrap();
    fs::rename(b.at("My Game/tex/deep"), b.at("deep")).unwrap();
    refused("packs/tex");
    fs::rename(b.at("deep"), b.at("My Game/tex/deep")).unwrap();
    fs::remove_file(b.at("lmb/packs/tex")).unwrap();
    // our own folders must not be links at all
    for name in [STATE, BACKUPS] {
        symlink(b.at("My Game"), b.at("lmb").join(name)).unwrap();
        assert!(b.setup().is_err(), "{name}");
        fs::remove_file(b.at("lmb").join(name)).unwrap();
    }
    assert_eq!(b.picture("My Game"), game);
}

#[test]
fn a_full_run_and_a_second_one_that_keeps_everything() {
    let b = Bench::new("full");
    b.put("lmb/larp.exe", "old exe");
    let game = b.picture("My Game");
    assert!(!b.set_up());
    b.setup().unwrap();
    assert_eq!(b.picture("My Game"), game);
    assert_eq!(b.text("lmb/larp.exe"), "game game_scarlett_master.exe");
    let line = format!("{}\n", windows_path(&b.at("My Game")).unwrap());
    assert_eq!(b.text("lmb/larp-game-dir.txt"), line);
    let manifest = b.text("lmb/larp-manifest.json");
    assert!(manifest.contains(&format!("\"larp-game-dir.txt\": \"{}\"", sha256_hex(line.as_bytes()))));
    assert_eq!(b.text("lmb/larp-manifest.sha256"), format!("{}\n", sha256_hex(manifest.as_bytes())));
    assert!(b.at("lmb/packs/tex/a.txp").is_file() && b.at("lmb/packs/tex/deep/b.txp").is_file());
    assert_eq!(
        (b.text("lmb/lmb.toml"), b.text("lmb/data/save"), b.text("lmb/mods/mine.txt")),
        ("my".into(), "my save".into(), "my mod".into())
    );
    assert!(!b.at("lmb").join(STATE).exists());
    let backups = b.backups();
    assert_eq!(backups.len(), 1);
    assert_eq!(fs::read_to_string(backups[0].join("larp.exe")).unwrap(), "old exe");
    assert_eq!(plan_packs(&b.at("lmb"), &find_source("en", &b.at("My Game")).unwrap().textures).kept, 2);
    // cancelling is off only while the installed files change
    let told: Vec<String> = b.log.borrow().iter().filter(|l| l.starts_with("cancel: ")).cloned().collect();
    assert_eq!(told, ["cancel: false", "cancel: true"]);
    // for this release and this game folder only
    assert!(b.set_up() && !set_up(&b.at("lmb"), "0.9.2", &b.at("My Game")) && !set_up(&b.at("lmb"), "0.9.1", &b.at("other")));
    let lmb = b.picture("lmb");
    b.setup().unwrap();
    assert_eq!(b.picture("lmb"), lmb);
}

#[test]
fn a_failed_check_puts_the_old_files_back() {
    let b = Bench::new("rollback");
    let root = b.at("lmb");
    b.put("lmb/larp.exe", "old exe");
    b.put("tools/larp-convert.fail-verify", "");
    assert_eq!(b.setup(), Err(trf("en", "err.lmb_tool", &[("name", "larp-convert"), ("e", "exit code 1")])));
    assert!(b.text("lmb/larp.exe") == "old exe" && !root.join(MANIFEST).exists());
    assert!(b.backups().is_empty() && !root.join(PACKS).exists() && !is_interrupted(&root) && !b.set_up());
    // a run that was killed after moving files is undone by the next one
    fs::remove_file(b.at("tools/larp-convert.fail-verify")).unwrap();
    b.stage_all();
    b.publish();
    assert!(is_interrupted(&root));
    b.setup().unwrap();
    let backups = b.backups();
    assert_eq!(backups.len(), 1);
    assert_eq!(fs::read_to_string(backups[0].join("larp.exe")).unwrap(), "old exe");
}

#[test]
fn a_stopped_bake_goes_on_and_bad_packs_are_set_aside() {
    let b = Bench::new("packs");
    b.put("lmb/packs/tex/deep/b.txp", "a BAD pack");
    b.put("tools/larp-baker.fail-b.ttpf", "");
    assert!(b.setup().unwrap_err().contains("Finished texture packs are kept"));
    assert!(b.at("lmb/packs/tex/a.txp").is_file() && !b.at("lmb/packs/tex/deep/b.txp").exists() && !b.set_up());
    let aside: Vec<PathBuf> = fs::read_dir(b.at("lmb/packs/tex/deep")).unwrap().map(|e| e.unwrap().path()).collect();
    assert!(aside.len() == 1 && aside[0].file_name().unwrap().to_string_lossy().starts_with("b.txp.old-"));
    assert_eq!(fs::read_to_string(&aside[0]).unwrap(), "a BAD pack");
    fs::remove_file(b.at("tools/larp-baker.fail-b.ttpf")).unwrap();
    b.setup().unwrap();
    assert!(b.text("tools/larp-baker.log").contains("--level 2\n") && b.set_up());
    // whole by its header, but the baker finds it damaged
    let pack = b.at("lmb/packs/tex/a.txp");
    let mut bytes = fs::read(&pack).unwrap();
    bytes[96..99].copy_from_slice(b"BAD");
    fs::write(&pack, bytes).unwrap();
    assert!(b.setup().unwrap_err().contains("is damaged and was renamed") && !pack.exists() && !b.set_up());
    b.setup().unwrap();
    assert!(pack.is_file() && b.set_up());
}

#[test]
fn cancelling_leaves_the_release_as_it_was() {
    let b = Bench::new("cancel");
    b.put("lmb/larp.exe", "old exe");
    b.cancel.store(true, Ordering::SeqCst);
    assert_eq!(b.setup(), Err(tr("en", "err.lmb_cancelled").to_string()));
    assert!(b.text("lmb/larp.exe") == "old exe" && b.backups().is_empty() && !is_interrupted(&b.at("lmb")));
}

#[test]
fn refusals_leave_the_release_as_it_was() {
    let b = Bench::new("refuse");
    let lmb = b.picture("lmb");
    b.put("proc/77/cmdline", "Z:\\games\\larp.exe\0--x\0");
    assert_eq!(b.setup(), Err(tr("en", "err.lmb_busy").to_string()));
    fs::remove_dir_all(b.at("proc/77")).unwrap();
    assert_eq!(b.picture("lmb"), lmb);

    b.put("tools/larp-convert.extra", "");
    assert_eq!(b.setup(), Err(trf("en", "err.lmb_converter", &[("e", "lmb.toml")])));
    assert!(b.text("lmb/lmb.toml") == "my" && !b.at("lmb/larp.exe").exists());
    fs::remove_file(b.at("tools/larp-convert.extra")).unwrap();

    b.put("lmb/moonshot-setup.json", "{\n  \"pending\": {\n");
    assert_eq!(b.setup(), Err(tr("en", "err.lmb_setup_pending").to_string()));
    fs::remove_file(b.at("lmb/moonshot-setup.json")).unwrap();

    fs::create_dir(b.at("lmb/.git")).unwrap();
    assert!(b.setup().unwrap_err().contains("Git repository"));
    fs::remove_dir(b.at("lmb/.git")).unwrap();

    let inside = b.at("My Game/lmb");
    fs::rename(b.at("lmb"), &inside).unwrap();
    let why = || check("en", &inside, &b.at("My Game")).err().unwrap();
    assert!(why().contains("a folder of its own"));
    fs::remove_file(inside.join("tools/cut10c_calls.json")).unwrap();
    assert!(why().contains("tools/cut10c_calls.json"));
}
