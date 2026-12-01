//! Addon states and the only place transitions are decided
//! (`TABLE` below, docs/ARCHITECTURE.md). Pure: side effects are the caller's.

use std::fmt;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AddonState {
    Discovered,
    Validated,
    Rejected,
    AwaitingConfirmation,
    Starting,
    Running,
    Disabled,
    Failed,
    Quarantined,
}

impl AddonState {
    pub const ALL: [AddonState; 9] = [
        AddonState::Discovered,
        AddonState::Validated,
        AddonState::Rejected,
        AddonState::AwaitingConfirmation,
        AddonState::Starting,
        AddonState::Running,
        AddonState::Disabled,
        AddonState::Failed,
        AddonState::Quarantined,
    ];

    /// Host string key shown to the user.
    pub fn key(self) -> &'static str {
        match self {
            AddonState::Discovered => "addon.state.discovered",
            AddonState::Validated => "addon.state.validated",
            AddonState::Rejected => "addon.state.rejected",
            AddonState::AwaitingConfirmation => "addon.state.awaiting-confirmation",
            AddonState::Starting => "addon.state.starting",
            AddonState::Running => "addon.state.enabled",
            AddonState::Disabled => "addon.state.disabled",
            AddonState::Failed => "addon.state.failed",
            AddonState::Quarantined => "addon.state.quarantined",
        }
    }

    pub fn is_live(self) -> bool {
        matches!(self, AddonState::Starting | AddonState::Running)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    ManifestValid,
    ManifestInvalid,
    /// An import, or the first enable of a bundled addon (answered by the
    /// core itself, with no window).
    RequestConfirmation,
    /// The user confirmed. `start` is false when the addon cannot be started in
    /// this build (native addons, Q13): it is installed disabled.
    Confirm {
        start: bool,
    },
    /// The user cancelled. A bundled addon goes back to validated; an import is
    /// dropped.
    Cancel {
        bundled: bool,
    },
    Started,
    Disable,
    Enable,
    /// Enable from quarantine, after the user saw the warning.
    EnableAfterWarning,
    Failure,
    ThresholdReached,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Refused {
    pub from: AddonState,
    pub event: Event,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "event {:?} is not allowed in state {:?}",
            self.event, self.from
        )
    }
}

/// The next state, or `None` when the addon is dropped (a cancelled import).
pub fn next(from: AddonState, event: Event) -> Result<Option<AddonState>, Refused> {
    use AddonState::*;
    use Event::*;
    let to = match (from, event) {
        (Discovered, ManifestValid) => Validated,
        (Discovered, ManifestInvalid) => Rejected,
        (Validated, RequestConfirmation) => AwaitingConfirmation,
        // A native binary that changed since it was confirmed (N7).
        (Starting, RequestConfirmation) => AwaitingConfirmation,
        // An installed addon whose new confirmation was cancelled.
        (AwaitingConfirmation, Disable) => Disabled,
        (AwaitingConfirmation, Confirm { start: true }) => Starting,
        (AwaitingConfirmation, Confirm { start: false }) => Disabled,
        (AwaitingConfirmation, Cancel { bundled: true }) => Validated,
        (AwaitingConfirmation, Cancel { bundled: false }) => return Ok(None),
        (Starting, Started) => Running,
        (Starting | Running | Failed, Disable) => Disabled,
        (Starting | Running, Failure) => Failed,
        (Disabled | Failed, Enable) => Starting,
        (Failed, ThresholdReached) => Quarantined,
        (Quarantined, EnableAfterWarning) => Starting,
        _ => return Err(Refused { from, event }),
    };
    Ok(Some(to))
}

#[cfg(test)]
mod tests {
    use super::*;
    use AddonState::*;
    use Event::*;

    const EVENTS: [Event; 13] = [
        ManifestValid,
        ManifestInvalid,
        RequestConfirmation,
        Confirm { start: true },
        Confirm { start: false },
        Cancel { bundled: true },
        Cancel { bundled: false },
        Started,
        Disable,
        Enable,
        EnableAfterWarning,
        Failure,
        ThresholdReached,
    ];

    /// The state table. Every pair not listed must
    /// be refused.
    const TABLE: &[(AddonState, Event, Option<AddonState>)] = &[
        (Discovered, ManifestValid, Some(Validated)),
        (Discovered, ManifestInvalid, Some(Rejected)),
        (Validated, RequestConfirmation, Some(AwaitingConfirmation)),
        (Starting, RequestConfirmation, Some(AwaitingConfirmation)),
        (AwaitingConfirmation, Disable, Some(Disabled)),
        (
            AwaitingConfirmation,
            Confirm { start: true },
            Some(Starting),
        ),
        (
            AwaitingConfirmation,
            Confirm { start: false },
            Some(Disabled),
        ),
        (
            AwaitingConfirmation,
            Cancel { bundled: true },
            Some(Validated),
        ),
        (AwaitingConfirmation, Cancel { bundled: false }, None),
        (Starting, Started, Some(Running)),
        (Starting, Disable, Some(Disabled)),
        (Running, Disable, Some(Disabled)),
        (Failed, Disable, Some(Disabled)),
        (Starting, Failure, Some(Failed)),
        (Running, Failure, Some(Failed)),
        (Disabled, Enable, Some(Starting)),
        (Failed, Enable, Some(Starting)),
        (Failed, ThresholdReached, Some(Quarantined)),
        (Quarantined, EnableAfterWarning, Some(Starting)),
    ];

    #[test]
    fn every_state_and_event_pair_matches_the_table() {
        let mut allowed = 0;
        for from in AddonState::ALL {
            for event in EVENTS {
                let expected = TABLE
                    .iter()
                    .find(|(f, e, _)| *f == from && *e == event)
                    .map(|(_, _, to)| *to);
                match (next(from, event), expected) {
                    (Ok(to), Some(want)) => {
                        assert_eq!(to, want, "{from:?} + {event:?}");
                        allowed += 1;
                    }
                    (Err(r), None) => assert_eq!(r, Refused { from, event }),
                    (got, want) => panic!("{from:?} + {event:?}: got {got:?}, table says {want:?}"),
                }
            }
        }
        assert_eq!(allowed, TABLE.len());
    }

    #[test]
    fn quarantine_is_left_only_through_the_warning() {
        assert!(next(Quarantined, Enable).is_err());
        assert!(
            next(Quarantined, Disable).is_err(),
            "disable then enable would skip the warning"
        );
        assert_eq!(next(Quarantined, EnableAfterWarning), Ok(Some(Starting)));
    }

    #[test]
    fn no_state_can_skip_confirmation_to_run() {
        for from in [Discovered, Validated, Rejected] {
            for event in [Enable, Started, Confirm { start: true }, EnableAfterWarning] {
                assert!(next(from, event).is_err(), "{from:?} + {event:?}");
            }
        }
    }
}
