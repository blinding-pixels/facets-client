import SwiftUI

struct OperationalItem: Identifiable, Hashable {
    typealias Kind = TodayItem.Kind

    let id: String
    let kind: Kind
    let title: String
    let projectId: String?
    let projectName: String?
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

    init(_ record: SpaceOperationalDayItemDto, projects: [String: String], on day: SpaceOperationalDateDto?) {
        id = record.recordId
        kind = record.kind
        title = record.title
        projectId = record.sourceProjectId
        projectName = record.sourceProjectId.flatMap { projects[$0] }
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
    let listed: [OperationalItem]
    let timeline: [OperationalItem]
    let openTasks: Int
    let upcomingEvents: Int
    let pendingReminders: Int

    init(items: [OperationalItem] = [], unreadable: String? = nil) {
        self.items = items
        self.unreadable = unreadable
        listed = items.sorted { ($0.open ? 0 : 1, $0.title, $0.id) < ($1.open ? 0 : 1, $1.title, $1.id) }
        let open = items.filter(\.open)
        timeline = Array(open.filter { $0.day != nil }.reversed()) + open.filter { $0.day == nil }
        openTasks = items.count { $0.kind == .task && $0.open }
        upcomingEvents = items.count { $0.kind == .event && $0.upcoming }
        pendingReminders = items.count { $0.kind == .reminder && $0.open }
    }

    static func scoped(_ items: [OperationalItem], to projectId: String?) -> [OperationalItem] {
        projectId.map { id in items.filter { $0.projectId == id } } ?? items
    }
}

enum OperationalKind: String, CaseIterable, Identifiable {
    case calendar, tasks, reminders

    var id: String { rawValue }
    var title: String { rawValue.capitalized }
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
        return switch day.relative {
        case .yesterday: "Yesterday"
        case .today: "Today"
        case .tomorrow: "Tomorrow"
        case .other: times.words(day.startsAt, .day)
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
                let open = records.openTasks
                Text(projectCount == 0 ? "No Projects in this Space yet."
                     : "\(open) open task\(open == 1 ? "" : "s") across \(projectCount) Project\(projectCount == 1 ? "" : "s").")
                LabeledContent("Projects", value: "\(projectCount)")
                LabeledContent("Open tasks", value: "\(open)")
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

    private var readOnly: Bool { session.today.spaces.first { $0.spaceId == scope.spaceId }?.editable != true }
    private var context: String { scope.projectId == nil ? "Space" : "Project" }
    private var records: OperationalRecords? { session.held(.records(spaceId: scope.spaceId)) }
    private var week: SpaceOperationalDaysDto? { session.held(.week(spaceId: scope.spaceId, of: weekOf)) }

    var body: some View {
        FacetsList {
            if let records, records.unreadable == nil {
                let items = OperationalRecords.scoped(records.listed, to: scope.projectId).filter { $0.kind == kind.item }
                if kind == .calendar { calendar(items) } else { list(items) }
                StatusLine(words: status)
            } else if let records {
                StatePanel(title: "\(kind.title) unavailable", systemImage: "exclamationmark.triangle", message: records.unreadable ?? "")
            }
        }
        .navigationTitle("\(context) \(kind.title)")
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
            Text("\(item.projectName ?? scope.name) • \(WhenWords.moment(item, times))").foregroundStyle(Tokens.Tint.secondary)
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
            .disabled(readOnly)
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
                            Text(event.projectName ?? scope.name).foregroundStyle(Tokens.Tint.secondary)
                            if let location = event.location, !location.isEmpty { Text(location) }
                            if !readOnly {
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

    private func change(_ item: OperationalItem, _ change: OperationalChange) async {
        status = await session.change(item, change, in: scope.spaceId)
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
    @State private var filter: OperationalItem.Kind?

    private var records: OperationalRecords? { session.held(.records(spaceId: scope.spaceId)) }

    var body: some View {
        FacetsList {
            Picker("Timeline filters", selection: $filter) {
                Text("All").tag(OperationalItem.Kind?.none)
                Text("Tasks").tag(OperationalItem.Kind?.some(.task))
                Text("Events").tag(OperationalItem.Kind?.some(.event))
                Text("Reminders").tag(OperationalItem.Kind?.some(.reminder))
            }
            .pickerStyle(.segmented)
            if let records, records.unreadable == nil {
                let items = OperationalRecords.scoped(records.timeline, to: scope.projectId).filter { filter == nil || $0.kind == filter }
                if items.isEmpty { Text("No timeline records match the current filter.") }
                ForEach(Self.days(items, times)) { day in
                    Section(day.label) {
                        ForEach(day.items) { item in
                            let moment = WhenWords.moment(item, times)
                            NavigationLink {
                                OperationalScreen(session: session, scope: scope, kind: Self.kind(item.kind), selected: item.id)
                            } label: {
                                VStack(alignment: .leading) {
                                    Text(item.kind.word.capitalized).font(Tokens.Typeface.status)
                                    Text(item.title).font(Tokens.Typeface.emphasis)
                                    Text(moment).foregroundStyle(Tokens.Tint.secondary)
                                }
                            }
                            .accessibilityLabel("\(item.kind.word): \(item.title). \(moment)")
                        }
                    }
                }
            } else if let records {
                StatePanel(title: "Timeline unavailable", systemImage: "exclamationmark.triangle", message: records.unreadable ?? "")
            }
        }
        .navigationTitle(scope.projectId == nil ? "Timeline" : "Project timeline")
        .task { await session.hold(.records(spaceId: scope.spaceId)) }
    }

    struct Day: Identifiable {
        let id: String
        let label: String
        var items: [OperationalItem]
    }

    static func days(_ items: [OperationalItem], _ times: Times) -> [Day] {
        var days: [Day] = []
        for item in items {
            let id = item.day?.date ?? ""
            if let index = days.firstIndex(where: { $0.id == id }) {
                days[index].items.append(item)
            } else {
                days.append(Day(id: id, label: WhenWords.day(item.day, times), items: [item]))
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
