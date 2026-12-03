import PandoreShellCore
import SwiftUI

/// The Wings settings page (docs/DECISIONS.md, "Wings"). A small picture of
/// the closed notch, drawn like the circle picture of the Notch page, with
/// its 3 slots on each side. A click on a slot chooses it; under the picture,
/// the wings already there in priority order (drag to reorder, remove) and
/// the wings available from there (a click puts one there). The core checks
/// every place again.
struct WingsPage: View {
    let model: AppModel
    let send: (ShellInput) -> Void

    @State private var chosen = Slot(side: "right", n: 1)

    struct Slot: Hashable {
        let side: String
        let n: Int
        var place: String { "\(side)-\(n)" }
    }

    /// A declared wing of an installed addon, with where it is.
    struct Item: Identifiable {
        let addon: AddonSummary
        let wing: WingView
        let side: String?
        let slots: ClosedRange<Int>?
        var ref: WingRef { WingRef(id: addon.id, wing: wing.id) }
        var id: WingRef { ref }
        /// What a drag carries.
        var token: String { "\(addon.id)\n\(wing.id)" }
    }

    /// Every wing; the placed ones first, in priority order.
    private var items: [Item] {
        model.addons.flatMap { a in
            a.wings.map { w in
                let p = w.place.flatMap(Self.parse)
                return Item(addon: a, wing: w, side: p?.side, slots: p.map { $0.slot...($0.slot + w.size - 1) })
            }
        }
        .sorted { ($0.wing.priority ?? .max) < ($1.wing.priority ?? .max) }
    }

    private func here(_ slot: Slot) -> [Item] {
        items.filter { $0.side == slot.side && $0.slots?.contains(slot.n) == true }
    }

    /// Wings that fit from the chosen slot and do not start there already; a
    /// non-conditional one never shares a slot with another non-conditional.
    private var available: [Item] {
        items.filter { item in
            let range = chosen.n...(chosen.n + item.wing.size - 1)
            guard range.upperBound <= 3, !(item.side == chosen.side && item.slots?.lowerBound == chosen.n) else { return false }
            return item.wing.conditional || !items.contains { other in
                other.ref != item.ref && !other.wing.conditional && other.side == chosen.side
                    && other.slots?.overlaps(range) == true
            }
        }
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                Text(verbatim: L.text("shell.settings.page.wings")).font(.title.bold())
                WingsPreview(chosen: $chosen, here: here, drop: drop)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 28)
                    .background(Color.well, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.line, lineWidth: 1))
                if items.isEmpty {
                    Text(verbatim: L.text("shell.wings.empty")).foregroundStyle(.secondary).card()
                } else {
                    placedSection
                    availableSection
                }
            }
            .padding(28)
            .frame(maxWidth: 760, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
    }

    // MARK: sections

    private var placedSection: some View {
        let placed = here(chosen)
        return section(L.text("shell.wings.here", [("slot", Self.title(chosen.side, chosen.n...chosen.n))])) {
            if placed.isEmpty {
                Text(verbatim: L.text("shell.wings.nothing-here")).foregroundStyle(.secondary)
            }
            ForEach(Array(placed.enumerated()), id: \.element.id) { i, item in
                if i > 0 { Divider() }
                row(item, draggable: placed.count > 1) {
                    Button { send(.setWingPlace(id: item.addon.id, wing: item.wing.id, place: nil)) } label: {
                        Text(verbatim: L.text("shell.wings.remove"))
                    }
                }
                .dropDestination(for: String.self) { tokens, _ in
                    guard let token = tokens.first else { return false }
                    return move(token, before: item, among: placed)
                }
            }
            if placed.count > 1 {
                Text(verbatim: L.text("shell.wings.drag")).font(.callout).foregroundStyle(.secondary)
            }
        }
    }

    private var availableSection: some View {
        section(L.text("shell.wings.add")) {
            if available.isEmpty {
                Text(verbatim: L.text("shell.wings.nothing")).foregroundStyle(.secondary)
            }
            ForEach(Array(available.enumerated()), id: \.element.id) { i, item in
                if i > 0 { Divider() }
                row(item, draggable: false) {
                    Button { send(.setWingPlace(id: item.addon.id, wing: item.wing.id, place: chosen.place)) } label: {
                        Text(verbatim: L.text(item.slots == nil ? "shell.wings.put" : "shell.wings.move"))
                    }
                }
            }
        }
    }

    private func section<C: View>(_ title: String, @ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: title).font(.headline)
            VStack(alignment: .leading, spacing: 8) { content() }.card()
        }
    }

    /// The addon's tile, the wing name over its details, and an action.
    private func row(_ item: Item, draggable: Bool, @ViewBuilder action: () -> some View) -> some View {
        HStack(spacing: 12) {
            if draggable {
                Image(systemName: "line.3.horizontal")
                    .foregroundStyle(.tertiary)
                    .accessibilityHidden(true)
            }
            AddonTile(addon: item.addon, size: 30)
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: item.wing.name)
                Text(verbatim: detail(item)).font(.caption).foregroundStyle(.secondary)
            }
            Spacer(minLength: 8)
            action()
        }
        .contentShape(Rectangle())
        .draggable(item.token) {
            Text(verbatim: item.wing.name).padding(6).background(Color.cellHover, in: RoundedRectangle(cornerRadius: 6))
        }
    }

    /// The addon, the slot count, conditional, and where it is now.
    private func detail(_ item: Item) -> String {
        var parts = [item.addon.name, L.text("shell.wings.slots", [("count", String(item.wing.size))])]
        if item.wing.conditional { parts.append(L.text("shell.wings.conditional")) }
        if let side = item.side, let slots = item.slots { parts.append(Self.title(side, slots)) }
        return parts.joined(separator: " · ")
    }

    /// Puts the dragged wing just before `target` among the wings of the
    /// chosen slot; the other placed wings keep their places in the order.
    private func move(_ token: String, before target: Item, among placed: [Item]) -> Bool {
        guard let dragged = placed.first(where: { $0.token == token }), dragged.ref != target.ref else { return false }
        var local = placed.filter { $0.ref != dragged.ref }
        local.insert(dragged, at: local.firstIndex { $0.ref == target.ref } ?? local.endIndex)
        let mine = Set(placed.map(\.ref))
        var next = local.makeIterator()
        let order = items.filter { $0.slots != nil }.map { mine.contains($0.ref) ? next.next()!.ref : $0.ref }
        send(.setWingOrder(order))
        return true
    }

    /// A wing dropped on a slot of the picture: placed there and that slot
    /// chosen. The core refuses a place where it does not fit.
    private func drop(_ token: String, on slot: Slot) -> Bool {
        guard let item = items.first(where: { $0.token == token }) else { return false }
        chosen = slot
        guard !(item.side == slot.side && item.slots?.lowerBound == slot.n), slot.n + item.wing.size - 1 <= 3 else { return false }
        send(.setWingPlace(id: item.addon.id, wing: item.wing.id, place: slot.place))
        return true
    }

    static func parse(_ place: String) -> (side: String, slot: Int)? {
        let parts = place.split(separator: "-")
        guard parts.count == 2, let n = Int(parts[1]) else { return nil }
        return (String(parts[0]), n)
    }

    /// `Left 1`, `Right 2-3`.
    static func title(_ side: String, _ slots: ClosedRange<Int>) -> String {
        let range = slots.count == 1 ? "\(slots.lowerBound)" : "\(slots.lowerBound)-\(slots.upperBound)"
        return side == "left" ? L.text("shell.wings.left", [("slots", range)])
            : L.text("shell.wings.right", [("slots", range)])
    }
}

/// The closed notch, black, with its 3 slots on each side of the camera
/// housing. A slot shows the icon of its first wing, a count when it holds
/// more, or a dashed outline with a plus when empty; the chosen one has a ring.
private struct WingsPreview: View {
    @Binding var chosen: WingsPage.Slot
    let here: (WingsPage.Slot) -> [WingsPage.Item]
    let drop: (String, WingsPage.Slot) -> Bool
    @State private var target: WingsPage.Slot?

    private let d: CGFloat = 28
    private let gap: CGFloat = 6

    var body: some View {
        HStack(spacing: gap) {
            ForEach([3, 2, 1], id: \.self) { slot(WingsPage.Slot(side: "left", n: $0)) }
            // The camera housing.
            Capsule().fill(Color.cellHover)
                .frame(width: 70, height: 6)
                .padding(.horizontal, 10)
                .accessibilityHidden(true)
            ForEach([1, 2, 3], id: \.self) { slot(WingsPage.Slot(side: "right", n: $0)) }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(UnevenRoundedRectangle(bottomLeadingRadius: 14, bottomTrailingRadius: 14).fill(.black))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: L.text("shell.settings.page.wings")))
    }

    private func slot(_ s: WingsPage.Slot) -> some View {
        let wings = here(s)
        let selected = s == chosen
        let shape = RoundedRectangle(cornerRadius: 7, style: .continuous)
        return Group {
            ZStack(alignment: .topTrailing) {
                if let first = wings.first {
                    shape.fill(Color.cell)
                    AddonIcon(addon: first.addon, size: 14)
                        .foregroundStyle(Color.bone.opacity(first.wing.conditional ? 0.55 : 1))
                        .frame(width: d, height: d)
                    if wings.count > 1 {
                        Text(verbatim: "\(wings.count)")
                            .font(.system(size: 8, weight: .bold))
                            .foregroundStyle(Color.bone)
                            .padding(.horizontal, 3)
                            .background(Capsule().fill(Color.aegean))
                            .offset(x: 3, y: -3)
                    }
                } else {
                    shape.strokeBorder(Color.warmGrey, style: StrokeStyle(lineWidth: 1.5, dash: [3, 3]))
                    Image(systemName: "plus").font(.system(size: 10, weight: .semibold))
                        .foregroundStyle(Color.warmGrey)
                        .frame(width: d, height: d)
                }
                shape.strokeBorder(Color.bone, lineWidth: selected || target == s ? 2 : 0)
            }
            .frame(width: d, height: d)
            .scaleEffect(target == s ? 1.15 : 1)
            .animation(.easeOut(duration: 0.12), value: target)
            .contentShape(shape)
        }
        // A tap, not a Button: a Button keeps the mouse-down a drag starts from.
        .onTapGesture { chosen = s }
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { chosen = s }
        // Drag the first wing of a slot to another slot, or a wing from the lists below onto a slot.
        .modifier(DragIf(token: wings.first?.token, preview: wings.first.map { AnyView(AddonIcon(addon: $0.addon, size: 16)) }))
        .dropDestination(for: String.self) { tokens, _ in
            tokens.first.map { drop($0, s) } ?? false
        } isTargeted: { on in
            if on { target = s } else if target == s { target = nil }
        }
        .help(Text(verbatim: ([WingsPage.title(s.side, s.n...s.n)] + wings.map(\.wing.name)).joined(separator: " · ")))
        .accessibilityLabel(Text(verbatim: WingsPage.title(s.side, s.n...s.n)))
        .accessibilityValue(Text(verbatim: wings.map(\.wing.name).joined(separator: ", ")))
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// `.draggable` only when there is something to drag.
struct DragIf: ViewModifier {
    let token: String?
    let preview: AnyView?

    func body(content: Content) -> some View {
        if let token {
            content.draggable(token) { preview.padding(8).background(Color.cellHover, in: Circle()).foregroundStyle(Color.bone) }
        } else {
            content
        }
    }
}
