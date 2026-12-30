//! Holds every function ported to Blood against its Rust version: the fixtures, and generated
//! broken input. `larp-launcher-blood --blood-compare [SEED]` runs it on both systems, and
//! `blood/build.sh test` runs it with Blood as a library. It writes only to a temporary folder.
//!
//! A trap in Blood ends the program (exit code 101 and Blood's message), which is a failure too.

use crate::{blood, ini, nvheap, stuck, titlevalues};
use std::fmt::{Debug, Write};
use std::path::Path;
use std::time::{Duration, Instant};

const SETTINGS: [&str; 2] =
    [include_str!("../tests/fixtures/settings-v1.2.3.ini"), include_str!("../tests/fixtures/settings-v1.2.3-default.ini")];
const LOGS: [&str; 2] = [include_str!("../tests/fixtures/play-perf-inworld.log"), include_str!("../tests/fixtures/play-perf-sample.log")];

/// Jobs that Blood answers at the same time, as the launcher's threads do.
const THREADS: u64 = 8;
/// Generated inputs per thread for each kind.
const ROUNDS: u32 = if cfg!(debug_assertions) { 300 } else { 3000 };

/// What ini files are made of, whole and broken.
const INI: &[&str] = &[
    "\n",
    "\n",
    "\r\n",
    "\r",
    "\r\r\n",
    " ",
    "\t",
    "\u{b}",
    "\u{85}",
    "\u{a0}",
    "\u{1680}",
    "\u{2003}",
    "\u{2028}",
    "\u{202f}",
    "\u{205f}",
    "\u{3000}",
    "\u{200b}",
    "\u{feff}",
    "\0",
    "\u{1b}",
    "\"",
    "\\",
    "ä",
    "’",
    "\u{1F600}",
    "e\u{301}",
    ";",
    "; ",
    "#",
    "# ",
    ";; ",
    "[",
    "]",
    "[]",
    "[ ]",
    "[picture]",
    "[ picture ]",
    "[Picture]\n",
    "[x]\r\n",
    "=",
    " = ",
    "==",
    "a",
    "A",
    "key",
    "Key",
    "key = 1\n",
    "a = 2\r\n",
    "key=",
    "=1\n",
    "; Values: ",
    "Values: ",
    "; Values: 0 to 30. x\n",
    "; Values: default, 1 to 2, on (x). ",
    " to ",
    ", ",
    ",",
    ". ",
    ".",
    "...",
    " (",
    ")",
    "(",
    "0",
    "-1",
    "+5",
    ".5",
    "5.",
    "1e3",
    "1E-3",
    "1e999",
    "-1e999",
    "1e-999",
    "0x10",
    "1_0",
    "inf",
    "-Infinity",
    "nan",
    "-NaN",
    "0.1",
    "179769313486231580793728971405301",
    "4.9406564584124654e-324",
    "2.2250738585072011e-308",
    "9007199254740993",
    "123456789012345678901234567890.123456789",
];

/// What the lines that matter in play.log are made of.
const LOG: &[&str] = &[
    "\n",
    "\r\n",
    "\r",
    " ",
    "nvidia ",
    "nvidia         effective application: ",
    " effective application: ",
    "profile \"",
    "profile \"Larp (shader heap)\", matched application \"larp.exe\", ",
    "profile \"Some Game\", matched application \"",
    "\", matched application",
    "in no profile, ",
    "shader heap ",
    "shader heap not set (the driver's 512 MiB)",
    "shader heap 2048 MiB (0x80000000)",
    "shader heap 1024 MiB",
    "not set",
    " MiB",
    "MiB",
    "2047.5",
    "2047.4999999999999",
    "0.5",
    "-3",
    "1e10",
    "nan",
    "inf",
    "4294967295.4",
    "effective application: the basename lookup did not identify the same profile",
    "settings       the title's own values:",
    "the title's own values: ",
    "the title\u{2019}s own values: ",
    "the title",
    "'s own values:",
    "resolution=3840x2160",
    "a=b",
    "a = c",
    "ä=’",
    "=",
    "==",
    ",",
    ", ",
    "\u{1b}",
    "\u{1b}[",
    "\u{1b}[1;32m",
    "\u{1b}]",
    "\u{1b}]0;x\u{7}",
    "\u{1b}]0;x\u{1b}\\",
    "\u{1b}é",
    "\u{7}",
    "\\",
    "\"",
    "\0",
    "\u{2028}",
    "\u{a0}",
    "é",
    "\u{1F600}",
    "~",
    "@",
    "?",
];

/// xorshift64*: the same inputs for the same seed on every system.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 33) as usize % n.max(1)
    }

    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }

    fn pick<'a, T: ?Sized>(&mut self, list: &[&'a T]) -> &'a T {
        list[self.below(list.len())]
    }

    /// Up to `most` pieces of `list` after each other.
    fn text(&mut self, list: &[&str], most: usize) -> String {
        (0..self.below(most + 1)).map(|_| self.pick(list)).collect()
    }

    /// `text` with a few pieces put in, places cut out and the end cut off.
    fn broken(&mut self, text: &str, list: &[&str]) -> String {
        let mut chars: Vec<char> = text.chars().collect();
        for _ in 0..=self.below(12) {
            let at = self.below(chars.len() + 1);
            match self.below(8) {
                0 => chars.truncate(at),
                1 | 2 => drop(chars.drain(at..(at + self.below(40)).min(chars.len()))),
                _ => drop(chars.splice(at..at, self.pick(list).chars())),
            }
        }
        chars.into_iter().collect()
    }
}

/// `f` in Rust and in Blood; Err when they differ. Debug tells apart what `==` does not (-0.0) and
/// finds equal what `==` does not (NaN).
fn same<T: Debug>(what: &str, input: &dyn Debug, f: impl Fn() -> T) -> Result<(), String> {
    let refused = blood::counts().1;
    let (rust, ported) = (format!("{:?}", blood::in_rust(&f)), format!("{:?}", f()));
    if blood::counts().1 != refused {
        return Err(format!("{what}: Blood gave no answer\ninput: {input:?}"));
    }
    if rust != ported {
        return Err(format!("{what} differs\ninput: {input:?}\nRust:  {rust}\nBlood: {ported}"));
    }
    Ok(())
}

fn same_ini(text: &str, r: &mut Random) -> Result<(), String> {
    same("ini::parse", &text, || ini::parse(text))?;
    // sections and keys of the file itself, and others
    let known = blood::in_rust(|| ini::parse(text));
    let target = |r: &mut Random| {
        if known.is_empty() || r.chance(4) {
            (r.pick(&["", "picture", "x", "new", "a]b", "ä"]).to_string(), r.pick(&["a", "key", "Key", "neu", "", "ß"]).to_string())
        } else {
            let s = &known[r.below(known.len())];
            (s.section.clone(), s.key.clone())
        }
    };
    let values = ["", "1", "on", "ä b", "a\nb = 2", "\u{3000}", "\"q\"", "x\r"];
    let changes: Vec<ini::Change> = (0..r.below(5))
        .map(|_| {
            let (section, key) = target(r);
            (section, key, r.pick(&values).to_string())
        })
        .collect();
    same("ini::set_values", &(text, &changes), || ini::set_values(text, &changes))?;
    let targets: Vec<_> = (0..r.below(4)).map(|_| target(r)).collect();
    let section = target(r).0;
    let upper: Vec<String> = targets.iter().map(|t| if r.chance(2) { t.1.to_uppercase() } else { t.1.clone() }).collect();
    let keys: Vec<&str> = upper.iter().map(String::as_str).collect();
    same("ini::remove_keys", &(text, &section, &keys), || ini::remove_keys(text, &section, &keys))?;
    let drop = |s: &str, k: &str| targets.iter().any(|t| t.0 == s && t.1 == k);
    same("ini::remove_key_lines", &(text, &targets), || ini::remove_key_lines(text, drop))
}

/// A play.log in the folder `dir`, read by both.
fn same_log(dir: &Path, bytes: &[u8], r: &mut Random) -> Result<(), String> {
    let file = dir.join("logs").join("play.log");
    std::fs::write(&file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    let shown = String::from_utf8_lossy(bytes);
    same("titlevalues::parse_title_values", &shown, || titlevalues::parse_title_values(&shown))?;
    same("titlevalues::from_play_log", &bytes, || titlevalues::from_play_log(dir))?;
    let code = [-2005270523, -2005270522, -2005270521, 0, 1, i32::MIN][r.below(6).min(r.below(6))];
    let vram = [0.0, -0.0, 8.0, 10.999999999999998, 11.0, 15.6, 24.0, f64::NAN, f64::INFINITY, -1.0][r.below(10)];
    same("nvheap::advice", &(bytes, code, vram), || nvheap::advice(dir, code, vram))
}

fn same_stuck(r: &mut Random) -> Result<(), String> {
    let code = [None, Some(0), Some(259), Some(1), Some(0xC000_0005), Some(u32::MAX)][r.below(6)];
    let probe = match r.below(6) {
        0 => stuck::Probe::NoSuchProcess,
        1 => stuck::Probe::Denied,
        _ => stuck::Probe::Open { exit_code: code, signaled: r.chance(3), deleting: r.chance(3) },
    };
    same("stuck::ending", &probe, || stuck::ending(probe))?;
    let (gone, taken) = (r.chance(2), r.chance(2));
    same("stuck::stop_result", &(gone, taken), || stuck::stop_result(gone, taken))?;
    // one life of a tracker: looks and kills at times that mostly go on by two seconds
    let ids = [(0, 0), (10, 1), (10, 2), (20, u64::MAX), (u32::MAX, 7)];
    let mut now = if r.chance(9) { u64::MAX - 40 } else { r.below(1000) as u64 };
    let steps: Vec<_> = (0..r.below(60))
        .map(|_| {
            now = if r.chance(20) { r.next() >> r.below(64) } else { now.saturating_add([2, 2, 2, 0, 5, 7][r.below(6)]) };
            let kill = r.chance(9).then(|| ids[r.below(5)]);
            let seen = ids.map(|id| (!r.chance(4)).then(|| stuck::Seen { id, ending: !r.chance(9) }));
            (now, kill, seen.into_iter().take(r.below(4)).flatten().collect::<Vec<_>>())
        })
        .collect();
    same("stuck::Tracker", &steps, || {
        let mut t = stuck::Tracker::new();
        let mut out = String::new();
        for (now, kill, seen) in &steps {
            if let Some(id) = kill {
                t.killed(*now, *id);
            }
            let _ = write!(out, "{:?} {:?} ", t.look(*now, seen), t.ending);
            for pid in [0, 10, 20, u32::MAX] {
                let _ = write!(out, "{}{} ", t.is_stuck_pid(pid), t.is_ending_pid(pid));
            }
        }
        out
    })
}

fn one_thread(seed: u64, dir: &Path) -> Result<(), String> {
    let mut r = Random::new(seed);
    std::fs::create_dir_all(dir.join("logs")).map_err(|e| e.to_string())?;
    for text in SETTINGS {
        same_ini(text, &mut r)?;
        same_ini(&text.replace('\n', "\r\n"), &mut r)?;
    }
    for log in LOGS {
        same_log(dir, log.as_bytes(), &mut r)?;
    }
    for i in 0..ROUNDS {
        let text = r.text(INI, 60);
        same_ini(&text, &mut r)?;
        same_stuck(&mut r)?;
        let mut log = r.text(LOG, 40).into_bytes();
        // the line that counts, so that not every broken log says nothing
        if r.chance(2) {
            let line = r.text(LOG, 6);
            let end = r.text(LOG, 6);
            log.extend(format!("\nnvidia  effective application: {line}shader heap {end} MiB\nx the title's own values:{end}\n").bytes());
        }
        // and bytes that are not UTF-8
        for _ in 0..r.below(3) {
            let at = r.below(log.len() + 1);
            log.insert(at, [0xFF, 0xC3, 0xE2, 0x80, 0xF0, 0xED, 0xA0, 0xC0][r.below(8)]);
        }
        same_log(dir, &log, &mut r)?;
        // the fixtures are long: fewer of them
        if i % 10 == 0 {
            let text = SETTINGS[r.below(2)];
            let text = r.broken(text, INI);
            same_ini(&text, &mut r)?;
        }
    }
    // the line behind the part that is searched, and across its end
    for before in [256 * 1024 - 200, 256 * 1024 - 60, 256 * 1024 + 1] {
        let mut log = vec![b'\n'; before];
        log.extend(b"nvidia  effective application: in no profile, shader heap 1024 MiB\nx the title's own values: a=1\n");
        same_log(dir, &log, &mut r)?;
    }
    Ok(())
}

/// A folder without a log, one that is not there, and a log that another program writes to.
fn files(dir: &Path) -> Result<(), String> {
    let ask = |d: &Path| {
        same("titlevalues::from_play_log", &d, || titlevalues::from_play_log(d))?;
        same("nvheap::advice", &d, || nvheap::advice(d, -2005270523, 8.0))
    };
    std::fs::create_dir_all(dir.join("logs")).map_err(|e| e.to_string())?;
    ask(dir)?;
    ask(&dir.join("not there"))?;
    ask(Path::new(""))?;
    ask(Path::new("a\0b"))?;
    let file = dir.join("logs").join("play.log");
    let mut writer = std::fs::File::create(&file).map_err(|e| e.to_string())?;
    let line = b"nvidia  effective application: in no profile, shader heap 512 MiB\nthe title's own values: a=1\n";
    std::io::Write::write_all(&mut writer, line).map_err(|e| e.to_string())?;
    ask(dir)?;
    // both must have read it, not both failed
    let read = titlevalues::from_play_log(dir).is_some() && nvheap::advice(dir, -2005270523, 8.0).is_some();
    drop(writer);
    if !read {
        return Err("a log that is still open was not read".into());
    }
    // the same with a separator at the end, and on Windows with the other one
    let shown = dir.display().to_string();
    ask(Path::new(&format!("{shown}{}", std::path::MAIN_SEPARATOR)))?;
    ask(Path::new(&shown.replace('\\', "/")))?;
    // Windows drops a dot or a space at the end of a name, Blood's file calls refuse them
    ask(Path::new(&format!("{shown}.")))?;
    ask(Path::new(&format!("{shown} ")))
}

/// The time of `f`, the best of some runs.
fn time<T>(f: impl Fn() -> T) -> Duration {
    let one = |_| {
        let start = Instant::now();
        std::hint::black_box(f());
        start.elapsed()
    };
    (0..50).map(one).min().unwrap_or_default()
}

/// Compares everything; Ok with a short report when nothing differs.
pub fn run(seed: u64) -> Result<String, String> {
    let before = blood::counts();
    same("ini::parse", &"", || ini::parse(""))?;
    if blood::counts().0 == before.0 {
        return Err("Blood is not connected, so there is nothing to compare".into());
    }
    let dir = std::env::temp_dir().join(format!("larp-blood-compare-{}-ü ’", std::process::id()));
    let result = files(&dir.join("files")).and_then(|()| {
        std::thread::scope(|s| {
            let threads: Vec<_> = (0..THREADS)
                .map(|i| {
                    let dir = dir.join(format!("{i}"));
                    s.spawn(move || one_thread(seed.wrapping_mul(THREADS).wrapping_add(i), &dir))
                })
                .collect();
            threads.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| Err("a thread panicked".into())))
        })
    });
    let _ = std::fs::remove_dir_all(&dir);
    result.map_err(|e| format!("seed {seed}: {e}"))?;
    let text = SETTINGS[1];
    let (rust, ported) = (time(|| blood::in_rust(|| ini::parse(text))), time(|| ini::parse(text)));
    Ok(format!(
        "no difference in {} calls to Blood (seed {seed}); a whole settings.ini takes {rust:?} in Rust, {ported:?} in Blood",
        blood::counts().0 - before.0
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn rust_and_blood_answer_the_same() {
        // without Blood (`off`) there is nothing to compare
        if std::env::var(crate::blood::LIB_ENV).as_deref() != Ok("off") {
            println!("{}", super::run(1).unwrap());
        }
    }
}
