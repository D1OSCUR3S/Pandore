import SwiftUI

/// Shell strings. Every visible string goes through here.
func localized(_ key: String) -> String {
    Bundle.module.localizedString(forKey: key, value: nil, table: nil)
}

@MainActor
final class PanelState: ObservableObject {
    @Published var expanded = false
    @Published var notchHeight: CGFloat = 0
}

struct NotchView: View {
    @ObservedObject var bridge: HostBridge
    @ObservedObject var state: PanelState

    var body: some View {
        ZStack(alignment: .top) {
            UnevenRoundedRectangle(bottomLeadingRadius: 12, bottomTrailingRadius: 12)
                .fill(.black)
            if state.expanded {
                content
                    .padding(.top, state.notchHeight + 6)
                    .padding(.horizontal, 12)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(localized("shell.panel.label"))
        .preferredColorScheme(.dark)
    }

    @ViewBuilder private var content: some View {
        if let key = bridge.errorKey {
            Text(verbatim: localized(key)).foregroundStyle(.white)
        } else if let tree = bridge.tree {
            NodeView(node: tree) { bridge.send(node: $0, kind: $1) }
        }
    }
}

/// Maps each node to a native control. Text is already localized by the host,
/// so it is shown verbatim.
struct NodeView: View {
    let node: Node
    let send: (String, String) -> Void

    var body: some View {
        switch node {
        case .column(let children):
            VStack(spacing: 6) { ForEach(children.indices, id: \.self) { NodeView(node: children[$0], send: send) } }
        case .row(let children):
            HStack(spacing: 6) { ForEach(children.indices, id: \.self) { NodeView(node: children[$0], send: send) } }
        case .text(let text):
            Text(verbatim: text).foregroundStyle(.white)
        case .button(let id, let text):
            Button { send(id, "press") } label: { Text(verbatim: text) }
        }
    }
}
