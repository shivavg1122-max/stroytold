//! A start that never reached a window (#74, #104, #33).
//!
//! A graphics driver that crashes natively as the window opens takes the whole process with it:
//! no Rust code runs afterwards, so no dialog and no log line can say what happened, and the app
//! just vanishes. What can be done is to leave a mark before trying and remove it once the window
//! is open and has shown its first frames (the driver may crash while presenting them, after
//! eframe's setup callback has run); a mark found at the next start means the last one never got
//! there, and the app draws another way (see `main` and `renderer`). A start that does open the
//! window first writes that it opened into the mark, through the handle it holds, then removes it,
//! so a mark that can't be removed doesn't read as a failure; only one that can be neither
//! rewritten nor removed still does, as before. On Windows the mark also says what the start drew
//! with, so the next start reads what failed from the same file that says it failed.
//!
//! A start holds a lock on its mark, which the system lets go of when the process dies. A mark
//! still locked is a start under way (the icon double-clicked), not one that failed: on Windows
//! that would move the app to another renderer for good.

use craft_anything_platform::sync::Mutex;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read as _, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

/// Beside the settings, with `desktop.log`.
const MARKER: &str = "starting";
/// What a start's mark says once its window opened, in case the mark can't be removed.
const OPENED: &str = "opened";

/// This start's mark, kept open to keep its lock.
static HELD: Mutex<Option<File>> = Mutex::new(None);

fn marker(dir: &Path) -> PathBuf {
    dir.join(MARKER)
}

/// What the last start wrote in its mark ([`begin`]) if it ended before its window opened; `None`
/// when it opened it, when there was none, or while one is still under way.
pub fn last_start(dir: &Path) -> Option<String> {
    let mut mark = File::open(marker(dir)).ok()?;
    if matches!(mark.try_lock(), Err(TryLockError::WouldBlock)) {
        return None;
    }
    let mut record = String::new();
    // A mark that can't be read still says the start failed, only not with what.
    let _ = mark.read_to_string(&mut record);
    (record.trim() != OPENED).then_some(record)
}

/// Called right before the window is asked for, with what this start draws with (`record`), which
/// the next start reads from [`last_start`] if this one never opens its window. Whether the mark
/// holds it: when not (a folder that can't be written to, or another start under way), a failure
/// of this start can't be seen. Best effort otherwise: that only means no fallback.
pub fn begin(dir: &Path, record: &str) -> bool {
    // To stderr, not the log: `desktop.log` lives in this same folder and is dropped when the
    // folder can't be used, which is the case this says.
    begin_with(dir, record, &mut |message| eprintln!("{message}"))
}

/// [`begin`], with `report` for the first failure to create the folder or open the mark.
fn begin_with(dir: &Path, record: &str, report: &mut dyn FnMut(String)) -> bool {
    if let Err(e) = std::fs::create_dir_all(dir) {
        report(format!("start mark: cannot create {}: {e}", dir.display()));
        return false;
    }
    // Not truncated: the mark may be locked by a start that is still going.
    let mut mark = match OpenOptions::new().write(true).create(true).truncate(false).open(marker(dir)) {
        Ok(mark) => mark,
        Err(e) => {
            report(format!("start mark: cannot open {}: {e}", marker(dir).display()));
            return false;
        }
    };
    if mark.try_lock().is_err() {
        return false;
    }
    // Ours now: what an earlier start wrote goes.
    let written = mark.set_len(0).and_then(|()| mark.write_all(record.as_bytes())).and_then(|()| mark.flush());
    *HELD.lock().unwrap_or_else(PoisonError::into_inner) = Some(mark);
    written.is_ok()
}

/// Lets go of the mark but leaves it, as dying would: for a start that hands over to another.
#[cfg(any(windows, test))]
pub fn release() {
    HELD.lock().unwrap_or_else(PoisonError::into_inner).take();
}

/// Called once the window is open.
pub fn opened(dir: &Path) {
    say_opened();
    if let Err(e) = std::fs::remove_file(marker(dir))
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("start mark: cannot remove {}: {e}", marker(dir).display());
    }
}

/// Writes [`OPENED`] in this start's mark through the handle it holds, and lets go of it: so a mark
/// that can't be removed afterwards still doesn't read as a failed start.
fn say_opened() {
    if let Some(mut mark) = HELD.lock().unwrap_or_else(PoisonError::into_inner).take() {
        // From the start: the record written by `begin` left the cursor at its end.
        let _ = mark.set_len(0).and_then(|()| mark.rewind()).and_then(|()| mark.write_all(OPENED.as_bytes())).and_then(|()| mark.flush());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test at a time: they share this process's held mark, and one's `opened()` would let
    /// go of another's lock.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    /// #74: a start that dies before its window leaves the mark; one that opens it doesn't.
    #[test]
    fn a_start_that_never_opened_a_window_is_seen_by_the_next_one() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("config");
        assert_eq!(last_start(&dir), None, "a first start has nothing to retry");
        assert!(begin(&dir, "chain dx12 aside gl"));
        assert_eq!(last_start(&dir), None, "a second launch while this one opens is no failure");
        assert!(!begin(&dir, "chosen gl"), "nor does it get the mark");
        release();
        assert_eq!(last_start(&dir).as_deref(), Some("chain dx12 aside gl"), "the process died before opened(): what it drew with");
        assert!(begin(&dir, "chosen gl"));
        release();
        assert_eq!(last_start(&dir).as_deref(), Some("chosen gl"), "a second start in a row: its own record, not the first one's");
        opened(&dir);
        assert_eq!(last_start(&dir), None, "a window that opened clears it");
        opened(&dir);
        assert_eq!(last_start(&dir), None, "clearing twice is fine");
    }

    /// A start whose window opened but whose mark stays (it couldn't be removed) is no failure:
    /// the renderer it drew with must not be set aside or moved on from.
    #[test]
    fn a_mark_left_by_a_start_that_opened_is_no_failure() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("config");
        assert!(begin(&dir, "app=0.7.0 chosen gl"));
        say_opened(); // opened() without the removal.
        assert!(marker(&dir).exists(), "the mark stayed");
        assert_eq!(last_start(&dir), None);
        assert!(begin(&dir, "app=0.7.0 chosen gl"), "the next start takes the mark as usual");
        release();
        assert_eq!(last_start(&dir).as_deref(), Some("app=0.7.0 chosen gl"), "and its own failure is still seen");
    }

    #[test]
    fn a_folder_that_cannot_be_written_means_no_fallback_and_no_crash() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("not-a-folder");
        std::fs::write(&file, "").unwrap();
        let mut reports = Vec::new();
        assert!(!begin_with(&file, "chosen gl", &mut |m| reports.push(m)), "said, so the choice isn't used");
        assert_eq!(reports.len(), 1, "the first failure is said once, with no second one after it: {reports:?}");
        assert!(reports[0].contains("cannot create"), "{reports:?}");
        assert!(!begin_with(&file, "chosen gl", &mut |_| {}));
        assert_eq!(last_start(&file), None);
        opened(&file);
    }

    #[test]
    fn a_mark_that_cannot_be_opened_is_said_once_and_means_no_fallback() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let d = tempfile::tempdir().unwrap();
        // The folder is fine; a folder sits where the mark should be.
        std::fs::create_dir(marker(d.path())).unwrap();
        let mut reports = Vec::new();
        assert!(!begin_with(d.path(), "chosen gl", &mut |m| reports.push(m)));
        assert_eq!(reports.len(), 1, "{reports:?}");
        assert!(reports[0].contains("cannot open"), "{reports:?}");
    }
}
