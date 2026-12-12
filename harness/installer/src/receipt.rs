//! The receipt: what the installer wrote, so the uninstall removes exactly it.
//!
//! Every write is recorded with the sha256 of the content that was written.
//! The uninstall reads the receipt and removes what it lists: a file whose
//! content changed since the install is left alone and reported, because
//! somebody else wrote it and the installer does not own it.
//!
//! The receipt lives at `~/.local/share/prim/harness.receipt.json`: the same
//! place the `prim` binary looks for it, so `prim uninstall harness` finds
//! the receipt the installer wrote.

use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// The version of the format. A receipt of another version is not read.
const FORMAT_VERSION: u32 = 1;

/// What the installer wrote.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// The path, as it was written.
    pub path: String,
    /// The sha256 of the content at the time it was written.
    pub sha256: String,
    /// What kind of thing it is.
    pub kind: Kind,
}

/// What kind of thing an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A file the installer wrote: the uninstall removes it.
    File,
    /// A directory the installer created: the uninstall removes it when it
    /// is empty, so a directory with somebody else's content stays.
    Dir,
    /// A managed region inside a file: the uninstall removes the region and
    /// leaves the rest of the file, because the file is not the installer's.
    Region,
}

/// The receipt of the harness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    /// The version of the format.
    pub version: u32,
    /// What the installer wrote.
    pub entries: Vec<Entry>,
}

// The entries of this run, plus the ones of the receipt that was there.
//
// The installer is one thread from start to end, so the entries live in the
// thread: there is no lock to take and no state shared between threads.
thread_local! {
    static ENTRIES: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// Where the receipt lives.
pub fn receipt_path(home: &Path) -> PathBuf {
    home.join(".local/share/prim/harness.receipt.json")
}

/// Starts the receipt: the entries of the receipt that was already there are
/// kept, so a second install does not forget what the first one wrote.
pub fn begin(home: &Path) {
    ENTRIES.with(|entries| {
        entries.borrow_mut().clear();
        if let Some(previous) = load(home) {
            entries.borrow_mut().extend(previous.entries);
        }
    });
}

/// Records a file the installer wrote.
pub fn record_file(path: &Path) {
    let Ok(hash) = crate::sha256_of(path) else {
        return;
    };
    push(Entry {
        path: path.to_string_lossy().into_owned(),
        sha256: hash,
        kind: Kind::File,
    });
}

/// Records a directory the installer created.
pub fn record_dir(path: &Path) {
    push(Entry {
        path: path.to_string_lossy().into_owned(),
        sha256: String::new(),
        kind: Kind::Dir,
    });
}

/// Records a managed region inside a file.
pub fn record_region(path: &Path) {
    push(Entry {
        path: path.to_string_lossy().into_owned(),
        sha256: String::new(),
        kind: Kind::Region,
    });
}

/// Records every file of a tree, and the tree itself.
pub fn record_tree(dir: &Path) {
    record_dir(dir);
    record_files_of(dir);
}

/// Records every file under a directory, without the directory.
fn record_files_of(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        if path.is_dir() {
            record_files_of(&path);
        } else {
            record_file(&path);
        }
    }
}

/// Adds an entry, replacing the one of the same path.
fn push(entry: Entry) {
    ENTRIES.with(|entries| {
        let mut entries = entries.borrow_mut();
        entries.retain(|old| old.path != entry.path);
        entries.push(entry);
    });
}

/// Writes the receipt.
pub fn save(home: &Path) -> std::io::Result<()> {
    let entries = ENTRIES.with(|entries| entries.borrow().clone());
    let receipt = Receipt {
        version: FORMAT_VERSION,
        entries,
    };
    let path = receipt_path(home);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text =
        serde_json::to_string_pretty(&receipt).map_err(|e| std::io::Error::other(e.to_string()))?;
    std::fs::write(&path, text)
}

/// Reads the receipt, if it is there and of a version this code knows.
pub fn load(home: &Path) -> Option<Receipt> {
    let path = receipt_path(home);
    let text = std::fs::read_to_string(path).ok()?;
    let receipt: Receipt = serde_json::from_str(&text).ok()?;
    (receipt.version == FORMAT_VERSION).then_some(receipt)
}

/// What the uninstall could not remove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skipped {
    /// The content changed since the install: it is not the installer's.
    Changed(String),
    /// The path is not there anymore.
    Missing(String),
    /// The directory still has content that is not the installer's.
    NotEmpty(String),
}

impl Skipped {
    /// The message the user reads.
    pub fn message(&self) -> String {
        match self {
            Skipped::Changed(path) => {
                format!("{path} cambio desde la instalacion; no se borra")
            }
            Skipped::Missing(path) => format!("{path} ya no esta"),
            Skipped::NotEmpty(path) => {
                format!("{path} tiene contenido que no es del harness; no se borra")
            }
        }
    }
}

/// Removes what the receipt lists.
///
/// A file is removed only when its content is the one that was written: the
/// hash is the proof that nothing else touched it. A managed region is
/// removed from the file that holds it. A directory is removed when it ends
/// up empty.
///
/// Returns what it could not remove.
pub fn remove_all(home: &Path) -> Vec<Skipped> {
    let Some(receipt) = load(home) else {
        return Vec::new();
    };
    let mut skipped = Vec::new();
    let mut regions = Vec::new();

    for entry in &receipt.entries {
        let path = PathBuf::from(&entry.path);
        match entry.kind {
            Kind::File => {
                if !path.exists() {
                    skipped.push(Skipped::Missing(entry.path.clone()));
                    continue;
                }
                match crate::sha256_of(&path) {
                    Ok(hash) if hash == entry.sha256 => {
                        if let Err(e) = std::fs::remove_file(&path) {
                            skipped.push(Skipped::Changed(format!("{}: {e}", entry.path)));
                        }
                    }
                    Ok(_) => skipped.push(Skipped::Changed(entry.path.clone())),
                    Err(message) => {
                        skipped.push(Skipped::Changed(format!("{}: {message}", entry.path)))
                    }
                }
            }
            Kind::Dir => {
                if !path.exists() {
                    continue;
                }
                match std::fs::remove_dir(&path) {
                    Ok(()) => {}
                    Err(_) => skipped.push(Skipped::NotEmpty(entry.path.clone())),
                }
            }
            Kind::Region => regions.push(path),
        }
    }

    // The regions go last: the files they live in were not removed, so the
    // region has to be taken out of them.
    for path in regions {
        crate::agent::remove_region(&path);
    }

    let _ = std::fs::remove_file(receipt_path(home));
    skipped
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A HOME of its own: the tests never touch the host.
    fn scratch(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("prim-receipt-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("home");
        base
    }

    /// The file the installer wrote, with the content it had.
    fn write_file(dir: &Path, name: &str, content: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, content).expect("write");
        path
    }

    /// The receipt names the file and the hash of what was written.
    #[test]
    fn the_receipt_records_the_file_and_its_hash() {
        let home = scratch("records");
        let dir = home.join("bin");
        fs::create_dir_all(&dir).expect("dir");
        let file = write_file(&dir, "d2", "contenido");

        begin(&home);
        record_file(&file);
        save(&home).expect("save");

        let receipt = load(&home).expect("the receipt is there");
        assert_eq!(receipt.version, FORMAT_VERSION);
        assert_eq!(receipt.entries.len(), 1);
        assert_eq!(receipt.entries[0].path, file.to_string_lossy());
        assert_eq!(receipt.entries[0].kind, Kind::File);
        assert_eq!(
            receipt.entries[0].sha256,
            crate::sha256_of(&file).expect("hash")
        );
        let _ = fs::remove_dir_all(&home);
    }

    /// The uninstall removes the file the receipt names.
    #[test]
    fn the_uninstall_removes_the_file_it_recorded() {
        let home = scratch("removes");
        let dir = home.join("bin");
        fs::create_dir_all(&dir).expect("dir");
        let file = write_file(&dir, "d2", "contenido");

        begin(&home);
        record_file(&file);
        save(&home).expect("save");

        let skipped = remove_all(&home);
        assert!(skipped.is_empty(), "{skipped:?}");
        assert!(!file.exists(), "the file is gone");
        let _ = fs::remove_dir_all(&home);
    }

    /// A file that changed since the install is not the installer's: the
    /// uninstall leaves it and says so.
    #[test]
    fn a_file_that_changed_is_not_removed() {
        let home = scratch("changed");
        let dir = home.join("bin");
        fs::create_dir_all(&dir).expect("dir");
        let file = write_file(&dir, "d2", "contenido");

        begin(&home);
        record_file(&file);
        save(&home).expect("save");

        // Somebody else writes the file after the install.
        fs::write(&file, "otro contenido").expect("write");

        let skipped = remove_all(&home);
        assert_eq!(skipped.len(), 1);
        assert!(matches!(skipped[0], Skipped::Changed(_)), "{skipped:?}");
        assert!(file.exists(), "the file is still there");
        let _ = fs::remove_dir_all(&home);
    }

    /// A directory with content that is not the harness' stays.
    #[test]
    fn a_directory_with_foreign_content_stays() {
        let home = scratch("not-empty");
        let dir = home.join("skills");
        fs::create_dir_all(&dir).expect("dir");
        let own = write_file(&dir, "own.md", "del harness");
        let foreign = write_file(&dir, "otro.md", "de otro");

        begin(&home);
        record_file(&own);
        record_dir(&dir);
        save(&home).expect("save");

        let skipped = remove_all(&home);
        assert_eq!(skipped.len(), 1);
        assert!(matches!(skipped[0], Skipped::NotEmpty(_)), "{skipped:?}");
        assert!(!own.exists(), "the own file is gone");
        assert!(foreign.exists(), "the foreign file stays");
        let _ = fs::remove_dir_all(&home);
    }

    /// A second install keeps what the first one wrote: the receipt does not
    /// forget.
    #[test]
    fn a_second_install_keeps_what_the_first_one_wrote() {
        let home = scratch("second");
        let dir = home.join("bin");
        fs::create_dir_all(&dir).expect("dir");
        let first = write_file(&dir, "visual", "el primero");
        let second = write_file(&dir, "docs", "el segundo");

        begin(&home);
        record_file(&first);
        save(&home).expect("save");

        begin(&home);
        record_file(&second);
        save(&home).expect("save");

        let receipt = load(&home).expect("the receipt is there");
        assert_eq!(receipt.entries.len(), 2, "{receipt:?}");
        let _ = fs::remove_dir_all(&home);
    }

    /// A receipt of another version is not read: the uninstall does not
    /// remove what it cannot understand.
    #[test]
    fn a_receipt_of_another_version_is_not_read() {
        let home = scratch("version");
        let path = receipt_path(&home);
        fs::create_dir_all(path.parent().expect("dir")).expect("dir");
        fs::write(
            &path,
            r#"{"version": 999, "entries": [{"path": "/tmp/x", "sha256": "a", "kind": "file"}]}"#,
        )
        .expect("write");

        assert!(load(&home).is_none());
        let _ = fs::remove_dir_all(&home);
    }
}
