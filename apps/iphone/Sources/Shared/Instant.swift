import SwiftUI

enum Instant {
    private static let withFraction = Date.ISO8601FormatStyle(includingFractionalSeconds: true)

    static var now: Date { .now }

    static func date(_ text: String) -> Date? {
        (try? Date(text, strategy: withFraction)) ?? (try? Date(text, strategy: .iso8601))
    }

    static func date(ms: UInt64) -> Date { Date(timeIntervalSince1970: Double(ms) / 1000) }

    static func text(_ date: Date) -> String { date.formatted(.iso8601) }

    static func zone(_ identifier: String?) -> TimeZone {
        identifier.map { TimeZone(identifier: $0) ?? .gmt } ?? .autoupdatingCurrent
    }

    static func day(_ text: String, in zone: TimeZone) -> Date? { try? Date(text, strategy: localDay(zone)) }

    static func dayText(_ date: Date, in zone: TimeZone) -> String { date.formatted(localDay(zone)) }

    private static func localDay(_ zone: TimeZone) -> Date.ISO8601FormatStyle {
        Date.ISO8601FormatStyle(timeZone: zone).year().month().day()
    }
}

struct Times {
    enum Shape { case clock, day, weekday, longDay, dayAndYear, moment }

    let zone: TimeZone
    let locale: Locale

    func words(_ date: Date, _ shape: Shape) -> String {
        let day = Date.FormatStyle(locale: locale, timeZone: zone)
        return switch shape {
        case .clock: date.formatted(Date.FormatStyle(date: .omitted, time: .shortened, locale: locale, timeZone: zone))
        case .moment: date.formatted(Date.FormatStyle(date: .abbreviated, time: .shortened, locale: locale, timeZone: zone))
        case .day: date.formatted(day.month(.abbreviated).day())
        case .weekday: date.formatted(day.weekday(.abbreviated).month(.abbreviated).day())
        case .longDay: date.formatted(day.weekday(.wide).month(.wide).day())
        case .dayAndYear: date.formatted(day.month(.abbreviated).day().year())
        }
    }

    func words(_ text: String, _ shape: Shape) -> String { Instant.date(text).map { words($0, shape) } ?? text }

    func span(_ at: String?, _ endsAt: String?) -> String? {
        switch (at.map { words($0, .clock) }, endsAt.map { words($0, .clock) }) {
        case let (start?, end?): "\(start) to \(end)"
        case let (start?, nil): start
        case let (nil, end?): "Until \(end)"
        case (nil, nil): nil
        }
    }

    func relative(_ text: String) -> String {
        Instant.date(text)?.formatted(Date.RelativeFormatStyle(presentation: .named, locale: locale)) ?? text
    }
}

extension EnvironmentValues {
    var times: Times { Times(zone: timeZone, locale: locale) }
}

struct TimePicker: View {
    let label: String
    @Binding var date: Date
    var from = Date.distantPast
    var parts: DatePickerComponents = [.date, .hourAndMinute]
    var zone: TimeZone?

    var body: some View {
        DatePicker(label, selection: $date, in: from..., displayedComponents: parts)
            .transformEnvironment(\.timeZone) { if let zone { $0 = zone } }
    }
}

extension TimePicker {
    init(_ label: String, minutesAfterMidnight minutes: UInt16, save: @escaping (UInt16) -> Void) {
        self.init(label: label, date: Binding(get: { Date(timeIntervalSince1970: TimeInterval(minutes) * 60) },
                                              set: { save(UInt16(clamping: Int($0.timeIntervalSince1970) / 60)) }),
                  parts: .hourAndMinute, zone: .gmt)
    }
}

struct DayStrip {
    let day: ClosedRange<Date>
    private static let step: TimeInterval = 5 * 60

    var marks: [Date] { (0..<4).map { day.lowerBound.addingTimeInterval(Double($0) * 6 * 3600) } }

    func share(of date: Date) -> Double {
        min(max(date.timeIntervalSince(day.lowerBound) / day.upperBound.timeIntervalSince(day.lowerBound), 0), 1)
    }

    func at(_ share: Double) -> Date {
        let span = day.upperBound.timeIntervalSince(day.lowerBound)
        return day.lowerBound.addingTimeInterval(min((min(max(share, 0), 1) * span / Self.step).rounded() * Self.step, span - Self.step))
    }
}
