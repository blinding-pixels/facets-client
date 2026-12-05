import Foundation

enum HeldRead: Hashable {
    case records(spaceId: String)
    case space(spaceId: String)
    case storage(spaceId: String)
    case week(spaceId: String, of: String?)
    case documents(spaceId: String, projectId: String)
    case files(spaceId: String, projectId: String?)
    case preview(fileId: String, spaceId: String, projectId: String?)
    case accountStatus, syncActivity, backup, devices, accountStorage, settings, invites
}

enum HeldReads {
    static let quiet = TaskLocal(wrappedValue: false)
}

extension PhoneSession {
    func held<Value>(_ read: HeldRead) -> Value? { heldReads[read] as? Value }

    func hold(_ read: HeldRead) async {
        guard heldReads[read] == nil else { return }
        heldAsks.insert(read)
        await reread(read)
    }

    func reread(_ read: HeldRead) async {
        if let value = await answer(read), phase == .ready { heldReads[read] = value }
    }

    func reread() async {
        await loadToday()
        await heldPass?.value
    }

    func refreshHeld() {
        guard heldPass == nil else { return }
        heldPass = Task {
            var passed = -1
            while passed != revision, phase == .ready, !Task.isCancelled {
                passed = revision
                let reads = everyRead
                heldReads = heldReads.filter { reads.contains($0.key) || heldAsks.contains($0.key) }
                await HeldReads.quiet.withValue(true) {
                    await withTaskGroup(of: Void.self) { group in
                        for read in reads {
                            group.addTask { @MainActor in
                                if let value = await self.answer(read), self.phase == .ready, !Task.isCancelled { self.heldReads[read] = value }
                            }
                        }
                    }
                }
            }
            if !Task.isCancelled { heldPass = nil }
        }
    }

    private var everyRead: Set<HeldRead> {
        var reads: Set<HeldRead> = [.accountStatus, .syncActivity, .backup, .devices, .accountStorage, .settings, .invites]
        for space in today.spaces where space.membershipStatus != .joining {
            reads.formUnion([.records(spaceId: space.spaceId), .week(spaceId: space.spaceId, of: nil), .files(spaceId: space.spaceId, projectId: nil)])
            if space.isActive { reads.formUnion([.space(spaceId: space.spaceId), .storage(spaceId: space.spaceId)]) }
        }
        for project in today.model?.projects ?? [] where project.isAccessible {
            reads.formUnion([.documents(spaceId: project.spaceId, projectId: project.sourceProjectId),
                             .files(spaceId: project.spaceId, projectId: project.sourceProjectId)])
        }
        return reads.union(heldAsks)
    }

    private func answer(_ read: HeldRead) async -> Any? {
        switch read {
        case let .records(spaceId): return await readOperationalRecords(in: spaceId)
        case let .space(spaceId): return await spaceDetail(spaceId)
        case let .storage(spaceId): return await storage(of: spaceId)
        case let .week(spaceId, day): return await operationalWeek(in: spaceId, of: day)
        case let .documents(spaceId, projectId): return await documents(spaceId: spaceId, projectId: projectId)
        case let .files(spaceId, projectId): return await files(spaceId: spaceId, projectId: projectId)
        case let .preview(fileId, spaceId, projectId):
            return await previewDecision(.init(fileId: fileId, spaceId: spaceId, sourceProjectId: projectId))
        case .accountStatus: return await accountStatus()
        case .syncActivity: return await syncActivity()
        case .backup: return await cloudBackupStatus()
        case .devices: return await devices()
        case .accountStorage: return await accountStorage()
        case .settings: return await accountSettings()
        case .invites: return await receivedInvites()
        }
    }
}
