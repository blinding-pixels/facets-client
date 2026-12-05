import SwiftUI

struct SpaceScreen: View {
    @ObservedObject var session: PhoneSession
    let spaceId: String
    @State private var status: String?

    var body: some View {
        let space = session.detail(spaceId).space
        FacetsList {
            if let space {
                if space.membershipStatus == .joining {
                    StatePanel(title: "Joining \(space.name)", systemImage: "arrow.down.circle", message: "This Space opens as soon as it arrives on this device.")
                } else {
                    hub(space)
                }
            } else {
                StatePanel(title: "Space unavailable", systemImage: "exclamationmark.triangle", message: "This Space could not be opened. Return to Home and try again.")
            }
        }
        .navigationTitle(space?.name ?? "Space")
        .toolbar { SearchButton(session: session, scope: space.map { SpaceScope(spaceId: spaceId, name: $0.name) }) }
        .task(id: spaceId) { await session.openSpace(spaceId) }
    }

    @ViewBuilder private func hub(_ space: SpacesReadModelSpaceDto) -> some View {
        let scope = SpaceScope(spaceId: spaceId, name: space.name)
        let detail = session.detail(spaceId)
        if !space.isActive {
            ReadOnlySection(space: space)
        }
        SpaceSummarySection(scope: scope, projectCount: detail.projects.count, records: session.held(.records(spaceId: spaceId)))
        if space.isActive {
            BillingSection(session: session, space: space)
            StorageSection(storage: session.held(.storage(spaceId: spaceId)))
            AttentionSection(space: space)
        }
        Section("Views") {
            NavigationLink("Timeline") { SpaceTimelineScreen(session: session, scope: scope) }
            ForEach(OperationalKind.allCases) { kind in
                NavigationLink(kind.title) { OperationalScreen(session: session, scope: scope, kind: kind) }
            }
            NavigationLink("Files") { FilesScreen(session: session, scope: scope) }
        }
        ProjectsSection(session: session, space: space, projects: detail.projects)
        if space.isActive {
            Section {
                NavigationLink {
                    MembersScreen(session: session, spaceId: spaceId)
                } label: {
                    if case let .success(read) = session.roster(spaceId) {
                        LabeledContent("Members", value: "\(read.members.count)")
                    } else {
                        Text("Members")
                    }
                }
            }
        }
        EndOfSpaceSection(session: session, space: space, status: $status)
        if status != nil {
            StatusLine(words: status)
        }
    }
}

struct ReadOnlySection: View {
    let space: SpacesReadModelSpaceDto

    var body: some View {
        Section {
            VStack(alignment: .leading, spacing: 6) {
                Text(space.membershipStatus == .closed ? "This Space is closed" : "Collaboration access denied")
                    .font(Tokens.Typeface.emphasis)
                    .accessibilityAddTraits(.isHeader)
                if let cleanup {
                    Text(cleanup)
                }
                Text(body(for: space.membershipStatus))
            }
            .accessibilityElement(children: .combine)
        }
    }

    private var cleanup: String? {
        guard space.membershipStatus == .closed else { return nil }
        switch space.cloudCleanupStatus {
        case .inProgress?: return "Cleaning up this Space's cloud files. You can remove it from this device when that finishes."
        case .done?: return "This Space's cloud files are removed."
        case .needsAttention?: return "Facets couldn't remove \(space.name)'s files from the cloud."
        case nil: return nil
        }
    }

    private func body(for status: SpaceMembershipStatusDto) -> String {
        switch status {
        case .closed: "Its owner closed it for every member. This is the local copy as it existed when it closed. It is read-only."
        case .deviceRevoked: "This device was revoked. This is the local copy of the Space as it existed when access ended. It is read-only."
        default: "You’re no longer a member. This is the local copy of the Space as it existed when access ended. It is read-only."
        }
    }
}

struct BillingSection: View {
    @ObservedObject var session: PhoneSession
    let space: SpacesReadModelSpaceDto
    @State private var opening = false
    @State private var status: String?

    var body: some View {
        let billing = space.billingStatus
        if billing.notice != nil || status != nil {
            Section("Space billing") {
                switch billing.notice {
                case .frozenManage?:
                    Text("This Space is frozen.").font(Tokens.Typeface.emphasis)
                    Text(Self.ownerAdvice(billing.freezeReason))
                case .frozenAskOwner?:
                    Text("This Space is frozen.").font(Tokens.Typeface.emphasis)
                    Text("You can still read everything. Ask the Space owner to update billing.")
                case .manage?, nil:
                    EmptyView()
                }
                if billing.canManageBilling {
                    Button(opening ? "Opening billing" : "Manage Space billing") { Task { await openBilling() } }
                        .disabled(opening)
                }
                StatusLine(words: status ?? (billing.notice == .frozenManage ? "You can still read everything." : nil))
            }
        }
    }

    static func ownerAdvice(_ reason: SpaceBillingFreezeReasonDto?) -> String {
        switch reason {
        case .seatOverage?: "Add seats or reduce members to unfreeze this Space."
        case .storageOverage?: "Reduce storage or add paid seats to unfreeze this Space."
        case .subscriptionLapsed?, .entitlementExpired?: "Restore the subscription to unfreeze this Space."
        case .entitlementPending?: "Confirming payment. This Space unfreezes as soon as the payment confirms."
        case .entitlementUnavailable?, nil: "Add seats, reduce members, restore the subscription, or reduce storage to unfreeze this Space."
        }
    }

    private func openBilling() async {
        opening = true
        defer { opening = false }
        status = await openSpaceBilling(session, spaceId: space.spaceId)
    }
}

@MainActor func openSpaceBilling(_ session: PhoneSession, spaceId: String) async -> String? {
    billingOpened(session, await session.openBilling(for: spaceId), opened: "Billing opened in your browser.", forSpace: true)
}

@MainActor func openAccountBilling(_ session: PhoneSession, _ page: AccountBillingPageDto, opened: String) async -> String? {
    billingOpened(session, await session.openAccountBilling(page), opened: opened, forSpace: false)
}

@MainActor private func billingOpened(_ session: PhoneSession, _ response: OpenSpaceBillingResponseDto?, opened: String, forSpace: Bool) -> String? {
    guard let response else { return nil }
    if response.status == .opened { return opened }
    switch response.unavailableReason {
    case .invalidSpaceBillingRequest?, .spaceBillingUnavailable?:
        session.problem = forSpace ? "Billing couldn't open for this Space." : "Billing didn't open. Try again."
    case .accountLinkRequired?:
        session.problem = forSpace ? "Link your Facets account before managing Space billing." : "Link your Facets account before managing billing."
    case .ownerAuthorityRequired?: session.problem = "Only the Space owner can manage billing."
    case .externalBrowserUnavailable?: session.problem = "Facets couldn't open your browser."
    case .billingUrlUntrusted?, .billingManagementUnavailable?, nil:
        session.problem = forSpace ? "Space billing is unavailable." : "Billing didn't open. Try again."
    }
    return nil
}

struct StorageSection: View {
    let storage: Result<QuerySpaceStorageResponseDto, Unavailable>?
    @Environment(\.times) private var times

    var body: some View {
        if let storage {
            Section("Storage") {
                switch storage {
                case let .failure(unavailable): Text(unavailable.words)
                case let .success(response): rows(response)
                }
            }
        }
    }

    @ViewBuilder private func rows(_ response: QuerySpaceStorageResponseDto) -> some View {
        if let summary = response.summary {
            LabeledContent("Files in this Space", value: Self.bytes(summary.filesBytes))
            if let used = summary.usedBytes, let limit = summary.limitBytes {
                LabeledContent(summary.pool == .account ? "Your storage, across your free Spaces" : "This Space's storage",
                               value: "\(Self.bytes(used)) of \(Self.bytes(limit)) used")
            }
            LabeledContent("As of", value: times.words(Instant.date(ms: summary.observedAtUnixMs), .moment))
        } else {
            switch response.unavailableReason {
            case .notSeenYet?: Text("Storage appears here once Facets reaches the internet.")
            case nil: Text("Storage usage isn't available right now.")
            }
        }
    }

    static func bytes(_ count: UInt64) -> String { ByteCountFormatter.string(fromByteCount: Int64(count), countStyle: .binary) }
}

struct AttentionSection: View {
    let space: SpacesReadModelSpaceDto

    var body: some View {
        if let admission = space.lifecycleStatus.admission {
            Section("Attention needed") {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Membership change blocked").font(Tokens.Typeface.emphasis)
                    Text(Self.words(admission.reason))
                }
                .accessibilityElement(children: .combine)
            }
        }
    }

    static func words(_ reason: SpaceAdmissionBlockedReasonDto) -> String {
        switch reason {
        case .memberLimitExceeded: "This account reached its member limit. Free capacity, then this membership change can continue."
        case .seatOverage: "This Space is full. Add seats or remove members, then try again."
        case .subscriptionLapsed, .entitlementExpired, .entitlementUnavailable:
            "We're having some trouble processing your billing. Please write to us if this issue persists."
        }
    }
}

struct EndOfSpaceSection: View {
    @ObservedObject var session: PhoneSession
    let space: SpacesReadModelSpaceDto
    @Binding var status: String?
    @Environment(\.dismiss) private var dismiss
    @State private var confirming = false
    @State private var working = false
    @State private var retryId: String?

    private enum Variant { case delete, remove, forget }

    private var variant: Variant? {
        switch space.membershipStatus {
        case .closed: .remove
        case .removed, .deviceRevoked: .forget
        case .active where space.canDelete: .delete
        default: nil
        }
    }

    var body: some View {
        if let variant {
            Section {
                Text(variant == .delete
                     ? "Permanently remove this Space, its Projects, member access, and cloud-backed files."
                     : "Remove the local copy of this Space from this device.")
                if space.cleaningUp {
                    Text("Cloud cleanup is in progress. This Space can be removed when cleanup finishes.")
                }
                Button(role: .destructive) { confirming = true } label: {
                    Label(working ? progress(variant) : action(variant), systemImage: "trash")
                }
                .disabled(space.cleaningUp || working)
                .confirmationDialog(heading(variant), isPresented: $confirming, titleVisibility: .visible) {
                    Button(action(variant), role: .destructive) { Task { await confirm(variant) } }
                    if variant == .delete, space.billingStatus.canManageBilling {
                        Button("Manage Space billing") { Task { status = await openSpaceBilling(session, spaceId: space.spaceId) } }
                    }
                    Button("Cancel", role: .cancel) {}
                } message: {
                    Text(message(variant))
                }
            } header: {
                Text("\(variant == .remove ? "Remove" : variant == .forget ? "Forget" : "Delete") \(space.name)")
            }
        }
    }

    private func action(_ variant: Variant) -> String {
        switch variant {
        case .delete: "Delete Space"
        case .remove: "Remove from this device"
        case .forget: "Forget Space"
        }
    }

    private func progress(_ variant: Variant) -> String {
        switch variant {
        case .delete: "Deleting"
        case .remove: "Removing"
        case .forget: "Forgetting"
        }
    }

    private func heading(_ variant: Variant) -> String {
        switch variant {
        case .delete: "Delete \(space.name)?"
        case .remove: "Remove from this device"
        case .forget: "Forget this Space?"
        }
    }

    private func message(_ variant: Variant) -> String {
        switch variant {
        case .remove: return "This Space was closed by its owner. Removing it deletes the local copy from this device only."
        case .forget: return "You no longer have access. This removes the local copy from this device. It does not affect other members."
        case .delete:
            let billing = space.billingStatus.notice == nil
                ? "" : "\n\nDeleting a Space does not cancel billing. Cancelling billing does not delete this Space."
            return "This permanently closes this Space for everyone and ends all member access. Confirm with Face ID or your passcode. Cloud files are deleted asynchronously after closure. The Closed Space stays on this device until you remove it. This cannot be undone." + billing
        }
    }

    private func confirm(_ variant: Variant) async {
        working = true
        defer { working = false }
        let id = retryId ?? mutationId(variant == .delete ? "spaces-delete-space" : "spaces-forget-space")
        retryId = id
        let name = space.name
        status = "\(variant == .remove ? "Removing" : variant == .forget ? "Forgetting" : "Deleting") \(name)."
        let reason: SpaceRefusalReasonDto?
        let done: String?
        if variant == .delete {
            guard let result = await session.deleteSpace(space.spaceId, mutationId: id) else { return status = nil }
            reason = result.denialReason ?? result.unavailableReason
            switch result.status {
            case .pending: done = "\(name) closure pending"
            case .applied, .replayed: done = "\(name) closed"
            case .denied, .unavailable: done = nil
            }
        } else {
            guard let result = await session.forgetSpace(space.spaceId, mutationId: id) else { return status = nil }
            reason = result.denialReason ?? result.unavailableReason
            done = result.status == .applied || result.status == .replayed
                ? (variant == .remove ? "\(name) removed from this device" : "\(name) forgotten") : nil
        }
        guard let done else {
            return status = session.report(reason, or: "Facets couldn't remove this Space.")
        }
        retryId = nil
        status = done
        announce(done)
        if variant != .delete { dismiss() }
    }
}
