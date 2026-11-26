import AppKit
import PandoreShellCore
import SwiftUI

/// What a node needs from its surroundings.
struct TreeContext {
    let addonName: String
    let package: String
    let send: (WidgetEvent) -> Void
}

/// One `Node` as SwiftUI (SHELL-PLAN section 5). Spacing is the shell's
/// choice; no animation of tree changes.
struct NodeView: View {
    let node: Node
    let cx: TreeContext

    var body: some View {
        switch node {
        case let .column(children):
            VStack(alignment: .leading, spacing: 8) { kids(children) }
                .accessibilityElement(children: .contain)
        case let .row(children):
            HStack(spacing: 8) { kids(children) }
                .accessibilityElement(children: .contain)
        case let .scroll(child):
            ScrollView(.vertical) { NodeView(node: child, cx: cx).frame(maxWidth: .infinity, alignment: .leading) }
        case let .text(text, style):
            Text(verbatim: text)
                .font(font(style))
                .foregroundStyle(color(style.color))
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
        case let .button(id, label):
            Button { cx.send(WidgetEvent(node: id, kind: .press)) } label: { Text(verbatim: label) }
        case let .textInput(input):
            TextInputView(input: input, cx: cx).id(input.id)
        case let .image(path):
            ImageNode(path: path, cx: cx)
        case let .meter(value):
            ProgressView(value: min(max(value, 0), 1))
                .accessibilityLabel(Text(verbatim: cx.addonName))
                .accessibilityValue(Text(verbatim: L.text("shell.meter.value", [("percent", "\(Int((value * 100).rounded()))")])))
        case .spacer:
            Spacer(minLength: 0).accessibilityHidden(true)
        case let .header(leading, trailing):
            // Shown in the top band by the panel; the core refuses it elsewhere.
            HStack(spacing: 8) { kids(leading); Spacer(minLength: 0); kids(trailing) }
        }
    }

    private func kids(_ children: [Node]) -> some View {
        ForEach(children.indices, id: \.self) { NodeView(node: children[$0], cx: cx) }
    }

    private func font(_ s: Node.TextStyle) -> Font {
        let base: Font = switch s.size {
        case .small: .caption
        case .normal: .body
        case .large: .title3
        }
        let weighted = base.weight(s.weight == .bold ? .bold : .regular)
        return s.monospace ? weighted.monospaced() : weighted
    }

    private func color(_ c: Node.TextColor) -> Color {
        switch c {
        case .default: .primary
        case .secondary: .secondary
        case .error: Color(nsColor: .systemRed)
        }
    }
}

/// `text-input`: change on each edit, submit on Return (single line) or
/// Command-Return (multiline), focus and blur. While focused, a new tree
/// does not overwrite what the user types (SHELL-PLAN section 5).
private struct TextInputView: View {
    let input: Node.TextInput
    let cx: TreeContext
    @State private var text = ""
    @FocusState private var focused: Bool

    private var label: String { input.placeholder ?? L.text("shell.text-input.label") }

    var body: some View {
        field
            .focused($focused)
            .accessibilityLabel(Text(verbatim: label))
            .onAppear { text = input.value }
            .onChange(of: input.value) { _, new in
                if !focused { text = new }
            }
            .onChange(of: text) { _, new in
                if new != input.value { cx.send(WidgetEvent(node: input.id, kind: .change, value: new)) }
            }
            .onChange(of: focused) { _, now in
                cx.send(WidgetEvent(node: input.id, kind: now ? .focus : .blur))
            }
    }

    @ViewBuilder private var field: some View {
        if input.secure {
            SecureField(text: $text, prompt: Text(verbatim: label)) { Text(verbatim: label) }
                .onSubmit(submit)
        } else if input.multiline {
            TextEditor(text: $text)
                .font(.body)
                .frame(minHeight: 80)
                .scrollContentBackground(.hidden)
                .background(Color(nsColor: .textBackgroundColor).opacity(0.3))
                .overlay(alignment: .topLeading) {
                    if text.isEmpty {
                        Text(verbatim: label).foregroundStyle(.secondary).padding(4).allowsHitTesting(false)
                            .accessibilityHidden(true)
                    }
                }
                .onKeyPress(.return, phases: .down) { press in
                    guard press.modifiers.contains(.command) else { return .ignored }
                    submit()
                    return .handled
                }
        } else {
            TextField(text: $text, prompt: Text(verbatim: label)) { Text(verbatim: label) }
                .onSubmit(submit)
        }
    }

    private func submit() {
        cx.send(WidgetEvent(node: input.id, kind: .submit, value: text))
    }
}

/// `image`: a file of the addon package, at most the panel width.
private struct ImageNode: View {
    let path: String
    let cx: TreeContext

    var body: some View {
        let url = URL(fileURLWithPath: cx.package).appendingPathComponent(path)
        if let image = NSImage(contentsOf: url) {
            Image(nsImage: image).resizable().scaledToFit().frame(maxWidth: .infinity, maxHeight: 200)
                .accessibilityLabel(Text(verbatim: "\(cx.addonName), \(L.text("shell.image.label"))"))
        }
    }
}
