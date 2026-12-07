import SwiftUI

struct DocumentsScreen: View {
    @ObservedObject var session: PhoneSession
    let space: SpacesReadModelSpaceDto
    let project: SpacesReadModelProjectDto
    var open: String?
    @Environment(\.times) private var times
    @State private var status: String?
    @State private var creating = false
    @State private var opened: ProjectDocumentSummaryDto?
    @State private var created: String?

    private var readOnly: Bool { !space.editable }
    private var listed: HeldRead { .documents(spaceId: project.spaceId, projectId: project.sourceProjectId) }
    private var listing: QueryProjectDocumentsResponseDto? { session.held(listed) }

    var body: some View {
        FacetsList {
            if let reason = listing?.unavailableReason {
                Section("Documents status") {
                    Text(reason == .documentsNotYetAvailable ? "Documents are not yet available." : "The Project documents surface is unavailable.")
                }
            } else if let documents = listing?.documents {
                Section("Project documents") {
                    if documents.isEmpty {
                        Text(readOnly ? "No documents in this local copy." : "No documents yet. Create the first project document.")
                    }
                    ForEach(Array(documents.enumerated()), id: \.element.documentId) { index, document in
                        row(document, label: "\(project.name) document \(index + 1)")
                    }
                }
                StatusLine(words: status)
            }
        }
        .navigationTitle("Documents")
        .navigationDestination(item: $opened) { document in
            DocumentEditorScreen(session: session, space: space, project: project,
                                 document: listing?.documents.first { $0.documentId == document.documentId } ?? document,
                                 isNew: document.documentId == created)
                .modifier(HidesBar())
        }
        .toolbar {
            if !readOnly {
                Button(creating ? "Creating…" : "New document") { Task { await create() } }
                    .disabled(creating || listing == nil || listing?.unavailableReason != nil)
            }
        }
        .task {
            await session.hold(listed)
            guard let open else { return }
            if let document = listing?.documents.first(where: { $0.documentId == open && !$0.arriving }) {
                opened = document
            } else {
                status = "The requested document is missing or inaccessible. Select another document from the list."
            }
        }
    }

    private func row(_ document: ProjectDocumentSummaryDto, label: String) -> some View {
        let subtitle = document.arriving ? "Arriving"
            : document.updatedAt.map { "Updated \(times.words($0, .moment))" } ?? "Not saved yet"
        return Button { opened = document } label: {
            LabeledContent(label, value: subtitle)
        }
        .disabled(document.arriving)
        .accessibilityLabel(document.arriving ? label : "Open \(label)")
        .accessibilityValue(subtitle)
        .swipeActions {
            if !readOnly {
                Button("Delete", role: .destructive) { Task { await delete(document) } }
            }
        }
        .accessibilityActions {
            if !readOnly { Button("Delete \(label)") { Task { await delete(document) } } }
        }
    }

    private func create() async {
        creating = true
        defer { creating = false }
        guard let response = await session.createDocument(in: project) else { return }
        guard let document = response.document else {
            return status = response.unavailableReason.map(SpaceWords.refusal) ?? "Facets could not create a new document."
        }
        created = document.documentId
        opened = document
    }

    private func delete(_ document: ProjectDocumentSummaryDto) async {
        guard let result = await session.deleteDocument(document) else { return }
        status = result.status == .applied || result.status == .replayed ? "Document deleted." : "Facets could not delete that document."
        announce(status ?? "")
    }
}
