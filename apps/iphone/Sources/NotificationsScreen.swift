import SwiftUI

struct NotificationWords {
    var title: String
    var summary: String?
    var destination: Destination?
    var retryActionId: String?
    var projectId: String?

    init(_ notification: HomeReadModelNotificationDto) {
        let fields = notification.summary
        let text = { (value: String?) in value?.trimmingCharacters(in: .whitespacesAndNewlines).nonEmpty }
        let space = text(fields.displaySpaceName) ?? "this Space"
        destination = notification.target.map {
            Destination(spaceId: $0.spaceId, projectId: $0.sourceProjectId, surface: $0.surface ?? "hub", itemId: $0.itemId)
        }
        projectId = notification.target?.sourceProjectId
        switch notification.reason {
        case .membershipActionNotApplied:
            title = "Membership change was not applied"
            summary = "Your membership change was not applied. Review the current members, then try again."
            retryActionId = notification.entityId
        case .spaceInviteReceived:
            let inviter = text(fields.memberName) ?? "Someone"
            (title, summary) = ("New Space invite", "\(inviter) invited you to \(text(fields.displaySpaceName) ?? "a Space").")
        case .spaceInviteAccepted:
            (title, summary) = ("Invite accepted", "\(space) will open once your invite is confirmed.")
        case .spaceInviteProcessed:
            let member = text(fields.memberName) ?? "New member"
            (title, summary) = ("New member added", "\(member) can now access \(space).")
        case .spaceInviteExpired:
            (title, summary) = ("Space invite expired", "Ask the Space owner to send a new invite for \(space).")
        case .spaceInviteRevoked:
            (title, summary) = ("Space invite revoked", "The invite for \(space) is no longer available.")
        case .spaceInviteDenied:
            (title, summary) = ("Space invite unavailable", "Open the invite inbox for the latest status.")
        case .syncConflictingCarrier, .fileDeletedBeforeAttach, .membershipRemovalStuck, .spaceInviteNotSent, .accountRecovered,
             .teammateActivity:
            if let heading = text(fields.title), let body = text(fields.body) {
                (title, summary) = (heading, body)
            } else {
                (title, summary) = Self.fallback(notification)
            }
        default:
            (title, summary) = Self.fallback(notification)
        }
    }

    private static func fallback(_ notification: HomeReadModelNotificationDto) -> (String, String?) {
        let reason = "\(notification.reason)".map { $0.isUppercase ? " \($0)" : "\($0)" }.joined()
        return (reason.prefix(1).uppercased() + reason.dropFirst(), notification.entityKind.map { "\($0) update" } ?? "Facets update")
    }
}

struct NotificationsButton: View {
    @ObservedObject var session: PhoneSession
    @State private var open = false

    var body: some View {
        let unread = session.today.notifications.count { $0.readAt == nil }
        Button { open = true } label: {
            Image(systemName: "bell").overlay(alignment: .topTrailing) {
                if unread > 0 {
                    Text(unread > 99 ? "99+" : "\(unread)").font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.onPrimary)
                        .padding(.horizontal, 4).background(Tokens.Tint.primaryContainer, in: Capsule()).offset(x: 10, y: -10)
                }
            }
        }
        .accessibilityLabel(unread == 0 ? "Notifications, no unread notifications"
                            : "Notifications, \(unread) unread notification\(unread == 1 ? "" : "s")")
        .sheet(isPresented: $open) { NotificationsScreen(session: session).platformPrompts(session) }
    }
}

struct NotificationsScreen: View {
    @ObservedObject var session: PhoneSession
    @Environment(\.dismiss) private var dismiss
    @State private var showAll = false
    @State private var alertsOff = false
    @State private var path: [Destination] = []

    var body: some View {
        let shown = session.today.notifications.filter { showAll || $0.readAt == nil }
        let unread = session.today.notifications.count { $0.readAt == nil }
        NavigationStack(path: $path) {
            FacetsList {
                Picker("Notification filter", selection: $showAll) {
                    Text("Unread").tag(false)
                    Text("All").tag(true)
                }
                .pickerStyle(.segmented)
                if alertsOff {
                    Label("Alerts are off. Turn on notifications for Facets in Settings.", systemImage: "bell.slash")
                }
                if shown.isEmpty {
                    Text(showAll ? "No notifications yet." : "You're all caught up.")
                }
                ForEach(shown, id: \.notificationId) { NotificationRow(session: session, notification: $0) }
            }
            .navigationTitle("Notifications")
            .navigationBarTitleDisplayMode(.inline)
            .navigationDestination(for: Destination.self) { DestinationView(session: session, destination: $0) }
            .environment(\.openPlace) { path.append($0) }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close") { dismiss() }.accessibilityLabel("Close notifications")
                }
                ToolbarItem(placement: .primaryAction) {
                    NavigationLink {
                        NotificationSettingsView(session: session)
                    } label: {
                        Label("Notification settings", systemImage: "gearshape")
                    }
                }
            }
            .accessibilityHint(unread == 0 ? "No unread notifications" : "\(unread) unread notification\(unread == 1 ? "" : "s")")
            .task { alertsOff = await ReminderNotifications.alertsDenied() }
        }
    }
}

struct NotificationRow: View {
    @ObservedObject var session: PhoneSession
    let notification: HomeReadModelNotificationDto
    @Environment(\.openPlace) private var openPlace
    @State private var busy = false
    @State private var status: String?
    @Environment(\.times) private var times

    var body: some View {
        let words = NotificationWords(notification)
        let read = notification.readAt != nil
        VStack(alignment: .leading, spacing: 6) {
            Text(words.title).font(Tokens.Typeface.emphasis)
            if let summary = words.summary { Text(summary) }
            Text(times.relative(notification.createdAt)).font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
            RowStack {
                if let actionId = words.retryActionId, let spaceId = notification.spaceId,
                   session.today.spaces.first(where: { $0.spaceId == spaceId })?.membershipStatus != .closed {
                    Button("Try again") { Task { await retry(actionId, in: spaceId) } }
                        .accessibilityLabel("Try again: \(words.title)")
                } else if let destination = words.destination {
                    Button("Open") {
                        openPlace(destination)
                        if !read { Task { await markRead() } }
                    }
                    .accessibilityLabel("Open: \(words.title)")
                } else if notification.reason == .spaceInviteReceived {
                    NavigationLink("Open") {
                        ReceivedInvitesScreen(session: session).task { if !read { await markRead() } }
                    }
                    .accessibilityLabel("Open: \(words.title)")
                }
                if !read {
                    Button(busy ? "Marking read" : "Mark read") { Task { await markRead() } }
                        .accessibilityLabel("Mark read: \(words.title)")
                        .disabled(busy)
                }
            }
            .facetsButton()
            StatusLine(words: status)
        }
        .facetsRow(highlighted: !read, by: 0.08)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("\(read ? "Read" : "Unread"): \(words.title)")
    }

    private func markRead() async {
        busy = true
        defer { busy = false }
        guard let result = await session.markNotificationRead(notification.notificationId) else { return }
        status = result.status == .applied ? "Notification marked read."
            : result.unavailableReason.map(SpaceWords.refusal) ?? "This notification couldn't be marked read. Try again."
    }

    private func retry(_ actionId: String, in spaceId: String) async {
        guard let result = await session.retryMembershipAction(actionId, in: spaceId) else { return }
        status = switch result.status {
        case .applied, .pending, .replayed: "Membership change submitted."
        case .denied, .unavailable: (result.denialReason ?? result.unavailableReason).map(SpaceWords.refusal)
            ?? "This membership change couldn't be retried. Try again."
        }
    }
}

private extension String {
    var nonEmpty: String? { isEmpty ? nil : self }
}
