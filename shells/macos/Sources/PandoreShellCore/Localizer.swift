import Foundation

/// Turns host string keys into display text. Translations write named
/// parameters as `{name}`. A parameter value that is itself a host key (for
/// example a badge state) is translated too. A missing key shows as the key,
/// the same rule the core uses for addon strings.
public struct Localizer: Sendable {
    private let lookup: @Sendable (String) -> String?

    public init(lookup: @escaping @Sendable (String) -> String?) {
        self.lookup = lookup
    }

    /// Reads the compiled `Localizable.strings` of a bundle, in the user's language.
    public static func bundle(_ bundle: Bundle) -> Localizer {
        let missing = "\u{0}"
        return Localizer { key in
            let value = bundle.localizedString(forKey: key, value: missing, table: nil)
            return value == missing ? nil : value
        }
    }

    public func text(_ key: String, _ params: [(String, String)] = []) -> String {
        var out = lookup(key) ?? key
        for (name, value) in params {
            out = out.replacingOccurrences(of: "{\(name)}", with: lookup(value) ?? value)
        }
        return out
    }

    public func text(_ message: HostMessage) -> String {
        text(message.key, message.params.map { ($0.name, $0.value) })
    }
}
