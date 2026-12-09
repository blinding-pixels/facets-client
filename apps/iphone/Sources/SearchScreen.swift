import SwiftUI

struct SearchButton: View {
    @ObservedObject var session: PhoneSession
    var scope: SpaceScope?
    @State private var open = false

    var body: some View {
        Button { open = true } label: { Image(systemName: "magnifyingglass") }
            .accessibilityLabel("Search")
            .keyboardShortcut("k", modifiers: .command)
            .sheet(isPresented: $open) { SearchScreen(session: session, scope: scope).platformPrompts(session) }
    }
}

struct SearchScreen: View {
    @ObservedObject var session: PhoneSession
    let scope: SpaceScope?
    @Environment(\.dismiss) private var dismiss
    @State private var query = ""
    @State private var results: Result<[SearchResultDto], Unavailable>?
    @State private var path: [Destination] = []

    private static let kinds: Set<String> = ["space", "project", "task", "event", "reminder", "thought", "document", "file"]

    var body: some View {
        NavigationStack(path: $path) {
            FacetsList {
                switch results {
                case nil:
                    Text("Start typing to search across your Spaces and Projects.")
                case let .failure(unavailable)?:
                    Text(unavailable.words)
                case let .success(found)? where found.isEmpty:
                    Text("No results matched that search.")
                case let .success(found)?:
                    ForEach(found, id: \.id) { result in
                        NavigationLink(value: Destination(result.target)) { row(result) }
                    }
                }
            }
            .navigationTitle("Search across Facets")
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "Type to search across Facets")
            .navigationDestination(for: Destination.self) { DestinationView(session: session, destination: $0) }
            .environment(\.openPlace) { path.append($0) }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Close") { dismiss() }.accessibilityLabel("Close search") }
            }
            .task(id: query) {
                let query = query.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !query.isEmpty else { return results = nil }
                let found = await session.search(query, from: scope).map { $0.filter { Self.kinds.contains($0.kind) } }
                guard !Task.isCancelled else { return }
                results = found
                if case let .success(found)? = results { announce(found.isEmpty ? "No results matched that search." : "\(found.count) results") }
            }
        }
    }

    private func row(_ result: SearchResultDto) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(result.title).font(Tokens.Typeface.emphasis)
            Text(result.subtitle ?? result.kind.capitalized).font(Tokens.Typeface.rowDetail).foregroundStyle(Tokens.Tint.secondary)
            if let snippet = result.snippet {
                Text(Self.highlighted(snippet)).accessibilityLabel("Match: \(snippet.text)")
            }
        }
    }

    static func highlighted(_ snippet: SearchResultSnippetDto) -> AttributedString {
        var text = AttributedString(snippet.text)
        let utf16 = snippet.text.utf16
        for range in snippet.matchedRanges {
            let lower = min(Int(range.start), utf16.count), upper = min(Int(range.end), utf16.count)
            guard lower < upper,
                  let from = AttributedString.Index(String.Index(utf16Offset: lower, in: snippet.text), within: text),
                  let to = AttributedString.Index(String.Index(utf16Offset: upper, in: snippet.text), within: text) else { continue }
            text[from..<to].inlinePresentationIntent = .stronglyEmphasized
        }
        return text
    }
}
