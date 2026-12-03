import CoreGraphics
import Foundation
@testable import PandoreShellCore
import XCTest

private func fixture(_ name: String) throws -> Data {
    let url = try XCTUnwrap(Bundle.module.url(forResource: name, withExtension: "json", subdirectory: "Fixtures"))
    return try Data(contentsOf: url)
}

final class MessageTests: XCTestCase {
    /// The store messages as serde writes them (`ShellMessage::Store`,
    /// `SourceConfirmation`, `StoreError` in crates/pandore-core/src/bus.rs).
    func testStoreMessagesDecode() throws {
        let store = """
        {"Store":{"official_present":true,
         "sources":[{"id":"official","name":"o/r","url":"https://raw.githubusercontent.com/o/r/HEAD/index.json","official":true,"enabled":true,
                     "fetching":false,"fetched_at":1000,"error":{"key":"store.error.network","params":[]}}],
         "entries":[{"source":"official","source_name":"o/r","official":true,"id":"org.x.notes","name":"Notes","description":"Write notes.","icon":"<svg/>","version":"0.1.0","tier":"wasm",
                     "origin":"https://example.org/notes","badges":{"macos":{"state":"works","reasons":[]}},
                     "installable_here":true,"installed":true,"installed_from":"official",
                     "installed_version":"0.0.9","update":true,"update_asks":false}],
         "installing":[["official","org.x.other"]],"check_updates":true,"auto_update":false}}
        """
        guard case let .store(s) = try ShellMessage.decode(Data(store.utf8)) else { return XCTFail("not a store") }
        XCTAssertEqual(s.sources.first?.error?.key, "store.error.network")
        XCTAssertEqual(s.sources.first?.name, "o/r")
        XCTAssertEqual(s.entries.first?.sourceName, "o/r")
        XCTAssertEqual(s.entries.first?.name, "Notes")
        XCTAssertEqual(s.entries.first?.icon, "<svg/>")
        XCTAssertEqual(s.entries.first?.installedFrom, "official")
        XCTAssertEqual(s.entries.first?.key, "official/org.x.notes")
        XCTAssertFalse(s.isInstalling(s.entries[0]))
        XCTAssertEqual(s.entries[0].installedVersion, "0.0.9")
        XCTAssertTrue(s.entries[0].update && !s.entries[0].updateAsks)
        XCTAssertTrue(s.checkUpdates && !s.autoUpdate)
        let confirm = #"{"SourceConfirmation":{"token":7,"name":"e.org/i.json","url":"https://e.org/i.json","warning":{"key":"store.warning.unreviewed","params":[]}}}"#
        guard case .sourceConfirmation(7, "e.org/i.json", "https://e.org/i.json", let w) = try ShellMessage.decode(Data(confirm.utf8)) else {
            return XCTFail("not a source confirmation")
        }
        XCTAssertEqual(w.key, "store.warning.unreviewed")
        let error = #"{"StoreError":{"message":{"key":"store.error.hash-mismatch","params":[["id","org.x.y"]]}}}"#
        guard case let .storeError(m) = try ShellMessage.decode(Data(error.utf8)) else { return XCTFail("not an error") }
        XCTAssertEqual(m.params.first, .init(name: "id", value: "org.x.y"))
    }

    func testStoreInputsEncodeAsSerdeReadsThem() {
        func text(_ i: ShellInput) -> String { String(decoding: i.json(), as: UTF8.self) }
        XCTAssertEqual(text(.storeOpen), #""StoreOpen""#)
        XCTAssertEqual(text(.sourceRestoreOfficial), #""SourceRestoreOfficial""#)
        XCTAssertEqual(text(.storeInstall(source: "official", id: "org.x.y")),
                       #"{"StoreInstall":{"id":"org.x.y","source":"official"}}"#)
        XCTAssertEqual(text(.sourceAnswer(token: 3, confirm: false)),
                       #"{"SourceAnswer":{"decision":"Cancel","token":3}}"#)
        XCTAssertEqual(text(.storeUpdate(id: "org.x.y")), #"{"StoreUpdate":{"id":"org.x.y"}}"#)
        XCTAssertEqual(text(.storeSetUpdates(check: true, autoUpdate: false)),
                       #"{"StoreSetUpdates":{"auto_update":false,"check":true}}"#)
    }

    func testNotesTreeDecodesEveryNode() throws {
        guard case let .tree(id, tree) = try ShellMessage.decode(fixture("notes-tree")) else {
            return XCTFail("not a tree")
        }
        XCTAssertEqual(id, "org.pandore.notes")
        guard case let .column(children) = tree, case .scroll = children.first else {
            return XCTFail("\(tree)")
        }
        XCTAssertFalse(tree.hasTextInput)
    }

    func testConfirmationsDecode() throws {
        for name in ["notes", "metrics"] {
            guard case let .confirmationRequest(r) = try ShellMessage.decode(fixture("\(name)-confirmation")) else {
                return XCTFail(name)
            }
            XCTAssertEqual(r.unsignedNotice.key, "import.notice.unsigned")
            XCTAssertNil(r.nativeWarning)
            XCTAssertEqual(Set(r.badges.keys), ["macos", "linux", "windows"])
            XCTAssertFalse(r.required.isEmpty)
        }
        guard case let .confirmationRequest(m) = try ShellMessage.decode(fixture("metrics-confirmation")) else {
            return XCTFail()
        }
        XCTAssertEqual(m.badges["macos"]?.state, .doesNotWork)
        XCTAssertEqual(m.badges["macos"]?.reasons.first?.params.first, .init(name: "capabilities", value: "system.metrics"))
        XCTAssertEqual(m.required.first?.titleKey, "permission.system.metrics.title")
        XCTAssertEqual(m.required.first?.scope, ["cpu", "memory"])
    }

    func testNativeConfirmationDecodes() throws {
        guard case let .confirmationRequest(r) = try ShellMessage.decode(fixture("native-confirmation")) else {
            return XCTFail()
        }
        XCTAssertEqual(r.tier, .native)
        XCTAssertEqual(r.nativeWarning?.key, "import.warning.native")
        XCTAssertEqual(r.unsandboxedWarning?.key, "import.warning.native-unsandboxed")
        XCTAssertEqual(r.quarantineNotice?.key, "import.notice.may-be-blocked")
        XCTAssertEqual(r.binaries, [BinaryLine(os: "macos", arch: "arm64", local: true)])
        XCTAssertEqual(r.inspection?.signature, .adHoc)
        XCTAssertEqual(r.inspection?.downloadQuarantine, true)
        XCTAssertEqual(r.required.first { $0.capability == "process.pty" }?.disclosedOnly, true)
        XCTAssertEqual(r.optional.first?.disclosedOnly, false)
        XCTAssertEqual(r.badges["linux"]?.state, .noBinary)
    }

    func testUninstallRoundTrip() throws {
        let m = try ShellMessage.decode(Data(#"{"Uninstalled":{"id":"org.x.y"}}"#.utf8))
        XCTAssertEqual(m, .uninstalled(id: "org.x.y"))
        let json = String(decoding: ShellInput.uninstall(id: "org.x.y").json(), as: UTF8.self)
        XCTAssertEqual(json, #"{"Uninstall":{"id":"org.x.y"}}"#)
    }

    func testAddonListDecodesInOsOrder() throws {
        guard case let .addons(list) = try ShellMessage.decode(fixture("addons")) else { return XCTFail() }
        XCTAssertEqual(list.first?.state, .running)
        XCTAssertEqual(list.first?.state.key, "addon.state.enabled")
        XCTAssertEqual(list.first?.orderedBadges.map(\.0), [.macos, .linux, .windows])
        XCTAssertEqual(list.first?.package, "/fixture/notes")
        XCTAssertEqual(list.first?.settings, [])
    }

    func testSettingsDecodeAndEncode() throws {
        let json = #"[{"id":"n","title":"N","kind":"number","min":1,"max":10,"step":1,"value":2},"#
            + #"{"id":"c","title":"C","kind":"choice","options":[{"value":"a","title":"A"}],"value":"a"},"#
            + #"{"id":"t","title":"T","kind":"toggle","value":true}]"#
        let s = try JSONDecoder().decode([SettingView].self, from: Data(json.utf8))
        XCTAssertEqual(s.map(\.value), [.number(2), .text("a"), .bool(true)])
        XCTAssertEqual(s[0].max, 10)
        XCTAssertEqual(s[1].options?.first?.title, "A")
        let json3 = String(decoding: ShellInput.setSetting(id: "a", setting: "n", value: .number(3)).json(), as: UTF8.self)
        XCTAssertEqual(json3, #"{"SetSetting":{"id":"a","setting":"n","value":3}}"#)
        let half = String(decoding: ShellInput.setSetting(id: "a", setting: "n", value: .number(2.5)).json(), as: UTF8.self)
        XCTAssertEqual(half, #"{"SetSetting":{"id":"a","setting":"n","value":2.5}}"#)
    }

    func testTextInputAndMeterDecode() throws {
        let json = #"{"Tree":{"id":"a","tree":{"type":"column","children":[{"type":"text-input","id":"k","value":"x","placeholder":null,"multiline":false,"secure":true},{"type":"meter","value":0.5},{"type":"image","path":"art.png"},{"type":"image","path":null,"data":"AA==","size":40.0},{"type":"visualizer","active":true},{"type":"button","id":"p","label":"Play","icon":"play"}]}}}"#
        guard case let .tree(_, tree) = try ShellMessage.decode(Data(json.utf8)) else { return XCTFail() }
        XCTAssertTrue(tree.hasTextInput)
        XCTAssertEqual(tree, .column([
            .textInput(.init(id: "k", value: "x", placeholder: nil, multiline: false, secure: true)),
            .meter(0.5), .image(path: "art.png", data: nil, size: nil),
            .image(path: nil, data: "AA==", size: 40), .visualizer(active: true),
            .button(id: "p", label: "Play", icon: "play"),
        ]))
    }

    func testTerminalNodeAndOutputDecode() throws {
        let tree = #"{"Tree":{"id":"a","tree":{"type":"column","children":[{"type":"terminal","id":"term"}]}}}"#
        guard case let .tree(_, node) = try ShellMessage.decode(Data(tree.utf8)) else { return XCTFail() }
        XCTAssertEqual(node, .column([.terminal(id: "term", font: nil)]))
        XCTAssertTrue(node.hasTextInput)
        let out = #"{"Terminal":{"id":"a","node":"term","data":"\u001b[1mhi"}}"#
        XCTAssertEqual(try ShellMessage.decode(Data(out.utf8)), .terminal(id: "a", node: "term", data: "\u{1b}[1mhi"))
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        let keys = try encoder.encode(WidgetEvent(node: "term", kind: .resize, value: "80x24"))
        XCTAssertEqual(String(decoding: keys, as: UTF8.self), #"{"kind":"resize","node":"term","value":"80x24"}"#)
        let tab = try encoder.encode(WidgetEvent(node: "term", kind: .shortcut, value: "next"))
        XCTAssertEqual(String(decoding: tab, as: UTF8.self), #"{"kind":"shortcut","node":"term","value":"next"}"#)
    }

    @MainActor
    func testWingsDecodeAndPlacesEncode() throws {
        let json = #"{"Wings":{"left":[{"id":"m","wing":"cover","size":1,"children":[{"type":"image","data":"AA==","size":24}]}],"right":[]}}"#
        let wing = ShownWing(id: "m", wing: "cover", size: 1, children: [.image(path: nil, data: "AA==", size: 24)])
        let message = try ShellMessage.decode(Data(json.utf8))
        XCTAssertEqual(message, .wings(ShownWings(left: [wing])))
        let m = AppModel()
        m.apply(message)
        XCTAssertEqual(m.wings.left, [wing])
        let text = { (i: ShellInput) in String(decoding: i.json(), as: UTF8.self) }
        XCTAssertEqual(text(.setWingPlace(id: "m", wing: "cover", place: "right-2")),
                       #"{"SetWingPlace":{"id":"m","place":"right-2","wing":"cover"}}"#)
        XCTAssertEqual(text(.setWingPlace(id: "m", wing: "cover", place: nil)),
                       #"{"SetWingPlace":{"id":"m","place":null,"wing":"cover"}}"#)
        XCTAssertEqual(text(.setWingOrder([WingRef(id: "m", wing: "bars"), WingRef(id: "m", wing: "cover")])),
                       #"{"SetWingOrder":{"order":[{"id":"m","wing":"bars"},{"id":"m","wing":"cover"}]}}"#)
        let closed = #"{"TerminalClosed":{"id":"a","node":"term-1"}}"#
        XCTAssertEqual(try ShellMessage.decode(Data(closed.utf8)), .terminalClosed(id: "a", node: "term-1"))
    }

    func testUnknownNodeIsAnError() {
        let json = #"{"Tree":{"id":"a","tree":{"type":"canvas"}}}"#
        XCTAssertThrowsError(try ShellMessage.decode(Data(json.utf8)))
    }

    func testNoticesDecode() throws {
        let json = #"{"Notice":{"id":"a","message":{"key":"addon.failure.bad-tree","params":[["reason","tree.error.too-deep"]]}}}"#
        XCTAssertEqual(try ShellMessage.decode(Data(json.utf8)),
                       .notice(id: "a", message: .init(key: "addon.failure.bad-tree",
                                                       params: [.init(name: "reason", value: "tree.error.too-deep")])))
    }
}

final class InputTests: XCTestCase {
    private func object(_ input: ShellInput) throws -> NSDictionary {
        try XCTUnwrap(JSONSerialization.jsonObject(with: input.json()) as? NSDictionary)
    }

    func testWidgetEventsEncodeAsTheCoreReadsThem() throws {
        XCTAssertEqual(try object(.widget(id: "n", event: .init(node: "new", kind: .press))),
                       ["Widget": ["id": "n", "event": ["node": "new", "kind": "press"]]])
        XCTAssertEqual(try object(.widget(id: "n", event: .init(node: "body", kind: .change, value: "hé"))),
                       ["Widget": ["id": "n", "event": ["node": "body", "kind": "change", "value": "hé"]]])
    }

    func testOtherInputs() throws {
        XCTAssertEqual(try object(.answer(token: 7, confirm: false, nativeAcknowledged: false)),
                       ["Answer": ["token": 7, "decision": "Cancel", "native_acknowledged": false]])
        XCTAssertEqual(try object(.enable(id: "a", warningAcknowledged: true)),
                       ["Enable": ["id": "a", "warning_acknowledged": true]])
        XCTAssertEqual(try object(.importPackage(path: "/p", source: "/p")), ["Import": ["package": "/p", "source": "/p"]])
        XCTAssertEqual(try object(.disable(id: "a")), ["Disable": ["id": "a"]])
    }
}

final class TerminalRowsTests: XCTestCase {
    func testStartsSmallGrowsWithContentAndStopsAtTheMaximum() {
        // A prompt on the first row: the minimum.
        XCTAssertEqual(TerminalRows.needed(rows: 6, thumb: 1, lastUsedRow: 0, maxRows: 20), 6)
        // Text down to row 8 of 10, nothing scrolled off: 9 rows.
        XCTAssertEqual(TerminalRows.needed(rows: 10, thumb: 1, lastUsedRow: 8, maxRows: 20), 9)
        // 6 rows showing 15 lines: grow to 15, then no further than the maximum.
        XCTAssertEqual(TerminalRows.needed(rows: 6, thumb: 0.4, lastUsedRow: 5, maxRows: 20), 15)
        XCTAssertEqual(TerminalRows.needed(rows: 6, thumb: 0.1, lastUsedRow: 5, maxRows: 20), 20)
        // A full-screen program (alternate screen): every row.
        XCTAssertEqual(TerminalRows.needed(rows: 6, thumb: 0, lastUsedRow: 0, maxRows: 20), 20)
    }
}

final class LocalizerTests: XCTestCase {
    private let table = [
        "addon.failure.bad-tree": "Bad interface: {reason}",
        "tree.error.too-deep": "deeper than {limit}",
        "badge.state.partial": "Partial",
        "shell.badge.label": "{os}: {state}",
    ]

    private var l: Localizer { Localizer { [table] in table[$0] } }

    func testParametersAndNestedKeys() {
        XCTAssertEqual(l.text("addon.failure.bad-tree", [("reason", "tree.error.too-deep")]),
                       "Bad interface: deeper than {limit}")
        XCTAssertEqual(l.text("shell.badge.label", [("os", "macOS"), ("state", "badge.state.partial")]), "macOS: Partial")
    }

    func testMissingKeyShowsTheKey() {
        XCTAssertEqual(l.text("nope.key"), "nope.key")
    }
}

final class GeometryTests: XCTestCase {
    /// The built-in display measured in Step 2: 1470 x 956, notch 179 x 32.
    private let notch = ScreenInfo(frame: CGRect(x: 0, y: 0, width: 1470, height: 956),
                                   visibleFrame: CGRect(x: 0, y: 0, width: 1470, height: 924), safeTop: 32,
                                   auxiliaryTopLeft: CGRect(x: 0, y: 924, width: 645.5, height: 32),
                                   auxiliaryTopRight: CGRect(x: 824.5, y: 924, width: 645.5, height: 32),
                                   menuBarThickness: 24)
    private let external = ScreenInfo(frame: CGRect(x: 1470, y: 0, width: 1920, height: 1080),
                                      visibleFrame: CGRect(x: 1470, y: 0, width: 1920, height: 1055), safeTop: 0,
                                      auxiliaryTopLeft: nil, auxiliaryTopRight: nil, menuBarThickness: 24)

    func testNotchShapeMatchesTheCameraHousing() {
        XCTAssertEqual(NotchGeometry.collapsed(on: notch), CGRect(x: 645.5, y: 924, width: 179, height: 32))
    }

    func testWingsWidenEachSideOfTheClosedShape() {
        let one = ShownWing(id: "a", wing: "w", size: 1, children: [])
        let two = ShownWing(id: "a", wing: "v", size: 2, children: [])
        let (l, r) = (NotchGeometry.width(of: [one]), NotchGeometry.width(of: [one, two]))
        XCTAssertEqual(l, NotchGeometry.slot)
        XCTAssertEqual(r, 3 * NotchGeometry.slot)
        XCTAssertEqual(NotchGeometry.collapsed(on: notch, left: l, right: r),
                       CGRect(x: 645.5 - l, y: 924, width: 179 + l + r, height: 32))
        XCTAssertEqual(NotchGeometry.width(of: []), 0)
    }

    func testFallbackShapeOnAScreenWithoutNotch() {
        XCTAssertEqual(NotchGeometry.collapsed(on: external), CGRect(x: 2340, y: 1055, width: 180, height: 25))
    }

    func testAutoHiddenMenuBarUsesTheStatusBarThickness() {
        let hidden = ScreenInfo(frame: external.frame, visibleFrame: CGRect(x: 1470, y: 0, width: 1920, height: 1080),
                                safeTop: 0, auxiliaryTopLeft: nil, auxiliaryTopRight: nil, menuBarThickness: 24)
        XCTAssertEqual(NotchGeometry.collapsed(on: hidden).height, 24)
    }

    func testScreenChoice() {
        XCTAssertEqual(NotchGeometry.pickScreen([external, notch]), 1, "the notch screen wins, even when not main")
        XCTAssertEqual(NotchGeometry.pickScreen([external]), 0, "lid closed: the first screen")
        XCTAssertNil(NotchGeometry.pickScreen([]))
    }

    func testOpenPanelFitsItsContentUpToAMaximum() {
        let small = NotchGeometry.open(on: notch, contentHeight: 20, bottomCircles: 0)
        // Short content: the minimum, with as much room under the third
        // circle as above the first one.
        XCTAssertEqual(small.shape.height, 180)
        XCTAssertEqual(small.shape.height - (small.left[2].y + NotchGeometry.circle / 2),
                       small.left[0].y - NotchGeometry.circle / 2)
        let mid = NotchGeometry.open(on: notch, contentHeight: 200, bottomCircles: 0)
        XCTAssertEqual(mid.shape.height, 32 + 200 + NotchGeometry.bottomPadding)
        let big = NotchGeometry.open(on: notch, contentHeight: 5000, bottomCircles: 0)
        XCTAssertEqual(big.shape.height, 400)
        XCTAssertEqual(big.shape.maxY, notch.frame.maxY)
        XCTAssertEqual(big.shape.midX, NotchGeometry.collapsed(on: notch).midX, "grows evenly from the notch")
        XCTAssertEqual(big.shape.width, 560)
    }

    func testCirclesSitBesideAndUnderTheShape() {
        let o = NotchGeometry.open(on: notch, contentHeight: 150, bottomCircles: 3)
        let d = NotchGeometry.circle, gap = NotchGeometry.gap
        XCTAssertEqual(o.window.width, o.shape.width + 2 * (d + gap))
        XCTAssertEqual(o.window.height, o.shape.height + gap + d)
        XCTAssertEqual(o.left.map(\.x), [d / 2, d / 2, d / 2])
        XCTAssertEqual(o.right.map(\.x), Array(repeating: o.window.width - d / 2, count: 3))
        XCTAssertEqual(o.left.map(\.y), [gap + d / 2, 2 * gap + 1.5 * d, 3 * gap + 2.5 * d], "from the top of the screen")
        XCTAssertEqual(o.bottom.map(\.x), [o.window.width / 2 - d - gap, o.window.width / 2, o.window.width / 2 + d + gap])
        XCTAssertTrue(o.bottom.allSatisfy { $0.y == o.shape.height + gap + d / 2 })
        let none = NotchGeometry.open(on: notch, contentHeight: 150, bottomCircles: 0)
        XCTAssertEqual(none.window.height, none.shape.height, "no row reserved without bottom circles")
        XCTAssertTrue(notch.frame.contains(o.window))
    }

    func testOpenPanelStaysInsideASmallScreen() {
        let small = ScreenInfo(frame: CGRect(x: 0, y: 0, width: 400, height: 300),
                               visibleFrame: CGRect(x: 0, y: 0, width: 400, height: 276), safeTop: 0,
                               auxiliaryTopLeft: nil, auxiliaryTopRight: nil, menuBarThickness: 24)
        let o = NotchGeometry.open(on: small, contentHeight: 5000, bottomCircles: 1)
        XCTAssertTrue(small.frame.contains(o.window), "\(o.window)")
        XCTAssertEqual(o.shape.height, 24 + 138)
    }
}

final class PanelStateTests: XCTestCase {
    func testOpensAfterTheHoverDelay() {
        var s = PanelState()
        XCTAssertFalse(s.sample(inCollapsed: true, inExpanded: true, isKey: false, now: 0))
        XCTAssertFalse(s.sample(inCollapsed: true, inExpanded: true, isKey: false, now: 0.05))
        XCTAssertTrue(s.sample(inCollapsed: true, inExpanded: true, isKey: false, now: 0.1))
        XCTAssertEqual(s.phase, .expanded)
    }

    func testAPassingPointerDoesNotOpen() {
        var s = PanelState()
        s.sample(inCollapsed: true, inExpanded: true, isKey: false, now: 0)
        s.sample(inCollapsed: false, inExpanded: false, isKey: false, now: 0.05)
        s.sample(inCollapsed: true, inExpanded: true, isKey: false, now: 0.08)
        XCTAssertEqual(s.phase, .collapsed)
        XCTAssertFalse(s.idle)
        s.sample(inCollapsed: false, inExpanded: false, isKey: false, now: 0.1)
        XCTAssertTrue(s.idle)
    }

    func testClosesAfterThePointerStaysOut() {
        var s = PanelState()
        s.open()
        XCTAssertFalse(s.sample(inCollapsed: false, inExpanded: false, isKey: false, now: 1))
        XCTAssertFalse(s.sample(inCollapsed: false, inExpanded: true, isKey: false, now: 1.2), "back inside resets")
        XCTAssertFalse(s.sample(inCollapsed: false, inExpanded: false, isKey: false, now: 1.3))
        XCTAssertTrue(s.sample(inCollapsed: false, inExpanded: false, isKey: false, now: 1.6))
        XCTAssertEqual(s.phase, .collapsed)
    }

    func testStaysOpenWhilePinned() {
        var s = PanelState()
        s.open()
        s.pinned = true
        XCTAssertFalse(s.sample(inCollapsed: false, inExpanded: false, isKey: false, now: 0))
        XCTAssertFalse(s.sample(inCollapsed: false, inExpanded: false, isKey: false, now: 5))
        XCTAssertEqual(s.phase, .expanded)
        s.pinned = false
        s.sample(inCollapsed: false, inExpanded: false, isKey: false, now: 10)
        XCTAssertTrue(s.sample(inCollapsed: false, inExpanded: false, isKey: false, now: 10.3))
    }

    func testStaysOpenWhileKey() {
        var s = PanelState()
        s.open()
        XCTAssertFalse(s.sample(inCollapsed: false, inExpanded: false, isKey: true, now: 0))
        XCTAssertFalse(s.sample(inCollapsed: false, inExpanded: false, isKey: true, now: 5))
        XCTAssertEqual(s.phase, .expanded)
    }
}

@MainActor
final class ModelTests: XCTestCase {
    private func summary(_ id: String, _ state: AddonState) throws -> AddonSummary {
        let json = #"{"id":"\#(id)","version":"0.1.0","tier":"wasm","name":"\#(id)","description":"d","state":"\#(state.rawValue)","bundled":true,"package":"/p","icon":"/p/icon.svg","badges":{},"settings":[],"wings":[]}"#
        return try JSONDecoder().decode(AddonSummary.self, from: Data(json.utf8))
    }

    func testTreesNoticesAndSelection() throws {
        let m = AppModel()
        m.apply(.addons([try summary("a", .running), try summary("b", .disabled)]))
        XCTAssertEqual(m.selected, "a")
        m.apply(.tree(id: "a", tree: .column([.textInput(.init(id: "t", value: "", placeholder: nil, multiline: false, secure: false))])))
        XCTAssertTrue(m.wantsKeyboard)
        m.apply(.notice(id: "a", message: .init(key: "addon.failure.trap")))
        XCTAssertNil(m.selectedTree, "a notice replaces the addon UI")
        XCTAssertFalse(m.wantsKeyboard)
        m.apply(.addons([try summary("a", .failed)]))
        XCTAssertEqual(m.running.map(\.id), ["a"], "a failed addon with a notice still shows it")
        m.apply(.notice(id: nil, message: .init(key: "storage.error.write")))
        XCTAssertEqual(m.notices.map(\.key), ["storage.error.write"])
    }

    func testAnEmptyTreeIsNoPageButKeepsItsTransients() throws {
        let m = AppModel()
        m.apply(.addons([try summary("hud", .running), try summary("a", .running)]))
        m.apply(.tree(id: "hud", tree: .noPage))
        XCTAssertEqual(m.pages.map(\.id), ["a"])
        XCTAssertEqual(m.selected, "a", "a page-less addon is never selected")
        m.slots[CircleSlot.rightTop.rawValue] = "hud"
        XCTAssertTrue(m.circles(CircleSlot.right).isEmpty)
        XCTAssertEqual(m.placeable.map(\.id), ["a"], "settings do not offer it")
        m.apply(.transient(id: "hud", leading: [.icon("volume")], trailing: [.meter(0.5)], durationMs: 1500))
        m.apply(.addons([try summary("hud", .running), try summary("a", .running)]))
        XCTAssertNotNil(m.transient, "an addon list update keeps a running addon's transient")
        m.endTransient(m.transient!.seq)
        XCTAssertNil(m.transient)
    }

    func testCirclesShowOnlyAssignedRunningModules() throws {
        let m = AppModel()
        m.apply(.addons([try summary("a", .running), try summary("b", .disabled), try summary("c", .running)]))
        m.slots[CircleSlot.rightBottom.rawValue] = "a"
        m.slots[CircleSlot.rightTop.rawValue] = "c"
        m.slots[CircleSlot.bottomLeft.rawValue] = "b"
        m.slots[CircleSlot.bottomRight.rawValue] = "c"
        XCTAssertEqual(m.circles(CircleSlot.right).map { $0.0 }, [.rightTop, .rightBottom])
        XCTAssertEqual(CircleSlot.settingsOrder.count, CircleSlot.allCases.count, "every slot has a picker")
        XCTAssertEqual(m.circles(CircleSlot.bottom).map { $0.1.id }, ["c"], "a disabled module has no circle")
        m.showingList = true
        XCTAssertFalse(m.wantsKeyboard)
        m.show("c")
        XCTAssertEqual(m.selected, "c")
        XCTAssertFalse(m.showingList)
    }

    func testOpenTabRule() throws {
        let m = AppModel()
        m.apply(.addons([try summary("a", .running), try summary("b", .running), try summary("c", .disabled)]))
        m.show("b")
        // Last: nothing changes.
        m.panelClosed(now: 0)
        m.panelOpened(now: 100)
        XCTAssertEqual(m.selected, "b")
        // A fixed module, unless reopened within keepLastFor.
        m.openTab = OpenTab(start: .module("a"), keepLastFor: 10)
        m.panelClosed(now: 100)
        m.panelOpened(now: 105)
        XCTAssertEqual(m.selected, "b", "reopened within 10 s: the last one")
        m.panelClosed(now: 110)
        m.panelOpened(now: 121)
        XCTAssertEqual(m.selected, "a")
        // The list; a module that is not running leaves the last one.
        m.openTab = OpenTab(start: .list)
        m.panelOpened(now: 200)
        XCTAssertTrue(m.showingList)
        m.show("b")
        m.openTab = OpenTab(start: .module("c"))
        m.panelOpened(now: 300)
        XCTAssertEqual(m.selected, "b")
        XCTAssertEqual(OpenTab.start(stored: OpenTab(start: .module("x.y")).stored), .module("x.y"))
        XCTAssertEqual(OpenTab.start(stored: nil), .last)
    }

    func testAppUpdatePicksHighestReleaseWithDiskImage() throws {
        func release(_ tag: String, draft: Bool = false, assets: Bool = true) -> String {
            let dmg = "Pandore-\(tag)-macos-arm64.dmg"
            let list = assets ? """
                {"name":"\(dmg)","browser_download_url":"https://x/\(dmg)"},
                {"name":"\(dmg).sha256","browser_download_url":"https://x/\(dmg).sha256"}
                """ : ""
            return #"{"tag_name":"\#(tag)","draft":\#(draft),"assets":[\#(list)]}"#
        }
        let json = "[" + [release("v0.3.0", draft: true), release("v0.2.10"), release("v0.2.9"),
                          release("v0.4.0", assets: false), release("v1.0.0-rc1"), release("v0.1.0")].joined(separator: ",") + "]"
        let r = try XCTUnwrap(AppUpdate.newest(releasesJSON: Data(json.utf8), current: "0.1.1"))
        XCTAssertEqual(r.version, "0.2.10")
        XCTAssertEqual(r.sha256.absoluteString, "https://x/Pandore-v0.2.10-macos-arm64.dmg.sha256")
        XCTAssertNil(try AppUpdate.newest(releasesJSON: Data(json.utf8), current: "0.2.10"))
        XCTAssertTrue(AppUpdate.isNewer("0.10.0", than: "0.9.9"))
        XCTAssertFalse(AppUpdate.isNewer("1.0", than: "0.9.9"))
        XCTAssertEqual(AppUpdate.checksum(String(repeating: "Ab", count: 32) + "  Pandore.dmg\n"), String(repeating: "ab", count: 32))
        XCTAssertNil(AppUpdate.checksum("nothex  file"))
    }
}
