import SwiftUI

enum OperationalAction: Hashable {
    case markDone, snoozeHour, snoozeTomorrow, reschedule, open, delete

    var title: String {
        switch self {
        case .markDone: "Mark done"
        case .snoozeHour: "Snooze 1 hour"
        case .snoozeTomorrow: "Snooze until tomorrow"
        case .reschedule: "Reschedule"
        case .open: "Open in Space"
        case .delete: "Delete"
        }
    }

    var symbol: String {
        switch self {
        case .markDone: "checkmark.circle"
        case .snoozeHour: "clock.arrow.circlepath"
        case .snoozeTomorrow: "sunrise"
        case .reschedule: "calendar.badge.clock"
        case .open: "arrow.up.forward.square"
        case .delete: "trash"
        }
    }

    static func offered(for item: OperationalItem, editable: Bool) -> [OperationalAction] {
        guard editable else { return [.open] }
        let done: [Self] = item.open && item.kind != .event ? [.markDone] : []
        let snooze: [Self] = item.kind == .reminder && item.overdue ? [.snoozeHour, .snoozeTomorrow] : []
        let move: [Self] = item.kind == .event ? [] : [.reschedule]
        return done + snooze + move + [.open, .delete]
    }
}

struct OperationalActionButtons: View {
    let actions: [OperationalAction]
    let perform: (OperationalAction) -> Void

    var body: some View {
        ForEach(actions, id: \.self) { action in
            Button(action.title, systemImage: action.symbol, role: action == .delete ? .destructive : nil) { perform(action) }
        }
    }
}

struct OperationalDetails: View {
    @ObservedObject var session: PhoneSession
    let item: OperationalItem
    @Binding var status: String?

    var body: some View {
        LabeledContent("In", value: item.place)
        if let repeats = item.repeats { LabeledContent("Repeats", value: repeats) }
        LabeledContent("State", value: item.overdue ? "\(item.state.words), overdue" : item.state.words)
        if let priority = item.priority { LabeledContent("Priority", value: priority.capitalized) }
        if let location = item.location, !location.isEmpty { LabeledContent("Location", value: location) }
        OperationalAssignees(session: session, item: item, status: $status)
    }
}

struct OperationalAssignees: View {
    @ObservedObject var session: PhoneSession
    let item: OperationalItem
    @Binding var status: String?

    var body: some View {
        if session.editable(item.spaceId) {
            AssigneeMenu(session: session, item: item, status: $status)
        } else {
            AssigneeLine(assignees: item.assignees)
        }
    }
}

struct OperationalQuickView: View {
    @ObservedObject var session: PhoneSession
    let item: OperationalItem
    let perform: (OperationalAction) -> Void
    @State private var status: String?
    @Environment(\.times) private var times
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            FacetsList {
                Section {
                    Label(item.kind.word.capitalized, systemImage: item.kind.symbol)
                    LabeledContent("When", value: item.overdue ? "Overdue, due \(WhenWords.moment(item, times))" : item.todayLabel(times))
                    OperationalDetails(session: session, item: item, status: $status)
                    StatusLine(words: status)
                }
                Section {
                    OperationalActionButtons(actions: OperationalAction.offered(for: item, editable: session.editable(item.spaceId)),
                                             perform: perform)
                }
            }
            .inlineTitle(item.name)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
    }
}

extension View {
    func undoesDeletes(_ session: PhoneSession) -> some View {
        modifier(UndoesDeletes(session: session))
    }

    func asksWhichRepeat(_ deleting: Binding<OperationalItem?>, remove: @escaping (OperationalItem, OperationalChange) -> Void) -> some View {
        confirmationDialog(deleting.wrappedValue.map { "Delete \($0.title.isEmpty ? "this \($0.kind.word)" : $0.title)?" } ?? "",
                           isPresented: Binding(get: { deleting.wrappedValue != nil }, set: { if !$0 { deleting.wrappedValue = nil } }),
                           titleVisibility: .visible, presenting: deleting.wrappedValue) { item in
            Button("Delete only this one", role: .destructive) { remove(item, .deleteOne) }
            Button("Delete all repeats", role: .destructive) { remove(item, .delete) }
            Button("Cancel", role: .cancel) {}
        } message: { item in
            Text("This \(item.kind.word) repeats\(item.repeats.map { ": \($0)" } ?? "").")
        }
    }
}

private struct UndoesDeletes: ViewModifier {
    @ObservedObject var session: PhoneSession

    func body(content: Content) -> some View {
        content
            .safeAreaInset(edge: .top) {
                if let pending = session.pendingDelete {
                    HStack {
                        Text("Deleted \(pending.item.name).")
                        Spacer()
                        Button("Undo") { session.pendingDelete = nil }.facetsButton()
                    }
                    .padding(Tokens.Spacing.regular)
                    .background(Tokens.Tint.card)
                }
            }
            .accessibilityAnnouncement(session.pendingDelete.map { "Deleted \($0.item.name)." } ?? "")
            .onDisappear { Task { await session.sendPendingDelete() } }
    }
}
