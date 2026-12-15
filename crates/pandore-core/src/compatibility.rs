//! Compatibility badge per OS, docs/specs/MANIFEST.md section 4: six ordered
//! rows, first match wins. The badge describes the platform, never the grants.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::UserMessage;
use crate::capabilities::{Arch, Catalog, Os, ProvidedSet, StaticTable};
use crate::manifest::{Manifest, Tier};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BadgeState {
    Works,
    Partial,
    DoesNotWork,
    NoBinary,
    Unknown,
}

impl BadgeState {
    pub fn key(self) -> &'static str {
        match self {
            BadgeState::Works => "badge.state.works",
            BadgeState::Partial => "badge.state.partial",
            BadgeState::DoesNotWork => "badge.state.does-not-work",
            BadgeState::NoBinary => "badge.state.no-binary",
            BadgeState::Unknown => "badge.state.unknown",
        }
    }

    /// Whether the addon can run with this badge on the local machine.
    pub fn can_run(self) -> bool {
        matches!(self, BadgeState::Works | BadgeState::Partial)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Badge {
    pub state: BadgeState,
    /// Reasons, shown on demand.
    pub reasons: Vec<UserMessage>,
}

/// The local machine: its OS, architecture and runtime provided set.
#[derive(Clone, Debug)]
pub struct Local {
    pub os: Os,
    pub arch: Arch,
    pub provided: ProvidedSet,
}

/// One badge per OS. The local OS uses the runtime set, the others the static
/// table.
pub fn badges(
    manifest: &Manifest,
    local: &Local,
    table: &StaticTable,
    catalog: &Catalog,
) -> BTreeMap<Os, Badge> {
    Os::ALL
        .into_iter()
        .map(|os| {
            let (provided, arch) = if os == local.os {
                (Some(&local.provided), Some(local.arch))
            } else {
                (table.by_os.get(&os), None)
            };
            (os, badge(manifest, os, arch, provided, catalog))
        })
        .collect()
}

/// A capability a native addon takes from the OS itself (provider `os`) is
/// there wherever the addon ships a binary; the host provides nothing.
pub fn from_os(manifest: &Manifest, name: &str, catalog: &Catalog) -> bool {
    manifest.tier == Tier::Native
        && catalog
            .get(name)
            .is_some_and(|c| c.provider == crate::capabilities::Provider::Os)
}

/// The badge for one OS. `arch` is given only for the local machine.
pub fn badge(
    manifest: &Manifest,
    os: Os,
    arch: Option<Arch>,
    provided: Option<&ProvidedSet>,
    catalog: &Catalog,
) -> Badge {
    let one = |state, reason: UserMessage| Badge {
        state,
        reasons: vec![reason],
    };
    // Row 1: native and no binary for this OS (or, locally, this architecture).
    if manifest.tier == Tier::Native {
        let for_os = manifest.binaries.iter().any(|b| b.os == os);
        if !for_os {
            return one(
                BadgeState::NoBinary,
                UserMessage::new("badge.reason.no-binary").with("os", os.name_key()),
            );
        }
        if let Some(arch) = arch
            && !manifest
                .binaries
                .iter()
                .any(|b| b.os == os && b.arch == arch)
        {
            return one(
                BadgeState::NoBinary,
                UserMessage::new("badge.reason.no-binary-for-arch")
                    .with("os", os.name_key())
                    .with("arch", arch.as_str()),
            );
        }
    }
    // A binary for another contract cannot run on any OS.
    if manifest.tier == Tier::Native
        && let Some(b) = manifest
            .binaries
            .iter()
            .find(|b| b.os == os && b.entry != crate::binary::NATIVE_ENTRY)
    {
        return one(
            BadgeState::DoesNotWork,
            UserMessage::new("badge.reason.unknown-entry").with("entry", b.entry.clone()),
        );
    }
    // Row 2: provided set unknown.
    let Some(provided) = provided else {
        return one(
            BadgeState::Unknown,
            UserMessage::new("badge.reason.unknown-platform").with("os", os.name_key()),
        );
    };
    // Row 3: host API.
    if !manifest.api_satisfied_by(&provided.api) {
        return one(
            BadgeState::DoesNotWork,
            UserMessage::new("badge.reason.api-mismatch")
                .with("api", manifest.api.to_string())
                .with("host", provided.api.to_string()),
        );
    }
    // Row 4: a required capability missing. Unknown to this release is told apart.
    let missing_required: Vec<&str> = manifest
        .required
        .iter()
        .map(|e| e.name.as_str())
        .filter(|n| !provided.provides(n) && !from_os(manifest, n, catalog))
        .collect();
    if !missing_required.is_empty() {
        let (unknown, known): (Vec<&str>, Vec<&str>) = missing_required
            .iter()
            .partition(|n| catalog.get(n).is_none());
        let mut reasons = Vec::new();
        if !known.is_empty() {
            reasons.push(
                UserMessage::new("badge.reason.missing-required")
                    .with("capabilities", known.join(", ")),
            );
        }
        if !unknown.is_empty() {
            reasons.push(
                UserMessage::new("badge.reason.needs-newer-pandore")
                    .with("capabilities", unknown.join(", ")),
            );
        }
        return Badge {
            state: BadgeState::DoesNotWork,
            reasons,
        };
    }
    // Row 5: an optional capability missing.
    let missing_optional: Vec<&str> = manifest
        .optional
        .iter()
        .map(|e| e.name.as_str())
        .filter(|n| !provided.provides(n) && !from_os(manifest, n, catalog))
        .collect();
    if !missing_optional.is_empty() {
        return one(
            BadgeState::Partial,
            UserMessage::new("badge.reason.missing-optional")
                .with("capabilities", missing_optional.join(", ")),
        );
    }
    // Row 6.
    Badge {
        state: BadgeState::Works,
        reasons: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capabilities::CapabilityEntry;
    use crate::manifest::{NativeBinary, host_api};
    use semver::{Version, VersionReq};

    fn manifest(
        tier: Tier,
        required: &[&str],
        optional: &[&str],
        binaries: &[(Os, Arch)],
    ) -> Manifest {
        let entries = |names: &[&str]| {
            names
                .iter()
                .map(|n| CapabilityEntry {
                    name: n.to_string(),
                    scope: None,
                    reason: None,
                })
                .collect()
        };
        Manifest {
            manifest_version: 1,
            id: "org.example.test".into(),
            version: Version::new(0, 1, 0),
            name: "addon.name".into(),
            description: "addon.description".into(),
            authors: vec![],
            license: None,
            homepage: None,
            tier,
            api: VersionReq::parse(">=0.1.0, <0.2.0").unwrap(),
            required: entries(required),
            optional: entries(optional),
            entry_module: (tier == Tier::Wasm).then(|| "a.wasm".into()),
            settings: Vec::new(),
            wings: Vec::new(),
            binaries: binaries
                .iter()
                .map(|(os, arch)| NativeBinary {
                    os: *os,
                    arch: *arch,
                    path: "bin/a".into(),
                    entry: crate::binary::NATIVE_ENTRY.into(),
                })
                .collect(),
            default_locale: "en".into(),
            resources: "locales".into(),
            icon: "icon.svg".into(),
        }
    }

    fn set(names: &[&str]) -> ProvidedSet {
        ProvidedSet {
            api: host_api(),
            capabilities: names.iter().map(|c| c.to_string()).collect(),
        }
    }

    /// The hypothetical P(os) of spec section 4, "Worked examples".
    fn spec_table() -> BTreeMap<Os, ProvidedSet> {
        let all = [
            "storage.kv",
            "storage.secret",
            "net.http",
            "ui.text-input",
            "clipboard.write",
            "system.metrics",
            "power.battery",
            "process.pty",
            "media.now-playing",
            "media.control",
        ];
        let without = |missing: &[&str]| ProvidedSet {
            api: host_api(),
            capabilities: all
                .iter()
                .filter(|c| !missing.contains(c))
                .map(|c| c.to_string())
                .collect(),
        };
        BTreeMap::from([
            (Os::Macos, without(&["media.now-playing", "media.control"])),
            (Os::Linux, without(&["storage.secret", "clipboard.write"])),
            (Os::Windows, without(&[])),
        ])
    }

    fn states(m: &Manifest) -> [BadgeState; 3] {
        let table = spec_table();
        Os::ALL.map(|os| badge(m, os, None, table.get(&os), Catalog::builtin()).state)
    }

    use BadgeState::*;

    #[test]
    fn spec_worked_examples() {
        let rows: [(&str, Manifest, [BadgeState; 3]); 5] = [
            (
                "notes",
                manifest(
                    Tier::Wasm,
                    &["storage.kv", "ui.text-input"],
                    &["clipboard.write"],
                    &[],
                ),
                [Works, Partial, Works],
            ),
            (
                "ai chat",
                manifest(
                    Tier::Wasm,
                    &["net.http", "ui.text-input", "storage.kv", "storage.secret"],
                    &["clipboard.write"],
                    &[],
                ),
                [Works, DoesNotWork, Works],
            ),
            (
                "music",
                manifest(
                    Tier::Wasm,
                    &["media.now-playing", "storage.kv"],
                    &["media.control"],
                    &[],
                ),
                [DoesNotWork, Works, Works],
            ),
            (
                "terminal",
                manifest(
                    Tier::Native,
                    &["process.pty", "ui.text-input", "storage.kv"],
                    &["clipboard.write"],
                    &[(Os::Macos, Arch::Arm64)],
                ),
                [Works, NoBinary, NoBinary],
            ),
            (
                "metrics",
                manifest(Tier::Wasm, &["system.metrics", "storage.kv"], &[], &[]),
                [Works, Works, Works],
            ),
        ];
        for (name, m, expected) in rows {
            assert_eq!(states(&m), expected, "{name} (macOS, Linux, Windows)");
        }
    }

    #[test]
    fn reasons_name_the_missing_capabilities() {
        let table = spec_table();
        let m = manifest(Tier::Wasm, &["storage.kv", "storage.secret"], &[], &[]);
        let b = badge(
            &m,
            Os::Linux,
            None,
            table.get(&Os::Linux),
            Catalog::builtin(),
        );
        assert_eq!(
            b.reasons,
            [UserMessage::new("badge.reason.missing-required")
                .with("capabilities", "storage.secret")]
        );
        let m = manifest(Tier::Wasm, &[], &["clipboard.write"], &[]);
        let b = badge(
            &m,
            Os::Linux,
            None,
            table.get(&Os::Linux),
            Catalog::builtin(),
        );
        assert_eq!(b.reasons[0].key, "badge.reason.missing-optional");
    }

    #[test]
    fn reasons_name_the_os_by_host_key() {
        let cat = Catalog::builtin();
        let native = manifest(Tier::Native, &[], &[], &[(Os::Macos, Arch::Arm64)]);
        let b = badge(&native, Os::Windows, None, None, cat);
        assert_eq!(b.reasons[0].param("os"), Some("shell.os.windows"));
        let b = badge(&native, Os::Macos, Some(Arch::X86_64), None, cat);
        assert_eq!(b.reasons[0].key, "badge.reason.no-binary-for-arch");
        assert_eq!(b.reasons[0].param("os"), Some("shell.os.macos"));
        assert_eq!(b.reasons[0].param("arch"), Some("x86_64"));
        let wasm = manifest(Tier::Wasm, &["storage.kv"], &[], &[]);
        let b = badge(&wasm, Os::Linux, None, None, cat);
        assert_eq!(b.reasons[0].param("os"), Some("shell.os.linux"));
    }

    #[test]
    fn row_order() {
        let table = spec_table();
        let cat = Catalog::builtin();
        // Row 1 before row 2: no binary wins over unknown.
        let native = manifest(Tier::Native, &[], &[], &[(Os::Macos, Arch::Arm64)]);
        assert_eq!(badge(&native, Os::Linux, None, None, cat).state, NoBinary);
        // Row 2: unknown platform.
        let wasm = manifest(Tier::Wasm, &["storage.kv"], &[], &[]);
        assert_eq!(badge(&wasm, Os::Linux, None, None, cat).state, Unknown);
        // Row 3 before row 4: API mismatch even when capabilities are missing.
        let mut old = manifest(Tier::Wasm, &["media.control"], &[], &[]);
        old.api = VersionReq::parse(">=0.0.1, <0.0.2").unwrap();
        let b = badge(&old, Os::Macos, None, table.get(&Os::Macos), cat);
        assert_eq!(
            (b.state, b.reasons[0].key.as_str()),
            (DoesNotWork, "badge.reason.api-mismatch")
        );
        // Row 4 before row 5.
        let both = manifest(Tier::Wasm, &["media.control"], &["media.now-playing"], &[]);
        assert_eq!(
            badge(&both, Os::Macos, None, table.get(&Os::Macos), cat).state,
            DoesNotWork
        );
    }

    #[test]
    fn unknown_required_capability_needs_a_newer_pandore() {
        let table = spec_table();
        let m = manifest(Tier::Wasm, &["future.thing", "storage.secret"], &[], &[]);
        let b = badge(
            &m,
            Os::Linux,
            None,
            table.get(&Os::Linux),
            Catalog::builtin(),
        );
        assert_eq!(b.state, DoesNotWork);
        let keys: Vec<&str> = b.reasons.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "badge.reason.missing-required",
                "badge.reason.needs-newer-pandore"
            ]
        );
        assert_eq!(b.reasons[1].param("capabilities"), Some("future.thing"));
    }

    #[test]
    fn local_architecture_is_checked() {
        let table = spec_table();
        let m = manifest(
            Tier::Native,
            &["storage.kv"],
            &[],
            &[(Os::Macos, Arch::Arm64)],
        );
        let cat = Catalog::builtin();
        let mac = table.get(&Os::Macos);
        assert_eq!(
            badge(&m, Os::Macos, Some(Arch::X86_64), mac, cat).state,
            NoBinary
        );
        assert_eq!(
            badge(&m, Os::Macos, Some(Arch::Arm64), mac, cat).state,
            Works
        );
        // Not local: the architecture is not known, so the OS alone counts.
        assert_eq!(badge(&m, Os::Macos, None, mac, cat).state, Works);
    }

    #[test]
    fn badges_use_runtime_set_locally_and_table_elsewhere() {
        let local = Local {
            os: Os::Macos,
            arch: Arch::Arm64,
            provided: ProvidedSet::local(host_api(), &[]),
        };
        let m = manifest(Tier::Wasm, &["storage.kv"], &[], &[]);
        let all = badges(&m, &local, &StaticTable::builtin(), Catalog::builtin());
        // Today the static table is empty, so only the local OS is known.
        assert_eq!(all[&Os::Macos].state, Works);
        assert_eq!(all[&Os::Linux].state, Unknown);
        assert_eq!(all[&Os::Windows].state, Unknown);
    }

    #[test]
    fn a_binary_for_an_unknown_contract_does_not_work() {
        let cat = Catalog::builtin();
        let mut m = manifest(Tier::Native, &[], &[], &[(Os::Macos, Arch::Arm64)]);
        m.binaries[0].entry = "something-else".into();
        let p = set(&[]);
        let b = badge(&m, Os::Macos, Some(Arch::Arm64), Some(&p), cat);
        assert_eq!(b.state, DoesNotWork);
        assert_eq!(b.reasons[0].key, "badge.reason.unknown-entry");
    }

    #[test]
    fn capabilities_from_the_os_count_for_native_addons_only() {
        let cat = Catalog::builtin();
        let p = set(&[]);
        let native = manifest(
            Tier::Native,
            &["process.pty"],
            &["media.control"],
            &[(Os::Macos, Arch::Arm64)],
        );
        assert_eq!(
            badge(&native, Os::Macos, Some(Arch::Arm64), Some(&p), cat).state,
            Works
        );
        let wasm = manifest(Tier::Wasm, &["process.pty"], &[], &[]);
        assert_eq!(
            badge(&wasm, Os::Macos, None, Some(&p), cat).state,
            DoesNotWork
        );
    }
}
