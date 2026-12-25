//! Applying key edits to the keyboard and undoing them (ADR-0009, ADR-0008, UX 0003 Option A).
//!
//! The pure parts (what happened, what to tell the user) are plain data. The device parts take a
//! [`Transport`], so they are tested with a scripted keyboard; only [`write_in_background`] and
//! [`restore_in_background`] open the real one.

use std::time::{SystemTime, UNIX_EPOCH};

use yunzii_device::{
    ApplyError, ChangeResult, HidApiTransport, KeyChange, LightingApplyError, LightingState,
    LightingWriteOutcome, Snapshot, SnapshotStore, TableId, Transport, WriteLayer, apply_changes,
    apply_lighting, capture, capture_with_lighting, enumerate_hid_devices, restore_changes,
    restore_lighting, select_config_interface,
};

use crate::assignments::Keymap;
use crate::keyboard;
use crate::pending::{KeyEdit, LightingEdit};

/// What came of an attempt to write the pending key edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteOutcome {
    /// Nothing was sent to the keyboard.
    NotWritten(NotWritten),
    /// The edits were tried, one result per edit, in order.
    Done {
        results: Vec<ChangeResult>,
        /// How the lighting edit went, when there was one.
        lighting: Option<LightingResult>,
        /// File name of the restore point saved before the first write.
        restore_point: String,
    },
}

/// What came of the lighting edit of an apply (ADR-0012).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingResult {
    /// Written, read back, and all seven bytes are as wanted.
    Verified,
    /// The keyboard already had that state: nothing was sent.
    Unchanged,
    /// Written, but the read-back never matched.
    DidNotTake,
    /// A failure after the write was sent: the lighting may or may not have changed.
    Unknown,
    /// Refused before anything was sent for it.
    Refused,
    /// A key stopped the apply first, so lighting was not tried.
    NotAttempted,
}

impl LightingResult {
    fn of(result: &Result<LightingWriteOutcome, LightingApplyError>) -> Self {
        match result {
            Ok(LightingWriteOutcome::Unchanged) => Self::Unchanged,
            Ok(LightingWriteOutcome::Verified) => Self::Verified,
            Ok(LightingWriteOutcome::DidNotTake { .. }) => Self::DidNotTake,
            Err(LightingApplyError::Write(_) | LightingApplyError::ReadBack(_)) => Self::Unknown,
            Err(_) => Self::Refused,
        }
    }

    /// Whether the lighting now is as wanted, as far as is known.
    pub const fn is_done(&self) -> bool {
        matches!(self, Self::Verified | Self::Unchanged)
    }

    /// Whether a write may have reached the keyboard.
    pub const fn may_have_written(&self) -> bool {
        matches!(self, Self::Verified | Self::DidNotTake | Self::Unknown)
    }

    /// The result as a short word for the Details table.
    pub const fn text(&self) -> &'static str {
        match self {
            Self::Verified => "Verified",
            Self::Unchanged => "Already set",
            Self::DidNotTake => "Did not take",
            Self::Unknown => "Unknown",
            Self::Refused => "Refused",
            Self::NotAttempted => "Not written",
        }
    }
}

/// What puts the lighting back: the state the app wrote, and the one it replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightingRestore {
    /// What the keyboard has after the apply.
    pub applied: LightingState,
    /// What it had before.
    pub original: LightingState,
}

/// Why nothing was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotWritten {
    /// The keyboard no longer matches what the app read.
    Stale,
    /// Something else stopped the apply before the first write; the text says what.
    Failed(String),
}

/// Where applying and restoring stand, for the banner.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Apply {
    #[default]
    Idle,
    Writing(usize),
    NotWritten(NotWritten),
    Done(Box<Report>),
    Restoring,
    Restored(usize),
    RestoreFailed(String),
}

/// A finished apply, kept so the banner can explain it and offer Restore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub edits: Vec<KeyEdit>,
    pub results: Vec<ChangeResult>,
    /// The lighting edit and how it went, when the apply had one.
    pub lighting: Option<(LightingEdit, LightingResult)>,
    pub restore_point: String,
    /// Whether the per-key table is unfolded.
    pub details: bool,
    /// Whether the user is being asked to confirm Restore.
    pub confirming: bool,
}

/// How an apply ended, in the user's terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Every change is on the keyboard and was checked.
    Verified,
    /// A key was written but does not hold the new value; the later ones were not tried.
    DidNotTake,
    /// Something failed after a write was sent: the key may or may not have changed.
    Unknown,
    /// A key was refused before anything was sent for it.
    Refused,
}

impl Report {
    pub fn new(
        edits: Vec<KeyEdit>,
        results: Vec<ChangeResult>,
        lighting: Option<(LightingEdit, LightingResult)>,
        restore_point: String,
    ) -> Self {
        Self {
            edits,
            results,
            lighting,
            restore_point,
            details: false,
            confirming: false,
        }
    }

    pub fn verdict(&self) -> Verdict {
        match self.results.iter().find(|result| !result.is_done()) {
            Some(ChangeResult::DidNotTake(_)) => Verdict::DidNotTake,
            Some(ChangeResult::Unknown(_)) => Verdict::Unknown,
            Some(_) => Verdict::Refused,
            None => match &self.lighting {
                Some((_, LightingResult::DidNotTake)) => Verdict::DidNotTake,
                Some((_, LightingResult::Unknown)) => Verdict::Unknown,
                Some((_, result)) if !result.is_done() => Verdict::Refused,
                _ => Verdict::Verified,
            },
        }
    }

    /// How many changes the apply covered: the keys and the lighting.
    pub fn change_count(&self) -> usize {
        self.edits.len() + usize::from(self.lighting.is_some())
    }

    /// The edits that are on the keyboard now (or already were): they leave the pending list.
    pub fn settled(&self) -> impl Iterator<Item = &KeyEdit> {
        self.edits
            .iter()
            .zip(&self.results)
            .filter(|(_, result)| result.is_done())
            .map(|(edit, _)| edit)
    }

    /// The name and the result word of the first change that did not verify: the keys first, then
    /// the lighting.
    pub fn problem(&self) -> Option<(String, &'static str)> {
        let key = self
            .edits
            .iter()
            .zip(&self.results)
            .find(|(_, result)| !result.is_done())
            .map(|(edit, result)| (key_name(edit), result_text(result)));
        key.or_else(|| {
            self.lighting
                .as_ref()
                .filter(|(_, result)| !result.is_done())
                .map(|(_, result)| ("Lighting".to_owned(), result.text()))
        })
    }

    /// How many changes were not tried because an earlier one stopped the apply.
    pub fn not_attempted(&self) -> usize {
        let keys = self
            .results
            .iter()
            .filter(|result| **result == ChangeResult::NotAttempted)
            .count();
        let lighting = matches!(&self.lighting, Some((_, LightingResult::NotAttempted)));
        keys + usize::from(lighting)
    }

    /// What puts the lighting back, when it may have been written.
    pub fn undo_lighting(&self) -> Option<LightingRestore> {
        self.lighting
            .as_ref()
            .filter(|(_, result)| result.may_have_written())
            .map(|(edit, _)| LightingRestore {
                applied: edit.wanted,
                original: edit.was,
            })
    }

    /// What puts every key that may have been written back to what it was.
    pub fn undo(&self) -> Vec<KeyChange> {
        self.edits
            .iter()
            .zip(&self.results)
            .filter(|(_, result)| result.may_have_written())
            .map(|(edit, _)| KeyChange {
                target: edit.target,
                action: edit.was,
            })
            .rev()
            .collect()
    }
}

/// What a key is called in the report, for example "Q" or "Fn + Q".
pub fn key_name(edit: &KeyEdit) -> String {
    let label = keyboard::key_at_position(edit.target.column, edit.target.row)
        .map_or("a key", |key| key.label);
    match edit.target.layer {
        WriteLayer::Base => label.to_owned(),
        WriteLayer::Fn => format!("Fn + {label}"),
    }
}

/// The result as a short word for the Details table.
pub fn result_text(result: &ChangeResult) -> &'static str {
    match result {
        ChangeResult::Verified => "Verified",
        ChangeResult::Unchanged => "Already set",
        ChangeResult::DidNotTake(_) => "Did not take",
        ChangeResult::Unknown(_) => "Unknown",
        ChangeResult::Refused(_) => "Refused",
        ChangeResult::NotAttempted => "Not written",
    }
}

fn table_id(edit: &KeyEdit) -> TableId {
    match edit.target.layer {
        WriteLayer::Base => TableId::Base(edit.target.profile),
        WriteLayer::Fn => TableId::Fn,
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Writes `edits` and then `lighting` after checking that the keyboard still holds what `read`
/// says and saving a restore point in `store`. Nothing is sent unless both succeed. Lighting is
/// only tried when every key verified.
pub fn write_edits<T: Transport + ?Sized>(
    transport: &mut T,
    edits: &[KeyEdit],
    lighting: Option<LightingEdit>,
    read: &Keymap,
    store: &SnapshotStore,
    taken: u64,
) -> WriteOutcome {
    let mut ids: Vec<TableId> = Vec::new();
    for edit in edits {
        let id = table_id(edit);
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let captured = if lighting.is_some() {
        capture_with_lighting(transport, &ids, taken)
    } else {
        capture(transport, &ids, taken)
    };
    let snapshot = match captured {
        Ok(snapshot) => snapshot,
        Err(error) => {
            return WriteOutcome::NotWritten(NotWritten::Failed(format!(
                "Reading the keyboard failed: {error}."
            )));
        }
    };
    let lighting_moved = lighting.is_some() && snapshot.lighting() != Some(&read.lighting());
    if lighting_moved || ids.iter().any(|id| snapshot.table(*id) != read.table(*id)) {
        return WriteOutcome::NotWritten(NotWritten::Stale);
    }
    let restore_point = match store.save(&snapshot) {
        Ok(path) => path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        Err(error) => {
            return WriteOutcome::NotWritten(NotWritten::Failed(format!(
                "Could not save a restore point first: {error}."
            )));
        }
    };
    let changes: Vec<KeyChange> = edits
        .iter()
        .map(|edit| KeyChange {
            target: edit.target,
            action: edit.action,
        })
        .collect();
    let results = apply_changes(transport, &changes, &snapshot);
    let lighting = lighting.map(|edit| {
        if results.iter().all(ChangeResult::is_done) {
            LightingResult::of(&apply_lighting(transport, &edit.wanted, &snapshot))
        } else {
            LightingResult::NotAttempted
        }
    });
    WriteOutcome::Done {
        results,
        lighting,
        restore_point,
    }
}

/// Opens the keyboard, runs `job` on it, and reports failures to open as text.
pub(crate) fn with_keyboard<R>(job: impl FnOnce(&mut HidApiTransport) -> R) -> Result<R, String> {
    let devices = enumerate_hid_devices().map_err(|error| error.to_string())?;
    let info = select_config_interface(&devices).map_err(|error| error.to_string())?;
    let mut transport = HidApiTransport::open(info).map_err(|error| error.to_string())?;
    Ok(job(&mut transport))
}

/// [`write_edits`] on the real keyboard, on its own thread so the window stays responsive.
pub async fn write_in_background(
    edits: Vec<KeyEdit>,
    lighting: Option<LightingEdit>,
    read: Box<Keymap>,
) -> WriteOutcome {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let outcome = match SnapshotStore::in_user_data() {
            None => WriteOutcome::NotWritten(NotWritten::Failed(
                "Could not find a folder for the restore point.".to_owned(),
            )),
            Some(store) => with_keyboard(|transport| {
                write_edits(transport, &edits, lighting, &read, &store, now())
            })
            .unwrap_or_else(|reason| WriteOutcome::NotWritten(NotWritten::Failed(reason))),
        };
        // The receiver is only gone if the app is closing; the outcome is on the keyboard anyway.
        let _ = sender.send(outcome);
    });
    receiver.await.unwrap_or_else(|_| {
        WriteOutcome::NotWritten(NotWritten::Failed(
            "The writer stopped unexpectedly.".to_owned(),
        ))
    })
}

/// [`restore_all`] on the real keyboard, on its own thread. `Ok` when everything is back.
pub async fn restore_in_background(
    changes: Vec<KeyChange>,
    lighting: Option<LightingRestore>,
) -> Result<(), String> {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let outcome = with_keyboard(|transport| restore_all(transport, &changes, lighting, now()))
            .and_then(|outcome| outcome);
        let _ = sender.send(outcome);
    });
    receiver
        .await
        .unwrap_or_else(|_| Err("The restorer stopped unexpectedly.".to_owned()))
}

/// Puts the lighting back, then the keys. Stops at the first thing that does not go back.
pub fn restore_all<T: Transport + ?Sized>(
    transport: &mut T,
    changes: &[KeyChange],
    lighting: Option<LightingRestore>,
    now: u64,
) -> Result<(), String> {
    if let Some(restore) = lighting {
        let snapshot = Snapshot::of_lighting(now, restore.original);
        match restore_lighting(transport, &restore.applied, &snapshot) {
            Ok(LightingWriteOutcome::Verified | LightingWriteOutcome::Unchanged) => {}
            Ok(LightingWriteOutcome::DidNotTake { .. }) => {
                return Err("The lighting did not go back.".to_owned());
            }
            Err(LightingApplyError::Stale) => {
                return Err("The lighting changed since it was written.".to_owned());
            }
            Err(LightingApplyError::Write(_) | LightingApplyError::ReadBack(_)) => {
                return Err("The connection dropped while restoring the lighting.".to_owned());
            }
            Err(error) => return Err(format!("{error}.")),
        }
    }
    restore_verdict(&restore_changes(transport, changes, now))
}

/// `Ok` when every restored key verified, otherwise what went wrong.
pub fn restore_verdict(results: &[ChangeResult]) -> Result<(), String> {
    match results.iter().find(|result| !result.is_done()) {
        None => Ok(()),
        Some(ChangeResult::Refused(ApplyError::Read(error))) => {
            Err(format!("Reading the keyboard failed: {error}."))
        }
        Some(ChangeResult::Refused(error)) => Err(format!("{error}.")),
        Some(ChangeResult::Unknown(_)) => Err("The connection dropped while restoring.".to_owned()),
        Some(_) => Err("A key did not go back.".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use yunzii_device::{
        ApplyError, ChangeResult, FEATURE_REPORT_LEN, KeyAction, KeyChange, KeyTable, KeyTarget,
        LightingState, MockTransport, Report, SnapshotStore, TransportError, WriteLayer,
    };

    use super::{
        LightingRestore, LightingResult, NotWritten, Report as ApplyReport, Verdict, WriteOutcome,
        key_name, restore_all, restore_verdict, write_edits,
    };
    use crate::pending::{KeyEdit, LightingEdit};
    use crate::testdata::{captured_base_table, captured_keymap};

    const A: KeyAction = KeyAction::Keyboard(0x04);
    const Q: KeyAction = KeyAction::Keyboard(0x14);

    fn q_target() -> KeyTarget {
        KeyTarget {
            layer: WriteLayer::Base,
            profile: 0,
            column: 1,
            row: 2,
        }
    }

    fn edit() -> KeyEdit {
        KeyEdit {
            target: q_target(),
            action: A,
            was: Q,
        }
    }

    fn pages(table: &KeyTable) -> Vec<Result<Report, TransportError>> {
        table
            .to_bytes()
            .chunks(FEATURE_REPORT_LEN)
            .map(|page| Ok(Report::from_slice(page).unwrap()))
            .collect()
    }

    fn with_a() -> KeyTable {
        captured_base_table()
            .with_raw(1, 2, A.encode().unwrap())
            .unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("yunzii-writing-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn base_writes(transport: &MockTransport) -> usize {
        transport
            .sent()
            .iter()
            .filter(|report| report.as_bytes()[0] == 0x13)
            .count()
    }

    #[test]
    fn a_restore_point_is_saved_and_then_the_change_is_written_and_checked() {
        let dir = folder("ok");
        let store = SnapshotStore::new(dir.clone());
        let base = captured_base_table();
        let mut replies = pages(&base);
        replies.push(Ok(crate::testdata::state_reply(0x85, 0)));
        replies.extend([&base, &with_a()].into_iter().flat_map(pages));
        let mut transport = MockTransport::with_replies(replies);
        let outcome = write_edits(
            &mut transport,
            &[edit()],
            None,
            &captured_keymap(),
            &store,
            7,
        );
        let WriteOutcome::Done {
            results,
            lighting,
            restore_point,
        } = outcome
        else {
            panic!("expected a write, got {outcome:?}");
        };
        assert_eq!(results, [ChangeResult::Verified]);
        assert_eq!(lighting, None);
        assert!(restore_point.starts_with("snapshot-7-"), "{restore_point}");
        assert!(dir.join(&restore_point).is_file());
        assert_eq!(base_writes(&transport), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_keyboard_that_changed_since_it_was_read_is_not_written_and_no_restore_point_is_made() {
        let dir = folder("stale");
        let store = SnapshotStore::new(dir.clone());
        let changed = with_a();
        let mut transport = MockTransport::with_replies(pages(&changed));
        let outcome = write_edits(
            &mut transport,
            &[edit()],
            None,
            &captured_keymap(),
            &store,
            7,
        );
        assert_eq!(outcome, WriteOutcome::NotWritten(NotWritten::Stale));
        assert_eq!(base_writes(&transport), 0);
        assert!(!dir.exists());
    }

    #[test]
    fn nothing_is_written_when_the_restore_point_cannot_be_saved() {
        let blocker = folder("blocked");
        std::fs::write(&blocker, b"a file, not a folder").unwrap();
        let store = SnapshotStore::new(blocker.join("inside"));
        let mut transport = MockTransport::with_replies(pages(&captured_base_table()));
        let outcome = write_edits(
            &mut transport,
            &[edit()],
            None,
            &captured_keymap(),
            &store,
            7,
        );
        assert!(matches!(
            outcome,
            WriteOutcome::NotWritten(NotWritten::Failed(ref reason)) if reason.contains("restore point")
        ));
        assert_eq!(base_writes(&transport), 0);
        let _ = std::fs::remove_file(blocker);
    }

    #[test]
    fn nothing_is_written_when_the_keyboard_cannot_be_read() {
        let store = SnapshotStore::new(folder("unreadable"));
        let mut transport = MockTransport::with_replies([Err(TransportError::Disconnected)]);
        let outcome = write_edits(
            &mut transport,
            &[edit()],
            None,
            &captured_keymap(),
            &store,
            7,
        );
        assert!(matches!(
            outcome,
            WriteOutcome::NotWritten(NotWritten::Failed(_))
        ));
        assert_eq!(base_writes(&transport), 0);
    }

    fn report(results: Vec<ChangeResult>) -> ApplyReport {
        let second = KeyEdit {
            target: KeyTarget {
                column: 2,
                ..q_target()
            },
            action: A,
            was: Q,
        };
        let third = KeyEdit {
            target: KeyTarget {
                column: 3,
                ..q_target()
            },
            action: A,
            was: Q,
        };
        ApplyReport::new(
            vec![edit(), second, third],
            results,
            None,
            "snapshot-1-0.txt".to_owned(),
        )
    }

    #[test]
    fn a_report_says_what_settled_what_stopped_and_what_to_undo() {
        let all = report(vec![ChangeResult::Verified; 3]);
        assert_eq!(all.verdict(), Verdict::Verified);
        assert_eq!(all.settled().count(), 3);
        assert_eq!(all.undo().len(), 3);

        let stopped = report(vec![
            ChangeResult::Verified,
            ChangeResult::Unknown(ApplyError::Write(TransportError::Disconnected)),
            ChangeResult::NotAttempted,
        ]);
        assert_eq!(stopped.verdict(), Verdict::Unknown);
        assert_eq!(stopped.settled().count(), 1);
        assert_eq!(stopped.not_attempted(), 1);
        let (name, word) = stopped.problem().unwrap();
        assert_ne!(name, "");
        assert_eq!(word, "Unknown");
        // The key that may have changed is undone first-to-last in reverse, and the untouched one never.
        let undo = stopped.undo();
        assert_eq!(undo.len(), 2);
        assert_eq!(undo[0].target.column, 2);
        assert_eq!(undo[1].target.column, 1);
        assert!(undo.iter().all(|change: &KeyChange| change.action == Q));
    }

    #[test]
    fn keys_are_named_the_way_the_user_knows_them() {
        assert_eq!(key_name(&edit()), "Q");
        let fn_q = KeyEdit {
            target: KeyTarget {
                layer: WriteLayer::Fn,
                ..q_target()
            },
            ..edit()
        };
        assert_eq!(key_name(&fn_q), "Fn + Q");
    }

    #[test]
    fn a_restore_is_good_only_when_every_key_went_back() {
        assert_eq!(
            restore_verdict(&[ChangeResult::Verified, ChangeResult::Unchanged]),
            Ok(())
        );
        assert!(restore_verdict(&[ChangeResult::NotAttempted]).is_err());
        assert!(
            restore_verdict(&[ChangeResult::Unknown(ApplyError::Write(
                TransportError::Disconnected
            ))])
            .unwrap_err()
            .contains("dropped")
        );
    }

    /// Hardware test of the app's apply and restore path: `write_edits` with a restore point, then
    /// `restore_changes` with what the report undoes. Opt-in: `#[ignore]` and
    /// `YUNZII_ALLOW_KEY_WRITE=1`. It uses base-layer position (1, 4) of the active profile, which
    /// has no physical key, and checks the keymap is identical afterwards.
    #[test]
    #[ignore = "writes to a connected keyboard"]
    fn the_apply_and_restore_path_works_on_the_keyboard() {
        use yunzii_device::{
            HidApiTransport, KeyAction, TableId, Transport, build_request, enumerate_hid_devices,
            restore_changes, select_config_interface,
        };

        use super::now;
        use crate::assignments::read_keymap;

        if std::env::var_os("YUNZII_ALLOW_KEY_WRITE").is_none_or(|v| v != "1") {
            eprintln!("YUNZII_ALLOW_KEY_WRITE=1 is not set: nothing was written");
            return;
        }
        let devices = enumerate_hid_devices().unwrap();
        let mut transport =
            HidApiTransport::open(select_config_interface(&devices).unwrap()).unwrap();
        let before = read_keymap(&mut transport).unwrap();
        let profile = before.profile();
        let position = KeyTarget {
            layer: WriteLayer::Base,
            profile,
            column: 1,
            row: 4,
        };
        let empty = before
            .table(TableId::Base(profile))
            .and_then(|table| table.action(position.column, position.row));
        if empty != Some(KeyAction::Unassigned) {
            eprintln!("(1, 4) is not empty on profile {profile}: nothing was written");
            return;
        }
        let edit = KeyEdit {
            target: position,
            action: A,
            was: KeyAction::Unassigned,
        };
        let dir = folder("hardware");
        let store = SnapshotStore::new(dir.clone());
        let outcome = write_edits(&mut transport, &[edit], None, &before, &store, now());
        let WriteOutcome::Done {
            results,
            restore_point,
            ..
        } = outcome.clone()
        else {
            panic!("expected a write, got {outcome:?}");
        };
        let report = ApplyReport::new(vec![edit], results, None, restore_point.clone());
        let restored = restore_changes(&mut transport, &report.undo(), now());
        let after = read_keymap(&mut transport).unwrap();
        let _ = transport.send_feature_report(&build_request(0x86, 0, 0));
        let _ = transport.get_feature_report();
        eprintln!(
            "profile {profile}: verdict {:?}, restore point {restore_point}, restored {restored:?}",
            report.verdict()
        );
        assert!(dir.join(&restore_point).is_file());
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(report.verdict(), Verdict::Verified);
        assert_eq!(restored, [ChangeResult::Verified]);
        assert_eq!(after, before);
    }

    fn lighting_edit(brightness: u8) -> LightingEdit {
        let was = captured_keymap().lighting();
        LightingEdit {
            wanted: was.with_brightness(brightness).unwrap(),
            was,
        }
    }

    fn lighting_report(state: LightingState) -> Report {
        let mut bytes = [0u8; FEATURE_REPORT_LEN];
        bytes[..8].copy_from_slice(&[0x87, 0x0B, 0x04, state.brightness(), 0x11, 0xB0, 0x56, 0x03]);
        Report::from_slice(&bytes).unwrap()
    }

    fn lighting_writes(transport: &MockTransport) -> usize {
        transport
            .sent()
            .iter()
            .filter(|report| report.as_bytes()[0] == 0x07)
            .count()
    }

    #[test]
    fn lighting_alone_is_saved_in_the_restore_point_then_written_and_checked() {
        let dir = folder("lighting");
        let store = SnapshotStore::new(dir.clone());
        let change = lighting_edit(2);
        let replies = [change.was, change.was, change.wanted]
            .map(lighting_report)
            .map(Ok);
        let mut transport = MockTransport::with_replies(replies);
        let outcome = write_edits(
            &mut transport,
            &[],
            Some(change),
            &captured_keymap(),
            &store,
            7,
        );
        let WriteOutcome::Done {
            results,
            lighting,
            restore_point,
        } = outcome
        else {
            panic!("expected a write, got {outcome:?}");
        };
        assert_eq!(results, []);
        assert_eq!(lighting, Some(LightingResult::Verified));
        assert_eq!(lighting_writes(&transport), 1);
        let saved = std::fs::read_to_string(dir.join(restore_point)).unwrap();
        assert!(saved.contains("\nlighting 0b040411b05603\n"), "{saved}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn lighting_that_changed_since_it_was_read_is_not_written() {
        let dir = folder("lighting-stale");
        let store = SnapshotStore::new(dir.clone());
        let change = lighting_edit(2);
        let mut transport = MockTransport::with_replies([Ok(lighting_report(change.wanted))]);
        let outcome = write_edits(
            &mut transport,
            &[],
            Some(change),
            &captured_keymap(),
            &store,
            7,
        );
        assert_eq!(outcome, WriteOutcome::NotWritten(NotWritten::Stale));
        assert_eq!(lighting_writes(&transport), 0);
        assert!(!dir.exists());
    }

    #[test]
    fn keys_are_written_before_lighting_and_both_share_one_restore_point() {
        let dir = folder("keys-and-lighting");
        let store = SnapshotStore::new(dir.clone());
        let change = lighting_edit(2);
        let base = captured_base_table();
        let mut replies = vec![Ok(lighting_report(change.was))];
        replies.extend(pages(&base));
        replies.push(Ok(crate::testdata::state_reply(0x85, 0)));
        replies.extend([&base, &with_a()].into_iter().flat_map(pages));
        replies.extend([change.was, change.wanted].map(lighting_report).map(Ok));
        let mut transport = MockTransport::with_replies(replies);
        let outcome = write_edits(
            &mut transport,
            &[edit()],
            Some(change),
            &captured_keymap(),
            &store,
            7,
        );
        let WriteOutcome::Done {
            results, lighting, ..
        } = outcome
        else {
            panic!("expected a write, got {outcome:?}");
        };
        assert_eq!(results, [ChangeResult::Verified]);
        assert_eq!(lighting, Some(LightingResult::Verified));
        let kinds: Vec<u8> = transport
            .sent()
            .iter()
            .map(|report| report.as_bytes()[0])
            .filter(|command| matches!(command, 0x13 | 0x07))
            .collect();
        assert_eq!(kinds, [0x13, 0x07]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_key_that_does_not_verify_stops_the_lighting() {
        let dir = folder("key-stops-lighting");
        let store = SnapshotStore::new(dir.clone());
        let change = lighting_edit(2);
        let base = captured_base_table();
        let mut replies = vec![Ok(lighting_report(change.was))];
        replies.extend(pages(&base));
        replies.push(Ok(crate::testdata::state_reply(0x85, 0)));
        replies.extend(pages(&with_a()));
        let mut transport = MockTransport::with_replies(replies);
        let outcome = write_edits(
            &mut transport,
            &[edit()],
            Some(change),
            &captured_keymap(),
            &store,
            7,
        );
        let WriteOutcome::Done {
            results, lighting, ..
        } = outcome
        else {
            panic!("expected a write, got {outcome:?}");
        };
        assert!(matches!(results[0], ChangeResult::Refused(_)));
        assert_eq!(lighting, Some(LightingResult::NotAttempted));
        assert_eq!(lighting_writes(&transport), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn report_with(lighting: LightingResult) -> ApplyReport {
        ApplyReport::new(
            vec![edit()],
            vec![ChangeResult::Verified],
            Some((lighting_edit(2), lighting)),
            "snapshot-1-0.txt".to_owned(),
        )
    }

    #[test]
    fn a_report_counts_and_judges_the_lighting_with_the_keys() {
        let done = report_with(LightingResult::Verified);
        assert_eq!(done.verdict(), Verdict::Verified);
        assert_eq!(done.change_count(), 2);
        assert_eq!(done.problem(), None);
        let restore = done.undo_lighting().unwrap();
        assert_eq!(restore.applied, lighting_edit(2).wanted);
        assert_eq!(restore.original, lighting_edit(2).was);

        let stuck = report_with(LightingResult::DidNotTake);
        assert_eq!(stuck.verdict(), Verdict::DidNotTake);
        assert_eq!(
            stuck.problem(),
            Some(("Lighting".to_owned(), "Did not take"))
        );
        assert!(stuck.undo_lighting().is_some());

        let lost = report_with(LightingResult::Unknown);
        assert_eq!(lost.verdict(), Verdict::Unknown);

        let refused = report_with(LightingResult::Refused);
        assert_eq!(refused.verdict(), Verdict::Refused);
        assert_eq!(refused.undo_lighting(), None);

        let skipped = report_with(LightingResult::NotAttempted);
        assert_eq!(skipped.not_attempted(), 1);
        assert_eq!(skipped.undo_lighting(), None);
    }

    #[test]
    fn restoring_puts_the_lighting_back_before_the_keys() {
        let change = lighting_edit(2);
        let restore = LightingRestore {
            applied: change.wanted,
            original: change.was,
        };
        let mut transport =
            MockTransport::with_replies([change.wanted, change.was].map(lighting_report).map(Ok));
        assert_eq!(restore_all(&mut transport, &[], Some(restore), 9), Ok(()));
        assert_eq!(lighting_writes(&transport), 1);
        assert_eq!(
            &transport.sent()[1].as_bytes()[1..8],
            &[0x0B, 0x04, 0x04, 0x11, 0xB0, 0x56, 0x03]
        );
    }

    #[test]
    fn a_lighting_restore_that_cannot_be_done_says_so_and_sends_nothing_more() {
        let change = lighting_edit(2);
        let restore = LightingRestore {
            applied: change.wanted,
            original: change.was,
        };
        let other = change.was.with_brightness(0).unwrap();
        let mut transport = MockTransport::with_replies([Ok(lighting_report(other))]);
        let outcome = restore_all(&mut transport, &[], Some(restore), 9);
        assert_eq!(
            outcome,
            Err("The lighting changed since it was written.".to_owned())
        );
        assert_eq!(lighting_writes(&transport), 0);
    }
}
