//! The game's lists kept in files (`FILE_LLIST`: the players' past seasons, injuries, bans) through handles that stay
//! open.
//!
//! The original opens and closes the file for every chain it reads and every record it adds. With a save of several
//! seasons (a 70 MB "player stats history.tmp") each open of the changed file costs tens of milliseconds (a virus
//! scanner looks at it again), most of the time of the computer clubs' transfer day. The handles share everything, so
//! the game's own streams and these see each other's writes; `close_all` runs before those files are deleted, renamed
//! or extracted again.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::os::windows::fs::FileExt;
use std::sync::Mutex;

static OPEN: Mutex<Option<HashMap<Vec<u8>, File>>> = Mutex::new(None);

/// Runs `f` on the open handle of `path` (opened now if it was not); `None` when there is no such file or `f` fails.
fn with_file<R>(path: &[u8], f: impl FnOnce(&File) -> Option<R>) -> Option<R> {
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let files = open.get_or_insert_with(HashMap::new);
    if !files.contains_key(path) {
        files.insert(path.to_vec(), OpenOptions::new().read(true).write(true).open(std::str::from_utf8(path).ok()?).ok()?);
    }
    f(&files[path])
}

/// Opens `path` and keeps it (the match files, written after every match); false: go the original way.
pub(crate) fn open(path: &[u8]) -> bool {
    with_file(path, |_| Some(())).is_some()
}

pub(crate) fn read_at(path: &[u8], b: &mut [u8], at: u64) -> bool {
    with_file(path, |f| (f.seek_read(b, at).ok()? == b.len()).then_some(())).is_some()
}

pub(crate) fn write_at(path: &[u8], b: &[u8], at: u64) -> bool {
    with_file(path, |f| (f.seek_write(b, at).ok()? == b.len()).then_some(())).is_some()
}

pub(crate) fn len(path: &[u8]) -> Option<u64> {
    with_file(path, |f| Some(f.metadata().ok()?.len()))
}

/// The records of the chain from `first` to `last`, as `FILE_LLIST::get_nodes` walks it; `None` when anything fails
/// (the caller then goes the original way, with its error boxes).
pub(crate) fn chain(path: &[u8], size: usize, first: i32, last: i32) -> Option<Vec<Vec<u8>>> {
    with_file(path, |file| {
        let mut out = Vec::new();
        let mut at = first;
        loop {
            let mut b = vec![0u8; size + 4];
            // a chain that comes back on itself would never end
            if at < 0 || out.len() > 100_000 || file.seek_read(&mut b, at as u64).ok()? != size + 4 {
                return None;
            }
            let next = i32::from_le_bytes(b[size..].try_into().unwrap());
            b.truncate(size);
            out.push(b);
            if first == last || next == -1 || at == last {
                return Some(out);
            }
            at = next;
        }
    })
}

/// Adds a record after the node at `last`, as `FILE_LLIST::add_node` does (the same bytes at the same places); gives
/// the new first and last offsets. `None` when anything fails, with the offsets as they were (the original way then
/// tries again and shows its error box).
pub(crate) fn add(path: &[u8], first: i32, last: i32, record: &[u8]) -> Option<(i32, i32)> {
    with_file(path, |file| {
        let write = |b: &[u8], at: i32| (at >= 0 && file.seek_write(b, at as u64).ok()? == b.len()).then_some(());
        let end = i32::try_from(file.metadata().ok()?.len()).ok()?;
        let mut node = record.to_vec();
        node.extend((-1i32).to_le_bytes());
        if first == -1 && last == -1 {
            write(&node, end)?;
            return Some((end, end));
        }
        if last == -1 {
            write(record, first)?;
            return Some((first, first));
        }
        let mut next = [0u8; 4];
        let link = last.checked_add(record.len() as i32)?;
        if last < 0 || file.seek_read(&mut next, link as u64).ok()? != 4 {
            return None;
        }
        let next = i32::from_le_bytes(next);
        if next > -1 {
            write(record, next)?; // the next node is already there
            return Some((first, next));
        }
        write(&node, end)?;
        write(&end.to_le_bytes(), link)?;
        Some((first, end))
    })
}

/// Closes the handles: the files are about to be deleted, renamed or replaced.
pub(crate) fn close_all() {
    *OPEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    #[test]
    fn history_file_chains() {
        let path = std::env::temp_dir().join("cm_history_files_test.tmp");
        let name = path.to_str().unwrap().as_bytes();
        std::fs::write(&path, []).unwrap();
        let read = |(a, b)| super::chain(name, 2, a, b).map(|v| v.iter().map(|r| r[0]).collect::<Vec<_>>());
        let add = |(a, b), v: u8| super::add(name, a, b, &[v, 0]).unwrap();
        // two chains through each other
        let mut x = add((-1, -1), 1);
        let mut y = add((-1, -1), 10);
        x = add(x, 2);
        y = add(y, 11);
        x = add(x, 3);
        assert_eq!((read(x), read(y)), (Some(vec![1, 2, 3]), Some(vec![10, 11])));
        assert_eq!((x, y), ((0, 24), (6, 18)));
        // a reset chain (last -1) takes its own nodes again
        let r = add(add((x.0, -1), 7), 8);
        assert_eq!((r, read(r)), ((0, 12), Some(vec![7, 8])));
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 30);
        assert_eq!(read((100, 100)), None);
        // what another stream writes is seen
        use std::io::Write;
        OpenOptions::new().write(true).open(&path).unwrap().write_all(&[9]).unwrap();
        assert_eq!(read((0, 0)), Some(vec![9]));
        super::close_all();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read((0, 0)), None);
    }

    use std::fs::OpenOptions;
}
