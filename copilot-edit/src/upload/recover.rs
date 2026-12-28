// SPDX-License-Identifier: GPL-3.0-only
//! How many times an upload connects again after losing its link.

use super::Error;

/// Connections an upload may open after its first, across lost links and
/// refused dials alike. A dial takes about five seconds, so this covers the
/// minute the car keeps a push it was cut off from.
const AGAIN: u32 = 8;

/// What is left of an upload's allowance, and what to tell the user about it.
pub(super) struct Recovery {
    left: u32,
    note: Option<String>,
}

impl Default for Recovery {
    fn default() -> Self {
        Self {
            left: AGAIN,
            note: None,
        }
    }
}

impl Recovery {
    /// Whether to connect again after a push failed with `error` at
    /// `percent`. A refusal from the car is an answer, not a lost link.
    pub fn after_push(&mut self, error: &Error, percent: u8) -> bool {
        if !error.lost_link() || self.left == 0 {
            return false;
        }
        self.left -= 1;
        self.note = Some(format!(
            "The connection was lost at {percent}%. Reconnecting to carry on from there."
        ));
        true
    }

    /// Whether to dial again after a connection could not be opened, which
    /// is only worth doing on the way back to a push already begun.
    pub fn after_dial(&mut self) -> bool {
        if self.note.is_none() || self.left == 0 {
            return false;
        }
        self.left -= 1;
        true
    }

    /// What to show while an interrupted upload is being picked up.
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_link_is_reconnected_and_a_refusal_is_not() {
        let mut recovery = Recovery::default();
        assert!(!recovery.after_push(&Error::Refused(0x05), 40));
        assert!(recovery.note().is_none());
        assert!(recovery.after_push(&Error::Silent, 40));
        assert!(recovery.note().is_some_and(|n| n.contains("40%")));
    }

    #[test]
    fn a_first_connection_that_fails_is_not_dialled_again() {
        // Nothing has been sent, so the user is better served by the reason.
        assert!(!Recovery::default().after_dial());
    }

    #[test]
    fn the_allowance_runs_out() {
        let mut recovery = Recovery::default();
        let mut goes = 0;
        while recovery.after_push(&Error::Link("gone".into()), 10) || recovery.after_dial() {
            goes += 1;
            assert!(goes <= AGAIN, "an upload reconnected without end");
        }
        assert_eq!(goes, AGAIN);
    }
}
