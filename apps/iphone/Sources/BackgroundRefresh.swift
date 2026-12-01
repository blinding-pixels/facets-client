import BackgroundTasks
import Foundation

enum BackgroundRefresh {
    static let identifier = "app.facets.iphone.refresh"
    @MainActor static weak var session: PhoneSession?

    static func register() {
        BGTaskScheduler.shared.register(forTaskWithIdentifier: identifier, using: nil) { task in
            let finish = Finish(task)
            task.expirationHandler = { finish.once(false) }
            Task { @MainActor in
                schedule()
                let outcome = await session?.syncInBackground() ?? .dataClosed
                finish.once(outcome != .failed)
            }
        }
    }

    @MainActor static func schedule() {
        guard session?.retirement == nil else { return }
        try? BGTaskScheduler.shared.submit(BGAppRefreshTaskRequest(identifier: identifier))
    }

    static func stop() {
        BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: identifier)
    }

    private final class Finish: @unchecked Sendable {
        private let task: BGTask
        private let lock = NSLock()
        private var done = false

        init(_ task: BGTask) { self.task = task }

        func once(_ success: Bool) {
            lock.lock()
            defer { lock.unlock() }
            guard !done else { return }
            done = true
            task.setTaskCompleted(success: success)
        }
    }
}
