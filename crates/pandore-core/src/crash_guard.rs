//! Crash guard, docs/specs/MANIFEST.md section 7: markers around phases that
//! can take the app down, failure counting, quarantine.
//!
//! No automatic restart (Q8): a failed addon stays failed until the next launch
//! or until the user enables it again.

use crate::storage::{CoreState, StorageError, Store};

/// N failures within a window quarantine the addon. Host settings; the default
/// is 3 failures in 10 minutes (Q7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuarantinePolicy {
    pub failures: usize,
    pub window_secs: u64,
}

impl Default for QuarantinePolicy {
    fn default() -> Self {
        Self {
            failures: 3,
            window_secs: 600,
        }
    }
}

/// Adds a failure at `now`, forgets the ones outside the window, and says
/// whether the threshold is reached.
pub fn record_failure(history: &mut Vec<u64>, now: u64, policy: QuarantinePolicy) -> bool {
    history.push(now);
    history.retain(|t| now.saturating_sub(*t) < policy.window_secs);
    history.len() >= policy.failures.max(1)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchFailure {
    pub id: String,
    pub quarantined: bool,
}

/// At launch: each marker left means that addon was in a risky phase when the
/// app died. Counts one failure, quarantines if the threshold is reached, and
/// clears the marker. The caller does not load these addons in this launch.
/// Markers of addons that are not installed are cleared and ignored.
pub fn check_markers_at_launch(
    store: &Store,
    state: &mut CoreState,
    now: u64,
    policy: QuarantinePolicy,
) -> Result<Vec<LaunchFailure>, StorageError> {
    let mut out = Vec::new();
    for id in store.markers()? {
        if let Some(addon) = state.addons.get_mut(&id) {
            let quarantined = record_failure(&mut addon.failures, now, policy);
            addon.quarantined |= quarantined;
            out.push(LaunchFailure {
                id: id.clone(),
                quarantined,
            });
        }
        store.clear_marker(&id)?;
    }
    if !out.is_empty() {
        store.save_state(state)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::InstalledAddon;

    const P: QuarantinePolicy = QuarantinePolicy {
        failures: 3,
        window_secs: 600,
    };

    #[test]
    fn default_is_three_in_ten_minutes() {
        assert_eq!(QuarantinePolicy::default(), P);
    }

    #[test]
    fn threshold_within_the_window() {
        let mut h = Vec::new();
        assert!(!record_failure(&mut h, 1000, P));
        assert!(!record_failure(&mut h, 1100, P));
        assert!(record_failure(&mut h, 1599, P));
    }

    #[test]
    fn failures_outside_the_window_do_not_count() {
        let mut h = Vec::new();
        record_failure(&mut h, 0, P);
        record_failure(&mut h, 100, P);
        assert!(
            !record_failure(&mut h, 650, P),
            "the failure at 0 is out of the window"
        );
        assert_eq!(h, [100, 650]);
    }

    #[test]
    fn marker_left_at_launch_counts_and_is_cleared() {
        let store = Store::open(crate::test_dir("guard")).unwrap();
        let mut state = CoreState::default();
        state.addons.insert(
            "org.example.a".into(),
            InstalledAddon {
                enabled: true,
                failures: vec![950, 990],
                ..Default::default()
            },
        );
        state.addons.insert(
            "org.example.b".into(),
            InstalledAddon {
                enabled: true,
                ..Default::default()
            },
        );
        store.set_marker("org.example.a").unwrap();
        store.set_marker("org.example.b").unwrap();
        store.set_marker("org.example.gone").unwrap();

        let out = check_markers_at_launch(&store, &mut state, 1000, P).unwrap();
        assert_eq!(
            out,
            [
                LaunchFailure {
                    id: "org.example.a".into(),
                    quarantined: true
                },
                LaunchFailure {
                    id: "org.example.b".into(),
                    quarantined: false
                },
            ]
        );
        assert!(store.markers().unwrap().is_empty());
        let saved = store.load_state().unwrap().value;
        assert!(saved.addons["org.example.a"].quarantined);
        assert_eq!(saved.addons["org.example.b"].failures, [1000]);
    }
}
