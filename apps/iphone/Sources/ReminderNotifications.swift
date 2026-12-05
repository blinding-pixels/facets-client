import Foundation
import SwiftUI
import UIKit
import UserNotifications

extension DeviceNotificationShowDto {
    static let choices: [DeviceNotificationShowDto] = [.content, .nameOnly, .nothing]

    var label: String {
        switch self {
        case .content: "Name, content and actions"
        case .nameOnly: "Name only"
        case .nothing: "No name or content"
        }
    }
}

struct ScheduledReminder: Equatable {
    let id: String
    let title: String
    let spaceName: String
    let firesIn: TimeInterval
    let occurrence: [String: String]

    init(_ reminder: UpcomingReminderDto) {
        id = "facets.reminder.\(reminder.spaceId).\(reminder.reminderId).\(reminder.remindAt)"
        title = reminder.title
        spaceName = reminder.spaceName ?? "Facets"
        firesIn = TimeInterval(reminder.firesInMs) / 1000
        occurrence = ["spaceId": reminder.spaceId, "reminderId": reminder.reminderId, "occurrence": reminder.remindAt]
    }
}

final class ReminderNotifications {
    private static let category = "facets.reminder"
    private static let actionable = "facets.reminder.actions"
    private let center: UNUserNotificationCenter

    init(center: UNUserNotificationCenter = .current()) {
        self.center = center
    }

    private static let actions = [
        ("facets.reminder.done", "Mark done"),
        ("facets.reminder.hour", "Snooze 1 hour"),
        ("facets.reminder.tomorrow", "Snooze until tomorrow"),
    ]

    @MainActor private static let delegate = Delegate()

    @MainActor static func install(acting: @escaping (ReminderAlertActionRequestDto, String) async -> Void,
                                   openingPendingInvites: @escaping () async -> Void) {
        delegate.acting = acting
        delegate.openingPendingInvites = openingPendingInvites
        let center = UNUserNotificationCenter.current()
        center.delegate = delegate
        center.setNotificationCategories([UNNotificationCategory(
            identifier: actionable,
            actions: actions.map { UNNotificationAction(identifier: $0.0, title: $0.1, options: [.authenticationRequired]) },
            intentIdentifiers: [])])
    }

    static func alertsDenied() async -> Bool {
        await UNUserNotificationCenter.current().notificationSettings().authorizationStatus == .denied
    }

    @MainActor private final class Delegate: NSObject, UNUserNotificationCenterDelegate {
        var acting: ((ReminderAlertActionRequestDto, String) async -> Void)?
        var openingPendingInvites: (() async -> Void)?

        func userNotificationCenter(_ center: UNUserNotificationCenter,
                                    willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
            [.banner, .list, .sound]
        }

        func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
            if response.actionIdentifier == UNNotificationDefaultActionIdentifier,
               response.notification.request.content.userInfo["opensPendingInvites"] as? Bool == true {
                await openingPendingInvites?()
            }
            guard let request = ReminderNotifications.action(for: response) else { return }
            await acting?(request, response.notification.request.content.title)
        }
    }

    func notApplied(_ title: String, words: String, sound: String?) async throws {
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = words
        content.sound = Self.sound(named: sound)
        content.categoryIdentifier = Self.category
        try await center.add(UNNotificationRequest(identifier: "facets.reminder.not-applied.\(UUID().uuidString)",
                                                   content: content, trigger: nil))
    }

    func notice(_ notificationId: String, title: String, body: String, show: DeviceNotificationShowDto,
                opensPendingInvites: Bool) async throws {
        guard await allowed(asking: false) else { return }
        let content = UNMutableNotificationContent()
        if show == .content {
            (content.title, content.body) = (title, body)
        } else {
            content.body = "You have a new notification"
        }
        content.sound = .default
        content.userInfo = ["opensPendingInvites": opensPendingInvites]
        try await center.add(UNNotificationRequest(identifier: "facets.notice.\(notificationId)", content: content, trigger: nil))
    }

    static func action(for response: UNNotificationResponse) -> ReminderAlertActionRequestDto? {
        let info = response.notification.request.content.userInfo
        let action: ReminderAlertActionDto
        switch response.actionIdentifier {
        case actions[0].0: action = .done
        case actions[1].0: action = .snooze(until: .inAnHour)
        case actions[2].0: action = .snooze(until: .tomorrow(deviceTimeZone: TimeZone.current.identifier))
        default: return nil
        }
        guard let spaceId = info["spaceId"] as? String,
              let reminderId = info["reminderId"] as? String,
              let occurrence = info["occurrence"] as? String else { return nil }
        return ReminderAlertActionRequestDto(spaceId: spaceId, reminderId: reminderId, occurrence: occurrence, action: action)
    }

    static func sound(named name: String?) -> UNNotificationSound {
        name.map { UNNotificationSound(named: UNNotificationSoundName($0)) } ?? .default
    }

    static func content(for reminder: ScheduledReminder, show: DeviceNotificationShowDto, sound: String?) -> UNMutableNotificationContent {
        let content = UNMutableNotificationContent()
        switch show {
        case .content:
            content.title = reminder.title
            content.subtitle = reminder.spaceName
        case .nameOnly:
            content.title = reminder.spaceName
            content.body = "You have a reminder"
        case .nothing:
            content.body = "You have a reminder"
        }
        content.sound = Self.sound(named: sound)
        content.categoryIdentifier = show == .content ? actionable : category
        content.userInfo = reminder.occurrence
        return content
    }

    func withdrawAll() async {
        let pending = await center.pendingNotificationRequests().filter(Self.isReminder).map(\.identifier)
        let delivered = await center.deliveredNotifications().map(\.request).filter(Self.isReminder).map(\.identifier)
        center.removePendingNotificationRequests(withIdentifiers: pending)
        center.removeDeliveredNotifications(withIdentifiers: delivered)
    }

    func replaceAll(with reminders: [ScheduledReminder], show: DeviceNotificationShowDto, sound: String?) async -> Bool {
        let wanted = Dictionary(reminders.map { ($0.id, Self.request(for: $0, show: show, sound: sound)) },
                                uniquingKeysWith: { first, _ in first })
        let pending = Dictionary(await center.pendingNotificationRequests()
            .filter(Self.isReminder)
            .map { ($0.identifier, $0) }, uniquingKeysWith: { first, _ in first })
        let alerting = await allowed(asking: false)
        let stale = pending.filter { id, request in
            !alerting || wanted[id].map { !Self.same($0, request) } ?? true
        }
        center.removePendingNotificationRequests(withIdentifiers: Array(stale.keys))
        guard alerting else { return reminders.isEmpty }
        var scheduled = true
        for (id, request) in wanted where stale[id] != nil || pending[id] == nil {
            if (try? await center.add(request)) == nil { scheduled = false }
        }
        return scheduled
    }

    private static func isReminder(_ request: UNNotificationRequest) -> Bool {
        [category, actionable].contains(request.content.categoryIdentifier)
    }

    private static func request(for reminder: ScheduledReminder, show: DeviceNotificationShowDto, sound: String?) -> UNNotificationRequest {
        UNNotificationRequest(
            identifier: reminder.id,
            content: content(for: reminder, show: show, sound: sound),
            trigger: UNTimeIntervalNotificationTrigger(timeInterval: reminder.firesIn, repeats: false))
    }

    private static func same(_ wanted: UNNotificationRequest, _ pending: UNNotificationRequest) -> Bool {
        wanted.content.title == pending.content.title
            && wanted.content.subtitle == pending.content.subtitle
            && wanted.content.body == pending.content.body
            && wanted.content.categoryIdentifier == pending.content.categoryIdentifier
    }

    func decided() async -> Bool {
        await center.notificationSettings().authorizationStatus != .notDetermined
    }

    func allowed(asking: Bool) async -> Bool {
        let status = await center.notificationSettings().authorizationStatus
        if status == .notDetermined && asking {
            return (try? await center.requestAuthorization(options: [.alert, .sound])) == true
        }
        let alerting: [UNAuthorizationStatus] = [.authorized, .provisional, .ephemeral]
        return alerting.contains(status)
    }
}

struct NotificationSettingsView: View {
    @ObservedObject var session: PhoneSession
    @Environment(\.openURL) private var openURL

    var body: some View {
        FacetsForm {
            if session.notificationsUndecided {
                Section { Button("Turn on notifications") { Task { await session.turnOnNotifications() } } }
            }
            if let settings = session.deviceSettings {
                Picker("Show", selection: Binding(get: { settings.notificationShow },
                                                  set: { value in Task { await session.saveDeviceSettings(notificationShow: value) } })) {
                    ForEach(DeviceNotificationShowDto.choices, id: \.self) { Text($0.label).tag($0) }
                }
                .pickerStyle(.inline)
            }
            Section {
                Text("Reminders are set on this iPhone ahead of time. With No name or content they say only “You have a reminder”.")
            }
            if let settings = URL(string: UIApplication.openNotificationSettingsURLString) {
                Section {
                    Button("Open iPhone Settings") { openURL(settings) }
                        .accessibilityIdentifier("open-iphone-settings")
                } footer: {
                    Text("Turn notifications for Facets on or off.")
                }
            }
        }
        .navigationTitle("Notifications")
    }
}
