import Foundation

extension DeviceLockAfterDto {
    static let choices: [DeviceLockAfterDto] = [.immediately, .oneMinute, .fiveMinutes, .fifteenMinutes, .oneHour]

    var label: String {
        switch self {
        case .immediately: "Immediately"
        case .oneMinute: "After 1 minute"
        case .fiveMinutes: "After 5 minutes"
        case .fifteenMinutes: "After 15 minutes"
        case .oneHour: "After 1 hour"
        }
    }
}

final class LockTimer {
    var seconds: UInt32?
    private let now: () -> TimeInterval
    private var leftAt: TimeInterval?
    private var phoneLockedSinceLeaving = false

    init(now: @escaping () -> TimeInterval = { TimeInterval(clock_gettime_nsec_np(CLOCK_MONOTONIC)) / 1e9 }) {
        self.now = now
    }

    func left() {
        if leftAt == nil { leftAt = now() }
    }

    func phoneLocked() { phoneLockedSinceLeaving = true }

    func mustUnlockOnReturn() -> Bool {
        defer { leftAt = nil; phoneLockedSinceLeaving = false }
        guard let leftAt else { return phoneLockedSinceLeaving }
        return phoneLockedSinceLeaving || now() - leftAt >= TimeInterval(seconds ?? 0)
    }
}
