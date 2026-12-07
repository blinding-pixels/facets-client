import SwiftUI

struct Destination: Hashable {
    var spaceId: String
    var projectId: String?
    var surface = "hub"
    var itemId: String?
    var documentId: String?
    var fileId: String?

    init(spaceId: String, projectId: String? = nil, surface: String = "hub", itemId: String? = nil,
         documentId: String? = nil, fileId: String? = nil) {
        (self.spaceId, self.projectId, self.surface) = (spaceId, projectId, surface)
        (self.itemId, self.documentId, self.fileId) = (itemId, documentId, fileId)
    }

    static let quickThoughts = Destination(spaceId: "", surface: "quick-thoughts")
    var isHome: Bool { spaceId.isEmpty }

    init(_ target: SearchResultTargetDto) {
        switch target {
        case .homeSection:
            self = .quickThoughts
        case let .spaceOverview(spaceId, surface, itemId, _, fileId):
            self.init(spaceId: spaceId, surface: surface, itemId: itemId, fileId: fileId)
        case let .projectSurface(spaceId, projectId, surface, itemId, _, documentId, fileId):
            self.init(spaceId: spaceId, projectId: projectId, surface: surface, itemId: itemId,
                      documentId: documentId, fileId: fileId)
        }
    }
}

struct DestinationView: View {
    @ObservedObject var session: PhoneSession
    let destination: Destination

    var body: some View {
        if destination.isHome {
            homeBody
        } else {
            spaceBody
        }
    }

    @ViewBuilder private var homeBody: some View {
        switch destination.surface {
        case "spaces": FacetsList { SpacesSection(session: session) }.navigationTitle("Spaces")
        case "recent": RecentScreen(session: session)
        case "timeline": SpaceTimelineScreen(session: session, scope: .everySpace)
        case let surface where OperationalKind(rawValue: surface) != nil:
            OperationalScreen(session: session, scope: .everySpace, kind: OperationalKind(rawValue: surface)!)
        default: QuickThoughtsScreen(session: session)
        }
    }

    @ViewBuilder private var spaceBody: some View {
        let detail = session.detail(destination.spaceId)
        if let space = detail.space {
            screen(space, detail.projects)
        } else {
            StatePanel(title: "Not found", systemImage: "questionmark.folder", message: "This item doesn't exist anymore.")
        }
    }

    @ViewBuilder private func screen(_ space: SpacesReadModelSpaceDto, _ projects: [SpacesReadModelProjectDto]) -> some View {
        let project = destination.projectId.flatMap { id in projects.first { $0.sourceProjectId == id && $0.isAccessible } }
        let scope = SpaceScope(spaceId: space.spaceId, projectId: project?.sourceProjectId, name: project?.name ?? space.name)
        switch (destination.surface, project) {
        case ("documents", let project?):
            DocumentsScreen(session: session, space: space, project: project, open: destination.documentId)
        case ("members", nil) where space.isActive:
            MembersScreen(session: session, spaceId: space.spaceId)
        case ("members", nil):
            StatePanel(title: "Members unavailable", systemImage: "person.2.slash",
                       message: "This Space is a read-only copy on this iPhone, so its member list isn't shown.")
        case ("projects", nil):
            FacetsList { ProjectsSection(session: session, space: space, projects: projects) }.navigationTitle("Projects")
        case ("files", _):
            if let fileId = destination.fileId {
                FileDetailScreen(session: session, scope: scope, fileId: fileId, closed: !space.isActive)
            } else {
                FilesScreen(session: session, scope: scope)
            }
        case ("timeline", _):
            SpaceTimelineScreen(session: session, scope: scope)
        case let (surface, _) where OperationalKind(rawValue: surface) != nil:
            OperationalScreen(session: session, scope: scope, kind: OperationalKind(rawValue: surface)!, selected: destination.itemId)
        case (_, let project?):
            ProjectScreen(session: session, spaceId: space.spaceId, projectId: project.sourceProjectId)
        case (_, nil) where destination.projectId != nil:
            StatePanel(title: "Project unavailable", systemImage: "exclamationmark.triangle", message: "The requested Project is missing or inaccessible. Return to the parent Space to recover.")
        default:
            SpaceScreen(session: session, spaceId: space.spaceId)
        }
    }
}

struct QuickThoughtsScreen: View {
    @ObservedObject var session: PhoneSession

    var body: some View {
        FacetsList {
            if session.today.thoughts.isEmpty {
                Text("No quick thoughts yet.")
            } else {
                ForEach(session.today.thoughts, id: \.thoughtId) { QuickThoughtRow(session: session, thought: $0) }
            }
        }
        .navigationTitle("Quick thoughts")
    }
}

struct QuickThoughtRow: View {
    @ObservedObject var session: PhoneSession
    let thought: QuickThoughtDto

    var body: some View {
        Text(thought.text)
            .accessibilityIdentifier("quick-thought")
            .swipeActions { Button("Dismiss") { dismiss() } }
            .accessibilityAction(named: "Dismiss") { dismiss() }
    }

    private func dismiss() {
        Task { await session.dismissThought(thought.thoughtId) }
    }
}
