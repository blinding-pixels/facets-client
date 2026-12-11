import SwiftUI
import UIKit

struct TodayView: View {
    @ObservedObject var session: PhoneSession
    @State private var showingAccount = false
    @State private var rescheduling: OperationalItem?
    @State private var quick: OperationalItem?
    @State private var afterQuick: (OperationalAction, OperationalItem)?
    @State private var deleting: OperationalItem?
    @State private var status: String?
    @StateObject private var places = Places()
    @State private var barHidden = false
    @Namespace private var addMorph
    @Environment(\.times) private var times

    var body: some View {
        NavigationStack(path: $places.path) {
            FacetsList {
                Section {
                    Text(session.today.dayStartsAt.map { times.words($0, .longDay) } ?? "")
                        .font(Tokens.Typeface.screenTitle)
                        .accessibilityAddTraits(.isHeader)
                    NavigationLink { SyncActivityView(session: session) } label: {
                        Text(SyncWords.line(session.today.sync)).font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
                    }
                    .accessibilityLabel("Sync: \(SyncWords.line(session.today.sync))")
                    RetiredNotice(session: session)
                    UpdateNotice(sync: session.today.sync)
                    if session.remindersWontAlert { RemindersOffNotice(session: session) }
                }
                Section {
                    if session.today.items.isEmpty && session.today.unreadSpaces == 0 {
                        Text("Nothing on today.").foregroundStyle(Tokens.Tint.secondary)
                    }
                    UnreadSpacesLine(count: session.today.unreadSpaces)
                    if let day = session.today.day {
                        TodayTrack(strip: DayStrip(day: day), items: shown(session.today.items), drop: drop)
                    }
                    ForEach(shown(session.today.items), id: \.key, content: row)
                    StatusLine(words: status)
                }
                if !shown(session.today.backlog).isEmpty {
                    Section("Backlog") { ForEach(shown(session.today.backlog), id: \.key, content: row) }
                }
                Section("Across your Spaces") {
                    NavigationLink("Tasks", value: Destination(spaceId: "", surface: "tasks"))
                    NavigationLink("Timeline", value: Destination(spaceId: "", surface: "timeline"))
                }
                SpacesSection(session: session)
                if !session.today.thoughts.isEmpty {
                    Section("Quick thoughts") {
                        ForEach(session.today.thoughts, id: \.thoughtId) { QuickThoughtRow(session: session, thought: $0) }
                    }
                }
            }
            .navigationTitle("Today")
            .refreshable { await session.loadToday() }
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button { showingAccount = true } label: {
                        Label("Account", systemImage: "person.crop.circle")
                    }
                }
                ToolbarItemGroup(placement: .topBarTrailing) {
                    SearchButton(session: session)
                    NotificationsButton(session: session)
                }
            }
            .sheet(isPresented: $showingAccount) { AccountSheet(session: session).platformPrompts(session) }
            .sheet(item: $rescheduling) { item in
                if let at = (item.overdue || item.backlog ? nil : item.at).flatMap(Instant.date) ?? session.today.nextHour.flatMap(Instant.date) {
                    RescheduleSheet(item: item, at: at, close: { rescheduling = nil }, save: { at in run { await session.reschedule(item, to: at) } })
                        .platformPrompts(session)
                }
            }
            .sheet(item: $quick, onDismiss: afterQuickView) { item in
                let shown = session.today.item(item.key) ?? item
                OperationalQuickView(session: session, item: shown) { action in
                    afterQuick = (action, shown)
                    quick = nil
                }
                .platformPrompts(session)
            }
            .asksWhichRepeat($deleting) { item, change in Task { await session.delete(item, change) } }
            .undoesDeletes(session)
            .navigationDestination(for: Destination.self) { DestinationView(session: session, destination: $0) }
            .environment(\.openPlace) { places.path.append($0) }
        }
        .id(places.homeResets)
        .environment(\.barHidden, $barHidden)
        .environment(\.recentPlaces, places.recent)
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if !barHidden { PhoneBar(session: session, places: places, morph: addMorph) }
        }
        .sheet(isPresented: Binding(get: { session.addSheetOpen && session.addInto == nil }, set: { _ in })) {
            AddSheet(session: session).modifier(MorphsFrom(id: addMorphID, in: addMorph)).platformPrompts(session)
        }
        .task(id: session.alertDestination) {
            guard let place = session.alertDestination else { return }
            places.open(place)
            session.alertDestination = nil
        }
        .sheet(isPresented: $session.showingPendingInvites) {
            NavigationStack {
                ReceivedInvitesScreen(session: session)
                    .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Close") { session.showingPendingInvites = false } } }
            }
            .platformPrompts(session)
        }
    }

    private func shown(_ items: [OperationalItem]) -> [OperationalItem] {
        items.filter { session.pendingDelete?.hides($0.id, occurrence: $0.occurrence) != true }
    }

    private func row(_ item: OperationalItem) -> some View {
        let editable = session.editable(item.spaceId)
        let actions = OperationalAction.offered(for: item, editable: editable)
        return Button { quick = item } label: {
            LabeledContent {
                Text(item.todayLabel(times)).font(Tokens.Typeface.status)
            } label: {
                Label(item.name, systemImage: item.kind.symbol)
                Text(item.place).font(Tokens.Typeface.rowDetail)
            }
            .contentShape(Rectangle())
        }
        .foregroundStyle(Tokens.Tint.text)
        .accessibilityElement(children: .combine)
        .accessibilityHint("Shows what it is")
        .accessibilityActions { OperationalActionButtons(actions: actions) { perform($0, on: item) } }
        .contextMenu { OperationalActionButtons(actions: actions) { perform($0, on: item) } }
        .swipeActions {
            if actions.contains(.markDone) { Button("Mark done") { perform(.markDone, on: item) } }
            if actions.contains(.reschedule) { Button("Reschedule") { perform(.reschedule, on: item) } }
        }
        .swipeActions(edge: .leading) {
            if actions.contains(.snoozeHour) { Button("Snooze 1 hour") { perform(.snoozeHour, on: item) } }
            if actions.contains(.snoozeTomorrow) { Button("Snooze until tomorrow") { perform(.snoozeTomorrow, on: item) } }
        }
        .modifier(Movable(key: item.key, movable: actions.contains(.reschedule)))
    }

    private func afterQuickView() {
        guard let (action, item) = afterQuick else { return }
        afterQuick = nil
        perform(action, on: item)
    }

    private func perform(_ action: OperationalAction, on item: OperationalItem) {
        switch action {
        case .markDone:
            run {
                let words = await session.change(item, item.kind == .task ? .complete : .dismiss, in: item.spaceId)
                if words == nil { session.sounds.play(.done) }
                return words
            }
        case .snoozeHour: run { await session.snooze(item, until: .inAnHour) }
        case .snoozeTomorrow: run { await session.snooze(item, until: .tomorrow(deviceTimeZone: TimeZone.current.identifier)) }
        case .reschedule: rescheduling = item
        case .open: places.path.append(item.destination)
        case .delete: if item.asksWhichRepeat { deleting = item } else { Task { await session.delete(item, .delete) } }
        }
    }

    private func drop(_ key: String, at: Date) -> Bool {
        guard let item = session.today.item(key), session.editable(item.spaceId), item.kind != .event else { return false }
        run { await session.reschedule(item, to: Instant.text(at)) }
        return true
    }

    private func run(_ change: @escaping () async -> String?) {
        Task { status = await change() }
    }
}

private struct Movable: ViewModifier {
    let key: String
    let movable: Bool

    func body(content: Content) -> some View {
        if movable { content.draggable(key) } else { content }
    }
}

struct TodayTrack: View {
    let strip: DayStrip
    let items: [OperationalItem]
    let drop: (String, Date) -> Bool
    @Environment(\.times) private var times
    @State private var targeted = false

    var body: some View {
        GeometryReader { box in
            let x = { (date: Date) in box.size.width * strip.share(of: date) }
            ZStack(alignment: .topLeading) {
                RoundedRectangle(cornerRadius: Tokens.Radius.control)
                    .fill(targeted ? AnyShapeStyle(Tokens.Tint.primary.opacity(0.12)) : AnyShapeStyle(Tokens.Tint.ground))
                    .strokeBorder(Tokens.Tint.line)
                ForEach(strip.marks, id: \.self) { mark in
                    Text(times.words(mark, .clock)).font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
                        .offset(x: x(mark) + 2, y: box.size.height - 18)
                }
                ForEach(items.filter { !$0.backlog && $0.at != nil }, id: \.key) { item in
                    if let at = item.at.flatMap(Instant.date) {
                        Circle().fill(Tokens.Tint.primary).frame(width: 12, height: 12).offset(x: x(at) - 6, y: 6)
                    }
                }
            }
            .dropDestination(for: String.self) { keys, point in
                keys.first.map { drop($0, strip.at(point.x / max(box.size.width, 1))) } ?? false
            } isTargeted: { targeted = $0 }
        }
        .frame(height: 48)
        .accessibilityElement()
        .accessibilityLabel("Today timeline")
        .accessibilityHint("Drag a task or reminder here to give it a time, or use its Reschedule action.")
        .accessibilityIdentifier("today-track")
    }
}

struct RemindersOffNotice: View {
    @ObservedObject var session: PhoneSession
    @Environment(\.openURL) private var openURL

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Spacing.tight) {
            Label("Notifications are off for Facets, so your reminders won't alert.", systemImage: "bell.slash")
            if session.notificationsUndecided {
                Button("Turn on notifications") { Task { await session.turnOnNotifications() } }
            } else if let settings = URL(string: UIApplication.openNotificationSettingsURLString) {
                Button("Turn on notifications in Settings") { openURL(settings) }
            }
        }
    }
}

struct UpdateNotice: View {
    let sync: SyncStatusDto?
    @State private var dismissedAtDaysLeft: UInt32?
    @Environment(\.openURL) private var openURL
    @Environment(\.times) private var times

    var body: some View {
        if let words = UpdateWords.notice(sync, times: times), !dismissed {
            VStack(alignment: .leading, spacing: Tokens.Spacing.tight) {
                Label(words, systemImage: "arrow.down.circle")
                    .font(Tokens.Typeface.status)
                    .accessibilityAddTraits(.updatesFrequently)
                HStack(spacing: Tokens.Spacing.tight) {
                    Button("Update now") { if let testFlight = URL(string: "itms-beta://") { openURL(testFlight) } }
                        .facetsButton(prominent: true)
                    if sync?.servicePhase != .updateRequired, let daysLeft = sync?.updateDeadline?.daysLeft {
                        Button("Not now") { dismissedAtDaysLeft = daysLeft }.facetsButton()
                    }
                }
            }
        }
    }

    private var dismissed: Bool {
        guard sync?.servicePhase != .updateRequired,
              let dismissedAtDaysLeft,
              let daysLeft = sync?.updateDeadline?.daysLeft else { return false }
        return daysLeft >= dismissedAtDaysLeft
    }
}

struct RescheduleSheet: View {
    let item: OperationalItem
    @State var at: Date
    let close: () -> Void
    let save: (String) -> Void

    var body: some View {
        NavigationStack {
            FacetsForm {
                TimePicker(label: "Remind me at", date: $at)
            }
            .navigationTitle("Reschedule \(item.name)")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel", action: close) }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") {
                        close()
                        save(Instant.text(at))
                    }
                }
            }
        }
    }
}
