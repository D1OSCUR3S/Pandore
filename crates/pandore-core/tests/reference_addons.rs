//! The five reference addons of docs/DECISIONS.md, as manifests the core must
//! accept (spec sections 2 and 9).

use std::path::PathBuf;

use pandore_core::capabilities::Catalog;
use pandore_core::manifest::{MANIFEST_FILE, Tier, load};

fn package(id: &str, tier_and_caps: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("pandore-core-ref")
        .join(format!("{}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("locales")).unwrap();
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(
        dir.join("locales/en.toml"),
        "\"addon.name\" = \"Addon\"\n\"reason.key\" = \"To keep your API key\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("addon.wasm"), b"").unwrap();
    std::fs::write(
        dir.join("icon.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    )
    .unwrap();
    std::fs::write(dir.join("bin/terminal-macos-arm64"), b"").unwrap();
    let text = format!(
        "manifest_version = 1\nid = \"{id}\"\nversion = \"0.1.0\"\nname = \"addon.name\"\ndescription = \"addon.name\"\nicon = \"icon.svg\"\napi = \">=0.1.0, <0.2.0\"\n{tier_and_caps}\n\
         [localization]\ndefault_locale = \"en\"\nresources = \"locales\"\n"
    );
    std::fs::write(dir.join(MANIFEST_FILE), text).unwrap();
    dir
}

const WASM: &str = "[entry]\nmodule = \"addon.wasm\"\n";

#[test]
fn all_five_reference_addons_are_accepted() {
    let cases = [
        (
            "org.example.notes",
            format!(
                "tier = \"wasm\"\n[capabilities]\nrequired = [{{ name = \"storage.kv\" }}, {{ name = \"ui.text-input\" }}]\n\
                 optional = [{{ name = \"clipboard.write\" }}]\n{WASM}"
            ),
            Tier::Wasm,
        ),
        (
            "org.example.metrics",
            format!(
                "tier = \"wasm\"\n[capabilities]\nrequired = [{{ name = \"system.metrics\", scope = [\"cpu\", \"memory\", \"network\"] }}, {{ name = \"storage.kv\" }}]\n\
                 optional = [{{ name = \"power.battery\" }}]\n{WASM}"
            ),
            Tier::Wasm,
        ),
        (
            "org.example.music",
            format!(
                "tier = \"wasm\"\n[capabilities]\nrequired = [{{ name = \"media.now-playing\" }}, {{ name = \"storage.kv\" }}]\n\
                 optional = [{{ name = \"media.control\" }}]\n{WASM}"
            ),
            Tier::Wasm,
        ),
        (
            "org.example.ai-chat",
            format!(
                "tier = \"wasm\"\n[capabilities]\nrequired = [{{ name = \"net.http\", scope = [\"api.example.org\"] }}, {{ name = \"ui.text-input\" }}, \
                 {{ name = \"storage.kv\" }}, {{ name = \"storage.secret\", reason = \"reason.key\" }}]\n\
                 optional = [{{ name = \"clipboard.write\" }}]\n{WASM}"
            ),
            Tier::Wasm,
        ),
        (
            "org.example.terminal",
            "tier = \"native\"\n[capabilities]\nrequired = [{ name = \"process.pty\" }, { name = \"ui.text-input\" }, { name = \"storage.kv\" }]\n\
             optional = [{ name = \"clipboard.write\" }]\n\
             [[binaries]]\nos = \"macos\"\narch = \"arm64\"\npath = \"bin/terminal-macos-arm64\"\nentry = \"pandore_main\"\n"
                .to_string(),
            Tier::Native,
        ),
    ];
    for (id, body, tier) in cases {
        let v =
            load(&package(id, &body), Catalog::builtin()).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(v.manifest.tier, tier, "{id}");
        assert!(v.warnings.is_empty(), "{id}: {:?}", v.warnings);
    }
}
