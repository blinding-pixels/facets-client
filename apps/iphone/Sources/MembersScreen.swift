import SwiftUI

struct MembersScreen: View {
    @ObservedObject var session: PhoneSession
    let spaceId: String
    @State private var status: String?
    @State private var drafts: [String: SpaceInviteRoleDto] = [:]
    @State private var removing: SpacesReadModelMemberDto?
    @State private var busy: String?
    @State private var full: FullReason?
    @State private var refused: (email: String, role: SpaceInviteRoleDto)?
    @State private var seatFreed = false
    @State private var wordCheck: WordCheck?

    enum FullReason: Identifiable {
        case full, lapsed
        var id: Self { self }
    }

    private var detail: SpaceDetail { session.detail(spaceId) }
    private var space: SpacesReadModelSpaceDto? { detail.space }
    private var roster: Result<SpaceDetailReadModelDto, Unavailable>? { session.roster(spaceId) }
    private var members: [SpacesReadModelMemberDto] { if case let .success(read) = roster { read.members } else { [] } }
    private var invites: [SpacesReadModelOpenInviteDto] { if case let .success(read) = roster { read.openInvites } else { [] } }

    var body: some View {
        FacetsList {
            Section("Members") {
                if case let .failure(unavailable) = roster { Text(unavailable.words) }
                StatusLine(words: status)
                ForEach(members, id: \.memberId) { member in memberRow(member) }
            }
            if !invites.isEmpty {
                Section("Invited, not joined yet") {
                    ForEach(invites, id: \.inviteId) { invite in
                        VStack(alignment: .leading, spacing: 4) {
                            VStack(alignment: .leading, spacing: 4) {
                                Text("New Facets Member").font(Tokens.Typeface.emphasis)
                                if let email = invite.email { Text(email) }
                            }
                            .accessibilityElement(children: .combine)
                            Text(Self.delivery(invite))
                                .font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
                            RowStack {
                                switch invite.delivery {
                                case .spaceFull: Button("Space is full") { full = .full }
                                case .billingBlocked: Button("Billing needs attention") { full = .lapsed }
                                default: EmptyView()
                                }
                                Button(busy == invite.inviteId ? "Cancelling" : "Cancel invite") {
                                    Task {
                                        busy = invite.inviteId
                                        status = await SpaceFullSheet.cancel(session, spaceId: spaceId, invite: invite)?.words
                                        busy = nil
                                    }
                                }
                                .accessibilityLabel("Cancel the invite to \(invite.email ?? "New Facets Member")")
                                .disabled(busy != nil)
                            }
                            .facetsButton()
                        }
                    }
                }
            }
            if let policy = detail.policy {
                InviteSection(session: session, spaceId: spaceId, policy: policy, invites: invites, members: members) { reason, email, role in
                    refused = (email, role)
                    seatFreed = false
                    full = reason
                }
            }
        }
        .navigationTitle("Members")
        .confirmationDialog("Remove \(removing?.name ?? "member") from this Space?",
                            isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
                            titleVisibility: .visible) {
            Button("Confirm remove", role: .destructive) {
                if let member = removing { Task { status = await remove(member) } }
            }
            Button("Cancel", role: .cancel) {}
        }
        .sheet(item: $full) { reason in
            SpaceFullSheet(session: session, space: space, reason: reason, invites: invites,
                           members: members.filter(\.canRemove),
                           refused: refused, seatFreed: $seatFreed, remove: remove)
                .platformPrompts(session)
        }
        .sheet(item: $wordCheck) { check in
            WordCheckPanel(session: session, check: check) { words in
                status = words
                wordCheck = nil
            } restart: {
                Task { await verify(check.member) }
            }
            .platformPrompts(session)
        }
    }

    @ViewBuilder private func memberRow(_ member: SpacesReadModelMemberDto) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            LabeledContent {
                Text(roleWord(member.role))
            } label: {
                Text(member.name).font(Tokens.Typeface.emphasis)
                if let email = member.email { Text(email) }
            }
            .accessibilityElement(children: .combine)
            if member.canRemove {
                Picker("Role", selection: Binding(
                    get: { drafts[member.memberId] ?? Self.inviteRole(member.role) },
                    set: { role in drafts[member.memberId] = role == Self.inviteRole(member.role) ? nil : role })) {
                    ForEach([SpaceInviteRoleDto.admin, .member, .viewer], id: \.self) { Text(roleWord($0)).tag($0) }
                }
                .pickerStyle(.segmented)
                .accessibilityLabel("Role for \(member.name)")
                .disabled(busy == member.memberId)
                if let role = drafts[member.memberId] {
                    RowStack {
                        Button(busy == member.memberId ? "Updating" : "Confirm role") { Task { await change(member, to: role) } }
                        Button("Cancel") { drafts[member.memberId] = nil }
                    }
                    .facetsButton()
                    .accessibilityElement(children: .contain)
                    .accessibilityLabel("Confirm role change for \(member.name)")
                }
            }
            RowStack {
                if member.canVerify {
                    Button(busy == "verify:\(member.memberId)" ? "Starting" : "Verify") { Task { await verify(member) } }
                        .accessibilityLabel("Verify \(member.name)")
                }
                if member.canRemove {
                    Button(busy == "remove:\(member.memberId)" ? "Removing" : "Remove", role: .destructive) { removing = member }
                        .accessibilityLabel("Remove \(member.name)")
                        .accessibilityHint("You'll be asked to confirm.")
                }
            }
            .facetsButton()
            .disabled(busy != nil)
        }
    }

    static func inviteRole(_ role: SpaceMembershipRoleDto) -> SpaceInviteRoleDto {
        switch role {
        case .admin, .owner: .admin
        case .member: .member
        case .viewer: .viewer
        }
    }

    static func delivery(_ invite: SpacesReadModelOpenInviteDto) -> String {
        switch invite.delivery {
        case .sent: "Invited as \(roleWord(invite.role)). Uses a seat until they join or the invite expires."
        case .waitingForConnection: "This invite will be sent when you're online."
        case .spaceFull: "This Space is full. The invite will be sent once there is a free seat."
        case .billingBlocked: "Billing for this Space needs attention. The invite will be sent once it's sorted."
        case .sending: "Sending"
        }
    }

    private func change(_ member: SpacesReadModelMemberDto, to role: SpaceInviteRoleDto) async {
        busy = member.memberId
        defer { busy = nil; drafts[member.memberId] = nil }
        guard let result = await session.change(.role(memberId: member.memberId, role), in: spaceId) else { return }
        status = Self.words(result, pending: "Changing role. The list updates once the change is confirmed.",
                            applied: "\(member.name)'s role changed to \(roleWord(role)).", failed: "Facets could not change that role.")
    }

    private func remove(_ member: SpacesReadModelMemberDto) async -> String? {
        busy = "remove:\(member.memberId)"
        defer { busy = nil }
        guard let result = await session.change(.remove(memberId: member.memberId), in: spaceId) else { return nil }
        if result.status == .applied || result.status == .replayed { seatFreed = true }
        return Self.words(result, pending: "Removing member. The list updates once the change is confirmed.",
                          applied: "Removed \(member.name).", failed: "Facets could not remove that member.")
    }

    private func verify(_ member: SpacesReadModelMemberDto) async {
        busy = "verify:\(member.memberId)"
        defer { busy = nil }
        wordCheck = nil
        let (check, words) = await WordCheck.begin(session, spaceId: spaceId, member: member)
        wordCheck = check
        status = words
    }

    static func words(_ result: SpaceMembershipMutationResultDto, pending: String, applied: String, failed: String) -> String {
        switch result.status {
        case .pending: pending
        case .applied, .replayed: applied
        case .denied, .unavailable: (result.denialReason ?? result.unavailableReason).map(SpaceWords.refusal) ?? failed
        }
    }
}

struct InviteSection: View {
    @ObservedObject var session: PhoneSession
    let spaceId: String
    let policy: SpacesReadModelInvitePolicyDto
    let invites: [SpacesReadModelOpenInviteDto]
    let members: [SpacesReadModelMemberDto]
    let blocked: (MembersScreen.FullReason, String, SpaceInviteRoleDto) -> Void
    @State private var role: SpaceInviteRoleDto?
    @State private var sending = false
    @State private var failure: String?
    @State private var followed: String?

    var body: some View {
        Section("Invite") {
            TextField("Email", text: email, prompt: Text("name@example.com"))
                .textContentType(.emailAddress)
                .keyboardType(.emailAddress)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .disabled(!policy.canInvite || sending)
            Picker("Access", selection: Binding(get: { chosenRole }, set: { role = $0 })) {
                ForEach(policy.availableRoles, id: \.self) { Text(roleWord($0)).tag($0) }
            }
            .pickerStyle(.navigationLink)
            .disabled(!policy.canInvite || sending)
            Button(sending ? "Inviting" : "Invite") { Task { await invite(email: email.wrappedValue, role: chosenRole) } }
                .disabled(!policy.canInvite || sending || email.wrappedValue.trimmingCharacters(in: .whitespaces).isEmpty)
            StatusLine(words: failure ?? followedWords ?? fallback)
        }
    }

    private var email: Binding<String> { session.typed("invite-email-\(spaceId)") }

    private var chosenRole: SpaceInviteRoleDto {
        role.flatMap { policy.availableRoles.contains($0) ? $0 : nil } ?? policy.defaultRole
    }

    private var fallback: String {
        if policy.canInvite { return policy.helperText }
        switch policy.unavailableReason {
        case .ownerAuthorityRequired?: return "Only Space owners and admins can invite."
        case .memberLimitExceeded?: return "Account collaborator limit reached for this invite."
        case .spaceJoining?: return policy.helperText
        default: return "Invites unavailable."
        }
    }

    private var followedWords: String? {
        guard let key = followed else { return nil }
        if let invite = invites.first(where: { $0.email?.lowercased() == key }) {
            return invite.delivery == .sent ? "Invite sent." : MembersScreen.delivery(invite)
        }
        return members.contains { $0.email?.lowercased() == key } ? "Invite sent." : "Sending"
    }

    private func invite(email: String, role: SpaceInviteRoleDto) async {
        sending = true
        failure = nil
        defer { sending = false }
        guard let result = await session.change(.invite(email: email, role), in: spaceId) else { return }
        switch result.status {
        case .applied, .pending, .replayed:
            followed = email.trimmingCharacters(in: .whitespaces).lowercased()
            if result.status != .replayed {
                self.email.wrappedValue = ""
                self.role = nil
            }
        case .denied, .unavailable:
            let reason = result.denialReason ?? result.unavailableReason
            failure = reason.map(SpaceWords.refusal) ?? "Facets could not invite that collaborator."
            if reason == .memberLimitExceeded { blocked(.full, email, role) }
            if reason == .subscriptionLapsed { blocked(.lapsed, email, role) }
        }
    }

    static func resend(_ session: PhoneSession, spaceId: String, email: String, role: SpaceInviteRoleDto) async -> String? {
        guard let result = await session.change(.invite(email: email, role), in: spaceId) else { return nil }
        return MembersScreen.words(result, pending: "Sending", applied: "Invite sent.", failed: "Facets could not invite that collaborator.")
    }
}

struct SpaceFullSheet: View {
    @ObservedObject var session: PhoneSession
    let space: SpacesReadModelSpaceDto?
    let reason: MembersScreen.FullReason
    let invites: [SpacesReadModelOpenInviteDto]
    let members: [SpacesReadModelMemberDto]
    let refused: (email: String, role: SpaceInviteRoleDto)?
    @Binding var seatFreed: Bool
    let remove: (SpacesReadModelMemberDto) async -> String?
    @Environment(\.dismiss) private var dismiss
    @State private var status: String?
    @State private var busy: String?

    var body: some View {
        let lapsed = reason == .lapsed
        let owner = space?.billingStatus.canManageBilling == true
        NavigationStack {
            FacetsList {
                Section {
                    Text(lapsed ? (owner ? "Renew the subscription to send this invite."
                                         : "Ask the Space owner to renew the subscription to send this invite.")
                                : "Free a seat or add seats to send this invite.")
                    StatusLine(words: status)
                }
                if !lapsed && !invites.isEmpty {
                    Section("Invites not yet accepted") {
                        ForEach(invites, id: \.inviteId) { invite in
                            LabeledContent("\(invite.email ?? "New Facets Member") · \(roleWord(invite.role))") {
                                Button(busy == invite.inviteId ? "Cancelling" : "Cancel invite") {
                                    Task {
                                        busy = invite.inviteId
                                        let cancelled = await Self.cancel(session, spaceId: invite.spaceId, invite: invite)
                                        status = cancelled?.words
                                        if cancelled?.seatFreed == true { seatFreed = true }
                                        busy = nil
                                    }
                                }
                                .disabled(busy != nil)
                            }
                        }
                    }
                }
                if !lapsed && !members.isEmpty {
                    Section("Members") {
                        ForEach(members, id: \.memberId) { member in
                            LabeledContent(member.name) {
                                Button(busy == member.memberId ? "Removing" : "Remove", role: .destructive) {
                                    Task {
                                        busy = member.memberId
                                        status = await remove(member)
                                        busy = nil
                                    }
                                }
                                .disabled(busy != nil)
                            }
                        }
                    }
                }
                Section {
                    if owner, let space {
                        Button(busy == "billing" ? "Opening billing" : (lapsed ? "Renew" : "Add seats")) {
                            Task {
                                busy = "billing"
                                status = await openSpaceBilling(session, spaceId: space.spaceId)
                                busy = nil
                            }
                        }
                    }
                    if let refused, lapsed || seatFreed, let space {
                        Button("Send invite to \(refused.email)") {
                            Task { status = await InviteSection.resend(session, spaceId: space.spaceId, email: refused.email, role: refused.role) }
                        }
                    }
                }
            }
            .navigationTitle(lapsed ? "Your subscription lapsed" : "This Space is full")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Close") { dismiss() } } }
        }
    }

    static func cancel(_ session: PhoneSession, spaceId: String, invite: SpacesReadModelOpenInviteDto) async -> (words: String, seatFreed: Bool)? {
        guard let result = await session.change(.cancelInvite(inviteId: invite.inviteId), in: spaceId) else { return nil }
        switch result.status {
        case .applied, .replayed, .pending: return ("Cancelled the invite to \(invite.email ?? "New Facets Member"). A seat is free.", true)
        case .denied, .unavailable:
            return (result.denialReason == .inviteNotOpen ? "That invite has already ended." : "Facets could not cancel that invite.", false)
        }
    }
}
