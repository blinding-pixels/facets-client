import SwiftUI

typealias AddKind = AddDraftKindDto

extension AddDraftKindDto: CaseIterable, Identifiable {
    public static let allCases: [Self] = [.task, .event, .reminder, .thought]
    public var id: Self { self }

    init?(_ preview: CapturePreviewResultDto) {
        switch preview {
        case .task: self = .task
        case .calendarEvent: self = .event
        case .reminder: self = .reminder
        case .thought: self = .thought
        case .ambiguous, .unsupported: return nil
        }
    }

    var title: String {
        switch self {
        case .task: "Task"
        case .event: "Event"
        case .reminder: "Reminder"
        case .thought: "Thought"
        }
    }
}

struct AddDraft: Equatable {
    static let priorities: [(CaptureTaskPriorityDto?, String)] = [(nil, "None"), (.low, "Low"), (.medium, "Medium"), (.high, "High")]

    var title = ""
    var hasDate = false
    var hasTime = false
    var due: Date
    var priority: CaptureTaskPriorityDto?
    var allDay = false
    var start: Date
    var end: Date?
    var location = ""
    var remindAt: Date
    var recurrence: CaptureRecurrenceDto?
    var assigneeChoices: [CaptureAssigneeChoiceDto] = []

    init(at now: Date) {
        due = now
        start = now
        remindAt = now
    }

    static func read(_ preview: CapturePreviewResultDto, at now: Date, in zone: TimeZone) -> AddDraft? {
        switch preview {
        case let .task(_, _, _, draft, _), let .calendarEvent(_, _, _, draft, _), let .reminder(_, _, _, draft, _):
            var read = AddDraft(at: now)
            read.apply(draft, in: zone)
            if case let .task(_, _, task, _, _) = preview { read.assigneeChoices = task.assigneeChoices }
            return read
        default:
            return nil
        }
    }

    mutating func take(_ read: AddDraft, since last: AddDraft) {
        func field<Value: Equatable>(_ path: WritableKeyPath<AddDraft, Value>) {
            if read[keyPath: path] != last[keyPath: path] { self[keyPath: path] = read[keyPath: path] }
        }
        field(\.title); field(\.hasDate); field(\.hasTime); field(\.due); field(\.priority); field(\.allDay)
        field(\.start); field(\.end); field(\.location); field(\.remindAt); field(\.recurrence); field(\.assigneeChoices)
    }

    private mutating func apply(_ draft: CaptureEditablePreviewDraftDto, in zone: TimeZone) {
        switch draft {
        case let .task(title, recurrence, due, _, _, priority):
            self.title = title
            self.recurrence = Self.repeating(recurrence)
            self.priority = priority
            switch due {
            case let .at(at)?: if let date = Instant.date(at) { (hasDate, hasTime, self.due) = (true, true, date) }
            case let .date(date)?: if let date = Instant.day(date, in: zone) { (hasDate, hasTime, self.due) = (true, false, date) }
            case nil: break
            }
        case let .calendarEvent(title, recurrence, schedule, _, _, _, _, location):
            self.title = title
            self.recurrence = Self.repeating(recurrence)
            self.location = location ?? ""
            switch schedule {
            case let .at(startAt, endAt)?:
                if let start = Instant.date(startAt) {
                    (allDay, self.start, end) = (false, start, endAt.flatMap(Instant.date))
                }
            case let .date(startDate, endDate)?:
                if let start = Instant.day(startDate, in: zone) {
                    (allDay, self.start, end) = (true, start, Instant.day(endDate, in: zone))
                }
            case nil: break
            }
        case let .reminder(title, recurrence, remindAt, _, location):
            self.title = title
            self.recurrence = Self.repeating(recurrence)
            self.location = location ?? ""
            if let at = remindAt.flatMap(Instant.date) { self.remindAt = at }
        case let .thought(title):
            self.title = title
            recurrence = nil
        }
    }

    private static func repeating(_ recurrence: CaptureRecurrenceDto?) -> CaptureRecurrenceDto? {
        recurrence?.rrule == nil ? nil : recurrence
    }
}

struct AddForm: Equatable {
    var kind: AddKind
    var kindPicked = false
    var sentence = ""
    var parsed: AddDraftDto?
    var opened: Date
    var read: AddDraft
    var draft: AddDraft
    var spaceId: String?
    var projectId: String?
    var newSpaceName = ""
    var clientMutationId = "iphone-add-\(UUID().uuidString)"
    var refusal: String?
    var timePickedFor: AddKind?
    var assigneePicks: [String: String?] = [:]

    init(kind: AddKind? = nil, sentence: String = "", opened: Date = Instant.now) {
        self.kind = kind ?? .thought
        kindPicked = kind != nil
        self.sentence = sentence
        self.opened = opened
        read = AddDraft(at: opened)
        draft = read
    }

    mutating func pick(_ kind: AddKind) {
        (self.kind, kindPicked) = (kind, true)
    }

    mutating func take(_ preview: CapturePreviewResultDto, for input: AddDraftDto, in zone: TimeZone) {
        if !kindPicked, let decided = AddKind(preview) { kind = decided }
        if let next = AddDraft.read(preview, at: opened, in: zone) {
            draft.take(next, since: read)
            read = next
        }
        parsed = AddDraftDto(kind: kind, sentence: input.sentence)
    }

    mutating func forgetAssignees() {
        (read.assigneeChoices, draft.assigneeChoices, assigneePicks, parsed) = ([], [], [:], nil)
    }

    func answer(_ choice: CaptureAssigneeChoiceDto) -> String?? {
        assigneePicks[choice.typed] ?? (choice.matched ? .some(choice.members.first?.memberId) : nil)
    }

    var assigneeMemberIds: [String] {
        guard kind == .task else { return [] }
        var seen = Set<String>()
        return draft.assigneeChoices.compactMap { answer($0).flatMap { $0 } }.filter { seen.insert($0).inserted }
    }

    mutating func pickedTimes() -> (at: String?, endAt: String?) {
        let picked: (at: Date, endAt: Date?, byHand: Bool)? = switch kind {
        case .event where !draft.allDay: (draft.start, draft.end, (draft.allDay, draft.start, draft.end) != (read.allDay, read.start, read.end))
        case .task where draft.hasDate && draft.hasTime: (draft.due, nil, (draft.hasTime, draft.due) != (read.hasTime, read.due))
        case .reminder: (draft.remindAt, nil, draft.remindAt != read.remindAt)
        default: nil
        }
        guard let picked else { return (nil, nil) }
        if picked.byHand { timePickedFor = kind }
        guard timePickedFor == kind else { return (nil, nil) }
        return (Instant.text(picked.at), picked.endAt.map(Instant.text))
    }

    func canSave(in today: TodayState) -> Bool {
        let title = (kind == .thought ? sentence : draft.title).trimmingCharacters(in: .whitespacesAndNewlines)
        return !title.isEmpty && (kind == .thought || today.captureSpace(picked: spaceId) != nil)
            && (kind != .task || draft.assigneeChoices.allSatisfy { answer($0) != nil })
    }

    func capture(in zone: TimeZone) -> CaptureEditableDraftDto {
        let title = draft.title.trimmingCharacters(in: .whitespacesAndNewlines)
        let location = draft.location.trimmingCharacters(in: .whitespaces)
        switch kind {
        case .task:
            let due: CaptureTaskDueDto? = draft.hasDate
                ? (draft.hasTime ? .at(at: Instant.text(draft.due)) : .date(date: Instant.dayText(draft.due, in: zone)))
                : nil
            return .task(title: title, recurrence: draft.recurrence, due: due, dueDateText: nil, dueTimeText: nil,
                         priority: draft.priority)
        case .event:
            let end = draft.end.map { max($0, draft.start) }
            let schedule: CaptureEventScheduleDto = draft.allDay
                ? .date(startDate: Instant.dayText(draft.start, in: zone), endDate: Instant.dayText(end ?? draft.start, in: zone))
                : .at(startAt: Instant.text(draft.start), endAt: end.map(Instant.text))
            return .calendarEvent(title: title, recurrence: draft.recurrence, schedule: schedule, dateText: nil, timeText: nil,
                                  endTimeText: nil, durationMinutes: nil, location: location.isEmpty ? nil : location)
        case .reminder:
            return .reminder(title: title, recurrence: draft.recurrence, remindAt: Instant.text(draft.remindAt),
                             remindAtText: nil, location: location.isEmpty ? nil : location)
        case .thought:
            return .thought(text: sentence)
        }
    }
}

struct AddSheet: View {
    @ObservedObject var session: PhoneSession
    @Binding private var form: AddForm
    @State private var naming = false
    @FocusState private var typing: Bool
    private var thinking: Bool { form.kindPicked && form.kind == .thought }

    init(session: PhoneSession) {
        self.session = session
        _form = Binding(get: { session.addForm ?? AddForm() }, set: { session.keepAddForm($0) })
    }

    var body: some View {
        NavigationStack {
            FacetsForm {
                Picker("Kind", selection: Binding(get: { form.kind }, set: { form.pick($0) })) {
                    ForEach(AddKind.allCases) { Text($0.title).tag($0) }
                }
                .pickerStyle(.segmented)
                Section {
                    TextField(thinking ? "What's on your mind?" : "Type it, like “dentist thursday 3pm”", text: $form.sentence, axis: .vertical)
                        .accessibilityLabel(thinking ? "Thought" : "Describe it in a sentence")
                        .focused($typing)
                    if session.listening {
                        Button("Stop dictating", systemImage: "mic.fill") { session.stopDictating() }
                    }
                }
                switch form.kind {
                case .task: taskFields
                case .event: eventFields
                case .reminder: reminderFields
                case .thought: EmptyView()
                }
                if form.kind != .thought { spaceSection }
                if form.kind == .task, !form.draft.assigneeChoices.isEmpty { assigneeSection }
                if form.kind != .thought {
                    if let refusal = form.refusal {
                        Section {
                            Text(refusal)
                                .foregroundStyle(Tokens.Tint.refusal)
                                .accessibilityAddTraits(.updatesFrequently)
                        }
                    }
                }
            }
            .onChange(of: session.today.zone) { Task { form.parsed = nil; await read() } }
            .onChange(of: captureSpaceId) { Task { form.forgetAssignees(); await read() } }
            .task(id: captureSpaceId) { if let captureSpaceId { await session.hold(.space(spaceId: captureSpaceId)) } }
            .navigationTitle("New \(form.kind.title)")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { session.closeAddSheet() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") { Task { await save() } }
                        .disabled(!form.canSave(in: session.today))
                }
            }
            .alert("New Space", isPresented: $naming) {
                TextField("Name", text: $form.newSpaceName)
                Button("Create") { Task { await createSpace() } }
                Button("Cancel", role: .cancel) {}
            }
            .task(id: AddDraftDto(kind: form.kind, sentence: form.sentence)) { await read() }
            .onAppear { typing = !session.listening }
        }
        .interactiveDismissDisabled()
    }

    private var taskFields: some View {
        Section {
            TextField("Title", text: $form.draft.title)
            Toggle("Due date", isOn: $form.draft.hasDate)
            if form.draft.hasDate {
                TimePicker(label: "Due", date: $form.draft.due, parts: form.draft.hasTime ? [.date, .hourAndMinute] : [.date])
                Toggle("Add a time", isOn: $form.draft.hasTime)
            }
            Picker("Priority", selection: $form.draft.priority) {
                ForEach(AddDraft.priorities, id: \.1) { priority, name in Text(name).tag(priority) }
            }
            .pickerStyle(.navigationLink)
            RepeatRow(recurrence: $form.draft.recurrence)
        }
    }

    private var eventFields: some View {
        Section {
            TextField("Title", text: $form.draft.title)
            Toggle("All day", isOn: $form.draft.allDay)
            TimePicker(label: "Starts", date: Binding(get: { form.draft.start }, set: { session.moveAddStart(to: $0) }), parts: form.draft.allDay ? [.date] : [.date, .hourAndMinute])
            if form.draft.end == nil {
                LabeledContent("Ends", value: form.draft.allDay ? "The same day" : "After your usual event length")
                Button("Choose when it ends") { form.draft.end = form.draft.start }
            } else {
                TimePicker(label: "Ends", date: Binding(get: { form.draft.end ?? form.draft.start }, set: { form.draft.end = $0 }),
                           from: form.draft.start, parts: form.draft.allDay ? [.date] : [.date, .hourAndMinute])
            }
            TextField("Location", text: $form.draft.location)
            RepeatRow(recurrence: $form.draft.recurrence)
        }
    }

    private var reminderFields: some View {
        Section {
            TextField("Title", text: $form.draft.title)
            TimePicker(label: "Remind me", date: $form.draft.remindAt)
            TextField("Location", text: $form.draft.location)
            RepeatRow(recurrence: $form.draft.recurrence)
        }
    }

    private var captureSpaceId: String? { session.today.captureSpace(picked: form.spaceId)?.spaceId }

    private var assigneeSection: some View {
        Section("For") {
            ForEach(Array(form.draft.assigneeChoices.enumerated()), id: \.offset) { _, choice in
                Picker(choice.matched ? "For" : "Who is \(choice.typed)?",
                       selection: Binding(get: { form.answer(choice) }, set: { form.assigneePicks[choice.typed] = $0 })) {
                    if !choice.matched { Text("Choose someone").tag(String??.none) }
                    ForEach(choice.matched ? spaceMembers(or: choice.members) : choice.members, id: \.memberId) {
                        Text($0.name).tag(String??.some($0.memberId))
                    }
                    Text(choice.matched ? "Nobody" : "Nobody (leave the name out)").tag(String??.some(nil))
                }
                .pickerStyle(.navigationLink)
            }
        }
    }

    private func spaceMembers(or fallback: [CaptureAssigneeMemberDto]) -> [CaptureAssigneeMemberDto] {
        guard let captureSpaceId, case let .success(roster) = session.roster(captureSpaceId) else { return fallback }
        return roster.members.map { CaptureAssigneeMemberDto(memberId: $0.memberId, name: $0.name) }
    }

    private var spaceSection: some View {
        Section("Space") {
            if session.today.publishableSpaces.isEmpty {
                Text("You don't have a Space you can add to yet.")
            } else {
                Picker("Space", selection: Binding(get: { session.today.captureSpace(picked: form.spaceId)?.spaceId }, set: { form.spaceId = $0 })) {
                    ForEach(session.today.publishableSpaces, id: \.spaceId) { Text($0.name).tag(Optional($0.spaceId)) }
                }
                .pickerStyle(.navigationLink)
                if let space = session.today.captureSpace(picked: form.spaceId), !projects(in: space).isEmpty {
                    Picker("Project", selection: Binding(get: { project(in: space)?.sourceProjectId }, set: { form.projectId = $0 })) {
                        Text("No Project").tag(String?.none)
                        ForEach(projects(in: space), id: \.sourceProjectId) { Text($0.name).tag(Optional($0.sourceProjectId)) }
                    }
                    .pickerStyle(.navigationLink)
                }
            }
            Button("New Space…") { naming = true }
        }
    }

    private func projects(in space: SpacesReadModelSpaceDto) -> [SpacesReadModelProjectDto] {
        session.detail(space.spaceId).projects.filter(\.isAccessible)
    }

    private func project(in space: SpacesReadModelSpaceDto) -> SpacesReadModelProjectDto? {
        projects(in: space).first { $0.sourceProjectId == form.projectId }
    }

    private func read() async {
        let input = AddDraftDto(kind: form.kind, sentence: form.sentence)
        guard !thinking, input != form.parsed, !input.sentence.trimmingCharacters(in: .whitespaces).isEmpty else { return }
        let picked = form.pickedTimes()
        let space = session.today.captureSpace(picked: form.spaceId)
        guard let preview = await session.preview(input.sentence, as: form.kindPicked ? input.kind : nil, picked: picked, in: space),
              input == AddDraftDto(kind: form.kind, sentence: form.sentence), input != form.parsed,
              space?.spaceId == captureSpaceId else { return }
        form.take(preview, for: input, in: session.today.zone)
    }

    private func createSpace() async {
        let name = form.newSpaceName.trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty, let id = await session.createSpace(named: name) else { return }
        form.newSpaceName = ""
        form.spaceId = id
    }

    private func save() async {
        await read()
        let saved: Bool
        if form.kind == .thought {
            saved = await session.saveThought(form.sentence, clientMutationId: form.clientMutationId)
        } else if let space = session.today.captureSpace(picked: form.spaceId) {
            form.refusal = await session.saveCapture(form.capture(in: session.today.zone), from: form.sentence, in: space,
                                                     project: project(in: space), for: form.assigneeMemberIds,
                                                     clientMutationId: form.clientMutationId)
            saved = form.refusal == nil
        } else {
            form.refusal = "Choose a Space you can add to."
            saved = false
        }
        if saved { session.closeAddSheet() }
    }
}

struct RepeatRow: View {
    @Binding var recurrence: CaptureRecurrenceDto?

    var body: some View {
        if let recurrence {
            LabeledContent("Repeats", value: recurrence.label)
            Button("Don't repeat") { self.recurrence = nil }
        }
    }
}
