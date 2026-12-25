//! Where snapshots live on disk and how they are saved and loaded (ADR-0008).
//!
//! Files are named `snapshot-<seconds>-<n>.txt` in a folder of the app's own data directory, only
//! the newest [`KEEP`] are kept, and nothing outside that folder is ever touched. Saving is atomic
//! (a temporary file, then a rename) and owner-only on Unix. Loading refuses symlinks and
//! oversized files before parsing.

use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::snapshot::{MAX_SNAPSHOT_BYTES, Snapshot, SnapshotError};

/// How many snapshots are kept; older ones are deleted when a new one is saved.
pub const KEEP: usize = 10;

const APP_DIR: &str = "yunzii-keyboard-configurator";
const SNAPSHOT_DIR: &str = "snapshots";
const PREFIX: &str = "snapshot-";
const SUFFIX: &str = ".txt";

/// Why loading a snapshot failed.
#[derive(Debug)]
pub enum LoadError {
    /// The file could not be read, is not a regular file, or is too large.
    Io(io::Error),
    /// The content is not a valid snapshot.
    Invalid(SnapshotError),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => error.fmt(f),
            Self::Invalid(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for LoadError {}

/// A folder holding snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotStore {
    dir: PathBuf,
}

/// The snapshot folder inside the user's data directory, from environment lookups `var`.
/// `None` when the needed variable is missing or not an absolute path.
#[must_use]
pub fn snapshot_dir_from(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = if cfg!(target_os = "windows") {
        absolute("APPDATA")?
    } else if cfg!(target_os = "macos") {
        absolute("HOME")?.join("Library/Application Support")
    } else {
        match absolute("XDG_DATA_HOME") {
            Some(dir) => dir,
            None => absolute("HOME")?.join(".local/share"),
        }
    };
    Some(base.join(APP_DIR).join(SNAPSHOT_DIR))
}

impl SnapshotStore {
    /// A store in `dir`; the folder is created when the first snapshot is saved.
    #[must_use]
    pub const fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The store in the user's data directory, if it can be located.
    #[must_use]
    pub fn in_user_data() -> Option<Self> {
        snapshot_dir_from(|name| std::env::var_os(name)).map(Self::new)
    }

    /// Saves `snapshot` and removes the oldest ones beyond [`KEEP`]. Returns the new file.
    ///
    /// # Errors
    ///
    /// Any I/O error while creating the folder or writing the file. A failed save leaves no
    /// partial snapshot behind.
    pub fn save(&self, snapshot: &Snapshot) -> io::Result<PathBuf> {
        create_private_dir(&self.dir)?;
        let number = self
            .entries()?
            .iter()
            .filter(|entry| entry.created == snapshot.created())
            .map(|entry| entry.number + 1)
            .max()
            .unwrap_or(0);
        let name = format!("{PREFIX}{}-{number}{SUFFIX}", snapshot.created());
        let target = self.dir.join(&name);
        let temporary = self.dir.join(format!(".{name}.tmp"));
        let written = write_new_private(&temporary, snapshot.to_text().as_bytes())
            .and_then(|()| fs::rename(&temporary, &target));
        if let Err(error) = written {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        self.prune()?;
        Ok(target)
    }

    /// The saved snapshots, oldest first.
    ///
    /// # Errors
    ///
    /// An I/O error other than the folder not existing yet.
    pub fn list(&self) -> io::Result<Vec<PathBuf>> {
        Ok(self
            .entries()?
            .into_iter()
            .map(|entry| entry.path)
            .collect())
    }

    /// The newest snapshot, if there is one.
    ///
    /// # Errors
    ///
    /// As [`Self::list`], or [`LoadError`] for the file itself.
    pub fn load_latest(&self) -> Result<Option<Snapshot>, LoadError> {
        let newest = self.list().map_err(LoadError::Io)?.pop();
        newest.map(|path| load(&path)).transpose()
    }

    fn entries(&self) -> io::Result<Vec<Entry>> {
        let reader = match fs::read_dir(&self.dir) {
            Ok(reader) => reader,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut entries = Vec::new();
        for item in reader {
            let item = item?;
            let Some(name) = item.file_name().to_str().and_then(parse_name) else {
                continue;
            };
            if item.file_type()?.is_file() {
                entries.push(Entry {
                    created: name.0,
                    number: name.1,
                    path: item.path(),
                });
            }
        }
        entries.sort_by_key(|entry| (entry.created, entry.number));
        Ok(entries)
    }

    fn prune(&self) -> io::Result<()> {
        let entries = self.entries()?;
        let excess = entries.len().saturating_sub(KEEP);
        for entry in &entries[..excess] {
            fs::remove_file(&entry.path)?;
        }
        Ok(())
    }
}

struct Entry {
    created: u64,
    number: u64,
    path: PathBuf,
}

/// `snapshot-<seconds>-<n>.txt` with plain decimal numbers, nothing else.
fn parse_name(name: &str) -> Option<(u64, u64)> {
    let middle = name.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
    let (created, number) = middle.split_once('-')?;
    let plain = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    (plain(created) && plain(number)).then_some(())?;
    Some((created.parse().ok()?, number.parse().ok()?))
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

fn write_new_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Loads one snapshot file.
///
/// # Errors
///
/// [`LoadError::Io`] if the path is not a regular file (a symlink is refused), cannot be read, is
/// not UTF-8 or is longer than [`MAX_SNAPSHOT_BYTES`]; [`LoadError::Invalid`] if the content does
/// not parse.
pub fn load(path: &Path) -> Result<Snapshot, LoadError> {
    let io_error =
        |message: &str| LoadError::Io(io::Error::new(io::ErrorKind::InvalidData, message));
    if !fs::symlink_metadata(path).map_err(LoadError::Io)?.is_file() {
        return Err(io_error("not a regular file"));
    }
    let mut text = String::new();
    let limit = u64::try_from(MAX_SNAPSHOT_BYTES).map_err(|_| io_error("limit"))? + 1;
    File::open(path)
        .and_then(|file| file.take(limit).read_to_string(&mut text))
        .map_err(LoadError::Io)?;
    Snapshot::parse(&text).map_err(LoadError::Invalid)
}

#[cfg(test)]
mod tests {
    use super::{KEEP, LoadError, SnapshotStore, load, parse_name, snapshot_dir_from};
    use crate::keymap::{KeyTable, TABLE_BYTES, TableId};
    use crate::snapshot::{Snapshot, SnapshotError};
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yunzii-store-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn snapshot(created: u64) -> Snapshot {
        let table = KeyTable::from_bytes(&[created.to_le_bytes()[0]; TABLE_BYTES]).unwrap();
        Snapshot::new(created, vec![(TableId::Fn, table)]).unwrap()
    }

    #[test]
    fn a_saved_snapshot_loads_back_identical() {
        let dir = temp_dir("roundtrip");
        let store = SnapshotStore::new(dir.join("nested/snapshots"));
        assert_eq!(store.load_latest().unwrap(), None);
        let path = store.save(&snapshot(100)).unwrap();
        assert!(path.ends_with("snapshot-100-0.txt"));
        assert_eq!(load(&path).unwrap(), snapshot(100));
        assert_eq!(store.load_latest().unwrap(), Some(snapshot(100)));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn snapshots_in_the_same_second_do_not_overwrite_each_other() {
        let dir = temp_dir("same-second");
        let store = SnapshotStore::new(dir.clone());
        let first = store.save(&snapshot(5)).unwrap();
        let second = store.save(&snapshot(5)).unwrap();
        assert_ne!(first, second);
        assert!(second.ends_with("snapshot-5-1.txt"));
        assert_eq!(store.list().unwrap(), [first, second]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_the_newest_snapshots_are_kept_and_nothing_else_is_deleted() {
        let dir = temp_dir("prune");
        let store = SnapshotStore::new(dir.clone());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "keep me").unwrap();
        fs::write(dir.join("snapshot-1-0.bak"), "keep me too").unwrap();
        for created in 1..=u64::try_from(KEEP + 3).unwrap() {
            store.save(&snapshot(created)).unwrap();
        }
        let kept = store.list().unwrap();
        assert_eq!(kept.len(), KEEP);
        assert!(kept[0].ends_with("snapshot-4-0.txt"));
        assert_eq!(store.load_latest().unwrap(), Some(snapshot(13)));
        assert!(dir.join("notes.txt").exists());
        assert!(dir.join("snapshot-1-0.bak").exists());
        assert!(
            fs::read_dir(&dir).unwrap().all(|e| !e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp"))
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn files_and_folder_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("perms");
        let store = SnapshotStore::new(dir.join("snapshots"));
        let path = store.save(&snapshot(1)).unwrap();
        let mode = |p: &std::path::Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&dir.join("snapshots")), 0o700);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_is_not_loaded() {
        let dir = temp_dir("symlink");
        fs::create_dir_all(&dir).unwrap();
        let real = SnapshotStore::new(dir.clone()).save(&snapshot(1)).unwrap();
        let link = dir.join("link.txt");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(matches!(load(&link), Err(LoadError::Io(_))));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn corrupt_and_oversized_files_are_refused() {
        let dir = temp_dir("corrupt");
        fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.txt");
        fs::write(&bad, "not a snapshot").unwrap();
        assert!(matches!(
            load(&bad),
            Err(LoadError::Invalid(SnapshotError::BadHeader))
        ));
        fs::write(&bad, vec![b'x'; crate::MAX_SNAPSHOT_BYTES * 4]).unwrap();
        assert!(matches!(
            load(&bad),
            Err(LoadError::Invalid(SnapshotError::TooLarge))
        ));
        fs::write(&bad, [0xFF, 0xFE]).unwrap();
        assert!(matches!(load(&bad), Err(LoadError::Io(_))));
        assert!(matches!(load(&dir.join("missing")), Err(LoadError::Io(_))));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_plain_snapshot_names_are_recognised() {
        assert_eq!(parse_name("snapshot-100-2.txt"), Some((100, 2)));
        for name in [
            "snapshot-1.txt",
            "snapshot--1-0.txt",
            "snapshot-1-0.bak",
            "snapshot-a-0.txt",
            "snapshot-1-0-0.txt",
            "snapshot-+1-0.txt",
            "Snapshot-1-0.txt",
            "snapshot-99999999999999999999999-0.txt",
        ] {
            assert_eq!(parse_name(name), None, "{name}");
        }
    }

    #[test]
    fn the_folder_comes_from_the_platform_data_directory() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| OsString::from(*value))
            }
        };
        let tail = PathBuf::from("yunzii-keyboard-configurator").join("snapshots");
        if cfg!(target_os = "windows") {
            let dir = snapshot_dir_from(env(&[("APPDATA", "C:\\Users\\x\\AppData\\Roaming")]));
            assert_eq!(
                dir,
                Some(PathBuf::from("C:\\Users\\x\\AppData\\Roaming").join(tail))
            );
        } else if cfg!(target_os = "macos") {
            let dir = snapshot_dir_from(env(&[("HOME", "/Users/x")]));
            assert_eq!(
                dir,
                Some(PathBuf::from("/Users/x/Library/Application Support").join(tail))
            );
        } else {
            let dir = snapshot_dir_from(env(&[("HOME", "/home/x")]));
            assert_eq!(dir, Some(PathBuf::from("/home/x/.local/share").join(&tail)));
            let dir = snapshot_dir_from(env(&[("HOME", "/home/x"), ("XDG_DATA_HOME", "/data")]));
            assert_eq!(dir, Some(PathBuf::from("/data").join(&tail)));
            let relative = snapshot_dir_from(env(&[("XDG_DATA_HOME", "data"), ("HOME", "home")]));
            assert_eq!(relative, None);
        }
        assert_eq!(snapshot_dir_from(|_| None), None);
    }
}
