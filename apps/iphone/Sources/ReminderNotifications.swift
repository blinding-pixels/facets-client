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
    let body: String
    let category: String
    let quietCategory: String
    let hidden: String
    let firesIn: TimeInterval
    let occurrence: [String: String]

    init(_ reminder: UpcomingReminderDto) {
        id = "facets.reminder.\(reminder.spaceId).\(reminder.reminderId).\(reminder.remindAt)"
        title = reminder.title
        spaceName = reminder.spaceName ?? "Facets"
        (body, category, quietCategory, hidden) = (reminder.body, reminder.category, reminder.quietCategory, reminder.hidden)
        firesIn = TimeInterval(reminder.firesInMs) / 1000
        occurrence = (["spaceId": reminder.spaceId, "reminderId": reminder.reminderId, "occurrence": reminder.occurrence,
                      "surface": reminder.surface, "itemId": reminder.itemId, "projectId": reminder.sourceProjectId]
            as [String: String?]).compactMapValues { $0 }
    }
}

struct TappedAlert {
    let spaceId: String
    let reminderId: String
    let occurrence: String
    let destination: Destination

    init?(_ info: [AnyHashable: Any]) {
        guard let spaceId = info["spaceId"] as? String, let reminderId = info["reminderId"] as? String,
              let occurrence = info["occurrence"] as? String else { return nil }
        (self.spaceId, self.reminderId, self.occurrence) = (spaceId, reminderId, occurrence)
        destination = Destination(spaceId: spaceId, projectId: info["projectId"] as? String,
                                  surface: info["surface"] as? String ?? "hub", itemId: info["itemId"] as? String)
    }

    func request(_ action: ReminderAlertActionDto) -> ReminderAlertActionRequestDto {
        ReminderAlertActionRequestDto(spaceId: spaceId, reminderId: reminderId, occurrence: occurrence, action: action)
    }
}

final class ReminderNotifications {
    private let center: UNUserNotificationCenter

    init(center: UNUserNotificationCenter = .current()) {
        self.center = center
    }

    @MainActor private static let delegate = Delegate()

    @MainActor static func install(answering: @escaping (TappedAlert, String?, String) async -> Void,
                                   openingPendingInvites: @escaping () async -> Void) {
        delegate.answering = answering
        delegate.openingPendingInvites = openingPendingInvites
        UNUserNotificationCenter.current().delegate = delegate
    }

    static func alertsDenied() async -> Bool {
        await UNUserNotificationCenter.current().notificationSettings().authorizationStatus == .denied
    }

    @MainActor private final class Delegate: NSObject, UNUserNotificationCenterDelegate {
        var answering: ((TappedAlert, String?, String) async -> Void)?
        var openingPendingInvites: (() async -> Void)?

        func userNotificationCenter(_ center: UNUserNotificationCenter,
                                    willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
            [.banner, .list, .sound]
        }

        func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
            let content = response.notification.request.content
            let tapped = response.actionIdentifier == UNNotificationDefaultActionIdentifier
            if tapped, content.userInfo["opensPendingInvites"] as? Bool == true {
                await openingPendingInvites?()
            }
            guard let alert = TappedAlert(content.userInfo) else { return }
            await answering?(alert, tapped ? nil : response.actionIdentifier, content.title)
        }
    }

    func notice(_ notificationId: String, words: NoticeWords, show: DeviceNotificationShowDto,
                opensPendingInvites: Bool, alert: NoticeAlert?) async throws {
        guard await allowed(asking: false) else { return }
        let content = UNMutableNotificationContent()
        if show == .content {
            (content.title, content.body, content.categoryIdentifier) = (words.title, words.body, words.category)
        } else {
            (content.body, content.categoryIdentifier) = (words.hidden, words.quietCategory)
        }
        let wakes = await center.deliveredNotifications().map(\.request)
            .filter { $0.content.userInfo["wake"] as? Bool == true }.map(\.identifier)
        center.removeDeliveredNotifications(withIdentifiers: wakes)
        content.sound = wakes.isEmpty ? .default : nil
        content.userInfo = (["opensPendingInvites": opensPendingInvites, "spaceId": alert?.spaceId,
                             "reminderId": alert?.reminderId, "occurrence": alert.map { _ in "" }, "surface": alert?.surface,
                             "itemId": alert?.itemId, "projectId": alert?.sourceProjectId] as [String: Any?]).compactMapValues { $0 }
        try await center.add(UNNotificationRequest(identifier: "facets.notice.\(notificationId)", content: content, trigger: nil))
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
            content.body = reminder.body
        case .nameOnly:
            content.title = reminder.spaceName
            content.body = reminder.hidden
        case .nothing:
            content.body = reminder.hidden
        }
        content.sound = Self.sound(named: sound)
        content.categoryIdentifier = show == .content ? reminder.category : reminder.quietCategory
        content.userInfo = reminder.occurrence
        return content
    }

    func withdrawAll() async {
        let pending = await center.pendingNotificationRequests().filter(Self.isReminder).map(\.identifier)
        let delivered = await center.deliveredNotifications().map(\.request).filter(Self.isReminder).map(\.identifier)
        center.removePendingNotificationRequests(withIdentifiers: pending)
        center.removeDeliveredNotifications(withIdentifiers: delivered)
    }

    func replaceAll(with reminders: [ScheduledReminder], categories: [AlertCategoryDto], show: DeviceNotificationShowDto,
                    sound: String?) async -> Bool {
        center.setNotificationCategories(Set(categories.map { category in
            UNNotificationCategory(identifier: category.id, actions: category.actions.map {
                UNNotificationAction(identifier: $0.id, title: $0.title, options: $0.opens ? [.foreground] : [.authenticationRequired])
            }, intentIdentifiers: [],
            hiddenPreviewsBodyPlaceholder: NSString.localizedUserNotificationString(forKey: category.placeholder, arguments: nil))
        }))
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
        request.content.userInfo["reminderId"] != nil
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
                Text("Reminders are set on this iPhone ahead of time. With No name or content they say only what kind they are, such as “1 new Calendar notification”.")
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
