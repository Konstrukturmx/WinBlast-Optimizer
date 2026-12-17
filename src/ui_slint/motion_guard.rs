//! Safety net for animations.
//!
//! Animations crashed or froze WinBlast0 on some older PCs and Windows 10 builds, so reduced
//! motion is on by default. When the user switches it off, a mark is left in the data folder
//! for a trial of [`TRIAL`]: if WinBlast0 closes by itself, crashes or never draws its window
//! within that time, the mark stays behind and the next start switches reduced motion on again
//! and says why. A trial that runs its time, or that the user ends by closing the window
//! normally, removes the mark.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a start (or the switch itself) with animations must survive.
pub const TRIAL: Duration = Duration::from_secs(15);

const MARK: &str = "motion-trial";

/// WinBlast0's data folder (next to the undo ledger).
pub fn data_dir() -> Option<PathBuf> {
    use crate::core::backend::SystemBackend;
    crate::core::backend::RealBackend.default_ledger_path().parent().map(Path::to_path_buf)
}

/// The mark's path in WinBlast0's data folder.
pub fn mark_path(data_dir: &Path) -> PathBuf {
    data_dir.join(MARK)
}

/// Start a trial: animations are about to run.
pub fn begin_trial(data_dir: &Path) {
    if let Err(e) = std::fs::write(mark_path(data_dir), b"1") {
        tracing::warn!("Could not write the motion mark: {e}");
    }
}

/// The trial passed (or the user ended it).
pub fn end_trial(data_dir: &Path) {
    let _ = std::fs::remove_file(mark_path(data_dir));
}

/// Did the last trial fail (mark left behind)?
pub fn last_trial_failed(data_dir: &Path) -> bool {
    mark_path(data_dir).exists()
}

/// What this start does: `(reduced_motion, tell_the_user)`. A failed trial with animations
/// switches reduced motion on; otherwise the saved choice stands.
pub fn decide(saved_reduced_motion: bool, last_trial_failed: bool) -> (bool, bool) {
    if last_trial_failed && !saved_reduced_motion {
        (true, true)
    } else {
        (saved_reduced_motion, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_trial_switches_reduced_motion_on_and_says_so() {
        assert_eq!(decide(false, true), (true, true));
        assert_eq!(decide(false, false), (false, false));
        assert_eq!(decide(true, true), (true, false));
        assert_eq!(decide(true, false), (true, false));
    }

    #[test]
    fn the_mark_lives_in_the_data_folder() {
        let dir = std::env::temp_dir().join(format!("wb-motion-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!last_trial_failed(&dir));
        begin_trial(&dir);
        assert!(last_trial_failed(&dir));
        end_trial(&dir);
        assert!(!last_trial_failed(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
