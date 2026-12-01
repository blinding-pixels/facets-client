import Foundation

extension PhoneSession {
    func readOperationalRecords(in spaceId: String) async -> OperationalRecords {
        let unreadable = "Facets couldn't read this Space's tasks, events, and reminders."
        guard let loaded = await read(or: unreadable, {
            try await self.host.facetsSpaceOperationalDayLoad(request: .init(
                spaceIds: [spaceId], deviceTimeZone: TimeZone.current.identifier, range: .records))
        }).value else { return OperationalRecords(unreadable: unreadable) }
        guard loaded.unreadableSpaces == 0 else {
            return OperationalRecords(unreadable: "This Space's tasks, events, and reminders can't be read right now.")
        }
        let projects = Dictionary(detail(spaceId).projects.map { ($0.sourceProjectId, $0.name) },
                                  uniquingKeysWith: { first, _ in first })
        let dated = loaded.days.flatMap { day in
            day.items.map { OperationalItem($0, projects: projects, on: day) }
        }
        return OperationalRecords(items: dated + loaded.undated.map { OperationalItem($0, projects: projects, on: nil) })
    }

    func operationalWeek(in spaceId: String, of day: String?) async -> SpaceOperationalDaysDto? {
        await read(or: "Facets couldn't read this week's events.") {
            try await self.host.facetsSpaceOperationalDayLoad(request: .init(
                spaceIds: [spaceId], deviceTimeZone: TimeZone.current.identifier, range: .week(of: day)))
        }.value
    }

    func saveCapture(_ draft: CaptureEditableDraftDto, from sentence: String, in space: SpacesReadModelSpaceDto,
                     clientMutationId: String) async -> String? {
        let couldNotSave = "Facets couldn't save this. Try again."
        guard let response = await read(or: couldNotSave, {
            try await self.host.facetsSubmitCapture(request: .init(
                clientMutationId: clientMutationId, sourceText: sentence, draft: draft,
                nowIso: nil, timezone: TimeZone.current.identifier, locale: Locale.current.identifier,
                scope: .space(label: space.name, spaceId: space.spaceId), captureApplyCapability: nil))
        }).value else { return couldNotSave }
        await loadToday()
        switch response.status {
        case .applied: return nil
        case .unavailable: return response.unavailableReason.map(SpaceWords.refusal) ?? response.message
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
