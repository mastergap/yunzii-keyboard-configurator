//! Setting up keyboard access on Linux (ADR-0007, UX 0002 option C).
//!
//! When the keyboard is found but cannot be opened, the app can install the bundled udev rule by
//! running the bundled helper through `pkexec`. The helper takes no arguments and writes one fixed
//! file, so nothing the user or the keyboard supplies reaches the privileged side.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use crate::connection::Connection;

/// The udev rule exactly as the helper installs it, shown to the user before anything is done.
pub const RULE_TEXT: &str = include_str!("../../../packaging/linux/70-yunzii-b75-pro.rules");

/// Where the helper writes the rule.
pub const RULE_DESTINATION: &str = "/etc/udev/rules.d/70-yunzii-b75-pro.rules";

/// Whether this platform needs a udev rule at all (only Linux does).
pub const NEEDS_RULE: bool = cfg!(target_os = "linux");

/// The file Flatpak puts at the root of every sandbox.
const FLATPAK_MARKER: &str = "/.flatpak-info";

static SANDBOXED: LazyLock<bool> = LazyLock::new(|| sandboxed_by(Path::new(FLATPAK_MARKER)));

/// Whether `marker` exists, which is how a Flatpak sandbox announces itself.
fn sandboxed_by(marker: &Path) -> bool {
    marker.exists()
}

/// Whether the app runs inside a Flatpak sandbox, where it cannot write to the host's udev rules.
pub fn in_flatpak() -> bool {
    *SANDBOXED
}

/// Whether the app may offer to install the rule itself: not inside a sandbox, where the user has
/// to run the commands on the host instead.
pub fn can_install() -> bool {
    NEEDS_RULE && !in_flatpak()
}

/// The shell commands that do by hand what the helper does, for systems without `pkexec`.
pub fn manual_commands() -> String {
    let rule = RULE_TEXT.trim_end();
    format!(
        "sudo tee {RULE_DESTINATION} >/dev/null <<'EOF'\n{rule}\nEOF\n\
         sudo udevadm control --reload-rules\n\
         sudo udevadm trigger --subsystem-match=hidraw\n"
    )
}

const HELPER_NAME: &str = "install-udev-rule.sh";
/// `pkexec` exit status when the user dismissed the password dialog or is not authorised.
const PKEXEC_DISMISSED: i32 = 126;
/// Longest error text shown in the banner.
const MAX_ERROR_CHARS: usize = 300;

/// How a setup attempt ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupOutcome {
    /// The helper installed the rule.
    Installed,
    /// The user dismissed the password dialog: nothing was changed.
    Cancelled,
    /// There is no `pkexec` on this system.
    NoPkexec,
    /// Anything else; the text says why.
    Failed(String),
}

/// What the access banner is currently showing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AccessSetup {
    /// Nothing started.
    #[default]
    Idle,
    /// The rule text is shown and the user is asked to confirm.
    Confirming,
    /// `pkexec` is running; the system password dialog is open.
    Waiting,
    /// The user dismissed the password dialog.
    Cancelled,
    /// This system has no `pkexec`.
    NoPkexec,
    /// The install failed.
    Failed(String),
    /// The rule is installed but the keyboard still cannot be opened: it needs a replug.
    Replug,
    /// The keyboard can be opened now.
    Done,
}

impl AccessSetup {
    /// The user asked to set up access: show the confirmation.
    pub fn request(&mut self) {
        if matches!(
            self,
            Self::Idle | Self::Cancelled | Self::NoPkexec | Self::Failed(_)
        ) {
            *self = Self::Confirming;
        }
    }

    /// The user declined the confirmation.
    pub fn decline(&mut self) {
        if *self == Self::Confirming {
            *self = Self::Idle;
        }
    }

    /// The user confirmed. Returns whether the installer should now be started.
    pub fn confirm(&mut self) -> bool {
        let confirming = *self == Self::Confirming;
        if confirming {
            *self = Self::Waiting;
        }
        confirming
    }

    /// The installer ended. Installing leaves the state at "replug" until a rescan proves access.
    pub fn finished(&mut self, outcome: SetupOutcome) {
        if *self != Self::Waiting {
            return;
        }
        *self = match outcome {
            SetupOutcome::Installed => Self::Replug,
            SetupOutcome::Cancelled => Self::Cancelled,
            SetupOutcome::NoPkexec => Self::NoPkexec,
            SetupOutcome::Failed(reason) => Self::Failed(reason),
        };
    }

    /// A scan produced `connection`: success is noticed, and stale prompts are dropped.
    pub fn connection_changed(&mut self, connection: &Connection) {
        match (&*self, connection) {
            (Self::Waiting | Self::Done, _) => {}
            (_, Connection::Detected) if *self == Self::Replug => *self = Self::Done,
            (Self::Replug, _) | (_, Connection::NoPermission) => {}
            _ => *self = Self::Idle,
        }
    }

    /// The user dismissed the success notice.
    pub fn dismiss_done(&mut self) {
        if *self == Self::Done {
            *self = Self::Idle;
        }
    }
}

/// The extra information the banner can unfold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawer {
    /// Why access is needed and what the rule contains.
    Details,
    /// Commands to run in a terminal instead of using the app.
    Manual,
}

/// Which drawer is open and whether the manual commands were just copied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Drawers {
    open: Option<Drawer>,
    copied: bool,
}

impl Drawers {
    /// The open drawer, if any.
    pub const fn open(self) -> Option<Drawer> {
        self.open
    }

    /// Whether the manual commands were copied since the drawer was last changed.
    pub const fn copied(self) -> bool {
        self.copied
    }

    /// Opens `drawer`, or closes it when it is already open.
    pub fn toggle(&mut self, drawer: Drawer) {
        self.open = (self.open != Some(drawer)).then_some(drawer);
        self.copied = false;
    }

    /// Records that the manual commands went to the clipboard.
    pub fn mark_copied(&mut self) {
        self.copied = true;
    }

    /// Closes everything.
    pub fn close(&mut self) {
        *self = Self::default();
    }
}

/// Turns the result of running `pkexec` into an outcome. `exit` is the exit code (`None` if the
/// process was killed by a signal) and `stderr` its error output.
fn interpret(result: io::Result<(Option<i32>, String)>) -> SetupOutcome {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => SetupOutcome::NoPkexec,
        Err(error) => SetupOutcome::Failed(format!("could not start pkexec: {error}")),
        Ok((Some(0), _)) => SetupOutcome::Installed,
        Ok((Some(PKEXEC_DISMISSED), _)) => SetupOutcome::Cancelled,
        Ok((code, stderr)) => SetupOutcome::Failed(failure_text(code, &stderr)),
    }
}

/// The last non-empty line of `stderr`, shortened; or the exit status if there is none.
fn failure_text(code: Option<i32>, stderr: &str) -> String {
    let line = stderr.lines().rev().map(str::trim).find(|l| !l.is_empty());
    match (line, code) {
        (Some(line), _) => line.chars().take(MAX_ERROR_CHARS).collect(),
        (None, Some(code)) => format!("the installer exited with status {code}"),
        (None, None) => "the installer was interrupted".to_owned(),
    }
}

/// Finds the bundled helper next to the app (or in the source tree for development builds).
fn find_helper() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let mut candidates = vec![
        dir.join(HELPER_NAME),
        dir.join("../share/yunzii-keyboard-configurator")
            .join(HELPER_NAME),
    ];
    if cfg!(debug_assertions) {
        candidates.push(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../packaging/linux")
                .join(HELPER_NAME),
        );
    }
    candidates
        .into_iter()
        .filter_map(|path| path.canonicalize().ok())
        .find(|path| path.is_file())
}

/// The system `pkexec`, found at fixed locations rather than through `PATH`.
fn find_pkexec() -> Option<&'static Path> {
    ["/usr/bin/pkexec", "/bin/pkexec"]
        .into_iter()
        .map(Path::new)
        .find(|path| path.is_file())
}

/// Runs the helper through `pkexec` and waits for it. Blocks until the password dialog closes.
pub fn run_setup() -> SetupOutcome {
    let Some(pkexec) = find_pkexec() else {
        return SetupOutcome::NoPkexec;
    };
    let Some(helper) = find_helper() else {
        return SetupOutcome::Failed(
            "the bundled installer was not found next to the app".to_owned(),
        );
    };
    let result = Command::new(pkexec)
        .arg(helper)
        .stdin(Stdio::null())
        .output()
        .map(|out| {
            (
                out.status.code(),
                String::from_utf8_lossy(&out.stderr).into_owned(),
            )
        });
    interpret(result)
}

/// [`run_setup`] on its own thread, so the window stays responsive while the dialog is open.
pub async fn run_setup_in_background() -> SetupOutcome {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        // The receiver is only gone if the app is closing, and then nobody needs the outcome.
        let _ = sender.send(run_setup());
    });
    receiver
        .await
        .unwrap_or_else(|_| SetupOutcome::Failed("the installer stopped unexpectedly".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::{
        AccessSetup, Drawer, Drawers, RULE_DESTINATION, RULE_TEXT, SetupOutcome, failure_text,
        find_helper, interpret, manual_commands, sandboxed_by,
    };
    use crate::connection::Connection;
    use std::io;

    fn outcome(code: Option<i32>, stderr: &str) -> SetupOutcome {
        interpret(Ok((code, stderr.to_owned())))
    }

    #[test]
    fn exit_codes_map_to_outcomes() {
        assert_eq!(outcome(Some(0), ""), SetupOutcome::Installed);
        assert_eq!(
            outcome(Some(126), "Error: Not authorized"),
            SetupOutcome::Cancelled
        );
        assert_eq!(
            outcome(Some(1), "first\n\ninstall: read-only file system\n"),
            SetupOutcome::Failed("install: read-only file system".to_owned())
        );
    }

    #[test]
    fn a_missing_pkexec_is_its_own_outcome() {
        let missing = interpret(Err(io::Error::from(io::ErrorKind::NotFound)));
        assert_eq!(missing, SetupOutcome::NoPkexec);
        let other = interpret(Err(io::Error::from(io::ErrorKind::PermissionDenied)));
        assert!(matches!(other, SetupOutcome::Failed(m) if m.contains("could not start pkexec")));
    }

    #[test]
    fn failure_text_is_bounded_and_never_empty() {
        assert_eq!(
            failure_text(Some(3), ""),
            "the installer exited with status 3"
        );
        assert_eq!(failure_text(None, "  \n"), "the installer was interrupted");
        assert_eq!(
            failure_text(Some(1), &"é".repeat(1000)).chars().count(),
            300
        );
    }

    #[test]
    fn the_shown_rule_is_the_bundled_rule() {
        assert!(RULE_TEXT.contains(r#"ATTRS{idVendor}=="3151""#));
        assert!(RULE_TEXT.contains(r#"ATTRS{bInterfaceNumber}=="02""#));
    }

    #[test]
    fn the_helper_is_found_in_the_source_tree_for_development_builds() {
        let helper = find_helper().expect("helper next to the sources");
        assert!(helper.is_absolute());
        assert!(helper.ends_with("packaging/linux/install-udev-rule.sh"));
    }

    #[test]
    fn nothing_starts_without_a_confirmation() {
        let mut access = AccessSetup::Idle;
        assert!(!access.confirm());
        access.request();
        assert_eq!(access, AccessSetup::Confirming);
        access.decline();
        assert_eq!(access, AccessSetup::Idle);
        access.request();
        assert!(access.confirm());
        assert_eq!(access, AccessSetup::Waiting);
        assert!(!access.confirm());
    }

    #[test]
    fn outcomes_move_the_banner_and_allow_another_try() {
        for (outcome, expected) in [
            (SetupOutcome::Cancelled, AccessSetup::Cancelled),
            (SetupOutcome::NoPkexec, AccessSetup::NoPkexec),
            (
                SetupOutcome::Failed("x".to_owned()),
                AccessSetup::Failed("x".to_owned()),
            ),
            (SetupOutcome::Installed, AccessSetup::Replug),
        ] {
            let mut access = AccessSetup::Waiting;
            access.finished(outcome);
            assert_eq!(access, expected);
        }
        let mut access = AccessSetup::Failed("x".to_owned());
        access.request();
        assert_eq!(access, AccessSetup::Confirming);
    }

    #[test]
    fn a_stray_result_is_ignored_unless_an_install_is_running() {
        let mut access = AccessSetup::Idle;
        access.finished(SetupOutcome::Installed);
        assert_eq!(access, AccessSetup::Idle);
    }

    #[test]
    fn a_working_connection_after_install_is_celebrated_then_dismissed() {
        let mut access = AccessSetup::Replug;
        access.connection_changed(&Connection::NoPermission);
        assert_eq!(access, AccessSetup::Replug);
        access.connection_changed(&Connection::NotFound);
        assert_eq!(access, AccessSetup::Replug);
        access.connection_changed(&Connection::Detected);
        assert_eq!(access, AccessSetup::Done);
        access.connection_changed(&Connection::NotFound);
        assert_eq!(access, AccessSetup::Done);
        access.dismiss_done();
        assert_eq!(access, AccessSetup::Idle);
    }

    #[test]
    fn stale_prompts_go_away_when_access_is_not_the_problem_any_more() {
        let mut access = AccessSetup::Failed("x".to_owned());
        access.connection_changed(&Connection::NoPermission);
        assert_eq!(access, AccessSetup::Failed("x".to_owned()));
        access.connection_changed(&Connection::NotFound);
        assert_eq!(access, AccessSetup::Idle);
        let mut waiting = AccessSetup::Waiting;
        waiting.connection_changed(&Connection::Detected);
        assert_eq!(waiting, AccessSetup::Waiting);
    }

    #[test]
    fn manual_commands_write_the_shown_rule_and_reload_udev() {
        let commands = manual_commands();
        let lines: Vec<&str> = commands.lines().collect();
        assert_eq!(
            lines[0],
            format!("sudo tee {RULE_DESTINATION} >/dev/null <<'EOF'")
        );
        let end = lines.iter().position(|l| *l == "EOF").expect("terminator");
        assert_eq!(lines[1..end].join("\n"), RULE_TEXT.trim_end());
        assert_eq!(
            lines[end + 1..],
            [
                "sudo udevadm control --reload-rules",
                "sudo udevadm trigger --subsystem-match=hidraw"
            ]
        );
        assert!(commands.ends_with('\n'));
    }

    #[test]
    fn drawers_toggle_switch_and_forget_the_copy_mark() {
        let mut drawers = Drawers::default();
        assert_eq!(drawers.open(), None);
        drawers.toggle(Drawer::Manual);
        drawers.mark_copied();
        assert!(drawers.copied());
        drawers.toggle(Drawer::Details);
        assert_eq!(drawers.open(), Some(Drawer::Details));
        assert!(!drawers.copied());
        drawers.toggle(Drawer::Details);
        assert_eq!(drawers.open(), None);
        drawers.toggle(Drawer::Manual);
        drawers.close();
        assert_eq!(drawers, Drawers::default());
    }

    #[test]
    fn a_sandbox_is_recognised_by_its_marker_file() {
        let dir = std::env::temp_dir().join(format!("yunzii-flatpak-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let marker = dir.join(".flatpak-info");
        assert!(!sandboxed_by(&marker));
        std::fs::write(&marker, "").expect("marker");
        assert!(sandboxed_by(&marker));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
