//! One edit at a time per project.
//!
//! Every command that changes artifacts reads the project, works out the new
//! text and writes whole files back. Two of them at once each write what they
//! read, and the one that finishes last wipes out the other's change, with
//! exit code 0 for both. So they take turns: the lock is held from before the
//! project is read until after the last file is written.

use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::Result;

use crate::{CheckAction, Command, SchemaAction, SupplierAction};

/// How long a command waits for its turn. There has to be an end, or
/// `rivet add … | rivet batch /dev/stdin`, where each side waits for the other,
/// never stops.
const LIMIT: Duration = Duration::from_secs(60);

/// Does this command write artifact files?
pub(crate) fn writes_artifacts(command: &Command) -> bool {
    match command {
        Command::Add { .. }
        | Command::Link { .. }
        | Command::Unlink { .. }
        | Command::Remove { .. }
        | Command::Batch { .. }
        | Command::Stamp { .. }
        | Command::Verify { .. }
        | Command::Shard { .. } => true,
        Command::Modify { dry_run, .. } | Command::Consolidate { dry_run, .. } => !dry_run,
        Command::Sql { query, .. } => !crate::sql_reads(query),
        Command::Schema {
            action: SchemaAction::Migrate { list, status, .. },
        } => !list && !status,
        Command::Check {
            action: CheckAction::Sources { update, .. },
        } => *update,
        Command::Supplier {
            action: SupplierAction::Pull { accept_drift, .. },
        } => *accept_drift,
        _ => false,
    }
}

/// Wait for the lock of the project in `dir` and hold it until the result is
/// dropped or the process ends.
///
/// The lock is on the folder itself, so there is no lock file to ignore or to
/// clean up, and a process that is killed leaves nothing behind. Where a
/// folder cannot be locked (Windows, some network drives) the command runs
/// without one, as it always did. A folder that is not there is reported by
/// the command itself.
///
/// # Errors
/// When another command still holds the lock after [`LIMIT`].
pub(crate) fn acquire(dir: &Path) -> Result<Option<File>> {
    acquire_within(dir, LIMIT)
}

// clippy.toml still says 1.85; the workspace needs 1.89, which has `try_lock`.
#[allow(clippy::incompatible_msrv)]
fn acquire_within(dir: &Path, limit: Duration) -> Result<Option<File>> {
    let Ok(file) = File::open(dir) else {
        return Ok(None);
    };
    let start = Instant::now();
    let mut told = false;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(std::fs::TryLockError::Error(e)) => {
                log::warn!(
                    "cannot lock {} ({e}): do not run another command that edits it now",
                    dir.display()
                );
                return Ok(None);
            }
            Err(std::fs::TryLockError::WouldBlock) => {}
        }
        if start.elapsed() >= limit {
            anyhow::bail!(
                "another rivet command has been editing {} for more than {} s; \
                 nothing was changed. Run this command again when it is done",
                dir.display(),
                limit.as_secs()
            );
        }
        if !told && start.elapsed() >= Duration::from_secs(1) {
            eprintln!(
                "waiting for another rivet command that edits {}",
                dir.display()
            );
            told = true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    // rivet: verifies REQ-446
    #[test]
    fn a_second_editor_waits_and_then_says_that_nothing_was_changed() {
        let dir = tempfile::tempdir().unwrap();
        let first = acquire(dir.path()).unwrap();
        assert!(first.is_some());
        let err = acquire_within(dir.path(), Duration::from_millis(50)).unwrap_err();
        assert!(err.to_string().contains("nothing was changed"), "{err}");
        drop(first);
        assert!(
            acquire_within(dir.path(), Duration::ZERO)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn a_folder_that_is_not_there_is_left_to_the_command() {
        assert!(acquire(Path::new("/no/such/folder")).unwrap().is_none());
    }
}
