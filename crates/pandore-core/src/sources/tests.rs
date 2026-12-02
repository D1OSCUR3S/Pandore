use super::*;
use crate::capabilities::{ProvidedSet, StaticTable};
use crate::compatibility::{BadgeState, Local, badges};

const SHA: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn index(addons: &str) -> String {
    format!(r#"{{"index_version": 1, "addons": [{addons}]}}"#)
}

fn wasm_entry(id: &str) -> String {
    format!(
        r#"{{"id": "{id}", "version": "0.1.0", "tier": "wasm", "api": ">=0.1.0, <0.2.0",
            "capabilities": {{"required": [{{"name": "storage.kv"}}], "optional": []}},
            "artifacts": [{{"platform": "any", "url": "https://example.org/a.tar.gz", "sha256": "{SHA}"}}],
            "origin": "https://example.org/repo", "signature": null}}"#
    )
}

fn native_entry(id: &str) -> String {
    format!(
        r#"{{"id": "{id}", "version": "1.2.0", "tier": "native", "api": ">=0.1.0, <0.2.0",
            "artifacts": [{{"platform": "macos-arm64", "url": "https://example.org/n.tar.gz", "sha256": "{SHA}"}}],
            "origin": "https://example.org/repo"}}"#
    )
}

fn key(r: Result<Index, UserMessage>) -> String {
    r.unwrap_err().key
}

#[test]
fn a_valid_index_parses() {
    let i = parse_index(
        index(&format!(
            "{},{}",
            wasm_entry("org.a.one"),
            native_entry("org.a.two")
        ))
        .as_bytes(),
    )
    .unwrap();
    assert_eq!(i.addons.len(), 2);
    let one = &i.addons[0];
    assert_eq!(one.tier, Tier::Wasm);
    assert_eq!(one.required[0].name, "storage.kv");
    assert_eq!(one.artifacts[0].platform, Platform::Any);
    assert_eq!(
        i.addons[1].artifacts[0].platform,
        Platform::Target(Os::Macos, Arch::Arm64)
    );
}

#[test]
fn a_malformed_index_is_rejected_without_panic() {
    for bad in [
        "".to_string(),
        "not json".into(),
        "[]".into(),
        r#"{"addons": []}"#.into(),
        r#"{"index_version": "1", "addons": []}"#.into(),
        index(&wasm_entry("Not An Id")),
        index(&wasm_entry("org.a.one").replace("0.1.0\"", "one\"")),
        index(&wasm_entry("org.a.one").replace(SHA, "abc")),
        index(&wasm_entry("org.a.one").replace(SHA, &SHA.to_uppercase().replace('0', "A"))),
        index(&wasm_entry("org.a.one").replace("https://example.org/a", "http://example.org/a")),
        index(&wasm_entry("org.a.one").replace("\"any\"", "\"macos-arm64\"")),
        index(&native_entry("org.a.two").replace("macos-arm64", "any")),
        index(&native_entry("org.a.two").replace("macos-arm64", "beos-m68k")),
        index(&wasm_entry("org.a.one").replace("\"signature\"", "\"surprise\"")),
        index(&wasm_entry("org.a.one").replace("storage.kv", "Storage KV")),
        index(&wasm_entry("org.a.one").replace("https://example.org/repo", "nope")),
        r#"{"index_version": 1, "addons": [], "extra": true}"#.into(),
    ] {
        let k = key(parse_index(bad.as_bytes()));
        assert_eq!(k, "store.error.index-malformed", "{bad}");
    }
    assert_eq!(
        key(parse_index(&vec![b' '; MAX_INDEX_BYTES + 1])),
        "store.error.too-large"
    );
}

#[test]
fn duplicate_ids_reject_the_index() {
    let text = index(&format!(
        "{},{}",
        wasm_entry("org.a.one"),
        wasm_entry("org.a.one")
    ));
    let err = parse_index(text.as_bytes()).unwrap_err();
    assert_eq!(err.key, "store.error.duplicate-id");
}

#[test]
fn an_unknown_index_major_is_reported_as_such() {
    // Even with fields this host does not know: the version is read first.
    let text = r#"{"index_version": 2, "addons": [{"future": true}]}"#;
    let err = parse_index(text.as_bytes()).unwrap_err();
    assert_eq!(err.key, "store.error.index-version");
    assert_eq!(err.params[0].1, "2");
}

#[test]
fn an_unsupported_platform_has_no_artifact_and_no_binary_badge() {
    let i = parse_index(index(&native_entry("org.a.two")).as_bytes()).unwrap();
    let a = &i.addons[0];
    assert!(a.artifact_for(Os::Macos, Arch::Arm64).is_some());
    assert!(a.artifact_for(Os::Macos, Arch::X86_64).is_none());
    assert!(a.artifact_for(Os::Linux, Arch::X86_64).is_none());

    let local = Local {
        os: Os::Macos,
        arch: Arch::X86_64,
        provided: ProvidedSet::local(crate::manifest::host_api(), &[]),
    };
    let b = badges(
        &a.badge_manifest(),
        &local,
        &StaticTable::builtin(),
        crate::capabilities::Catalog::builtin(),
    );
    assert_eq!(b[&Os::Macos].state, BadgeState::NoBinary);
    assert_eq!(b[&Os::Linux].state, BadgeState::NoBinary);
}

#[test]
fn sha256_matches_the_standard_vector() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn custom_sources_get_a_stable_file_safe_id() {
    let a = Source::custom("https://example.org/index.json");
    assert_eq!(a, Source::custom("https://example.org/index.json"));
    assert!(a.id.starts_with("s-") && a.id.len() == 18);
    assert!(!a.official);
    assert_eq!(SourcesState::default().sources, vec![Source::official()]);
}

// ---- unpacking ----

/// A tar.gz of raw entries: (name, type, mode, body). Names are written into
/// the header as given, so `..` and absolute paths can be tested.
fn raw_tar(entries: &[(&str, tar::EntryType, u32, &[u8])]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut b = tar::Builder::new(gz);
    for (name, kind, mode, body) in entries {
        let mut h = tar::Header::new_old();
        let field = &mut h.as_old_mut().name;
        field[..name.len()].copy_from_slice(name.as_bytes());
        h.set_entry_type(*kind);
        h.set_mode(*mode);
        h.set_size(body.len() as u64);
        if *kind == tar::EntryType::Symlink {
            h.set_link_name("/etc/passwd").unwrap();
        }
        h.set_cksum();
        b.append(&h, *body).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap()
}

#[test]
fn unpack_writes_files_and_keeps_only_the_executable_bit() {
    let dir = crate::test_dir("unpack-ok");
    let bytes = raw_tar(&[
        ("bin/", tar::EntryType::Directory, 0o755, b""),
        ("./manifest.toml", tar::EntryType::Regular, 0o666, b"m"),
        ("bin/addon", tar::EntryType::Regular, 0o4777, b"x"),
    ]);
    unpack(&bytes, &dir).unwrap();
    assert_eq!(std::fs::read(dir.join("manifest.toml")).unwrap(), b"m");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &str| std::fs::metadata(dir.join(p)).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode("manifest.toml"), 0o644);
        assert_eq!(mode("bin/addon"), 0o755, "no setuid, no world write");
    }
}

#[test]
fn unpack_refuses_paths_outside_the_package_links_and_garbage() {
    for (name, entries) in [
        (
            "parent",
            vec![("../evil", tar::EntryType::Regular, 0o644, &b"x"[..])],
        ),
        (
            "nested-parent",
            vec![("a/../../evil", tar::EntryType::Regular, 0o644, &b"x"[..])],
        ),
        (
            "absolute",
            vec![("/tmp/evil", tar::EntryType::Regular, 0o644, &b"x"[..])],
        ),
        (
            "symlink",
            vec![("link", tar::EntryType::Symlink, 0o777, &b""[..])],
        ),
        (
            "duplicate",
            vec![
                ("a", tar::EntryType::Regular, 0o644, &b"x"[..]),
                ("a", tar::EntryType::Regular, 0o644, &b"y"[..]),
            ],
        ),
    ] {
        let root = crate::test_dir(&format!("unpack-{name}"));
        let dest = root.join("pkg");
        std::fs::create_dir_all(&dest).unwrap();
        let err = unpack(&raw_tar(&entries), &dest).unwrap_err();
        assert_eq!(err.key, "store.error.bad-archive", "{name}");
        assert!(!root.join("evil").exists(), "{name}");
    }
    let dest = crate::test_dir("unpack-garbage");
    assert_eq!(
        unpack(b"not gzip", &dest).unwrap_err().key,
        "store.error.bad-archive"
    );
}

#[test]
fn the_downloaded_manifest_must_match_the_entry() {
    let i = parse_index(index(&wasm_entry("org.a.one")).as_bytes()).unwrap();
    let a = &i.addons[0];
    let mut m = a.badge_manifest();
    assert!(a.matches(&m));
    m.optional.push(CapabilityEntry {
        name: "clipboard.write".into(),
        scope: None,
        reason: None,
    });
    assert!(!a.matches(&m), "a capability the store did not show");
    let mut m = a.badge_manifest();
    m.version = Version::new(0, 2, 0);
    assert!(!a.matches(&m));
}

#[test]
fn the_example_in_the_spec_is_a_valid_index() {
    let doc = include_str!("../../../../docs/specs/SOURCES.md");
    let start = doc.find("```json\n").unwrap() + "```json\n".len();
    let end = start + doc[start..].find("```").unwrap();
    let i = parse_index(&doc.as_bytes()[start..end]).unwrap();
    assert_eq!(i.addons[0].id, "org.pandore.weather");
}

#[test]
fn sources_are_typed_and_shown_as_owner_slash_repo() {
    let raw = "https://raw.githubusercontent.com/D1OSCUR3S/Pandore-Marketplace/HEAD/index.json";
    for typed in [
        "D1OSCUR3S/Pandore-Marketplace",
        "  D1OSCUR3S/Pandore-Marketplace ",
        "https://github.com/D1OSCUR3S/Pandore-Marketplace",
        "https://github.com/D1OSCUR3S/Pandore-Marketplace/",
        "https://github.com/D1OSCUR3S/Pandore-Marketplace.git",
    ] {
        assert_eq!(source_url(typed).as_deref(), Some(raw), "{typed}");
    }
    assert_eq!(OFFICIAL_SOURCE_URL, raw);
    assert_eq!(source_name(raw), "D1OSCUR3S/Pandore-Marketplace");
    assert_eq!(
        source_name("https://raw.githubusercontent.com/a/b/main/index.json"),
        "a/b"
    );
    // Any other host stays a full URL, shown without the scheme.
    let other = "https://example.org/pandore/index.json";
    assert_eq!(source_url(other).as_deref(), Some(other));
    assert_eq!(source_name(other), "example.org/pandore/index.json");
    for bad in [
        "",
        "owner",
        "a/b/c",
        "../x",
        "a/..",
        "http://example.org/i.json",
        "own er/repo",
    ] {
        assert_eq!(source_url(bad), None, "{bad}");
    }
}

#[test]
fn name_description_and_icon_are_read_and_checked() {
    let with = |extra: &str| {
        let e = native_entry("org.a.one");
        index(&e.replacen('{', &format!("{{{extra},"), 1))
    };
    let i = parse_index(
        with(r#""name": {"en": "One", "fr": "Un"}, "description": {"en": "Does one thing."}, "icon": "<svg/>""#)
            .as_bytes(),
    )
    .unwrap();
    let a = &i.addons[0];
    assert_eq!(a.icon.as_deref(), Some("<svg/>"));
    let chain = |l: &str| vec![l.to_string()];
    assert_eq!(localized(&a.name, &chain("fr")), Some("Un"));
    assert_eq!(localized(&a.name, &chain("de")), Some("One"));
    assert_eq!(
        localized(&a.description, &chain("fr")),
        Some("Does one thing.")
    );
    assert_eq!(localized(&BTreeMap::new(), &chain("fr")), None);

    for bad in [
        r#""name": {"en": "  "}"#,
        r#""name": {"": "One"}"#,
        r#""icon": "not an icon""#,
    ] {
        assert_eq!(
            key(parse_index(with(bad).as_bytes())),
            "store.error.index-malformed",
            "{bad}"
        );
    }
    let long = format!(r#""description": {{"en": "{}"}}"#, "x".repeat(1001));
    assert_eq!(
        key(parse_index(with(&long).as_bytes())),
        "store.error.index-malformed"
    );
}
