import SwiftUI

struct BackupView: View {
    @ObservedObject var session: PhoneSession
    let linked: Bool
    @State private var running: String?
    @State private var message = ""
    @State private var armed: (generation: UInt64, createdAt: UInt64?)?
    @Environment(\.times) private var times

    var body: some View {
        FacetsForm {
            Section {
                if let summary { Text(summary) }
                if status?.state == .current, let status {
                    LabeledContent("Last backed up", value: date(status.lastBackedUpAtUnixMs))
                    LabeledContent("Backup generation", value: status.backupGeneration.map { "#\($0)" } ?? "Unavailable")
                    LabeledContent("Encrypted size", value: status.artifactSizeBytes.map {
                        ByteCountFormatter.string(fromByteCount: Int64($0), countStyle: .file)
                    } ?? "Unavailable")
                }
                if let checkedAt = status?.checkedAtUnixMs {
                    LabeledContent("Checked", value: date(checkedAt))
                }
            }
            Section {
                action("Back up now", busy: "Backing up…", disabled: !linked) {
                    message = "Creating and uploading an encrypted backup."
                    message = await session.backUpNow()
                }
                action("Save encrypted copy…", busy: "Saving…") {
                    message = "Choose where to save the encrypted backup, then enter your 12 recovery words."
                    message = await session.saveEncryptedCopy()
                }
                action("Restore encrypted copy…", busy: "Restoring…") {
                    message = "Choose an encrypted Facets backup, then enter your 12 recovery words."
                    message = await session.restoreEncryptedCopy()
                }
                if let armed {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("Restore backup #\(armed.generation) from \(date(armed.createdAt))? Existing Spaces are not deleted.")
                        Button("Restore this backup") {
                            self.armed = nil
                            run("Restoring…") {
                                message = "Downloading and verifying the backup you confirmed."
                                message = await session.restoreCloudBackup(generation: armed.generation)
                            }
                        }
                        .facetsButton(prominent: true)
                        Button("Cancel", role: .cancel) { self.armed = nil }
                            .facetsButton()
                    }
                    .accessibilityElement(children: .contain)
                    .accessibilityLabel("Confirm cloud restore")
                } else {
                    Button("Restore cloud backup…") {
                        guard let generation = status?.backupGeneration else { return }
                        message = ""
                        armed = (generation, status?.artifactCreatedAtUnixMs)
                    }
                    .disabled(running != nil || !linked || status?.state != .current)
                }
            }
            if let running {
                Section { Text(running) }
            }
            if !message.isEmpty {
                Section { Text(message).accessibilityIdentifier("backup-status") }
            }
            Section {
                Text("Local copies require your 12 recovery words to save or restore. Restoring creates fresh solo Spaces, Projects, and documents without deleting existing Spaces.")
                    .font(Tokens.Typeface.status)
                DisclosureGroup("What this backup includes") {
                    Text("Included: Solo Spaces and Projects; Documents and operational data; File contents.")
                    Text("Not included: Shared Spaces; Device credentials and Space membership authority; Replaceable local caches.")
                }
            }
        }
        .inlineTitle("Backup")
        .accessibilityAnnouncement(message)
    }

    private var status: DataBackupCloudStatusDto? { session.held(.backup) }

    private var summary: String? {
        if !linked { return "Turn on sync to save an encrypted backup to the cloud." }
        switch status?.state {
        case .notCheckedYet?: return "Facets checks for backups once it reaches the internet."
        case .unavailable?: return "Backup details aren't available right now."
        case .current?: return "Last backed up on \(date(status?.lastBackedUpAtUnixMs))."
        default: return "No completed cloud backup yet."
        }
    }

    private func action(_ title: String, busy: String, disabled: Bool = false, _ work: @escaping () async -> Void) -> some View {
        Button(running == busy ? busy : title) { run(busy, work) }
            .disabled(running != nil || disabled)
    }

    private func run(_ busy: String, _ work: @escaping () async -> Void) {
        running = busy
        Task {
            await work()
            running = nil
        }
    }

    private func date(_ unixMs: UInt64?) -> String {
        guard let unixMs, unixMs > 0 else { return "Unavailable" }
        return times.words(Instant.date(ms: unixMs), .moment)
    }
}
