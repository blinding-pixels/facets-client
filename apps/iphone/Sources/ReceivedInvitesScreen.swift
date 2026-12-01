import SwiftUI

struct ReceivedInvitesScreen: View {
    @ObservedObject var session: PhoneSession
    @State private var accepting: String?
    @State private var accepted: Set<String> = []
    @State private var status: String?
    @Environment(\.times) private var times

    private var received: (QueryPendingSpaceInvitesResponseDto?, [OwnMemberReturnRequestDto])? { session.held(.invites) }
    private var inbox: QueryPendingSpaceInvitesResponseDto? { received?.0 }
    private var returns: [OwnMemberReturnRequestDto] { received?.1 ?? [] }
    private var setup: String? {
        inbox?.verificationUnavailableReason.map { $0 == .pending ? "Facets is finishing invite setup." : "Facets is still setting up invites." }
    }

    var body: some View {
        FacetsList {
            Section {
                Text("Space invites appear after your account email is verified.")
                ForEach(returns.filter { $0.state == .unavailable }, id: \.requestId) { _ in
                    Text("No one in this Space could confirm you. Ask a member to invite you again.")
                }
                StatusLine(words: status ?? setup ?? discovery)
            }
            let pending = inbox?.invites.filter { $0.inviteState == .pending && !accepted.contains($0.inviteId) } ?? []
            if !pending.isEmpty {
                Section("Pending Space invites") {
                    ForEach(pending, id: \.inviteId) { invite in row(invite) }
                }
            }
            let processing = inbox?.processing ?? []
            if !processing.isEmpty {
                Section("Accepted Space invites") {
                    ForEach(processing, id: \.inviteId) { item in
                        LabeledContent {
                            Text(Self.progress(item))
                        } label: {
                            Text(item.displaySpaceName)
                            Text("\(roleWord(item.role)) invite")
                        }
                    }
                }
            }
            if inbox != nil, pending.isEmpty, processing.isEmpty, discovery == nil {
                Text("No pending Space invites for your verified email addresses.")
            }
        }
        .navigationTitle("Pending invites")
        .refreshable { await session.reread() }
    }

    private func row(_ invite: RecipientPendingSpaceInviteDto) -> some View {
        let warning = "You are rejoining \(invite.displaySpaceName). Your local documents and data in this Space will be updated if you accept."
        return VStack(alignment: .leading, spacing: 6) {
            Text(invite.displaySpaceName).font(Tokens.Typeface.emphasis)
            Text(invite.inviterDisplayName.map { "\(roleWord(invite.role)) invite from \($0)" } ?? "\(roleWord(invite.role)) Space invite")
            if invite.rejoining { Label(warning, systemImage: "exclamationmark.triangle") }
            Text("Expires \(times.words(Instant.date(ms: invite.expiresAtUnixMs), .dayAndYear))")
                .font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
            Button(accepting == invite.inviteId ? "Accepting…" : "Accept") { Task { await accept(invite) } }
                .facetsButton(prominent: true)
                .disabled(accepting != nil)
                .accessibilityHint(invite.rejoining ? warning : "")
        }
    }

    private var discovery: String? {
        guard let inbox else { return nil }
        guard let found = inbox.discovery else { return "Checking for Space invites." }
        if found.status == .unavailable { return found.unavailableReason.map(Self.discoveryWords) ?? "Facets couldn't check for invites. Try again." }
        if let count = found.relayPackageCount, count > 0, inbox.invites.isEmpty, inbox.processing.isEmpty,
           found.packages.isEmpty || found.materializedInviteCount > 0 {
            return "New invites found."
        }
        return nil
    }

    private func accept(_ invite: RecipientPendingSpaceInviteDto) async {
        accepting = invite.inviteId
        defer { accepting = nil }
        guard let response = await session.acceptInvite(invite.inviteId) else { return }
        guard response.status == .applied else {
            return status = response.unavailableReason.map(Self.acceptWords) ?? "Facets couldn't accept this invite. Try again."
        }
        accepted.insert(invite.inviteId)
        status = "Invite accepted. Joining this Space."
    }

    static func progress(_ item: RecipientClaimedInviteProcessingDto) -> String {
        let inviter = item.inviterDisplayName
        if item.inviteState == .superseded { return "Replaced by a newer invite" }
        if item.processingState == .cancelled { return inviter.map { "\($0) cancelled this invite." } ?? "Your inviter cancelled this invite." }
        if item.inviteState == .denied { return "Invitation denied" }
        switch item.processingState {
        case .processed: return "Ready to open"
        case .expired: return "Invite expired before joining completed"
        case .spaceClosed: return "This Space was closed."
        case .unavailable: return "Processing unavailable"
        default: return inviter.map { "Waiting for \($0) to share this Space's content." } ?? "Waiting for your inviter to share this Space's content."
        }
    }

    static func acceptWords(_ reason: AcceptSpaceInviteUnavailableReasonDto) -> String {
        switch reason {
        case .accountVerificationRequired: "Verify your email before accepting Space invites."
        case .connectionRequired: "You need to be online to accept this invite."
        case .localStoreLocked: "Facets is locked. Unlock it to accept this invite."
        case .localStoreNotOpen: "Facets is still opening your data."
        case .inviteExpired: "That invite has expired."
        case .inviteRevoked: "That invite was revoked."
        case .inviteMaterialRequired, .spaceGrantRequired: "This invite is still arriving."
        case .spaceAuthorityUnavailable: "This device doesn't have access to accept this invite."
        case .inviteUnavailable: "This invite is no longer available."
        }
    }

    static func discoveryWords(_ reason: DeliveredInviteDiscoveryUnavailableReasonDto) -> String {
        switch reason {
        case .accountVerificationRequired: "Verify your email to receive Space invites."
        case .accountVerificationUnavailable: "Email verification couldn't finish. Try again from your account settings."
        case .accountSessionInvalid, .accountSessionExpired: "Sign in again from your account settings to receive Space invites."
        case .accountLinkRequired: "Link your Facets account to receive Space invites."
        case .localStoreLocked, .localUnlockRequired: "Facets is locked. Unlock it to see your invites."
        case .localStoreNotOpen: "Facets is still opening your data."
        case .cloudSessionRequired, .relayUnavailable: "Facets will check for invites when it reconnects."
        case .relayNotConfigured: "Receiving Space invites isn't available on this device."
        case .identityAssertionRequired: "Facets is checking who sent this invite."
        case .identityAssertionInvalid: "The sender of this invite could not be verified."
        case .inviteInvalid: "This invite could not be verified."
        case .syncEpochMismatch: "This invite is still arriving."
        case .storeUnavailable: "Facets will check for invites when your data is available."
        }
    }
}
