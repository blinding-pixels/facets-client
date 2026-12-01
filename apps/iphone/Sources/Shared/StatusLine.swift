import SwiftUI

func announce(_ words: String) { AccessibilityNotification.Announcement(words).post() }

extension View {
    func accessibilityAnnouncement(_ words: String) -> some View {
        onChange(of: words) { _, words in
            if !words.isEmpty { announce(words) }
        }
    }
}

struct StatusLine: View {
    let words: String?
    @State private var opening: String?

    init(words: String?) {
        self.words = words
        _opening = State(initialValue: words)
    }

    var body: some View {
        if let words, !words.isEmpty {
            Text(words).font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
                .onChange(of: words, initial: true) {
                    if words != opening { announce(words) }
                    opening = nil
                }
        }
    }
}
