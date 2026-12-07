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
    private var leftAt: TimeInterval?

    private let now = { TimeInterval(clock_gettime_nsec_np(CLOCK_MONOTONIC)) / 1e9 }

    func left() {
        if leftAt == nil { leftAt = now() }
    }

    func mustUnlockOnReturn() -> Bool {
        defer { leftAt = nil }
        guard let leftAt else { return false }
        return now() - leftAt >= TimeInterval(seconds ?? 0)
    }
}
