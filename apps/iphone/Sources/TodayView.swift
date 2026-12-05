import SwiftUI
import UIKit

struct TodayView: View {
    @ObservedObject var session: PhoneSession
    @State private var showingAccount = false
    @State private var rescheduling: TodayItem?
    @State private var reminderError: String?
    @Namespace private var addMorph
    @Environment(\.times) private var times

    var body: some View {
        NavigationStack {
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
                    if session.remindersWontAlert { RemindersOffNotice(session: session) }
                }
                Section {
                    if session.today.items.isEmpty && session.today.unreadSpaces == 0 {
                        Text("Nothing on today.").foregroundStyle(Tokens.Tint.secondary)
                    }
                    UnreadSpacesLine(count: session.today.unreadSpaces)
                    ForEach(session.today.items, content: row)
                    if let reminderError { Text(reminderError).foregroundStyle(Tokens.Tint.secondary) }
                }
                if !session.today.backlog.isEmpty {
                    Section("Backlog") { ForEach(session.today.backlog, content: row) }
                }
                Section("Across your Spaces") {
                    NavigationLink("Tasks") { OperationalScreen(session: session, scope: .everySpace, kind: .tasks) }
                    NavigationLink("Timeline") { SpaceTimelineScreen(session: session, scope: .everySpace) }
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
            .safeAreaInset(edge: .bottom) {
                AddControl(morph: addMorph, add: { session.openAddSheet(nil) }) {
                    ForEach(AddKind.allCases) { kind in
                        Button(kind.title) { session.openAddSheet(kind) }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .trailing)
                .padding(.horizontal, Tokens.Spacing.regular)
                .padding(.bottom, Tokens.Spacing.tight)
            }
            .sheet(isPresented: Binding(get: { session.addSheetOpen && session.addInto == nil }, set: { _ in })) {
                AddSheet(session: session).modifier(MorphsFrom(id: addMorphID, in: addMorph)).platformPrompts(session)
            }
            .sheet(isPresented: $showingAccount) { AccountSheet(session: session).platformPrompts(session) }
            .sheet(isPresented: $session.showingPendingInvites) {
                NavigationStack {
                    ReceivedInvitesScreen(session: session)
                        .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Close") { session.showingPendingInvites = false } } }
                }
                .platformPrompts(session)
            }
            .sheet(item: $rescheduling) { item in
                if let at = session.today.nextHour.flatMap(Instant.date) {
                    RescheduleSheet(item: item, at: at, close: { rescheduling = nil }, save: { act(item, .at(at: $0)) })
                        .platformPrompts(session)
                }
            }
            .navigationDestination(for: Destination.self) { DestinationView(session: session, destination: $0) }
        }
    }

    private func row(_ item: TodayItem) -> some View {
        LabeledContent {
            Text(item.timeLabel(times)).font(Tokens.Typeface.status)
        } label: {
            Label(item.title, systemImage: Self.symbol(for: item.kind))
            Text(item.spaceName).font(Tokens.Typeface.rowDetail)
        }
        .accessibilityElement(children: .combine)
        .modifier(OverdueReminderActions(item: item, act: act, reschedule: { rescheduling = item }))
    }

    private func act(_ item: TodayItem, _ until: ReminderSnoozeDto?) {
        Task {
            if let until {
                reminderError = await session.snoozeReminder(item, until: until)
            } else {
                reminderError = await session.clearReminder(item)
            }
        }
    }

    static func symbol(for kind: TodayItem.Kind) -> String {
        switch kind {
        case .event: "calendar"
        case .task: "checkmark.circle"
        case .reminder: "bell"
        }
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

struct OverdueReminderActions: ViewModifier {
    let item: TodayItem
    let act: (TodayItem, ReminderSnoozeDto?) -> Void
    let reschedule: () -> Void

    func body(content: Content) -> some View {
        if item.kind == .reminder && item.overdue {
            content
                .swipeActions {
                    Button("Clear") { act(item, nil) }
                    Button("Reschedule") { reschedule() }
                }
                .swipeActions(edge: .leading) {
                    Button("Snooze 1 hour") { act(item, .inAnHour) }
                    Button("Snooze until tomorrow") { act(item, .tomorrow(deviceTimeZone: TimeZone.current.identifier)) }
                }
                .accessibilityAction(named: "Snooze 1 hour") { act(item, .inAnHour) }
                .accessibilityAction(named: "Snooze until tomorrow") { act(item, .tomorrow(deviceTimeZone: TimeZone.current.identifier)) }
                .accessibilityAction(named: "Clear") { act(item, nil) }
                .accessibilityAction(named: "Reschedule") { reschedule() }
        } else {
            content
        }
    }
}

struct RescheduleSheet: View {
    let item: TodayItem
    @State var at: Date
    let close: () -> Void
    let save: (String) -> Void

    var body: some View {
        NavigationStack {
            FacetsForm {
                TimePicker(label: "Remind me at", date: $at)
            }
            .navigationTitle("Reschedule \(item.title)")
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
