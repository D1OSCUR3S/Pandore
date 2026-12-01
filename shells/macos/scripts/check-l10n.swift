// Localization check for the macOS shell. Run: swift shells/macos/scripts/check-l10n.swift
// Fails when a host or shell key has no English or no French text in
// Resources/Localizable.xcstrings, or when Swift code passes a literal as
// visible text. Keys come from:
// - string literals in crates/pandore-core/src, crates/pandore-wasm/src and crates/pandore-native/src
//   with a host key prefix;
// - `permission.<capability>.title` and `.description` for every entry of
//   crates/pandore-core/data/catalog.toml;
// - key literals in the shell's Swift sources, plus the keys it builds at
//   run time (`shell.os.<os>`, `shell.signature.<state>`).
// It also fails when a string other than the App Sandbox entitlement label
// mentions a sandbox: no text may claim one (docs/DECISIONS.md, "Native tier from Step 6").
import Foundation

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .appendingPathComponent("../../..").standardizedFileURL
let shell = root.appendingPathComponent("shells/macos")

func files(_ dir: String, _ ext: String) -> [URL] {
    let base = root.appendingPathComponent(dir)
    let e = FileManager.default.enumerator(at: base, includingPropertiesForKeys: nil)
    return (e?.allObjects as? [URL] ?? []).filter { $0.pathExtension == ext }
}

func matches(_ pattern: String, in text: String) -> [String] {
    let re = try! NSRegularExpression(pattern: pattern)
    return re.matches(in: text, range: NSRange(text.startIndex..., in: text)).map {
        String(text[Range($0.range(at: 1), in: text)!])
    }
}

var keys = Set<String>()
let hostKey = #""((?:addon\.(?:state|failure|notice|error|warning|quarantined)|badge\.(?:state|reason)|import\.|manifest\.error\.|permission\.(?:error\.|disclosed-only)|storage\.(?:corrupt|error)|store\.(?:error|warning)\.|tree\.error\.)[a-z0-9.-]*)""#
for f in files("crates/pandore-core/src", "rs") + files("crates/pandore-wasm/src", "rs")
    + files("crates/pandore-native/src", "rs") {
    keys.formUnion(matches(hostKey, in: try! String(contentsOf: f, encoding: .utf8)))
}
let catalog = try! String(contentsOf: root.appendingPathComponent("crates/pandore-core/data/catalog.toml"), encoding: .utf8)
for name in matches(#"name = "([a-z.-]+)""#, in: catalog) {
    keys.insert("permission.\(name).title")
    keys.insert("permission.\(name).description")
}
var problems: [String] = []
for f in files("shells/macos/Sources", "swift") {
    let text = try! String(contentsOf: f, encoding: .utf8)
    keys.formUnion(matches(#""((?:shell\.|permission\.disclosed-)[a-z0-9.-]*[a-z0-9])""#, in: text))
    // Visible text must go through L.text: no literal in these calls.
    for call in [#"Text\(""#, #"Button\(""#, #"Label\(""#, #"title: ""#, #"Toggle\(""#,
                 #"messageText = ""#, #"informativeText = ""#, #"prompt = ""#, #"message = ""#,
                 #"accessibilityLabel\(""#, #"help\(""#] {
        for line in text.split(separator: "\n") where line.range(of: call, options: .regularExpression) != nil {
            problems.append("literal visible text in \(f.lastPathComponent): \(line.trimmingCharacters(in: .whitespaces))")
        }
    }
}
for os in ["macos", "linux", "windows"] { keys.insert("shell.os.\(os)") }
for s in ["none", "ad-hoc", "valid", "invalid"] { keys.insert("shell.signature.\(s)") }

let data = try! Data(contentsOf: shell.appendingPathComponent("Resources/Localizable.xcstrings"))
let strings = (try! JSONSerialization.jsonObject(with: data) as! [String: Any])["strings"] as! [String: Any]
for key in keys.sorted() {
    let loc = (strings[key] as? [String: Any])?["localizations"] as? [String: Any] ?? [:]
    for lang in ["en", "fr"] {
        let value = ((loc[lang] as? [String: Any])?["stringUnit"] as? [String: Any])?["value"] as? String
        if (value ?? "").isEmpty { problems.append("\(key): no \(lang) text") }
    }
}
// Only the entitlement label may name a sandbox, and it reports what the
// binary's signature says, nothing more.
for (key, entry) in strings where key != "shell.confirm.sandbox-entitlement" {
    let loc = (entry as? [String: Any])?["localizations"] as? [String: Any] ?? [:]
    for (lang, unit) in loc {
        let value = ((unit as? [String: Any])?["stringUnit"] as? [String: Any])?["value"] as? String ?? ""
        if value.range(of: "sandbox|bac à sable", options: [.regularExpression, .caseInsensitive]) != nil {
            problems.append("\(key) (\(lang)) mentions a sandbox: \(value)")
        }
    }
}
let unused = Set(strings.keys).subtracting(keys).sorted()
if !unused.isEmpty { print("note: catalog keys not found in code: \(unused.joined(separator: ", "))") }
if problems.isEmpty {
    print("localization ok: \(keys.count) keys, en and fr, no literal visible text")
} else {
    problems.forEach { print($0) }
    exit(1)
}
