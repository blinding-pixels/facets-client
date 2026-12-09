import Foundation

struct SpaceDetail {
    var space: SpacesReadModelSpaceDto?
    var projects: [SpacesReadModelProjectDto] = []
    var policy: SpacesReadModelInvitePolicyDto?

    init(_ model: QuerySpacesReadModelResponseDto?, spaceId: String) {
        guard let model else { return }
        space = model.spaces.first { $0.spaceId == spaceId }
        projects = model.projects.filter { $0.spaceId == spaceId }.sorted { $0.visibleOrder < $1.visibleOrder }
        policy = model.invitePolicies.first { $0.spaceId == spaceId }
    }
}

extension PhoneSession {
    func report(_ reason: SpaceRefusalReasonDto?, or fallback: String) -> String? {
        guard let reason else {
            problem = fallback
            return nil
        }
        if SpaceWords.waits(reason) { return SpaceWords.refusal(reason) }
        problem = SpaceWords.refusal(reason)
        return nil
    }

    func openSpace(_ spaceId: String) async {
        await read(refusal: CommandWords.refusal) { try await host.facetsSpacesOpenSpace(request: .init(spaceId: spaceId)) }
    }

    func detail(_ spaceId: String) -> SpaceDetail { SpaceDetail(today.model, spaceId: spaceId) }

    func roster(_ spaceId: String) -> Result<SpaceDetailReadModelDto, Unavailable>? { held(.space(spaceId: spaceId)) }

    func spaceDetail(_ spaceId: String) async -> Result<SpaceDetailReadModelDto, Unavailable> {
        await read(or: "This Space's members can't be read right now.", onScreen: true) {
            try await host.facetsSpaceDetailQuery(request: .init(spaceId: spaceId))
        }
    }

    func storage(of spaceId: String) async -> Result<QuerySpaceStorageResponseDto, Unavailable> {
        await read(or: "Storage usage isn't available right now.", onScreen: true) {
            try await host.facetsSpacesQueryStorage(request: .init(spaceId: spaceId))
        }
    }

    func createProject(in spaceId: String, named name: String, pinned: Bool) async -> CreateProjectResponseDto? {
        await read(or: "Project creation is unavailable.", reloads: true) {
            try await host.facetsSpacesCreateProject(request: .init(
                spaceId: spaceId, name: name, clientMutationId: mutationId("spaces-create-project"),
                presentation: .init(isPinned: pinned)))
        }.value
    }

    func reorderProjects(in spaceId: String, to ids: [String]) async -> SpaceProjectMutationResponseDto? {
        await read(or: "Project reorder is unavailable.", reloads: true) {
            try await host.facetsSpacesReorderProjects(request: .init(spaceId: spaceId, orderedProjectIds: ids))
        }.value
    }

    func deleteProject(_ projectId: String, in spaceId: String) async -> SpaceProjectMutationResponseDto? {
        await read(or: "Project deletion is unavailable.", reloads: true) {
            try await host.facetsSpacesDeleteProject(request: .init(spaceId: spaceId, projectId: projectId))
        }.value
    }

    func openBilling(for spaceId: String) async -> OpenSpaceBillingResponseDto? {
        await read(or: "Space billing is unavailable.", reloads: true) {
            try await host.facetsSpacesOpenPaidBilling(request: .init(spaceId: spaceId))
        }.value
    }

    func deleteSpace(_ spaceId: String, mutationId: String) async -> SpaceMembershipMutationResultDto? {
        await read(or: "Facets couldn't remove this Space.", reloads: true) {
            try await host.facetsSpacesDeleteSpace(request: .init(spaceId: spaceId, clientMutationId: mutationId))
        }.value
    }

    func forgetSpace(_ spaceId: String, mutationId: String) async -> SpaceProjectMutationResponseDto? {
        await read(or: "Facets couldn't remove this Space.", reloads: true) {
            try await host.facetsSpacesForgetSpace(request: .init(spaceId: spaceId, clientMutationId: mutationId))
        }.value
    }

    func change(_ change: MembershipChange, in spaceId: String) async -> SpaceMembershipMutationResultDto? {
        await read(or: change.failure, reloads: true) {
            switch change {
            case let .role(memberId, role):
                try await host.facetsSpacesUpdateMemberRole(request: .init(
                    spaceId: spaceId, memberId: memberId, role: role,
                    clientMutationId: mutationId("spaces-update-member-role")))
            case let .remove(memberId):
                try await host.facetsSpacesRemoveMember(request: .init(
                    spaceId: spaceId, memberId: memberId,
                    clientMutationId: mutationId("spaces-remove-member")))
            case let .invite(email, role):
                try await host.facetsSpacesInviteMember(request: .init(
                    spaceId: spaceId, email: email, role: role,
                    clientMutationId: mutationId("spaces-invite-member")))
            case let .cancelInvite(inviteId):
                try await host.facetsSpacesCancelInvite(request: .init(
                    spaceId: spaceId, inviteId: inviteId,
                    clientMutationId: mutationId("spaces-cancel-invite")))
            }
        }.value
    }

    func receivedInvites() async -> (QueryPendingSpaceInvitesResponseDto?, [OwnMemberReturnRequestDto]) {
        let invites = await read(or: "Facets couldn't load your invites. Try again.") {
            try await host.facetsSpacesPendingInvitesQuery(request: .init())
        }.value
        let returns = await read(or: "Facets couldn't load your returns to Spaces. Try again.") {
            try await host.facetsSpacesOwnMemberReturnsQuery(request: .init())
        }.value
        return (invites, returns?.requests ?? [])
    }

    func acceptInvite(_ inviteId: String) async -> AcceptSpaceInviteResponseDto? {
        await read(or: "Facets couldn't accept this invite. Try again.", reloads: true) {
            try await host.facetsSpacesAcceptInvite(request: .init(inviteId: inviteId))
        }.value
    }

    func saveToScratchPad(_ thought: String, space: SpacesReadModelSpaceDto, project: SpacesReadModelProjectDto,
                          clientMutationId: String) async -> CaptureSubmitResponseDto? {
        let response = await read(or: "This capture couldn't be saved. Try again.", reloads: true) {
            try await host.facetsSubmitCapture(request: .init(
                clientMutationId: clientMutationId, sourceText: thought,
                draft: .thought(text: thought), nowIso: nil, timezone: TimeZone.current.identifier,
                locale: Locale.current.identifier,
                scope: .project(label: project.name, spaceId: space.spaceId, projectId: project.sourceProjectId),
                captureApplyCapability: nil, assigneeMemberIds: []))
        }.value
        if let response { sounds.play(response.status == .applied ? .done : .error) }
        return response
    }

    func markNotificationRead(_ notificationId: String) async -> ShellMutationResultDto? {
        await read(or: "This notification couldn't be marked read. Try again.", reloads: true) {
            try await host.facetsShellMarkNotificationRead(request: .init(notificationId: notificationId))
        }.value
    }

    func retryMembershipAction(_ actionId: String, in spaceId: String) async -> SpaceMembershipMutationResultDto? {
        await read(or: "This membership change couldn't be retried. Try again.", reloads: true) {
            try await host.facetsSpacesRetryMembershipAction(request: .init(spaceId: spaceId, actionId: actionId))
        }.value
    }

    func search(_ query: String, from scope: SpaceScope?) async -> Result<[SearchResultDto], Unavailable> {
        let context = QuerySearchContextDto(routeKind: scope == nil ? "home" : scope?.projectId == nil ? "space" : "project",
                                            spaceId: scope?.spaceId, sourceProjectId: scope?.projectId)
        return await read(or: "Search isn't available right now.", onScreen: true) {
            try await host.facetsSearchQuery(request: .init(query: query, limit: 25, context: context)).results
        }
    }

    func beginWordCheck(spaceId: String, memberId: String) async -> BeginManualVerificationResponseDto? {
        await read(or: "Couldn't check this member's words. Try again.", reloads: true) {
            try await host.facetsAccountBeginManualVerificationForMember(request: .init(spaceId: spaceId, memberId: memberId))
        }.value
    }

    func confirmWordCheck(_ sessionId: String) async -> ConfirmManualVerificationResponseDto? {
        await read(or: "Couldn't check this member's words. Try again.", reloads: true) {
            try await host.facetsAccountConfirmManualVerification(request: .init(sessionId: sessionId))
        }.value
    }
}

enum MembershipChange {
    case role(memberId: String, SpaceInviteRoleDto)
    case remove(memberId: String)
    case invite(email: String, SpaceInviteRoleDto)
    case cancelInvite(inviteId: String)

    var failure: String {
        switch self {
        case .role: "Facets could not change that role."
        case .remove: "Facets could not remove that member."
        case .invite: "Facets could not send that invite."
        case .cancelInvite: "Facets could not cancel that invite."
        }
    }
}

func mutationId(_ prefix: String) -> String { "\(prefix):\(UUID().uuidString.lowercased())" }
