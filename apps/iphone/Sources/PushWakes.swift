import UIKit

final class PushWakes: NSObject, UIApplicationDelegate {
    @MainActor static weak var session: PhoneSession?

    static func start() { UIApplication.shared.registerForRemoteNotifications() }

    static func stop() { UIApplication.shared.unregisterForRemoteNotifications() }

    func application(_ application: UIApplication,
                     didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        ReminderNotifications.install(answering: { alert, actionId, title in await Self.session?.answer(alert, actionId: actionId, title: title) },
                                      openingPendingInvites: { Self.session?.showingPendingInvites = true })
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        let token = deviceToken.map { String(format: "%02x", $0) }.joined()
        Task { @MainActor in await Self.session?.pushTokenArrived(token) }
    }

    func application(
        _ application: UIApplication, didReceiveRemoteNotification userInfo: [AnyHashable: Any]
    ) async -> UIBackgroundFetchResult {
        guard application.applicationState != .active else { return .noData }
        switch await Self.session?.syncInBackground() ?? .dataClosed {
        case .newData: return .newData
        case .failed: return .failed
        case .noData, .dataClosed: return .noData
        }
    }
}
