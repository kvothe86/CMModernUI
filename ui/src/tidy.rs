//! The per-game files tidied away (user 2026-12-16: "is wel zooitje zo"): cmui's files are kept
//! per game (`cmui_diary_<game>.tsv`, Cheesecorner, fans, milestones, staff, kits, CM Challenge),
//! not per save, and stayed when the saves were gone.
//! - `poll`: a save written while a game is loaded (a `.sav` in the game folder newer than seen)
//!   is that game's: `cmui_saves.tsv`, a line `file \t game,game` (a network game's numbers).
//! - `sweep`, once at start: a game no save on disk is known for has its files moved into
//!   `cmui_archive\`; nothing is deleted.
//! - `path`: each feature's file name; a file in the archive comes back the moment its game asks
//!   for it (a save from before this, or one kept elsewhere: a client's saves are the host's).
use std::collections::HashMap;
use std::path::Path;

const INDEX: &str = "cmui_saves.tsv";
const ARCHIVE: &str = "cmui_archive";

/// A feature's file of a game, `<kind>_<game>.<ext>`, back from the archive when it is there.
pub fn path(kind: &str, game: u32, ext: &str) -> String {
    let name = format!("{kind}_{game:08x}.{ext}");
    if !Path::new(&name).exists() {
        let _ = std::fs::rename(format!("{ARCHIVE}\\{name}"), &name);
    }
    name
}

/// The game of a per-game file name: `cmui_<kind>_<8 hex>.<ext>` or `cmchallenge_<8 hex>.tsv`.
fn game_of(name: &str) -> Option<u32> {
    let (stem, _) = name.rsplit_once('.')?;
    let (kind, hex) = stem.rsplit_once('_')?;
    if hex.len() != 8 || !(kind.starts_with("cmui_") || kind == "cmchallenge") {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

fn read_index(text: &str) -> Vec<(String, Vec<u32>)> {
    text.lines().filter_map(|l| {
        let (file, games) = l.split_once('\t')?;
        Some((file.to_string(), games.split(',').filter_map(|g| u32::from_str_radix(g, 16).ok()).collect()))
    }).collect()
}

fn write_index(index: &[(String, Vec<u32>)]) {
    let text: String = index.iter().map(|(f, g)| format!("{f}\t{}\n", g.iter().map(|g| format!("{g:08x}")).collect::<Vec<_>>().join(","))).collect();
    let _ = std::fs::write(INDEX, text);
}

/// What `sweep` moves: the files of games none of whose known saves is still there. A game no
/// save is known for goes too (from before the index); `path` brings it back when it is loaded.
fn to_archive<'a>(files: &'a [String], index: &[(String, Vec<u32>)], exists: impl Fn(&str) -> bool) -> Vec<&'a String> {
    let alive: Vec<u32> = index.iter().filter(|(f, _)| exists(f)).flat_map(|(_, g)| g.iter().copied()).collect();
    files.iter().filter(|f| game_of(f).is_some_and(|g| !alive.contains(&g))).collect()
}

/// Once at start: the index without the saves gone, the files of games without a save archived.
pub fn sweep() {
    let mut index = read_index(&std::fs::read_to_string(INDEX).unwrap_or_default());
    index.retain(|(f, _)| Path::new(f).exists());
    write_index(&index);
    let files: Vec<String> = std::fs::read_dir(".").into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    let moving = to_archive(&files, &index, |f| Path::new(f).exists());
    if moving.is_empty() {
        return;
    }
    let _ = std::fs::create_dir_all(ARCHIVE);
    for f in &moving {
        let to = format!("{ARCHIVE}\\{f}");
        // (an older copy there gives way: this one was written later)
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::rename(f, &to);
    }
    crate::log(&format!("tidy: {} file(s) of games without a save into {ARCHIVE}", moving.len()));
}

/// Every few seconds on the game thread: a save written since the last look is the loaded game's.
#[allow(static_mut_refs)]
pub unsafe fn poll() {
    static mut NEXT: Option<std::time::Instant> = None;
    static mut SEEN: Option<HashMap<String, std::time::SystemTime>> = None;
    let now = std::time::Instant::now();
    if NEXT.is_some_and(|n| now < n) {
        return;
    }
    NEXT = Some(now + std::time::Duration::from_secs(3));
    let saves: HashMap<String, std::time::SystemTime> = std::fs::read_dir(".")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            name.to_ascii_lowercase().ends_with(".sav").then_some(())?;
            Some((name, e.metadata().ok()?.modified().ok()?))
        })
        .collect();
    let Some(seen) = SEEN.replace(saves.clone()) else { return };
    let written: Vec<&String> = saves.iter().filter(|(f, t)| seen.get(*f).is_none_or(|s| *t > s)).map(|(f, _)| f).collect();
    if written.is_empty() {
        return;
    }
    let games = crate::challenge::game_numbers();
    if games.is_empty() {
        return;
    }
    let mut index = read_index(&std::fs::read_to_string(INDEX).unwrap_or_default());
    for f in written {
        index.retain(|(g, _)| !g.eq_ignore_ascii_case(f));
        index.push((f.clone(), games.clone()));
    }
    write_index(&index);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_rules() {
        assert_eq!(game_of("cmui_diary_f1fbe524.tsv"), Some(0xf1fbe524));
        assert_eq!(game_of("cmchallenge_0000002a.tsv"), Some(42));
        assert_eq!(game_of("cmui_config.ps1"), None);
        assert_eq!(game_of("cmui_old.dll"), None);
        assert_eq!(game_of("cmui_season.txt"), None);
        assert_eq!(game_of("other_f1fbe524.txt"), None);
        let index = read_index("A.sav\t0000000a,0000000b\nB.sav\t0000000c\n");
        assert_eq!(index, vec![("A.sav".to_string(), vec![10, 11]), ("B.sav".to_string(), vec![12])]);
        let files: Vec<String> = ["cmui_diary_0000000a.tsv", "cmui_fans_0000000b.txt", "cmui_staff_0000000c.txt", "cmui_kits_0000000d.txt", "cmui_config.ps1"].map(String::from).to_vec();
        // B.sav gone: its game and the unknown one go, A's two numbers stay, the config stays
        let moving = to_archive(&files, &index, |f| f == "A.sav");
        assert_eq!(moving, vec!["cmui_staff_0000000c.txt", "cmui_kits_0000000d.txt"]);
    }
}
