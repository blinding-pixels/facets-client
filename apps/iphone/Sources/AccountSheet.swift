import SwiftUI

struct AccountSheet: View {
    @ObservedObject var session: PhoneSession
    @Environment(\.dismiss) private var dismiss

    private var status: AccountBootstrapStatusDto? { session.held(.accountStatus) }

    var body: some View {
        NavigationStack {
            FacetsList {
                Section {
                    RowStack(spacing: Tokens.Spacing.regular) {
                        AvatarImage(dataUrl: status?.avatar.previewDataUrl, name: session.today.name, size: 56)
                        VStack(alignment: .leading) {
                            Text(session.today.name).font(Tokens.Typeface.heading)
                            if status != nil, status?.recoveryPhrase.confirmedAt == nil {
                                Text("Recovery not set up yet").font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
                            }
                        }
                    }
                    .accessibilityElement(children: .combine)
                    if let id = status?.account?.facetsAccountId {
                        LabeledContent("Account ID", value: id.count <= 12 ? id : "\(id.prefix(6))…\(id.suffix(4))")
                            .accessibilityValue(id)
                    }
                    RetiredNotice(session: session)
                }
                Section {
                    NavigationLink("Name") { ProfileNameView(session: session) }
                    NavigationLink("Profile picture") { AvatarEditorView(session: session, avatar: status?.avatar) }
                    NavigationLink("Devices") { DevicesView(session: session) }
                    NavigationLink("Settings") { SettingsView(session: session) }
                }
                Section("Sync") {
                    SyncLinkSection(session: session, status: status)
                    NavigationLink { SyncActivityView(session: session) } label: {
                        Label(SyncWords.line(session.today.sync), systemImage: "arrow.triangle.2.circlepath")
                    }
                    .accessibilityLabel("Sync: \(SyncWords.line(session.today.sync))")
                    NavigationLink("Backup") { BackupView(session: session, linked: status?.accountLink.state == .linked) }
                }
                Section("Devices") {
                    Button("Add a device") { Task { await session.addDevice() } }
                        .accessibilityHint("Shows a code your new phone or Mac scans.")
                }
                AccountStorageSection(session: session)
                Section {
                    NavigationLink("Lock") { LockSettingsView(session: session) }
                    Button("Lock Facets") {
                        dismiss()
                        Task { await session.lockNow() }
                    }
                }
                Section {
                    NavigationLink("Report a problem") { FeedbackView(session: session, kind: .problem) }
                    NavigationLink("Product feedback") { FeedbackView(session: session, kind: .feedback) }
                    NavigationLink("About Facets and open-source licenses") { LegalNoticesView() }
                }
            }
            .navigationTitle("Account")
            .navigationBarTitleDisplayMode(.inline)
            .sheet(item: Binding(get: { session.shownCode }, set: { _ in })) { shown in
                ShowLinkCodeView(shown: shown) { session.answerShownCode($0) }.platformPrompts(session)
            }
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done", systemImage: "checkmark", role: .confirm) { dismiss() } } }
            .refreshable { await session.reread() }
        }
    }
}

struct AvatarImage: View {
    let dataUrl: String?
    let name: String
    let size: CGFloat
    @ScaledMetric(relativeTo: .headline) private var scale: CGFloat = 1

    private var image: UIImage? { AvatarEditorView.image(dataUrl) }

    private var initials: String {
        PersonNameComponentsFormatter().personNameComponents(from: name)?.formatted(.name(style: .abbreviated)) ?? ""
    }

    var body: some View {
        Group {
            if let image {
                Image(uiImage: image).resizable().scaledToFill()
            } else {
                Text(initials).font(Tokens.Typeface.emphasis).frame(maxWidth: .infinity, maxHeight: .infinity).background(.tint.opacity(0.2))
            }
        }
        .frame(width: size * scale, height: size * scale)
        .clipShape(Circle())
        .accessibilityElement()
        .accessibilityLabel(initials.isEmpty || image != nil ? "\(name) profile picture" : "\(name) profile picture, initials \(initials)")
    }
}

struct SyncActivityView: View {
    @ObservedObject var session: PhoneSession

    var body: some View {
        let activity: SyncActivityDto? = session.held(.syncActivity)
        let stops = SyncWords.stops(session.today.sync, spaces: session.today.spaces)
        FacetsList {
            Section {
                Text(SyncWords.line(session.today.sync)).font(Tokens.Typeface.emphasis)
            }
            Section("Waiting to send") {
                if let activity, activity.unavailableReason != nil {
                    Text(SyncWords.background(activity.unavailableReason))
                } else if activity?.items.isEmpty == true {
                    Text("Nothing is waiting to send.")
                }
                ForEach(Array((activity?.items ?? []).enumerated()), id: \.offset) { Text(SyncWords.item($0.element)) }
            }
            if !stops.isEmpty {
                Section("Spaces not syncing") { ForEach(stops, id: \.self) { Text($0) } }
            }
        }
        .inlineTitle("Sync")
        .refreshable { await session.reread() }
    }
}

struct LegalNoticesView: View {
    private let paragraphs = (Bundle.main.url(forResource: "THIRD_PARTY_NOTICES", withExtension: "md")
        .flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? "").components(separatedBy: "\n\n")

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 12) {
                Text("Copyright and attribution notices for Facets, its fonts, JavaScript packages, and Rust crates.")
                ForEach(Array(paragraphs.enumerated()), id: \.offset) { _, paragraph in
                    Text(paragraph).font(paragraph.hasPrefix("#") ? Tokens.Typeface.heading : Tokens.Typeface.code(.footnote))
                        .accessibilityAddTraits(paragraph.hasPrefix("#") ? .isHeader : [])
                }
            }
            .padding()
        }
        .inlineTitle("Open-source licenses")
    }
}
