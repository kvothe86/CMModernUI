// The side files: what our own pages keep per game next to the exe (`KINDS`), named after the game's number
// (`challenge::game_numbers`). Here is which file a game uses, how one is read and written, and how they stay in step with
// the save: each save writes `<save>.extra` next to the .sav with this game's files in it; loading that save puts them
// back. A save without one (or changed since) leaves the files as they are. Only the host (or a single
// player) saves, loads and runs the days, so a network client does nothing here.
#![allow(static_mut_refs)]

use super::cmui::game_file;
use super::{challenge, kits, own_news};
use crate::registro;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Mutex;

const LEAGUE: &str = "cmchallenge";
const KINDS: [(&str, &str); 9] = [
    ("cmui_diary", "tsv"), ("cmui_season", "txt"), ("cmui_milestones", "txt"), ("cmui_fans", "txt"), ("cmui_staff", "txt"),
    ("cmui_cheesecorner", "txt"), ("cmui_kits", "txt"), ("cmui_lineups", "txt"), (LEAGUE, "tsv"),
];
/// The kinds of which the files under the other managers' numbers are read too (`read_all`).
const MERGED: [&str; 2] = ["cmui_staff", "cmui_cheesecorner"];
/// What a load put away last, in the form of a save's own bundle.
const BEFORE_LOAD: &str = "cmui_before_load.extra";
const MARK: &[u8; 8] = b"CMEXTRA1";
/// How much of each end of the .sav goes in its stamp.
const END: u64 = 0x10000;

type Files = Vec<(String, Vec<u8>)>;

/// The files in use: kind, name, how many human managers there were when it was chosen.
static mut IN_USE: Vec<(&str, String, usize)> = Vec::new();
/// Counts the games loaded or left: what a part remembers of one is worth nothing in the next.
static mut GAME: u32 = 0;
/// The game comes from a save (else it is a new one, which has no files under other managers' numbers).
static mut LOADED: bool = false;
/// What was logged of this game: a file that stays locked is asked for at every draw.
static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn say(line: String) {
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if !said.contains(&line) {
        registro::linha(&line);
        said.push(line);
    }
}

fn exists(file: &str) -> bool {
    Path::new(file).exists()
}

/// The number of the game in memory in this session.
pub(crate) unsafe fn game() -> u32 {
    GAME
}

/// The names a kind's file can have, the first human manager's first.
unsafe fn names(kind: &str) -> Vec<String> {
    let ext = KINDS.iter().find(|k| k.0 == kind).map_or("txt", |k| k.1);
    let games = if kind == LEAGUE { challenge::league_numbers() } else { challenge::game_numbers() };
    games.into_iter().map(|g| game_file(kind, g, ext)).collect()
}

/// The first name that is there (`all`: of every manager, else of the first alone), else the first manager's.
fn choose(names: &[String], all: bool, there: impl Fn(&str) -> bool) -> Option<String> {
    names.iter().take(if all { names.len() } else { 1 }).find(|n| there(n)).or(names.first()).cloned()
}

/// This game's file of a kind; None before a human manager has a first job. Once there it stays the same for as long as
/// the game is played, whoever joins or leaves: the first manager, and with him the number, can change.
pub(crate) unsafe fn file(kind: &'static str) -> Option<String> {
    let humans = challenge::human_count();
    if let Some(u) = IN_USE.iter().find(|u| u.0 == kind) {
        if u.2 == humans || exists(&u.1) {
            return Some(u.1.clone());
        }
    }
    let chosen = choose(&names(kind), LOADED, exists)?;
    // (a new career of the same manager at the same club has the number of the last one: that one's files are put away,
    // not written on; the league is shared on purpose)
    if !LOADED && kind != LEAGUE && exists(&chosen) {
        let away = (1..).map(|k| format!("{chosen}.old{k}")).find(|a| !exists(a)).unwrap_or_default();
        if let Err(e) = std::fs::rename(&chosen, &away) {
            say(format!("side files: {chosen} of an earlier career cannot be put away ({e})"));
        }
    }
    IN_USE.retain(|u| u.0 != kind);
    IN_USE.push((kind, chosen.clone(), humans));
    Some(chosen)
}

/// This game's file of a kind, then those under the other managers' numbers: a save from before `.extra` may have
/// stories in several.
unsafe fn files(kind: &'static str) -> Vec<String> {
    let Some(own) = file(kind) else { return Vec::new() };
    let mut all = if LOADED { names(kind) } else { Vec::new() };
    all.retain(|n| *n != own && exists(n));
    all.insert(0, own);
    all
}

/// A file's bytes, none when it is not there. None: it is there but cannot be read now (a virus scanner, a cloud copy);
/// that is not an empty file, and nothing may be written over it.
pub(crate) fn read(file: &str) -> Option<Vec<u8>> {
    match std::fs::read(file) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == ErrorKind::NotFound => Some(Vec::new()),
        Err(e) => {
            say(format!("side files: {file} cannot be read, left as it is ({e})"));
            None
        }
    }
}

/// The same as text; a byte that is not UTF-8 costs a letter, not the file.
pub(crate) fn read_text(file: &str) -> Option<String> {
    read(file).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// `file`, or while it is not there `older`, the one file for all games of an earlier version.
pub(crate) fn read_or(file: &str, older: &str) -> Option<Vec<u8>> {
    read(if exists(file) { file } else { older })
}

/// The text of all `files` of a kind.
pub(crate) unsafe fn read_all(kind: &'static str) -> Option<String> {
    files(kind).iter().map(|f| read_text(f)).collect::<Option<Vec<_>>>().map(|t| t.join("\n"))
}

/// Writes a file whole or not at all: beside it first, then in its place. False: the old one stands.
pub(crate) fn put(file: &Path, data: &[u8]) -> bool {
    let mut temp = file.as_os_str().to_os_string();
    temp.push(".tmp");
    let done = std::fs::write(&temp, data).and_then(|_| std::fs::rename(&temp, file));
    if let Err(e) = &done {
        say(format!("side files: {} cannot be written ({e})", file.display()));
    }
    done.is_ok()
}

/// `put` for a part's own file; an empty name is a part that has not read its file.
pub(crate) fn write(file: &str, data: impl AsRef<[u8]>) -> bool {
    !file.is_empty() && put(Path::new(file), data.as_ref())
}

// ---- the bundle next to a save ----

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// What a .sav is known by: its size and the hash of its first and last 64 KB.
fn stamp(save: &Path) -> std::io::Result<(u64, u64)> {
    let mut f = std::fs::File::open(save)?;
    let size = f.metadata()?.len();
    let mut ends = Vec::new();
    f.by_ref().take(END).read_to_end(&mut ends)?;
    if size > END {
        f.seek(SeekFrom::Start(size - END))?;
        f.by_ref().take(END).read_to_end(&mut ends)?;
    }
    Ok((size, hash(&ends)))
}

/// The mark, the save's stamp, how many files, each with its name and data (a length before both), a hash of it all.
fn bundle(stamp: (u64, u64), files: &Files) -> Vec<u8> {
    let mut o = MARK.to_vec();
    o.extend(stamp.0.to_le_bytes());
    o.extend(stamp.1.to_le_bytes());
    o.extend((files.len() as u32).to_le_bytes());
    for (name, data) in files {
        for part in [name.as_bytes(), data.as_slice()] {
            o.extend((part.len() as u32).to_le_bytes());
            o.extend_from_slice(part);
        }
    }
    let sum = hash(&o);
    o.extend(sum.to_le_bytes());
    o
}

fn unbundle(bytes: &[u8]) -> Option<((u64, u64), Files)> {
    let (body, sum) = bytes.split_at(bytes.len().checked_sub(8)?);
    if !body.starts_with(MARK) || hash(body).to_le_bytes().as_slice() != sum {
        return None;
    }
    let mut rest = &body[MARK.len()..];
    let size = u64::from_le_bytes(take(&mut rest, 8)?.try_into().ok()?);
    let ends = u64::from_le_bytes(take(&mut rest, 8)?.try_into().ok()?);
    let mut files = Vec::new();
    for _ in 0..length(&mut rest)? {
        let n = length(&mut rest)?;
        let name = String::from_utf8(take(&mut rest, n)?.to_vec()).ok()?;
        let n = length(&mut rest)?;
        files.push((name, take(&mut rest, n)?.to_vec()));
    }
    Some(((size, ends), files))
}

fn take<'a>(rest: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let all: &'a [u8] = *rest;
    let part = all.get(..n)?;
    *rest = &all[n..];
    Some(part)
}

fn length(rest: &mut &[u8]) -> Option<usize> {
    Some(u32::from_le_bytes(take(rest, 4)?.try_into().ok()?) as usize)
}

/// The kind of a side file's name; None for any other name (a bundle can come from someone else's PC).
fn kind_of(name: &str) -> Option<&'static str> {
    let is = |kind: &str, ext: &str| {
        let number = name.strip_prefix(kind).and_then(|r| r.strip_prefix('_')).and_then(|r| r.strip_suffix(ext)).and_then(|r| r.strip_suffix('.'));
        number.is_some_and(|n| n.len() == 8 && n.bytes().all(|c| c.is_ascii_hexdigit()))
    };
    KINDS.iter().find(|k| is(k.0, k.1)).map(|k| k.0)
}

/// The files in the bundle of `save`, when it is there, whole, and of this very .sav.
fn fitting(save: &Path) -> Option<Files> {
    let name = save.with_extension("extra");
    let bytes = match std::fs::read(&name) {
        Ok(bytes) => bytes,
        Err(e) => {
            say(format!("side files: no {} ({e}); the files in the game's folder stand", name.display()));
            return None;
        }
    };
    let Some((of, files)) = unbundle(&bytes) else {
        say(format!("side files: {} is not whole; the files in the game's folder stand", name.display()));
        return None;
    };
    if stamp(save).ok() != Some(of) {
        say(format!("side files: {} belongs to another save; the files in the game's folder stand", name.display()));
        return None;
    }
    Some(files)
}

/// Puts a bundle's `files` in `dir`, and out of the way (`.old`) those of `later`, made since the save. What differs goes
/// in `BEFORE_LOAD` first; false: that could not be done, and nothing was changed.
fn put_back(dir: &Path, files: &Files, later: &[String]) -> bool {
    let (mut before, mut fresh): (Files, Vec<(&String, &Vec<u8>)>) = (Vec::new(), Vec::new());
    for (name, data) in files {
        match std::fs::read(dir.join(name)) {
            Ok(now) if now == *data => continue,
            Ok(now) => before.push((name.clone(), now)),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                say(format!("side files: {name} cannot be read ({e}); nothing put back"));
                return false;
            }
        }
        fresh.push((name, data));
    }
    for name in later {
        match std::fs::read(dir.join(name)) {
            Ok(now) => before.push((name.clone(), now)),
            Err(e) => {
                say(format!("side files: {name} cannot be read ({e}); nothing put back"));
                return false;
            }
        }
    }
    if !before.is_empty() && !put(&dir.join(BEFORE_LOAD), &bundle((0, 0), &before)) {
        return false;
    }
    for (name, data) in &fresh {
        put(&dir.join(name), data);
    }
    for name in later {
        if let Err(e) = std::fs::rename(dir.join(name), dir.join(format!("{name}.old"))) {
            say(format!("side files: {name} cannot be put away ({e})"));
        }
    }
    say(format!("side files: {} of the save's {} files put back, {} put away", fresh.len(), files.len(), later.len()));
    true
}

/// After a save: this game's files in `<save>.extra` next to it.
pub(crate) unsafe fn saved(save: &Path) {
    if challenge::human_count() == 0 {
        return;
    }
    let mut all: Files = Vec::new();
    for (kind, _) in KINDS {
        let mut names = files(kind);
        if !MERGED.contains(&kind) {
            names.truncate(1);
        }
        for name in names.into_iter().filter(|n| exists(n)) {
            // (a bundle without it would say the game had none)
            let Some(data) = read(&name) else { return };
            all.push((name, data));
        }
    }
    match stamp(save) {
        Ok(of) => {
            put(&save.with_extension("extra"), &bundle(of, &all));
        }
        Err(e) => say(format!("side files: {} cannot be read back, no .extra ({e})", save.display())),
    }
}

/// Before a load: a file asked for while it runs is the save's, never one of an earlier career to put away.
pub(crate) unsafe fn loading() {
    LOADED = true;
}

/// After a load: every part reads its file again, the save's own when there is a bundle of it.
pub(crate) unsafe fn loaded(save: &Path) {
    forget();
    // (a quick start is a new game)
    if !save.extension().is_some_and(|e| e.eq_ignore_ascii_case("sav")) {
        return;
    }
    LOADED = true;
    let Some(mut all) = fitting(save) else {
        // (a save of the old game: its files as they are now go with it, so that loading it again after a quit without
        // saving finds them so; none here yet, they may still be copied from the other PC)
        let extra = save.with_extension("extra");
        let _ = std::fs::rename(&extra, save.with_extension("extra.old"));
        if !extra.exists() && KINDS.iter().any(|k| file(k.0).is_some_and(|f| exists(&f))) {
            saved(save);
        }
        return;
    };
    all.retain(|f| kind_of(&f.0).is_some());
    let mut later = Vec::new();
    for (kind, _) in KINDS {
        if kind != LEAGUE && !all.iter().any(|f| kind_of(&f.0) == Some(kind)) {
            later.extend(names(kind).into_iter().next().filter(|n| exists(n)));
        }
    }
    put_back(Path::new(""), &all, &later);
    // (the names the game had when it was saved, whoever is its first manager now; the first of a kind is its own)
    let humans = challenge::human_count();
    for (name, _) in all.into_iter().filter(|f| exists(&f.0)) {
        let Some(kind) = kind_of(&name) else { continue };
        if !IN_USE.iter().any(|u| u.0 == kind) {
            IN_USE.push((kind, name, humans));
        }
    }
}

/// The game in memory is gone: nothing read for it counts any more (what changed is on disk already).
pub(crate) unsafe fn forget() {
    IN_USE.clear();
    LOADED = false;
    GAME = GAME.wrapping_add(1);
    SAID.lock().unwrap_or_else(|e| e.into_inner()).clear();
    challenge::forget();
    kits::forget();
    own_news::forget();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for a test.
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cm_side_files_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_file_of_a_game() {
        let names: Vec<String> = ["ann", "bob", "cem"].map(String::from).to_vec();
        let pick = |all: bool, there: &[&str]| choose(&names, all, |n| there.iter().any(|t| *t == n));
        assert_eq!(pick(true, &["ann", "bob"]).as_deref(), Some("ann"));
        assert_eq!(pick(true, &["cem"]).as_deref(), Some("cem")); // another manager's number: his name is kept
        assert_eq!(pick(true, &[]).as_deref(), Some("ann"));
        assert_eq!(pick(false, &["cem"]).as_deref(), Some("ann")); // a new game: that one is another game's
        assert_eq!(choose(&[], true, |_| true), None);
        assert_eq!(kind_of("cmui_diary_2a020041.tsv"), Some("cmui_diary"));
        assert_eq!(kind_of("cmchallenge_2a020041.tsv"), Some("cmchallenge"));
        for other in ["cmui_diary_2a020041.txt", "cmui_diary_2a02004.tsv", "../cmui_diary_2a020041.tsv", "cmui_diary_..\\..\\ab.tsv", "tweaks.cfg", ""] {
            assert_eq!(kind_of(other), None, "{other}");
        }
    }

    #[test]
    fn only_a_missing_file_is_empty() {
        let dir = folder("read");
        let at = |n: &str| dir.join(n).to_string_lossy().into_owned();
        assert_eq!(read(&at("none.txt")), Some(Vec::new()));
        // (a folder of that name, not empty: there, and neither to be read nor replaced)
        std::fs::create_dir_all(at("locked.txt/in it")).unwrap();
        assert_eq!(read(&at("locked.txt")), None);
        assert!(!write(&at("locked.txt"), "x") && Path::new(&at("locked.txt")).is_dir());
        // a stray byte costs no row
        std::fs::write(at("odd.txt"), b"1\tAnn\n2\tJos\xe9\n3\tCem\n").unwrap();
        assert_eq!(read_text(&at("odd.txt")).unwrap().lines().count(), 3);
        assert!(write(&at("odd.txt"), "new") && !write("", "x"));
        assert_eq!(read_text(&at("odd.txt")).as_deref(), Some("new"));
        assert!(!exists(&at("odd.txt.tmp")));
        assert_eq!(read_or(&at("none.txt"), &at("odd.txt")).as_deref(), Some(&b"new"[..]));
    }

    #[test]
    fn a_bundle_goes_with_its_save() {
        let dir = folder("bundle");
        let save = dir.join("game.sav");
        let extra = dir.join("game.extra");
        let mut sav: Vec<u8> = (0..200_000u32).map(|k| (k * 7) as u8).collect();
        std::fs::write(&save, &sav).unwrap();
        let files: Files = vec![("cmui_diary_2a020041.tsv".into(), b"B\t1\t2026\t7\t5\n".to_vec()), ("cmui_kits_2a020041.txt".into(), b"\xe9\0".to_vec()), ("cmui_fans_2a020041.txt".into(), Vec::new())];
        assert_eq!(fitting(&save), None); // no bundle
        let bytes = bundle(stamp(&save).unwrap(), &files);
        std::fs::write(&extra, &bytes).unwrap();
        assert_eq!(fitting(&save), Some(files.clone()));
        // cut off, or of another save (its end, or its size)
        std::fs::write(&extra, &bytes[..bytes.len() - 1]).unwrap();
        assert_eq!(fitting(&save), None);
        std::fs::write(&extra, &bytes).unwrap();
        *sav.last_mut().unwrap() ^= 1;
        std::fs::write(&save, &sav).unwrap();
        assert_eq!(fitting(&save), None);
        std::fs::write(&save, &sav[..100]).unwrap();
        assert_eq!(fitting(&save), None);
        assert!(unbundle(b"").is_none() && unbundle(MARK).is_none());

        // put back: what differs is kept in one bundle, a file made since the save goes out of the way
        let at = |n: &str| dir.join(n);
        std::fs::write(at("cmui_diary_2a020041.tsv"), "later").unwrap();
        std::fs::write(at("cmui_season_2a020041.txt"), "since").unwrap();
        assert!(put_back(&dir, &files, &["cmui_season_2a020041.txt".to_string()]));
        for (name, data) in &files {
            assert_eq!(std::fs::read(at(name)).unwrap(), *data);
        }
        assert!(!at("cmui_season_2a020041.txt").exists() && at("cmui_season_2a020041.txt.old").exists());
        let kept = || unbundle(&std::fs::read(at(BEFORE_LOAD)).unwrap()).unwrap().1;
        assert_eq!(kept(), [("cmui_diary_2a020041.tsv".to_string(), b"later".to_vec()), ("cmui_season_2a020041.txt".to_string(), b"since".to_vec())]);
        // the same again: nothing differs, the last backup stays
        assert!(put_back(&dir, &files, &[]));
        assert_eq!(kept().len(), 2);
    }
}
