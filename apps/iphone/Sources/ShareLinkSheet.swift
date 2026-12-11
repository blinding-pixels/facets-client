import SwiftUI
import UIKit

enum ShareLinkWords {
    static func refusal(_ reason: FileShareLinkUnavailableReasonDto?, space: SpacesReadModelSpaceDto?) -> String {
        switch reason {
        case .offline: "You're offline."
        case .subscriptionRequired:
            if space?.billingStatus.state == .frozen { "Ask the Space owner to update billing." }
            else if space?.billingStatus.canManageBilling == true { "Links come with a paid Space." }
            else { "Ask the Space owner to upgrade to share links." }
        case .stillUploading: "This file is still uploading."
        case .previewStillUploading: "Preview still uploading."
        case .viewNotOffered: "This file can only be shared as a download."
        case .fileInTrash: "Restore this file from Trash to share it."
        case .removed: "You were removed from this Space."
        case .notAllowed: "You can't share files in this Space."
        case .locked: "Unlock Facets to share files."
        case .notOnThisDevice: "This link was made on another device. Copy it there."
        case .unavailable, nil: "That didn't work. Try again."
        }
    }

    static func link(_ link: FileShareLinkDto, _ times: Times) -> String {
        [link.access == .view ? "View" : "Download",
         link.hasPassword ? "Password" : nil,
         link.madeByYou ? "You" : "Another member",
         "Expires \(times.words(Instant.date(ms: UInt64(max(link.expiresAtEpochSeconds, 0)) * 1000), .dayAndYear))"]
            .compactMap { $0 }.joined(separator: " · ")
    }
}

struct ShareLinkSheet: View {
    enum Listing { case listing, listed, offline, refused(FileShareLinkUnavailableReasonDto?) }

    @ObservedObject var session: PhoneSession
    let file: FilesManifestSummaryDto
    @State private var access: FileShareAccessDto
    @State private var days: UInt32 = 7
    @State private var withPassword = false
    @State private var password = ""
    @State private var made: String?
    @State private var making = false
    @State private var status: String?
    @State private var links: [FileShareLinkDto]?
    @State private var listing = Listing.listing
    @State private var offerUpgrade = false
    @Environment(\.times) private var times

    init(session: PhoneSession, file: FilesManifestSummaryDto) {
        self.session = session
        self.file = file
        _access = State(initialValue: file.permittedActions.contains(.shareView) ? .view : .download)
        _links = State(initialValue: session.shareLinksSeen[file.fileId])
    }

    private var space: SpacesReadModelSpaceDto? { session.today.spaces.first { $0.spaceId == file.spaceId } }
    private var frozen: Bool { space?.billingStatus.state == .frozen }

    var body: some View {
        FacetsList {
            if file.permittedActions.contains(.shareLink) {
                Section("Share link") {
                    Picker("People with the link can", selection: $access) {
                        if file.permittedActions.contains(.shareView) { Text("View").tag(FileShareAccessDto.view) }
                        Text("Download").tag(FileShareAccessDto.download)
                    }
                    .pickerStyle(.inline)
                    if access == .view { Text("No download button. People can still take screenshots.") }
                    Picker("Expires in", selection: $days) {
                        Text("1 day").tag(UInt32(1))
                        Text("7 days").tag(UInt32(7))
                        Text("30 days").tag(UInt32(30))
                    }
                    .pickerStyle(.inline)
                    Toggle("Add a password", isOn: $withPassword)
                    if withPassword {
                        SecureField("Password", text: $password)
                        Text("Send the password a different way than the link.")
                    }
                    Button(making ? "Making link…" : "Make link") { Task { await make() } }
                        .disabled(making || frozen || (withPassword && password.isEmpty))
                    if let made { Button("Copy link") { Task { await copy(made) } } }
                    if offerUpgrade {
                        Button("Upgrade") { Task { status = await openSpaceBilling(session, spaceId: file.spaceId) ?? status } }
                    }
                    if frozen { Text("Ask the Space owner to update billing.") }
                }
            } else {
                Text("You can't make links to files in this Space.")
            }
            StatusLine(words: status)
            Section("Links to this file") {
                ForEach(links ?? [], id: \.shareId) { link in
                    VStack(alignment: .leading) {
                        Text(ShareLinkWords.link(link, times))
                        RowStack {
                            if link.canCopy {
                                Button("Copy link") { Task { await copy(link.shareId) } }
                                    .accessibilityLabel("Copy link, \(ShareLinkWords.link(link, times))")
                            }
                            if link.revoking { Text("Revoking…") }
                            else if link.canRevoke {
                                Button("Revoke", role: .destructive) { Task { await revoke(link.shareId) } }
                                    .accessibilityLabel("Revoke link, \(ShareLinkWords.link(link, times))")
                            }
                        }
                        .facetsButton()
                    }
                }
                switch listing {
                case .listing: if links == nil { Text("Listing links…") }
                case .listed: if links?.isEmpty != false { Text("No links to this file.") }
                case .offline: Text(links == nil ? "You're offline, so the links to this file can't be listed." : "You're offline. These links may be out of date.")
                case .refused(let reason): Text(ShareLinkWords.refusal(reason, space: space))
                }
            }
        }
        .navigationTitle("Share link")
        .task { await refresh() }
    }

    private func remember(_ next: [FileShareLinkDto]?) {
        session.shareLinksSeen[file.fileId] = next
        links = next
    }

    private func refresh() async {
        let listed = await session.shareLinks(file)
        if let fresh = listed?.links {
            remember(fresh)
            listing = .listed
        } else if listed?.unavailableReason == .offline {
            listing = .offline
        } else {
            remember(nil)
            listing = .refused(listed?.unavailableReason)
        }
    }

    private func make() async {
        making = true
        offerUpgrade = false
        let typed = withPassword ? password : nil
        password = ""
        let created = await session.createShareLink(file, access: access, days: days, password: typed)
        making = false
        if let shareId = created?.shareId {
            made = shareId
            status = "Link ready."
            await refresh()
        } else {
            status = ShareLinkWords.refusal(created?.unavailableReason, space: space)
            offerUpgrade = created?.unavailableReason == .subscriptionRequired && space?.billingStatus.canManageBilling == true
        }
    }

    private func copy(_ shareId: String) async {
        let copied = await session.copyShareLink(spaceId: file.spaceId, shareId: shareId)
        if let url = copied?.url {
            UIPasteboard.general.string = url
            status = "Link copied."
        } else {
            status = ShareLinkWords.refusal(copied?.unavailableReason, space: space)
        }
    }

    private func revoke(_ shareId: String) async {
        guard let revoked = await session.revokeShareLink(spaceId: file.spaceId, shareId: shareId) else { return }
        if let reason = revoked.unavailableReason {
            status = ShareLinkWords.refusal(reason, space: space)
            return
        }
        status = "Revoking the link."
        remember(links?.map { $0.shareId == shareId ? FileShareLinkDto(shareId: $0.shareId, access: $0.access, hasPassword: $0.hasPassword,
            expiresAtEpochSeconds: $0.expiresAtEpochSeconds, madeByYou: $0.madeByYou, canCopy: $0.canCopy, canRevoke: $0.canRevoke, revoking: true) : $0 })
        await refresh()
    }
}
