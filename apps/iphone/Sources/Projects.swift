import SwiftUI

struct ProjectsSection: View {
    @ObservedObject var session: PhoneSession
    let space: SpacesReadModelSpaceDto
    let projects: [SpacesReadModelProjectDto]
    @State private var naming = false
    @State private var status: String?

    private var canPublish: Bool { space.editable }

    var body: some View {
        Section("Projects in this Space") {
            ForEach(Array(projects.enumerated()), id: \.element.sourceProjectId) { index, project in
                NavigationLink(value: Destination(spaceId: space.spaceId, projectId: project.sourceProjectId)) {
                    HStack {
                        Text(project.name)
                        Spacer()
                        if project.isPinned { Text("Pinned").foregroundStyle(Tokens.Tint.secondary) }
                    }
                }
                .accessibilityActions {
                    if canPublish {
                        if index > 0 { Button("Move Earlier") { Task { await move(index, by: -1) } } }
                        if index < projects.count - 1 { Button("Move Later") { Task { await move(index, by: 1) } } }
                    }
                }
                .contextMenu {
                    if canPublish {
                        Button("Move Earlier") { Task { await move(index, by: -1) } }.disabled(index == 0)
                        Button("Move Later") { Task { await move(index, by: 1) } }.disabled(index == projects.count - 1)
                    }
                }
            }
            if canPublish {
                Button("New Project") { naming = true }
                    .accessibilityLabel("New Project in \(space.name)")
                    .sheet(isPresented: $naming) { NewProjectForm(session: session, spaceId: space.spaceId, first: projects.isEmpty).platformPrompts(session) }
            }
            StatusLine(words: status)
        }
    }

    private func move(_ index: Int, by step: Int) async {
        var ids = projects.map(\.sourceProjectId)
        let name = projects[index].name
        let direction = step < 0 ? "earlier" : "later"
        ids.swapAt(index, index + step)
        status = "Moving \(name) \(direction)."
        guard let result = await session.reorderProjects(in: space.spaceId, to: ids) else { return status = nil }
        switch result.status {
        case .applied, .replayed: status = "\(name) moved \(direction)."
        case .denied, .unavailable:
            let reason = result.denialReason ?? result.unavailableReason
            status = "\(reason.map(SpaceWords.refusal) ?? (result.status == .denied ? "Project reorder isn't allowed." : "Project reorder didn't go through.")) \(name) was not moved."
        }
    }
}

struct NewProjectForm: View {
    @ObservedObject var session: PhoneSession
    let spaceId: String
    @Environment(\.dismiss) private var dismiss
    @Binding private var name: String
    @State private var pinned: Bool
    @State private var status: String?
    @State private var creating = false
    @FocusState private var focused: Bool

    init(session: PhoneSession, spaceId: String, first: Bool) {
        self.session = session
        self.spaceId = spaceId
        _pinned = State(initialValue: first)
        _name = session.typed("new-project/\(spaceId)")
    }

    var body: some View {
        NavigationStack {
            FacetsForm {
                TextField("Project name", text: $name)
                    .focused($focused)
                    .disabled(creating)
                    .onSubmit { Task { await create() } }
                Toggle("Pin this Project", isOn: $pinned)
                StatusLine(words: status ?? (name.trimmingCharacters(in: .whitespaces).isEmpty ? "Enter a Project name before creating it." : nil))
            }
            .onChange(of: name) { status = nil }
            .navigationTitle("New Project")
            .navigationBarTitleDisplayMode(.inline)
            .onAppear {
                focused = true
                announce("Project name field ready.")
            }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() }.disabled(creating) }
                ToolbarItem(placement: .confirmationAction) {
                    Button(creating ? "Creating…" : "Create") { Task { await create() } }.accessibilityLabel(creating ? "Creating…" : "Create Project").disabled(creating)
                }
            }
        }
    }

    private func create() async {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else {
            status = "Project name is required."
            focused = true
            return
        }
        creating = true
        status = "Creating Project…"
        defer { creating = false }
        guard let response = await session.createProject(in: spaceId, named: name, pinned: pinned) else { return status = nil }
        switch response.status {
        case .applied, .replayed:
            announce("Created Project \(name).")
            self.name = ""
            dismiss()
        case .denied, .unavailable:
            let reason = response.status == .denied ? response.denialReason : response.unavailableReason
            status = reason.map(SpaceWords.refusal)
                ?? (response.status == .denied ? "Project creation isn't allowed." : "Project creation didn't go through.")
        }
    }
}

struct ProjectScreen: View {
    @ObservedObject var session: PhoneSession
    let spaceId: String
    let projectId: String
    @Environment(\.dismiss) private var dismiss
    @State private var jotting = false
    @State private var confirmingDelete = false

    var body: some View {
        let detail = session.detail(spaceId)
        let space = detail.space
        let project = detail.projects.first { $0.sourceProjectId == projectId && $0.isAccessible }
        FacetsList {
            if let space, let project {
                hub(space, project, roster: session.roster(spaceId))
            } else {
                StatePanel(title: "Project unavailable", systemImage: "exclamationmark.triangle", message: space == nil
                    ? "The parent Space could not be opened. Return to Home and try again."
                    : "The requested Project is missing or inaccessible. Return to the parent Space to recover.")
            }
        }
        .navigationTitle(project?.name ?? "Project")
        .toolbar {
            SearchButton(session: session, scope: project.map { SpaceScope(spaceId: spaceId, projectId: projectId, name: $0.name) })
            if let space, let project, space.editable {
                Menu {
                    Button("Delete Project", role: .destructive) { confirmingDelete = true }
                } label: {
                    Label("More", systemImage: "ellipsis.circle")
                }
                .confirmationDialog("Delete \(project.name)?", isPresented: $confirmingDelete, titleVisibility: .visible) {
                    Button("Delete \(project.name)", role: .destructive) { Task { await delete(project) } }
                    Button("Cancel", role: .cancel) {}
                } message: {
                    Text("\(project.name) and its documents are removed for every member of this Space. Its tasks, events and reminders stay in the Space, and its files stay in Space Files.")
                }
            }
        }
    }

    @ViewBuilder private func hub(_ space: SpacesReadModelSpaceDto, _ project: SpacesReadModelProjectDto,
                                       roster: Result<SpaceDetailReadModelDto, Unavailable>?) -> some View {
        let scope = SpaceScope(spaceId: spaceId, projectId: projectId, name: project.name)
        if !space.isActive {
            ReadOnlySection(space: space)
        } else {
            Section {
                Button("Scratch Pad") { jotting = true }
                    .sheet(isPresented: $jotting) { ScratchPad(session: session, space: space, project: project).platformPrompts(session) }
            }
        }
        Section("Views") {
            NavigationLink("Documents") { DocumentsScreen(session: session, space: space, project: project) }
            ForEach(OperationalKind.allCases) { kind in
                NavigationLink(kind.title) { OperationalScreen(session: session, scope: scope, kind: kind) }
            }
            NavigationLink("Files") { FilesScreen(session: session, scope: scope) }
            NavigationLink("Project timeline") { SpaceTimelineScreen(session: session, scope: scope) }
        }
        ProjectUnreadSection(session: session, spaceId: spaceId, projectId: projectId)
        Section("Space members") {
            switch roster {
            case let .failure(unavailable): Text(unavailable.words)
            case let .success(read):
                if read.members.isEmpty { Text("No members yet.") }
                ForEach(read.members, id: \.memberId) { member in
                    LabeledContent {
                        Text(roleWord(member.role))
                    } label: {
                        Text(member.name)
                        if let email = member.email { Text(email) }
                    }
                }
            case nil: EmptyView()
            }
        }
    }

    private func delete(_ project: SpacesReadModelProjectDto) async {
        guard let result = await session.deleteProject(project.sourceProjectId, in: spaceId) else { return }
        switch result.status {
        case .applied, .replayed:
            announce("Deleted Project \(project.name).")
            dismiss()
        case .denied, .unavailable:
            session.problem = (result.denialReason ?? result.unavailableReason).map(SpaceWords.refusal)
                ?? "Project deletion didn't go through. \(project.name) was not deleted."
        }
    }
}

struct ProjectUnreadSection: View {
    @ObservedObject var session: PhoneSession
    let spaceId: String
    let projectId: String

    var body: some View {
        let unread = session.today.notifications.filter {
            $0.readAt == nil && $0.spaceId == spaceId && NotificationWords($0).projectId == projectId
        }
        Section("Unread in this Project") {
            if unread.isEmpty { Text("No unread notifications.") }
            ForEach(unread, id: \.notificationId) { NotificationRow(session: session, notification: $0) }
        }
    }
}

struct ScratchDraft: Equatable {
    var text = ""
    var clientMutationId = mutationId("capture")
}

struct ScratchPad: View {
    @ObservedObject var session: PhoneSession
    let space: SpacesReadModelSpaceDto
    let project: SpacesReadModelProjectDto
    @Environment(\.dismiss) private var dismiss
    @Binding private var draft: ScratchDraft
    @State private var saving = false
    @State private var status: String?

    init(session: PhoneSession, space: SpacesReadModelSpaceDto, project: SpacesReadModelProjectDto) {
        self.session = session
        self.space = space
        self.project = project
        let key = Self.key(project)
        _draft = Binding(get: { session.scratchPads[key] ?? ScratchDraft() }, set: { session.scratchPads[key] = $0 })
    }

    private static func key(_ project: SpacesReadModelProjectDto) -> String { "\(project.spaceId)/\(project.sourceProjectId)" }

    var body: some View {
        NavigationStack {
            FacetsForm {
                Section {
                    TextField("Thought", text: $draft.text, axis: .vertical)
                        .lineLimit(4...)
                        .disabled(saving)
                        .accessibilityLabel("\(project.name) Scratch Pad capture")
                } footer: {
                    Text("Notes for \(project.name).")
                }
                StatusLine(words: status)
            }
            .navigationTitle("Scratch Pad")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Close") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(saving ? "Saving" : "Save") { Task { await save() } }
                        .accessibilityLabel(saving ? "Saving" : "Save to Scratch Pad")
                        .disabled(saving || draft.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
    }

    private func save() async {
        let thought = draft.text.trimmingCharacters(in: .whitespacesAndNewlines)
        saving = true
        defer { saving = false }
        guard let response = await session.saveToScratchPad(thought, space: space, project: project, clientMutationId: draft.clientMutationId) else { return }
        guard response.status == .applied else {
            return status = response.unavailableReason.map(SpaceWords.refusal) ?? "This capture couldn't be saved. Try again."
        }
        draft = ScratchDraft()
        status = response.message.isEmpty ? "Saved to Scratch Pad." : response.message
    }
}
