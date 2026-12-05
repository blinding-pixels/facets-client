import SwiftUI

struct SpacesSection: View {
    @ObservedObject var session: PhoneSession
    @State private var naming = false
    @State private var arriving: [String: String] = [:]

    var body: some View {
        Section("Spaces") {
            if session.today.spaces.isEmpty {
                Text("No Spaces yet.")
            }
            ForEach(session.today.spaces, id: \.spaceId) { space in
                let today = session.today.todayWords(space)
                NavigationLink {
                    SpaceScreen(session: session, spaceId: space.spaceId)
                } label: {
                    LabeledContent {
                        Text([space.tag, today].compactMap { $0 }.joined(separator: " · "))
                    } label: {
                        Text(space.name).accessibilityIdentifier("space-name")
                    }
                }
                .accessibilityLabel(space.rowLabel)
                .accessibilityValue(today ?? "")
            }
            NavigationLink("Pending invites") { ReceivedInvitesScreen(session: session) }
                .onChange(of: session.revision) { announceArrivals() }
            Button("New Space") { naming = true }
                .sheet(isPresented: $naming) { NewSpaceForm(session: session).platformPrompts(session) }
        }
    }

    private func announceArrivals() {
        let now = Dictionary(session.today.spaces.filter { $0.lifecycleStatus.documentInstall != nil }.map { ($0.spaceId, $0.name) },
                             uniquingKeysWith: { first, _ in first })
        let joining = now.filter { arriving[$0.key] == nil }.map { "Joining \($0.value)." }
        let ready = session.today.spaces.filter { arriving[$0.spaceId] != nil && now[$0.spaceId] == nil }.map { "\($0.name) is ready." }
        arriving = now
        if !(joining + ready).isEmpty { announce((joining + ready).joined(separator: " ")) }
    }
}

struct NewSpaceForm: View {
    @ObservedObject var session: PhoneSession
    @Environment(\.dismiss) private var dismiss
    @Binding private var name: String
    @State private var status: String?
    @State private var creating = false
    @FocusState private var focused: Bool

    init(session: PhoneSession) {
        self.session = session
        _name = session.typed("new-space")
    }

    var body: some View {
        NavigationStack {
            FacetsForm {
                TextField("Space name", text: $name)
                    .focused($focused)
                    .disabled(creating)
                    .submitLabel(.done)
                    .onSubmit { Task { await create() } }
                StatusLine(words: status ?? (name.trimmingCharacters(in: .whitespaces).isEmpty ? "Enter a Space name before creating it." : nil))
            }
            .onChange(of: name) { status = nil }
            .navigationTitle("New Space")
            .navigationBarTitleDisplayMode(.inline)
            .onAppear { focused = true }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }.disabled(creating)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(creating ? "Creating…" : "Create Space") { Task { await create() } }.disabled(creating)
                }
            }
        }
    }

    private func create() async {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else {
            status = "Space name is required."
            focused = true
            return
        }
        creating = true
        status = "Creating Space…"
        defer { creating = false }
        let spaceId = await session.createSpace(named: name)
        guard session.problem == nil else { return status = nil }
        guard spaceId != nil else {
            return status = "The Space was created but couldn't be opened. Find it in the Spaces list."
        }
        announce("Created Space \(name).")
        self.name = ""
        dismiss()
    }
}
