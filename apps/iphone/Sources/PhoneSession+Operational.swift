import Foundation

extension PhoneSession {
    func readOperationalRecords(in spaceId: String) async -> OperationalRecords {
        let every = spaceId.isEmpty
        let unreadable = every ? "Facets couldn't read the tasks, events, and reminders in your Spaces."
            : "Facets couldn't read this Space's tasks, events, and reminders."
        let spaceIds = every ? today.spaces.filter { $0.membershipStatus != .joining }.map(\.spaceId) : [spaceId]
        guard let loaded = await read(or: unreadable, {
            try await self.host.facetsSpaceOperationalDayLoad(request: .init(
                spaceIds: spaceIds, deviceTimeZone: TimeZone.current.identifier, range: .records))
        }).value else { return OperationalRecords(unreadable: unreadable) }
        guard every || loaded.unreadableSpaces == 0 else {
            return OperationalRecords(unreadable: "This Space's tasks, events, and reminders can't be read right now.")
        }
        let spaces = Dictionary(today.spaces.map { ($0.spaceId, $0.name) }, uniquingKeysWith: { first, _ in first })
        let projects = Dictionary((today.model?.projects ?? []).map { ([$0.spaceId, $0.sourceProjectId], $0.name) },
                                  uniquingKeysWith: { first, _ in first })
        let item = { (record: SpaceOperationalDayItemDto, day: SpaceOperationalDateDto?) in
            OperationalItem(record, place: record.sourceProjectId.flatMap { projects[[record.spaceId, $0]] } ?? spaces[record.spaceId] ?? "", on: day)
        }
        let dated = loaded.days.flatMap { day in day.items.map { item($0, day) } }
        return OperationalRecords(items: dated + loaded.undated.map { item($0, nil) }, unreadSpaces: Int(loaded.unreadableSpaces),
                                  relative: [loaded.today: .today, loaded.previous: .yesterday, loaded.next: .tomorrow])
    }

    func operationalWeek(in spaceId: String, of day: String?) async -> SpaceOperationalDaysDto? {
        await read(or: "Facets couldn't read this week's events.") {
            try await self.host.facetsSpaceOperationalDayLoad(request: .init(
                spaceIds: [spaceId], deviceTimeZone: TimeZone.current.identifier, range: .week(of: day)))
        }.value
    }

    func saveCapture(_ draft: CaptureEditableDraftDto, from sentence: String, in space: SpacesReadModelSpaceDto,
                     project: SpacesReadModelProjectDto?, for assigneeMemberIds: [String], clientMutationId: String) async -> String? {
        let couldNotSave = "Facets couldn't save this. Try again."
        guard let response = await read(or: couldNotSave, {
            try await self.host.facetsSubmitCapture(request: .init(
                clientMutationId: clientMutationId, sourceText: sentence, draft: draft,
                nowIso: nil, timezone: TimeZone.current.identifier, locale: Locale.current.identifier,
                scope: project.map { .project(label: $0.name, spaceId: space.spaceId, projectId: $0.sourceProjectId) }
                    ?? .space(label: space.name, spaceId: space.spaceId), captureApplyCapability: nil,
                assigneeMemberIds: assigneeMemberIds))
        }).value else { return couldNotSave }
        await loadToday()
        switch response.status {
        case .applied:
            sounds.play(.done)
            return nil
        case .unavailable:
            sounds.play(.error)
            return response.unavailableReason.map(SpaceWords.refusal) ?? response.message
        }
    }

    func change(_ item: OperationalItem, _ change: OperationalChange, in spaceId: String) async -> String? {
        let id = item.id, project = item.projectId, occurrence = change == .deleteOne ? item.occurrence : nil
        let mutation: SpaceOperationalMutationDto = switch (item.kind, change) {
        case (.task, .complete): .completeTask(itemId: id, sourceProjectId: project, occurrence: item.occurrence)
        case (.task, .reopen): .reopenTask(itemId: id, sourceProjectId: project)
        case (.task, _): .deleteTask(itemId: id, sourceProjectId: project, occurrence: occurrence)
        case (.event, _): .deleteEvent(itemId: id, sourceProjectId: project, occurrence: occurrence)
        case (.reminder, .dismiss): .dismissReminder(reminderId: id, sourceProjectId: project, occurrence: item.occurrence)
        case (.reminder, _): .deleteReminder(reminderId: id, sourceProjectId: project, occurrence: occurrence)
        }
        return await saveRecord(mutation, in: spaceId, clientMutationId: mutationId("operational-save"))
    }

    func delete(_ item: OperationalItem, _ change: OperationalChange) async {
        let previous = pendingDelete
        pendingDelete = PendingDelete(item: item, change: change)
        await send(previous)
    }

    func sendPendingDelete() async {
        let pending = pendingDelete
        pendingDelete = nil
        await send(pending)
    }

    private func send(_ pending: PendingDelete?) async {
        guard let pending, let words = await change(pending.item, pending.change, in: pending.item.spaceId) else { return }
        problem = words
    }

    func assign(_ item: OperationalItem, to memberIds: [String]) async -> String? {
        let kind: CaptureEditableKindDto = switch item.kind {
        case .task: .task
        case .event: .calendarEvent
        case .reminder: .reminder
        }
        return await saveRecord(.assign(itemKind: kind, itemId: item.id, sourceProjectId: item.projectId, assigneeMemberIds: memberIds),
                                in: item.spaceId, clientMutationId: mutationId("operational-save"))
    }

    func clearReminder(_ item: TodayItem) async -> String? {
        await saveRecord(.dismissReminder(reminderId: item.recordId, sourceProjectId: item.projectId, occurrence: item.occurrence),
                         in: item.spaceId, clientMutationId: mutationId("operational-save"))
    }

    func snoozeReminder(_ item: TodayItem, until: ReminderSnoozeDto) async -> String? {
        await saveRecord(.snoozeReminder(reminderId: item.recordId, sourceProjectId: item.projectId, until: until,
                                         occurrence: item.occurrence),
                         in: item.spaceId, clientMutationId: mutationId("operational-save"))
    }
}
