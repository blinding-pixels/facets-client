import SwiftUI

struct OperationalItem: Identifiable, Hashable {
    typealias Kind = TodayItem.Kind

    let id: String
    let kind: Kind
    let title: String
    let spaceId: String
    let projectId: String?
    let place: String
    let day: SpaceOperationalDateDto?
    let at: String?
    let state: SpaceOperationalItemStateDto
    let open: Bool
    let upcoming: Bool
    let overdue: Bool
    let priority: String?
    let location: String?
    let repeats: String?
    var occurrence: String?

    init(_ record: SpaceOperationalDayItemDto, place: String, on day: SpaceOperationalDateDto?) {
        id = record.recordId
        kind = record.kind
        title = record.title
        spaceId = record.spaceId
        projectId = record.sourceProjectId
        self.place = place
        self.day = day
        at = record.at
        state = record.state
        open = record.open
        upcoming = record.upcoming
        overdue = record.overdue
        priority = record.priority
        location = record.location
        repeats = record.repeats
        occurrence = record.occurrence
    }
}

extension TodayItem.Kind {
    var word: String {
        switch self {
        case .task: "task"
        case .event: "event"
        case .reminder: "reminder"
        }
    }
}

extension SpaceOperationalItemStateDto {
    var words: String {
        switch self {
        case .todo: "To do"
        case .done: "Done"
        case .scheduled: "Scheduled"
        case .fired: "Completed"
        case .dismissed: "Dismissed"
        }
    }
}

struct OperationalRecords {
    let items: [OperationalItem]
    let unreadable: String?
    let unreadSpaces: Int
    let relative: [String: SpaceOperationalRelativeDayDto]
    let listed: [OperationalItem]
    let timeline: [OperationalItem]
    let openTasks: Int
    let upcomingEvents: Int
    let pendingReminders: Int

    init(items: [OperationalItem] = [], unreadable: String? = nil, unreadSpaces: Int = 0,
         relative: [String: SpaceOperationalRelativeDayDto] = [:]) {
        self.items = items
        self.unreadable = unreadable
        self.unreadSpaces = unreadSpaces
        self.relative = relative
        let open = items.filter(\.open)
        listed = open + items.filter { !$0.open }
        timeline = Array(open.filter { $0.day != nil }.reversed()) + open.filter { $0.day == nil }
        openTasks = items.count { $0.kind == .task && $0.open }
        upcomingEvents = items.count { $0.kind == .event && $0.upcoming }
        pendingReminders = items.count { $0.kind == .reminder && $0.open }
    }

    var openTaskSummary: String {
        let open = items.filter { $0.kind == .task && $0.open }
        let inProjects = open.compactMap(\.projectId)
        let inSpace = open.count - inProjects.count
        let projects = "in \(Self.count(Set(inProjects).count, "Project"))"
        if open.isEmpty { return "No open tasks." }
        if inProjects.isEmpty { return "\(Self.count(inSpace, "open task")) in this Space." }
        if inSpace == 0 { return "\(Self.count(inProjects.count, "open task")) \(projects)." }
        return "\(Self.count(open.count, "open task")): \(inSpace) in this Space, \(inProjects.count) \(projects)."
    }

    private static func count(_ amount: Int, _ noun: String) -> String { "\(amount) \(noun)\(amount == 1 ? "" : "s")" }

    static func scoped(_ items: [OperationalItem], to projectId: String?) -> [OperationalItem] {
        projectId.map { id in items.filter { $0.projectId == id } } ?? items
    }
}

enum OperationalKind: String, CaseIterable, Identifiable {
    case calendar, tasks, reminders

    var id: String { rawValue }
    var title: String { rawValue.capitalized }
    var add: AddKind {
        switch self {
        case .calendar: .event
        case .tasks: .task
        case .reminders: .reminder
        }
    }

    var item: OperationalItem.Kind {
        switch self {
        case .calendar: .event
        case .tasks: .task
        case .reminders: .reminder
        }
    }
}

enum WhenWords {
    static func day(_ day: SpaceOperationalDateDto?, _ times: Times) -> String {
        guard let day else { return "No date" }
        return Self.day(day.relative, starting: day.startsAt, times)
    }

    static func day(_ relative: SpaceOperationalRelativeDayDto, starting at: String, _ times: Times) -> String {
        switch relative {
        case .yesterday: "Yesterday"
        case .today: "Today"
        case .tomorrow: "Tomorrow"
        case .other: times.words(at, .day)
        }
    }

    static func moment(_ item: OperationalItem, _ times: Times) -> String {
        guard item.day != nil else { return "No date" }
        let label = day(item.day, times)
        guard let at = item.at else { return item.kind == .event ? "\(label) · All day" : label }
        return "\(label) at \(times.words(at, .clock))"
    }
}

struct SpaceSummarySection: View {
    let scope: SpaceScope
    let projectCount: Int
    let records: OperationalRecords?

    var body: some View {
        Section(scope.name) {
            if let records, records.unreadable == nil {
                Text(records.openTaskSummary)
                LabeledContent("Projects", value: "\(projectCount)")
                LabeledContent("Open tasks", value: "\(records.openTasks)")
                LabeledContent("Upcoming events", value: "\(records.upcomingEvents)")
                LabeledContent("Pending reminders", value: "\(records.pendingReminders)")
            } else {
                if let unreadable = records?.unreadable { Text(unreadable) }
                LabeledContent("Projects", value: "\(projectCount)")
            }
        }
    }
}

struct OperationalScreen: View {
    @ObservedObject var session: PhoneSession
    let scope: SpaceScope
    let kind: OperationalKind
    var selected: String?
    @Environment(\.times) private var times
    @State private var weekOf: String?
    @State private var day: String?
    @State private var status: String?
    @State private var revealed = false
    @State private var deleting: OperationalItem?

    private var context: String { scope.projectId == nil ? "Space" : "Project" }
    private var records: OperationalRecords? { session.held(.records(spaceId: scope.spaceId)) }
    private var week: SpaceOperationalDaysDto? { session.held(.week(spaceId: scope.spaceId, of: weekOf)) }

    var body: some View {
        FacetsList {
            if let records, records.unreadable == nil {
                let items = OperationalRecords.scoped(records.listed, to: scope.projectId).filter { $0.kind == kind.item }
                if kind == .calendar { calendar(items) } else { list(items) }
                UnreadSpacesLine(count: records.unreadSpaces)
                StatusLine(words: status)
            } else if let records {
                StatePanel(title: "\(kind.title) unavailable", systemImage: "exclamationmark.triangle", message: records.unreadable ?? "")
            }
        }
        .navigationTitle(scope.isEverySpace ? "\(kind.title) across your Spaces" : "\(context) \(kind.title)")
        .toolbar {
            if !scope.isEverySpace && !readOnly(scope.spaceId) {
                Button("Add \(kind.item.word)") { session.openAddSheet(kind.add, into: scope) }
                    .accessibilityLabel("Add \(kind.item.word) to \(scope.name)")
            }
        }
        .sheet(isPresented: Binding(get: { session.addSheetOpen && session.addInto == scope }, set: { _ in })) {
            AddSheet(session: session).platformPrompts(session)
        }
        .task {
            await session.hold(.records(spaceId: scope.spaceId))
            guard let selected, let records, records.unreadable == nil else { return }
            let item = records.items.first { $0.id == selected }
            status = item != nil
                ? "Selected \(kind.item.word) restored from search."
                : "The requested \(kind.item.word) is missing or inaccessible. Select another \(kind.item.word) from the list."
            if !revealed, let day = item?.day {
                revealed = true
                await session.hold(.week(spaceId: scope.spaceId, of: day.date))
                weekOf = day.date
            }
        }
        .task(id: weekOf) {
            guard kind == .calendar else { return }
            await session.hold(.week(spaceId: scope.spaceId, of: weekOf))
            for neighbour in [week?.previous, week?.next].compactMap({ $0 }) { await session.hold(.week(spaceId: scope.spaceId, of: neighbour)) }
        }
        .confirmationDialog(deleting.map { "Delete \($0.title.isEmpty ? "this \($0.kind.word)" : $0.title)?" } ?? "",
                            isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
                            titleVisibility: .visible, presenting: deleting) { item in
            Button("Delete only this one", role: .destructive) { Task { await change(item, .deleteOne) } }
            Button("Delete all repeats", role: .destructive) { Task { await change(item, .delete) } }
            Button("Cancel", role: .cancel) {}
        } message: { item in
            Text("This \(item.kind.word) repeats\(item.repeats.map { ": \($0)" } ?? "").")
        }
    }

    @ViewBuilder private func list(_ items: [OperationalItem]) -> some View {
        let active = items.count(where: \.open)
        Section {
            if items.isEmpty {
                Text("Nothing here.")
                Text("Nothing open in \(scope.name).").foregroundStyle(Tokens.Tint.secondary)
            }
            ForEach(items) { item in row(item) }
        } header: {
            Text("\(active) \(kind == .tasks ? "open" : "active") \(kind.item.word)\(active == 1 ? "" : "s")")
        }
    }

    private func row(_ item: OperationalItem) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(item.title.isEmpty ? "Untitled \(item.kind.word)" : item.title).font(Tokens.Typeface.emphasis)
            Text("\(item.place) • \(WhenWords.moment(item, times))").foregroundStyle(Tokens.Tint.secondary)
            if let location = item.location, !location.isEmpty { Text(location) }
            if let repeats = item.repeats { Text(repeats).foregroundStyle(Tokens.Tint.secondary) }
            HStack {
                Text(item.state.words)
                if item.overdue { Text("Overdue") }
                if let priority = item.priority { Text(priority.capitalized) }
            }
            .font(Tokens.Typeface.status)
            RowStack {
                if item.kind == .task {
                    Button(item.open ? "Mark complete" : "Mark incomplete") { Task { await change(item, item.open ? .complete : .reopen) } }
                } else if item.open {
                    Button("Dismiss") { Task { await change(item, .dismiss) } }
                }
                Button("Delete", role: .destructive) { delete(item) }
            }
            .facetsButton()
            .disabled(readOnly(item.spaceId))
        }
        .facetsRow(highlighted: item.id == selected, by: 0.12)
    }

    @ViewBuilder private func calendar(_ events: [OperationalItem]) -> some View {
        if let week {
            let byId = Dictionary(events.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
            let on = { (date: SpaceOperationalDateDto) in date.items.filter { $0.kind == .event && byId[$0.recordId] != nil } }
            let chosen = week.days.first { $0.date == day }
                ?? week.days.first { date in date.items.contains { $0.recordId == selected } }
                ?? week.days.first { $0.relative == .today } ?? week.days.first
            Section {
                RowStack {
                    Button("Back") { (weekOf, day) = (week.previous, nil) }
                        .accessibilityLabel("Previous week for \(context)")
                    Text([week.days.first, week.days.last].compactMap { $0.map { times.words($0.startsAt, .dayAndYear) } }
                        .joined(separator: " – "))
                        .frame(maxWidth: .infinity)
                    Button("Next") { (weekOf, day) = (week.next, nil) }
                        .accessibilityLabel("Next week for \(context)")
                }
                .buttonStyle(.borderless)
                ForEach(week.days, id: \.date) { date in
                    let count = on(date).count
                    Button { day = date.date } label: {
                        LabeledContent(times.words(date.startsAt, .weekday),
                                       value: count == 1 ? "1 event" : "\(count) events")
                    }
                    .accessibilityAddTraits(chosen?.date == date.date ? .isSelected : [])
                    .accessibilityValue(date.relative == .today ? "Today" : "")
                }
            }
            if let chosen {
                let title = times.words(chosen.startsAt, .longDay)
                Section(title) {
                    let agenda = on(chosen).compactMap { occurrence in byId[occurrence.recordId].map { (occurrence: occurrence, event: $0) } }
                    if agenda.isEmpty {
                        Text("No events for \(title). Try another day or switch the scope.")
                    }
                    ForEach(agenda, id: \.occurrence.id) { entry in
                        let event = entry.event
                        VStack(alignment: .leading, spacing: 4) {
                            Text(times.span(entry.occurrence.at, entry.occurrence.endsAt) ?? "All day")
                                .font(Tokens.Typeface.status)
                            Text(event.title.isEmpty ? "Untitled event" : event.title).font(Tokens.Typeface.emphasis)
                            Text(event.place).foregroundStyle(Tokens.Tint.secondary)
                            if let location = event.location, !location.isEmpty { Text(location) }
                            if !readOnly(event.spaceId) {
                                Button("Delete", role: .destructive) {
                                    var one = event
                                    one.occurrence = entry.occurrence.occurrence
                                    delete(one)
                                }.facetsButton()
                            }
                        }
                    }
                }
            }
        } else {
            Text("This week's events can't be read right now.")
        }
    }

    private func readOnly(_ spaceId: String) -> Bool { session.today.spaces.first { $0.spaceId == spaceId }?.editable != true }

    private func change(_ item: OperationalItem, _ change: OperationalChange) async {
        status = await session.change(item, change, in: item.spaceId)
    }

    private func delete(_ item: OperationalItem) {
        if item.occurrence == nil || (item.kind == .reminder && item.repeats == nil) { Task { await change(item, .delete) } } else { deleting = item }
    }
}

enum OperationalChange { case complete, reopen, dismiss, delete, deleteOne }

struct SpaceTimelineScreen: View {
    @ObservedObject var session: PhoneSession
    let scope: SpaceScope
    @Environment(\.times) private var times
    @State private var filter = Filter.all

    enum Filter: String, CaseIterable, Identifiable {
        case all = "All", tasks = "Tasks", events = "Events", reminders = "Reminders", documents = "Documents", files = "Files"
        var id: Self { self }
        func shows(_ kind: OperationalItem.Kind) -> Bool {
            switch (self, kind) {
            case (.all, _), (.tasks, .task), (.events, .event), (.reminders, .reminder): true
            default: false
            }
        }
    }

    private var records: OperationalRecords? { session.held(.records(spaceId: scope.spaceId)) }
    private var documents: QueryProjectDocumentsResponseDto? { scope.projectId.flatMap { session.held(.documents(spaceId: scope.spaceId, projectId: $0)) } }
    private var files: QueryProjectFilesResponseDto? { scope.projectId.flatMap { session.held(.files(spaceId: scope.spaceId, projectId: $0)) } }
    private var shownDocuments: [ProjectDocumentSummaryDto] { [.all, .documents].contains(filter) ? documents?.documents ?? [] : [] }
    private var shownFiles: [FilesManifestSummaryDto] { [.all, .files].contains(filter) ? files?.files ?? [] : [] }

    var body: some View {
        FacetsList {
            Picker("Timeline filters", selection: $filter) {
                ForEach(scope.projectId == nil ? Array(Filter.allCases.prefix(4)) : Filter.allCases) { Text($0.rawValue).tag($0) }
            }
            .pickerStyle(.navigationLink)
            if documents?.unavailableReason != nil || files?.unavailableReason != nil {
                Text("This Project's documents or files can't be read right now.").foregroundStyle(Tokens.Tint.secondary)
            }
            if let records, records.unreadable == nil {
                let entries = self.entries(records)
                if entries.isEmpty { Text("No timeline records match the current filter.") }
                UnreadSpacesLine(count: records.unreadSpaces)
                ForEach(Self.days(entries)) { day in
                    Section(day.label) {
                        ForEach(day.entries) { entry in
                            NavigationLink(value: entry.destination) {
                                VStack(alignment: .leading) {
                                    Text(entry.word.capitalized).font(Tokens.Typeface.status)
                                    Text(entry.title).font(Tokens.Typeface.emphasis)
                                    Text(entry.when).foregroundStyle(Tokens.Tint.secondary)
                                }
                            }
                            .accessibilityLabel("\(entry.word): \(entry.title). \(entry.when)")
                        }
                    }
                }
            } else if let records {
                StatePanel(title: "Timeline unavailable", systemImage: "exclamationmark.triangle", message: records.unreadable ?? "")
            }
        }
        .navigationTitle(scope.isEverySpace ? "Timeline across your Spaces" : scope.projectId == nil ? "Timeline" : "Project timeline")
        .task {
            await session.hold(.records(spaceId: scope.spaceId))
            guard let projectId = scope.projectId else { return }
            await session.hold(.documents(spaceId: scope.spaceId, projectId: projectId))
            await session.hold(.files(spaceId: scope.spaceId, projectId: projectId))
        }
    }

    struct Entry: Identifiable {
        let id: String
        let word: String
        let title: String
        let when: String
        let day: String
        let label: String
        let at: Date
        let destination: Destination
    }

    struct Day: Identifiable {
        let id: String
        let label: String
        var entries: [Entry]
    }

    private func entries(_ records: OperationalRecords) -> [Entry] {
        let recorded = OperationalRecords.scoped(records.timeline, to: scope.projectId).filter { filter.shows($0.kind) }.map { item in
            Entry(id: "\(item.spaceId)/\(item.id)", word: item.kind.word, title: item.title,
                  when: [WhenWords.moment(item, times), scope.isEverySpace ? item.place : nil].compactMap { $0 }.joined(separator: " · "),
                  day: item.day?.date ?? "", label: WhenWords.day(item.day, times),
                  at: Instant.date(item.at ?? item.day?.startsAt ?? "") ?? .distantPast,
                  destination: Destination(spaceId: item.spaceId, projectId: scope.projectId, surface: Self.kind(item.kind).rawValue, itemId: item.id))
        }
        let updated = { (word: String, id: String, title: String, at: String?, destination: Destination) in
            let date = at.flatMap(Instant.date)
            let day = date.map { Instant.dayText($0, in: times.zone) } ?? ""
            return Entry(id: "\(word)/\(id)", word: word, title: title,
                         when: date.map { "Updated \(times.words($0, .moment))" } ?? "Not saved yet", day: day,
                         label: at.map { WhenWords.day(records.relative[day] ?? .other, starting: $0, times) } ?? WhenWords.day(nil, times),
                         at: date ?? .distantPast, destination: destination)
        }
        let documented = shownDocuments.enumerated().map { index, document in
            updated("document", document.documentId, "\(scope.name) document \(index + 1)", document.updatedAt,
                    Destination(spaceId: scope.spaceId, projectId: scope.projectId, surface: "documents", documentId: document.documentId))
        }
        let filed = shownFiles.map { file in
            updated("file", file.fileId, file.displayName, file.updatedAt,
                    Destination(spaceId: scope.spaceId, projectId: scope.projectId, surface: "files", fileId: file.fileId))
        }
        var rest = (documented + filed).sorted { $0.at > $1.at }[...]
        var merged: [Entry] = []
        for entry in recorded {
            while let next = rest.first, next.at > entry.at {
                merged.append(next)
                rest = rest.dropFirst()
            }
            merged.append(entry)
        }
        return merged + rest
    }

    static func days(_ entries: [Entry]) -> [Day] {
        var days: [Day] = []
        for entry in entries {
            if let index = days.firstIndex(where: { $0.id == entry.day }) {
                days[index].entries.append(entry)
            } else {
                days.append(Day(id: entry.day, label: entry.label, entries: [entry]))
            }
        }
        return days
    }

    static func kind(_ kind: OperationalItem.Kind) -> OperationalKind {
        switch kind {
        case .task: .tasks
        case .event: .calendar
        case .reminder: .reminders
        }
    }
}
