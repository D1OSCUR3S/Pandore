use super::*;

const NOTES: &str = r#"
manifest_version = 1
id = "org.example.notes"
version = "0.1.0"
name = "addon.name"
icon = "icon.svg"
description = "addon.description"
license = "MIT"
tier = "wasm"
api = ">=0.1.0, <0.2.0"

[capabilities]
required = [{ name = "storage.kv" }, { name = "ui.text-input" }]
optional = [{ name = "clipboard.write", reason = "reason.copy-note" }]

[entry]
module = "notes.wasm"

[localization]
default_locale = "en"
resources = "locales"
"#;

const TERMINAL: &str = r#"
manifest_version = 1
id = "org.example.terminal"
version = "0.1.0"
name = "addon.name"
icon = "icon.svg"
description = "addon.description"
tier = "native"
api = ">=0.1.0, <0.2.0"

[capabilities]
required = [{ name = "process.pty" }, { name = "ui.text-input" }, { name = "storage.kv" }]
optional = [{ name = "clipboard.write" }]

[[binaries]]
os = "macos"
arch = "arm64"
path = "bin/terminal-macos-arm64"
entry = "pandore_main"

[localization]
default_locale = "en"
resources = "locales"
"#;

const STRINGS: &str = "\"addon.name\" = \"Notes\"\n\"addon.description\" = \"Plain notes\"\n\"reason.copy-note\" = \"Copy a note\"\n";

/// A package directory holding `manifest`, the locale file and the referenced files.
fn package(manifest: &str) -> PathBuf {
    let dir = crate::test_dir("manifest");
    std::fs::create_dir_all(dir.join("locales")).unwrap();
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("locales/en.toml"), STRINGS).unwrap();
    std::fs::write(dir.join("notes.wasm"), b"\0asm").unwrap();
    std::fs::write(
        dir.join("icon.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    )
    .unwrap();
    std::fs::write(dir.join("bin/terminal-macos-arm64"), b"").unwrap();
    std::fs::write(dir.join(MANIFEST_FILE), manifest).unwrap();
    dir
}

fn check(manifest: &str) -> Result<Validated, Vec<ManifestIssue>> {
    load(&package(manifest), Catalog::builtin())
}

fn keys(issues: &[ManifestIssue]) -> Vec<(String, String)> {
    issues
        .iter()
        .map(|i| (i.field.clone(), i.message.key.clone()))
        .collect()
}

#[test]
fn reference_manifests_are_valid() {
    let notes = check(NOTES).unwrap();
    assert_eq!(notes.manifest.id, "org.example.notes");
    assert_eq!(notes.manifest.tier, Tier::Wasm);
    assert_eq!(notes.manifest.required.len(), 2);
    assert_eq!(
        notes.manifest.optional[0].reason.as_deref(),
        Some("reason.copy-note")
    );
    assert!(notes.manifest.api_satisfied_by(&host_api()));
    assert!(notes.warnings.is_empty());

    let terminal = check(TERMINAL).unwrap();
    assert_eq!(terminal.manifest.binaries[0].os, Os::Macos);
    assert_eq!(terminal.manifest.binaries[0].arch, Arch::Arm64);
}

/// One row per rule of spec section 2: (case, from, to, field, key).
/// Each row edits the valid NOTES (or TERMINAL) manifest and expects one issue.
#[test]
fn each_rule_rejects_its_invalid_case() {
    type Row = (
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
    );
    let rows: &[Row] = &[
        (
            "missing icon",
            NOTES,
            "icon = \"icon.svg\"\n",
            "",
            "icon",
            "manifest.error.missing-field",
        ),
        (
            "icon not svg",
            NOTES,
            "\"icon.svg\"",
            "\"notes.wasm\"",
            "icon",
            "manifest.error.invalid-icon",
        ),
        (
            "icon not found",
            NOTES,
            "\"icon.svg\"",
            "\"missing.svg\"",
            "icon",
            "manifest.error.path-not-found",
        ),
        (
            "missing id",
            NOTES,
            "id = \"org.example.notes\"\n",
            "",
            "id",
            "manifest.error.missing-field",
        ),
        (
            "id one segment",
            NOTES,
            "\"org.example.notes\"",
            "\"notes\"",
            "id",
            "manifest.error.invalid-id",
        ),
        (
            "id uppercase",
            NOTES,
            "\"org.example.notes\"",
            "\"org.Example.notes\"",
            "id",
            "manifest.error.invalid-id",
        ),
        (
            "id empty segment",
            NOTES,
            "\"org.example.notes\"",
            "\"org..notes\"",
            "id",
            "manifest.error.invalid-id",
        ),
        (
            "id wrong type",
            NOTES,
            "\"org.example.notes\"",
            "3",
            "id",
            "manifest.error.wrong-type",
        ),
        (
            "version not semver",
            NOTES,
            "version = \"0.1.0\"",
            "version = \"0.1\"",
            "version",
            "manifest.error.invalid-version",
        ),
        (
            "missing name",
            NOTES,
            "name = \"addon.name\"\n",
            "",
            "name",
            "manifest.error.missing-field",
        ),
        (
            "name key absent",
            NOTES,
            "name = \"addon.name\"",
            "name = \"addon.title\"",
            "name",
            "manifest.error.missing-string",
        ),
        (
            "missing description",
            NOTES,
            "description = \"addon.description\"\n",
            "",
            "description",
            "manifest.error.missing-field",
        ),
        (
            "description key absent",
            NOTES,
            "\"addon.description\"\nlicense",
            "\"addon.summary\"\nlicense",
            "description",
            "manifest.error.missing-string",
        ),
        (
            "authors not strings",
            NOTES,
            "license = \"MIT\"",
            "license = \"MIT\"\nauthors = [1]",
            "authors",
            "manifest.error.wrong-type",
        ),
        (
            "license not SPDX",
            NOTES,
            "license = \"MIT\"",
            "license = \"MIT and stuff\"",
            "license",
            "manifest.error.invalid-license",
        ),
        (
            "homepage not https",
            NOTES,
            "license = \"MIT\"",
            "license = \"MIT\"\nhomepage = \"http://example.org\"",
            "homepage",
            "manifest.error.invalid-homepage",
        ),
        (
            "tier unknown",
            NOTES,
            "tier = \"wasm\"",
            "tier = \"js\"",
            "tier",
            "manifest.error.invalid-tier",
        ),
        (
            "api not a range",
            NOTES,
            ">=0.1.0, <0.2.0",
            "soon",
            "api",
            "manifest.error.invalid-api",
        ),
        (
            "api every version",
            NOTES,
            ">=0.1.0, <0.2.0",
            "*",
            "api",
            "manifest.error.api-unbounded",
        ),
        (
            "api no upper bound",
            NOTES,
            ">=0.1.0, <0.2.0",
            ">=0.1.0",
            "api",
            "manifest.error.api-unbounded",
        ),
        (
            "api into next 0.x minor",
            NOTES,
            ">=0.1.0, <0.2.0",
            ">=0.1.0, <1.0.0",
            "api",
            "manifest.error.api-unbounded",
        ),
        (
            "unknown top field",
            NOTES,
            "tier = \"wasm\"",
            "tier = \"wasm\"\ntierr = 1",
            "tierr",
            "manifest.error.unknown-field",
        ),
        (
            "unknown nested field",
            NOTES,
            "module = \"notes.wasm\"",
            "module = \"notes.wasm\"\nmodul = \"x\"",
            "entry.modul",
            "manifest.error.unknown-field",
        ),
        (
            "unknown entry field",
            NOTES,
            "{ name = \"storage.kv\" }",
            "{ name = \"storage.kv\", why = \"x\" }",
            "capabilities.required[0].why",
            "manifest.error.unknown-field",
        ),
        (
            "capability bad name",
            NOTES,
            "{ name = \"storage.kv\" }",
            "{ name = \"Storage\" }",
            "capabilities.required[0].name",
            "manifest.error.invalid-capability-name",
        ),
        (
            "capability in both lists",
            NOTES,
            "{ name = \"clipboard.write\", reason",
            "{ name = \"storage.kv\", reason",
            "capabilities.optional[0].name",
            "manifest.error.duplicate-capability",
        ),
        (
            "scope not allowed",
            NOTES,
            "{ name = \"storage.kv\" }",
            "{ name = \"storage.kv\", scope = [\"a\"] }",
            "capabilities.required[0].scope",
            "manifest.error.scope-not-allowed",
        ),
        (
            "scope missing",
            NOTES,
            "{ name = \"storage.kv\" }",
            "{ name = \"net.http\" }",
            "capabilities.required[0].scope",
            "manifest.error.scope-missing",
        ),
        (
            "scope invalid host",
            NOTES,
            "{ name = \"storage.kv\" }",
            "{ name = \"net.http\", scope = [\"*.example.org\"] }",
            "capabilities.required[0].scope",
            "manifest.error.scope-invalid",
        ),
        (
            "scope empty",
            NOTES,
            "{ name = \"storage.kv\" }",
            "{ name = \"system.metrics\", scope = [] }",
            "capabilities.required[0].scope",
            "manifest.error.scope-empty",
        ),
        (
            "reason key absent",
            NOTES,
            "reason = \"reason.copy-note\"",
            "reason = \"reason.other\"",
            "capabilities.optional[0].reason",
            "manifest.error.missing-string",
        ),
        (
            "wasm without module",
            NOTES,
            "[entry]\nmodule = \"notes.wasm\"\n",
            "",
            "entry.module",
            "manifest.error.missing-field",
        ),
        (
            "wasm with binaries",
            NOTES,
            "[entry]",
            "[[binaries]]\nos = \"macos\"\narch = \"arm64\"\npath = \"notes.wasm\"\nentry = \"x\"\n\n[entry]",
            "binaries",
            "manifest.error.field-not-for-tier",
        ),
        (
            "module absolute",
            NOTES,
            "module = \"notes.wasm\"",
            "module = \"/etc/hosts\"",
            "entry.module",
            "manifest.error.invalid-path",
        ),
        (
            "module parent",
            NOTES,
            "module = \"notes.wasm\"",
            "module = \"../notes.wasm\"",
            "entry.module",
            "manifest.error.invalid-path",
        ),
        (
            "module missing",
            NOTES,
            "module = \"notes.wasm\"",
            "module = \"other.wasm\"",
            "entry.module",
            "manifest.error.path-not-found",
        ),
        (
            "module is a directory",
            NOTES,
            "module = \"notes.wasm\"",
            "module = \"locales\"",
            "entry.module",
            "manifest.error.path-not-found",
        ),
        (
            "resources missing",
            NOTES,
            "resources = \"locales\"",
            "resources = \"strings\"",
            "localization.resources",
            "manifest.error.path-not-found",
        ),
        (
            "default locale not BCP 47",
            NOTES,
            "default_locale = \"en\"",
            "default_locale = \"en_US\"",
            "localization.default_locale",
            "manifest.error.invalid-locale",
        ),
        (
            "default locale file absent",
            NOTES,
            "default_locale = \"en\"",
            "default_locale = \"fr\"",
            "localization.resources",
            "manifest.error.default-locale-missing",
        ),
        (
            "missing localization",
            NOTES,
            "[localization]\ndefault_locale = \"en\"\nresources = \"locales\"\n",
            "",
            "localization",
            "manifest.error.missing-field",
        ),
        (
            "native with module",
            TERMINAL,
            "[localization]",
            "[entry]\nmodule = \"bin/terminal-macos-arm64\"\n\n[localization]",
            "entry.module",
            "manifest.error.field-not-for-tier",
        ),
        (
            "native no binaries",
            TERMINAL,
            "[[binaries]]\nos = \"macos\"\narch = \"arm64\"\npath = \"bin/terminal-macos-arm64\"\nentry = \"pandore_main\"\n",
            "",
            "binaries",
            "manifest.error.missing-field",
        ),
        (
            "binary os unknown",
            TERMINAL,
            "os = \"macos\"",
            "os = \"beos\"",
            "binaries[0].os",
            "manifest.error.invalid-os",
        ),
        (
            "binary arch unknown",
            TERMINAL,
            "arch = \"arm64\"",
            "arch = \"riscv\"",
            "binaries[0].arch",
            "manifest.error.invalid-arch",
        ),
        (
            "binary path missing",
            TERMINAL,
            "path = \"bin/terminal-macos-arm64\"",
            "path = \"bin/none\"",
            "binaries[0].path",
            "manifest.error.path-not-found",
        ),
        (
            "binary entry missing",
            TERMINAL,
            "entry = \"pandore_main\"\n",
            "",
            "binaries[0].entry",
            "manifest.error.missing-field",
        ),
    ];
    for (case, base, from, to, field, key) in rows {
        assert!(
            base.contains(from),
            "{case}: fixture does not contain {from:?}"
        );
        let text = base.replacen(from, to, 1);
        let issues = check(&text)
            .err()
            .unwrap_or_else(|| panic!("{case}: accepted"));
        assert_eq!(
            keys(&issues),
            vec![(field.to_string(), key.to_string())],
            "{case}"
        );
    }
}

#[test]
fn native_with_empty_binaries() {
    let block = "[[binaries]]\nos = \"macos\"\narch = \"arm64\"\npath = \"bin/terminal-macos-arm64\"\nentry = \"pandore_main\"\n";
    let text = TERMINAL.replacen(block, "", 1).replacen(
        "tier = \"native\"\n",
        "tier = \"native\"\nbinaries = []\n",
        1,
    );
    assert_eq!(
        keys(&check(&text).unwrap_err()),
        [("binaries".into(), "manifest.error.no-binaries".into())]
    );
}

#[test]
fn duplicate_binary_pair() {
    let extra = "[[binaries]]\nos = \"macos\"\narch = \"arm64\"\npath = \"bin/terminal-macos-arm64\"\nentry = \"pandore_main\"\n";
    let text = TERMINAL.replacen("[localization]", &format!("{extra}\n[localization]"), 1);
    assert_eq!(
        keys(&check(&text).unwrap_err()),
        [(
            "binaries[1]".into(),
            "manifest.error.duplicate-binary".into()
        )]
    );
}

#[test]
fn all_problems_are_reported_together() {
    let text = NOTES
        .replace("\"org.example.notes\"", "\"x\"")
        .replace("tier = \"wasm\"", "tier = \"js\"");
    let found = keys(&check(&text).unwrap_err());
    assert!(found.contains(&("id".into(), "manifest.error.invalid-id".into())));
    assert!(found.contains(&("tier".into(), "manifest.error.invalid-tier".into())));
}

#[test]
fn format_version_is_checked_first() {
    let newer = NOTES.replace(
        "manifest_version = 1",
        "manifest_version = 2\nfuture_field = 1",
    );
    let issues = check(&newer).unwrap_err();
    assert_eq!(
        keys(&issues),
        [(
            "manifest_version".into(),
            "manifest.error.needs-newer-pandore".into()
        )]
    );
    assert_eq!(issues[0].message.param("version"), Some("2"));
    let missing = NOTES.replace("manifest_version = 1", "");
    assert_eq!(
        keys(&check(&missing).unwrap_err()),
        [(
            "manifest_version".into(),
            "manifest.error.missing-field".into()
        )]
    );
    let zero = NOTES.replace("manifest_version = 1", "manifest_version = 0");
    assert_eq!(
        check(&zero).unwrap_err()[0].message.key,
        "manifest.error.invalid-manifest-version"
    );
}

#[test]
fn syntax_error_has_its_own_key() {
    let issues = check("id = ").unwrap_err();
    assert_eq!(issues[0].message.key, "manifest.error.syntax");
    assert!(issues[0].message.param("detail").is_some());
}

#[test]
fn unknown_capabilities() {
    let text = NOTES.replace(
        "{ name = \"clipboard.write\", reason = \"reason.copy-note\" }",
        "{ name = \"future.thing\" }",
    );
    let v = check(&text).unwrap();
    assert_eq!(v.warnings.len(), 1, "unknown optional is a warning");
    let text = NOTES.replace("{ name = \"storage.kv\" }", "{ name = \"future.thing\" }");
    assert!(
        check(&text).unwrap().warnings.is_empty(),
        "unknown required is left to the badge"
    );
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_package_is_refused() {
    let dir = package(NOTES);
    let outside = crate::test_dir("outside");
    std::fs::write(outside.join("evil.wasm"), b"").unwrap();
    std::os::unix::fs::symlink(outside.join("evil.wasm"), dir.join("link.wasm")).unwrap();
    std::fs::write(
        dir.join(MANIFEST_FILE),
        NOTES.replace("notes.wasm", "link.wasm"),
    )
    .unwrap();
    let issues = load(&dir, Catalog::builtin()).unwrap_err();
    assert_eq!(
        keys(&issues),
        [("entry.module".into(), "manifest.error.invalid-path".into())]
    );
}

#[test]
fn id_rule() {
    assert!(is_valid_id("org.example.notes") && is_valid_id("a1.b-2"));
    assert!(!is_valid_id(&format!("a.{}", "b".repeat(127))));
    for bad in ["notes", "org.example.", "org_example.notes", "org.exa mple"] {
        assert!(!is_valid_id(bad), "{bad}");
    }
}

#[test]
fn api_bounds() {
    let ok = |s: &str| has_upper_bound(&VersionReq::parse(s).unwrap());
    assert!(ok(">=0.1.0, <0.2.0") && ok("^0.1") && ok("~0.1.2") && ok("=0.1.0"));
    assert!(ok(">=1.2.0, <2.0.0") && ok("^1.2"));
    assert!(!ok("*") && !ok(">=0.1.0") && !ok(">=1.0.0, <3.0.0") && !ok(">=0.1.0, <0.3.0"));
}

#[test]
fn spdx_syntax() {
    for ok in [
        "MIT",
        "MIT OR Apache-2.0",
        "(MIT OR Apache-2.0) AND Unicode-3.0",
        "Apache-2.0 WITH LLVM-exception",
        "GPL-2.0+",
        "LicenseRef-x",
    ] {
        assert!(is_spdx_expression(ok), "{ok}");
    }
    for bad in [
        "",
        "MIT OR",
        "(MIT",
        "MIT)",
        "MIT WITH",
        "MIT and Apache-2.0",
        "MIT/Apache-2.0",
        "AND",
    ] {
        assert!(!is_spdx_expression(bad), "{bad}");
    }
}

#[test]
fn https_urls() {
    assert!(is_https_url("https://example.org") && is_https_url("https://example.org/a?b#c"));
    for bad in [
        "http://example.org",
        "https://",
        "https:///path",
        "https://exa mple.org",
        "example.org",
    ] {
        assert!(!is_https_url(bad), "{bad}");
    }
}

#[test]
fn bcp47_well_formed() {
    for ok in [
        "en",
        "fr-CA",
        "zh-Hant-TW",
        "es-419",
        "de-CH-1996",
        "en-a-bbb-x-priv",
    ] {
        assert!(is_bcp47(ok), "{ok}");
    }
    for bad in [
        "",
        "e",
        "en_US",
        "en-",
        "123",
        "en-a",
        "en-toolongsubtag",
        "en-x",
    ] {
        assert!(!is_bcp47(bad), "{bad}");
    }
}

const SETTINGS: &str = r#"
[[settings]]
id = "interval"
title = "addon.name"
kind = "number"
min = 1
max = 10
step = 1
default = 2

[[settings]]
id = "mode"
title = "addon.name"
kind = "choice"
default = "b"
options = [{ value = "a", title = "addon.name" }, { value = "b", title = "addon.description" }]

[[settings]]
id = "on"
title = "addon.name"
kind = "toggle"
default = true
"#;

#[test]
fn settings_are_read_with_their_defaults() {
    let m = check(&format!("{NOTES}{SETTINGS}")).unwrap().manifest;
    let ids: Vec<&str> = m.settings.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, ["interval", "mode", "on"]);
    assert_eq!(m.settings[0].default, serde_json::json!(2));
    assert_eq!(m.settings[2].default, serde_json::json!(true));
}

#[test]
fn bad_settings_are_reported() {
    for (from, to, field, key) in [
        (
            "default = 2",
            "default = 20",
            "settings[0].default",
            "manifest.error.invalid-setting-default",
        ),
        (
            "default = 2",
            "",
            "settings[0].default",
            "manifest.error.missing-field",
        ),
        (
            "default = 2",
            "default = [2]",
            "settings[0].default",
            "manifest.error.invalid-setting-default",
        ),
        (
            "min = 1",
            "min = 11",
            "settings[0].min",
            "manifest.error.invalid-setting-range",
        ),
        (
            "kind = \"toggle\"",
            "kind = \"slider\"",
            "settings[2].kind",
            "manifest.error.invalid-setting-kind",
        ),
        (
            "id = \"on\"",
            "id = \"mode\"",
            "settings[2].id",
            "manifest.error.duplicate-setting",
        ),
        (
            "id = \"on\"",
            "id = \"On\"",
            "settings[2].id",
            "manifest.error.invalid-setting-id",
        ),
        (
            "default = true",
            "default = true\nstep = 1",
            "settings[2].step",
            "manifest.error.unknown-field",
        ),
        (
            "title = \"addon.description\"",
            "title = \"nope\"",
            "settings[1].options[1].title",
            "manifest.error.missing-string",
        ),
    ] {
        let text = format!("{NOTES}{}", SETTINGS.replacen(from, to, 1));
        let issues = check(&text).unwrap_err();
        assert_eq!(
            keys(&issues),
            [(field.to_string(), key.to_string())],
            "{from} -> {to}"
        );
    }
}

const WINGS: &str = r#"
[[wings]]
id = "cover"
name = "addon.name"
size = 1
place = "left-1"

[[wings]]
id = "load"
name = "addon.name"
size = 3
conditional = true
"#;

#[test]
fn wings_are_read() {
    let m = check(&format!("{NOTES}{WINGS}")).unwrap().manifest;
    assert_eq!(m.wings.len(), 2);
    assert_eq!(m.wings[0].place, Some("left-1".parse().unwrap()));
    assert!(!m.wings[0].conditional && m.wings[1].conditional);
    assert_eq!(m.wings[1].size, 3);
}

#[test]
fn bad_wings_are_reported() {
    for (from, to, field, key) in [
        (
            "size = 3",
            "size = 4",
            "wings[1].size",
            "manifest.error.invalid-wing-size",
        ),
        (
            "size = 3",
            "",
            "wings[1].size",
            "manifest.error.missing-field",
        ),
        (
            "id = \"load\"",
            "id = \"cover\"",
            "wings[1].id",
            "manifest.error.duplicate-wing",
        ),
        (
            "id = \"load\"",
            "id = \"Load\"",
            "wings[1].id",
            "manifest.error.invalid-wing-id",
        ),
        (
            "place = \"left-1\"",
            "place = \"top-1\"",
            "wings[0].place",
            "manifest.error.invalid-wing-place",
        ),
        (
            "size = 3",
            "size = 3\nplace = \"right-2\"",
            "wings[1].place",
            "manifest.error.invalid-wing-place",
        ),
        (
            "name = \"addon.name\"\nsize = 1",
            "name = \"nope\"\nsize = 1",
            "wings[0].name",
            "manifest.error.missing-string",
        ),
    ] {
        let text = format!("{NOTES}{}", WINGS.replacen(from, to, 1));
        let issues = check(&text).unwrap_err();
        assert_eq!(
            keys(&issues),
            [(field.to_string(), key.to_string())],
            "{from} -> {to}"
        );
    }
}
