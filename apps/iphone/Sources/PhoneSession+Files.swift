import Foundation

extension PhoneSession {
    func files(spaceId: String, projectId: String?) async -> QueryProjectFilesResponseDto? {
        await read(or: "Files aren't available right now.") {
            if let projectId {
                return try await host.facetsFilesQueryProjectFiles(request: .init(
                    spaceId: spaceId, sourceProjectId: projectId))
            }
            return try await host.facetsFilesQuerySpaceFiles(request: .init(spaceId: spaceId))
        }.value
    }

    func addFile(to scope: SpaceScope) async -> RequestProjectFileUploadResponseDto? {
        await read(or: "Facets could not add the selected file.", reloads: true) {
            if let projectId = scope.projectId {
                return try await host.facetsFilesRequestProjectFileUpload(request: .init(
                    spaceId: scope.spaceId, sourceProjectId: projectId,
                    clientMutationId: mutationId("files-project-upload")))
            }
            return try await host.facetsFilesRequestSpaceFileUpload(request: .init(
                spaceId: scope.spaceId, clientMutationId: mutationId("files-space-upload")))
        }.value
    }

    func previewDecision(_ file: FilesFileIdentityDto) async -> FilesPreviewDecisionResponseDto? {
        await read { try await host.facetsFilesPreviewDecision(request: file) }.value
    }

    func materialize(_ file: FilesManifestSummaryDto) async -> FilesMaterializeResponseDto? {
        await read(or: "Facets couldn't download that file.", reloads: true) { try await host.facetsFilesMaterialize(request: file.identity) }.value
    }

    func openFile(_ file: FilesManifestSummaryDto) async -> FilesActionResultDto? {
        await read(or: "External open is unavailable for the selected file.", reloads: true) { try await host.facetsFilesOpenExternally(request: file.identity) }.value
    }

    func exportFile(_ file: FilesManifestSummaryDto) async -> FilesActionResultDto? {
        await read(or: "Export is unavailable for the selected file.", reloads: true) { try await host.facetsFilesExport(request: file.identity) }.value
    }

    func addFile(_ file: FilesManifestSummaryDto, toProject projectId: String) async -> FilesActionResultDto? {
        await read(or: "Facets couldn't add the file to that Project.", reloads: true) {
            try await host.facetsFilesAssociateFileWithProject(request: .init(
                spaceId: file.spaceId, fileId: file.fileId, projectId: projectId,
                clientMutationId: mutationId("files-associate-project")))
        }.value
    }

    func removeFile(_ file: FilesManifestSummaryDto, fromProject projectId: String) async -> FilesActionResultDto? {
        await read(or: "Facets could not remove the file from this Project.", reloads: true) {
            try await host.facetsFilesRemoveFileFromProject(request: .init(
                spaceId: file.spaceId, fileId: file.fileId, projectId: projectId,
                clientMutationId: mutationId("files-remove-project")))
        }.value
    }

    func createShareLink(_ file: FilesManifestSummaryDto, access: FileShareAccessDto, days: UInt32, password: String?) async -> FileShareLinkUrlResponseDto? {
        await read(or: "Facets couldn't make the link.") {
            try await host.facetsFilesCreateShareLink(request: .init(
                spaceId: file.spaceId, fileId: file.fileId, access: access, expiresInDays: days, password: password))
        }.value
    }

    func shareLinks(_ file: FilesManifestSummaryDto) async -> FileShareLinksResponseDto? {
        await read(or: "Facets couldn't list this file's links.") {
            try await host.facetsFilesShareLinks(request: .init(spaceId: file.spaceId, fileId: file.fileId))
        }.value
    }

    func copyShareLink(spaceId: String, shareId: String) async -> FileShareLinkUrlResponseDto? {
        await read(or: "Facets couldn't copy the link.") {
            try await host.facetsFilesCopyShareLink(request: .init(spaceId: spaceId, shareId: shareId))
        }.value
    }

    func revokeShareLink(spaceId: String, shareId: String) async -> FileShareLinkRevokeResponseDto? {
        await read(or: "Facets couldn't revoke the link.") {
            try await host.facetsFilesRevokeShareLink(request: .init(spaceId: spaceId, shareId: shareId))
        }.value
    }

    func withdrawUpload(_ file: FilesManifestSummaryDto) async -> FilesActionResultDto? {
        await read(or: "Facets could not withdraw the upload.", reloads: true) {
            try await host.facetsFilesWithdrawUpload(request: file.deletion("files-withdraw-upload"))
        }.value
    }

    func prepareDelete(_ file: FilesManifestSummaryDto) async -> PrepareDeleteResponseDto? {
        await read(or: "Facets could not prepare the delete confirmation.", reloads: true) {
            try await host.facetsFilesPrepareDelete(request: .init(fileId: file.fileId, spaceId: file.spaceId, sourceProjectId: file.sourceProjectId))
        }.value
    }

    func deletePermanently(_ file: FilesManifestSummaryDto) async -> FilesActionResultDto? {
        await read(or: "Delete is unavailable for the selected file.", reloads: true) {
            try await host.facetsFilesDeletePermanently(request: file.deletion("files-delete-permanent"))
        }.value
    }
}

extension FilesManifestSummaryDto {
    var identity: FilesFileIdentityDto { .init(fileId: fileId, spaceId: spaceId, sourceProjectId: sourceProjectId) }

    func deletion(_ prefix: String) -> FilesDeleteRequestDto {
        .init(fileId: fileId, spaceId: spaceId, sourceProjectId: sourceProjectId, clientMutationId: mutationId(prefix))
    }
}
