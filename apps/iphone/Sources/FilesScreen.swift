import SwiftUI

enum FilesWords {
    static func refusal(_ reason: FilesUnavailableReasonDto) -> String {
        switch reason {
        case .locked: "Unlock Facets to access files."
        case .deferred: "Files will appear once Facets finishes setting up this Space."
        case .pickerDismissed: "No file was chosen."
        case .materializationRequired: "Download this file to this iPhone to open it."
        case .tooLarge: "This file is too large to add."
        case .quotaDenied: "This Space is out of file storage."
        case .uploadDenied: "This upload was not allowed."
        case .deleteDenied: "This delete was not allowed."
        case .providerDenied: "Facets couldn't complete that file action."
        case .cloudDenied: "Cloud storage didn't accept this file. Try again later."
        case .cloudUnavailable: "Cloud storage isn't available right now."
        case .originalUploading: "The original is still uploading from the device that added it. It will open once the upload finishes."
        case .spaceClosed: "This Space is closed, so only files already on this iPhone can be opened."
        case .unavailable: "Files aren't available right now."
        }
    }

    static func failure(_ status: FilesActionStatusDto, _ reason: FilesUnavailableReasonDto?) -> String {
        if let reason { return refusal(reason) }
        switch status {
        case .quotaDenied: return refusal(.quotaDenied)
        case .uploadDenied: return refusal(.uploadDenied)
        case .deleteDenied: return refusal(.deleteDenied)
        case .providerDenied: return refusal(.providerDenied)
        case .cloudDenied: return refusal(.cloudDenied)
        case .applied, .unavailable: return refusal(.unavailable)
        }
    }

    static func storage(_ file: FilesManifestSummaryDto) -> String? {
        guard file.uploadState == .durable else { return nil }
        return switch file.materializationState {
        case .materialized: "On this iPhone"
        case .evictionPending: "Removing from this iPhone"
        case .revoked: "No longer shared"
        case .notMaterialized: "Not on this iPhone"
        }
    }

    static func upload(_ file: FilesManifestSummaryDto) -> String {
        switch file.uploadState {
        case .pending: "Waiting to upload"
        case .uploading: file.uploadProgressPercent.map { "Uploading \($0)%" } ?? "Uploading"
        case .finalizing: "Finishing upload"
        case .retryable: "Upload will retry"
        case .failedClosed: "Upload failed"
        case .durable: "Uploaded"
        }
    }

    static func stage(_ file: FilesManifestSummaryDto) -> String? {
        let name = file.displayName
        switch file.uploadState {
        case .pending: return "Added \(name). Waiting to upload."
        case .uploading: return "Uploading \(name)."
        case .finalizing: return "Finishing upload for \(name)."
        case .retryable: return "Upload for \(name) will retry."
        case .failedClosed: return "Upload could not complete for \(name)."
        case .durable: return nil
        }
    }

    static func size(_ bytes: UInt64) -> String { ByteCountFormatter.string(fromByteCount: Int64(bytes), countStyle: .binary) }

    static func updated(_ iso: String, _ times: Times) -> String { times.words(iso, .moment) }
}

struct FilesScreen: View {
    @ObservedObject var session: PhoneSession
    let scope: SpaceScope
    @State private var status: String?
    @State private var adding = false
    @State private var followed: (fileId: String, generation: UInt64)?

    private var listing: QueryProjectFilesResponseDto? { session.held(.files(spaceId: scope.spaceId, projectId: scope.projectId)) }
    private var followedFile: FilesManifestSummaryDto? { followed.flatMap { followed in listing?.files.first { $0.fileId == followed.fileId } } }
    private var space: SpacesReadModelSpaceDto? { session.today.spaces.first { $0.spaceId == scope.spaceId } }
    private var readOnly: Bool { space?.editable != true }

    var body: some View {
        FacetsList {
            if let reason = listing?.unavailableReason {
                Section("Files status") {
                    Text(FilesWords.refusal(reason))
                    if space?.isActive == true { Button("Retry") { Task { await session.loadToday() } } }
                }
            } else if let files = listing?.files {
                if files.isEmpty {
                    Section("No files yet") {
                        Text(readOnly ? "No files were kept in this copy."
                             : status ?? (adding ? "Adding your file…" : "Add a file to this \(scope.projectId == nil ? "Space" : "Project")."))
                    }
                } else {
                    Section("Shared files") {
                        ForEach(files, id: \.fileId) { file in
                            NavigationLink(value: Destination(spaceId: scope.spaceId, projectId: scope.projectId,
                                                              surface: "files", fileId: file.fileId)) { FileRow(file: file) }
                        }
                    }
                    StatusLine(words: status)
                }
            }
        }
        .navigationTitle("Files")
        .toolbar {
            if !readOnly {
                Button(adding ? "Preparing…" : "Add file") { Task { await add() } }
                    .disabled(adding || listing == nil || listing?.unavailableReason != nil)
            }
        }
        .task { await session.hold(.files(spaceId: scope.spaceId, projectId: scope.projectId)) }
        .onChange(of: followedFile?.uploadStateGeneration) {
            guard let file = followedFile, let generation = file.uploadStateGeneration, let followed, generation > followed.generation else { return }
            self.followed = (file.fileId, generation)
            if let words = FilesWords.stage(file) { status = words }
        }
    }

    private func add() async {
        adding = true
        status = "Uploading the file…"
        defer { adding = false }
        guard let response = await session.addFile(to: scope) else { return status = nil }
        if response.unavailableReason == .pickerDismissed { return status = nil }
        guard response.status == .applied else {
            return status = FilesWords.failure(response.status, response.unavailableReason)
        }
        guard let file = response.file else { return status = "Facets could not confirm the added file." }
        followed = (file.fileId, file.uploadStateGeneration ?? 0)
        status = FilesWords.stage(file) ?? "Added \(file.displayName)."
    }
}

struct FileRow: View {
    let file: FilesManifestSummaryDto
    @Environment(\.times) private var times

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(file.displayName).font(Tokens.Typeface.emphasis)
            Text(FilesWords.size(file.plaintextSizeBytes))
            Text([FilesWords.storage(file), "Updated \(FilesWords.updated(file.updatedAt, times))"].compactMap { $0 }.joined(separator: " · "))
                .foregroundStyle(Tokens.Tint.secondary)
            Text(FilesWords.upload(file)).foregroundStyle(Tokens.Tint.secondary)
            switch file.uploadState {
            case .uploading, .finalizing:
                ProgressView(value: Double(file.uploadState == .finalizing ? 100 : file.uploadProgressPercent ?? 0), total: 100)
                    .accessibilityLabel("\(file.displayName): upload progress")
            default:
                EmptyView()
            }
        }
        .font(Tokens.Typeface.rowDetail)
    }
}

struct FileDetailScreen: View {
    @ObservedObject var session: PhoneSession
    let scope: SpaceScope
    let fileId: String
    let closed: Bool
    @Environment(\.dismiss) private var dismiss
    @Environment(\.times) private var times
    @State private var status: String?
    @State private var busy: String?
    @State private var deleting: FilesDeleteConfirmationSummaryDto?

    private var listed: HeldRead { .files(spaceId: scope.spaceId, projectId: scope.projectId) }
    private var file: FilesManifestSummaryDto? { (session.held(listed) as QueryProjectFilesResponseDto?)?.files.first { $0.fileId == fileId } }
    private var preview: HeldRead? { file.map { HeldRead.preview(fileId: $0.fileId, spaceId: $0.spaceId, projectId: $0.sourceProjectId) } }
    private var decision: FilesPreviewDecisionResponseDto? { preview.flatMap { session.held($0) } }
    private var projects: [SpacesReadModelProjectDto] { session.detail(scope.spaceId).projects.filter(\.isAccessible) }

    var body: some View {
        FacetsList {
            if let file {
                details(file)
                actions(file)
            } else {
                Text("The requested file is missing or inaccessible. Select another file from the list.")
            }
        }
        .navigationTitle(file?.displayName ?? "File details")
        .task(id: preview) {
            await session.hold(listed)
            if let preview { await session.hold(preview) }
        }
        .confirmationDialog(deleting.map { "Permanently delete \($0.displayName)?" } ?? "",
                            isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
                            titleVisibility: .visible) {
            Button(busy == "delete" ? "Deleting…" : "Continue", role: .destructive) { Task { await delete() } }
            Button("Cancel", role: .cancel) { status = nil }
        } message: {
            Text(deleting.map(Self.impact) ?? "")
        }
    }

    @ViewBuilder private func details(_ file: FilesManifestSummaryDto) -> some View {
        Section {
            LabeledContent("Size", value: FilesWords.size(file.plaintextSizeBytes))
            if let storage = FilesWords.storage(file) { LabeledContent("Storage", value: storage) }
            LabeledContent("Upload", value: FilesWords.upload(file))
            LabeledContent("Media type", value: file.declaredMediaType ?? file.extensionHint ?? "Unknown")
            LabeledContent("Updated", value: FilesWords.updated(file.updatedAt, times))
        }
        Section("Opening") {
            Text(opening)
            if decision?.quarantineRequired == true {
                Label("Check it before opening.", systemImage: "exclamationmark.shield")
            }
        }
        Section("Project tags") {
            if file.associatedProjects.isEmpty { Text("No Project tags.") }
            ForEach(file.associatedProjects, id: \.projectId) { Text($0.name) }
            let addable = projects.filter { project in !file.associatedProjectIds.contains(project.sourceProjectId) }
            if !closed, file.permittedActions.contains(.addToProject), !addable.isEmpty {
                Menu(busy == "add" ? "Adding…" : "Add to Project") {
                    ForEach(addable, id: \.sourceProjectId) { project in
                        Button(project.name) { Task { await act("add", "Associating \(file.displayName) with a Project.") {
                            await session.addFile(file, toProject: project.sourceProjectId)
                        } done: { "Associated \(file.displayName) with \(project.name)." } } }
                    }
                }
            }
        }
    }

    @ViewBuilder private func actions(_ file: FilesManifestSummaryDto) -> some View {
        Section {
            if !closed || file.materializationState == .materialized {
                if file.materializationState != .materialized && !closed {
                    Button(busy == "download" ? "Downloading…" : "Download to this iPhone") { Task { await download(file) } }
                }
                Button(busy == "open" ? "Opening…" : "Open") { Task { await act("open", "Opening \(file.displayName).") {
                    await session.openFile(file)
                } done: { "Opened \(file.displayName)." } } }
                .disabled(decision?.openExternallyAllowed != true)
                Button(busy == "export" ? "Exporting…" : "Export") { Task { await act("export", "Exporting the file…") {
                    await session.exportFile(file)
                } done: { "Exported \(file.displayName). It's in the Files app, On My iPhone, Facets, Facets Exports." } } }
                .disabled(decision?.exportAllowed != true)
            }
            if !closed {
                if file.uploadState == .durable {
                    NavigationLink("Share link") {
                        ShareLinkSheet(session: session, file: file)
                    }
                }
                if let projectId = scope.projectId, file.permittedActions.contains(.removeFromProject) {
                    Button(busy == "remove" ? "Removing…" : "Remove from Project") { Task { await act("remove", "Removing \(file.displayName) from this Project.") {
                        await session.removeFile(file, fromProject: projectId)
                    } done: { "Removed \(file.displayName) from this Project." } } }
                }
                if file.permittedActions.contains(.withdrawUpload) {
                    Button(busy == "withdraw" ? "Withdrawing…" : "Withdraw upload", role: .destructive) { Task { await act("withdraw", "Withdrawing the upload of \(file.displayName).") {
                        await session.withdrawUpload(file)
                    } done: { "Withdrew the upload of \(file.displayName)." } } }
                }
                if file.permittedActions.contains(.deletePermanently) {
                    Button(busy == "prepare" ? "Preparing delete…" : file.uploadState == .durable ? "Delete file permanently" : "Delete failed upload",
                           role: .destructive) { Task { await prepareDelete(file) } }
                }
            }
        }
        .disabled(busy != nil)
        StatusLine(words: status)
    }

    private var opening: String {
        guard let decision else { return "" }
        if let reason = decision.unavailableReason { return FilesWords.refusal(reason) }
        switch decision.previewDisposition {
        case .inApp: return "Opens in Facets."
        case .blocked: return "This file type can't be opened from Facets."
        case .externalOnly: return "Opens in another app."
        }
    }

    static func impact(_ summary: FilesDeleteConfirmationSummaryDto) -> String {
        var words = "This deletes the file for everyone in this Space."
        if !summary.otherAssociatedProjects.isEmpty {
            words += " It's also in \(summary.otherAssociatedProjects.map(\.name).joined(separator: ", "))."
        }
        let titles = summary.usedInDocuments.map { "'\($0.title ?? "Untitled document")'" }
        if titles.count == 1 {
            words += " This file is used in the document \(titles[0]), deleting it here will remove it from that document as well."
        } else if titles.count > 1 {
            words += " This file is used in the documents \(titles.formatted(.list(type: .and))), deleting it here will remove it from those documents as well."
        }
        return words
    }

    private func act(_ name: String, _ progress: String, _ run: () async -> FilesActionResultDto?, done: () -> String) async {
        busy = name
        status = progress
        defer { busy = nil }
        guard let result = await run() else { return status = nil }
        status = result.status == .applied ? done() : FilesWords.failure(result.status, result.unavailableReason)
    }

    private func download(_ file: FilesManifestSummaryDto) async {
        busy = "download"
        status = "Downloading the file…"
        defer { busy = nil }
        guard let response = await session.materialize(file) else { return status = nil }
        guard let downloaded = response.file else {
            return status = response.unavailableReason.map(FilesWords.refusal) ?? "Facets couldn't download that file."
        }
        status = "Downloaded \(downloaded.displayName) to this iPhone."
    }

    private func prepareDelete(_ file: FilesManifestSummaryDto) async {
        busy = "prepare"
        status = "Preparing delete summary for \(file.displayName)."
        defer { busy = nil }
        guard let response = await session.prepareDelete(file) else { return status = nil }
        guard let summary = response.summary else {
            return status = response.unavailableReason.map(FilesWords.refusal) ?? "Facets could not prepare the delete confirmation."
        }
        deleting = summary
        status = "Review permanent delete summary for \(file.displayName)."
    }

    private func delete() async {
        guard let file else { return }
        busy = "delete"
        status = "Deleting \(file.displayName)."
        defer { busy = nil; deleting = nil }
        guard let result = await session.deletePermanently(file) else { return status = nil }
        guard result.status == .applied else { return status = FilesWords.failure(result.status, result.unavailableReason) }
        announce("Deleted \(file.displayName).")
        dismiss()
    }
}
