import Foundation

extension PhoneSession {
    func documents(spaceId: String, projectId: String) async -> QueryProjectDocumentsResponseDto? {
        await read(or: "The Project documents surface is unavailable.") {
            try await host.facetsDocumentsListProjectDocuments(request: .init(spaceId: spaceId, sourceProjectId: projectId))
        }.value
    }

    func createDocument(in project: SpacesReadModelProjectDto) async -> CreateProjectDocumentResponseDto? {
        await read(or: "Facets could not create a new document.", reloads: true) {
            try await host.facetsDocumentsCreateProjectDocument(request: .init(spaceId: project.spaceId, sourceProjectId: project.sourceProjectId))
        }.value
    }

    func deleteDocument(_ document: ProjectDocumentSummaryDto) async -> DocumentMutationResultDto? {
        await read(or: "Facets could not delete that document.", reloads: true) {
            try await host.facetsDocumentsDeleteProjectDocument(request: .init(
                scope: .init(spaceId: document.spaceId, sourceProjectId: document.sourceProjectId, documentId: document.documentId),
                clientMutationId: mutationId("documents-delete")))
        }.value
    }

    func documentEditorSend(_ command: String, _ requestJson: String) async -> Result<String, Unavailable> {
        await read(onScreen: true) { try await host.documentEditorSend(command: command, requestJson: requestJson) }
    }

    func fileEmbed(spaceId: String, fileId: String, original: Bool) async -> FileEmbedData? {
        await read { try await host.fileEmbed(spaceId: spaceId, fileId: fileId, original: original) }.value ?? nil
    }
}
