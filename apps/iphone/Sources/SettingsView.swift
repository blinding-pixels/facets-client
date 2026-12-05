import SwiftUI

struct SettingsView: View {
    @ObservedObject var session: PhoneSession
    @State private var failure: String?
    @State private var announcement = ""

    private var snapshot: AccountSettingsDto? { session.held(.settings) }

    private static let sections: [(AccountSettingsSectionDto, String, String)] = [
        (.dateAndTime, "Date and time", "How Facets reads and shows dates and times."),
        (.remindersAndEvents, "Reminders and events", "Used when you give a date without a time, or a start without an end."),
        (.timesOfDay, "Times of day", "What these words mean when you capture something like “tomorrow evening”."),
        (.mealTimes, "Meal times", "Used when you capture something like “lunch with Sam on Friday”."),
        (.holidays, "Holidays", "Used when you capture something like “the next working day”."),
        (.sounds, "Sounds", "Facets’ own quiet sounds when it unlocks, locks, saves a capture or can’t do what you asked, and for its notifications. Off uses the system sound for notifications."),
        (.account, "Account", "Your Facets account and the backups kept with it."),
    ]

    var body: some View {
        FacetsForm {
            if let snapshot, snapshot.status == .unavailable {
                Text(snapshot.unavailableReason == .localStoreLocked || snapshot.unavailableReason == .localStoreNotOpen
                     ? "Unlock Facets to see your settings." : "Your settings cannot be read right now.")
            } else if let snapshot {
                if let failure {
                    Text(failure).foregroundStyle(Tokens.Tint.refusal)
                }
                ForEach(Self.sections, id: \.1) { section, heading, description in
                    let settings = snapshot.settings.filter { $0.section == section }
                    if !settings.isEmpty {
                        Section {
                            ForEach(settings, id: \.setting) { setting in
                                SettingRow(setting: setting, snapshot: snapshot, session: session) { save(setting, $0) }
                            }
                        } header: {
                            Text(heading)
                        } footer: {
                            Text(description)
                        }
                    }
                }
            }
        }
        .inlineTitle("Settings")
        .accessibilityAnnouncement(announcement)
    }

    private func save(_ setting: AccountSettingDto, _ value: AccountSettingValueDto?) {
        Task {
            failure = await session.setSetting(setting.setting, value)
            await session.reread(.settings)
            let label = SettingWords.label(setting.setting)
            announcement = failure ?? (value == nil ? "\(label) is back to its default." : "\(label) saved.")
            await session.reread()
        }
    }
}


struct SettingRow: View {
    let setting: AccountSettingDto
    let snapshot: AccountSettingsDto
    @ObservedObject var session: PhoneSession
    let save: (AccountSettingValueDto?) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            control
            if let help = SettingWords.help(setting.setting) {
                Text(help).font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
            }
            if !setting.isDefault, setting.kind != .action {
                Button("Reset") { save(nil) }
                    .font(Tokens.Typeface.status)
                    .accessibilityLabel("Reset \(SettingWords.label(setting.setting)) to its default")
            }
        }
    }

    private var label: String { SettingWords.label(setting.setting) }

    @ViewBuilder private var control: some View {
        switch setting.value {
        case let .timeZone(zone):
            Picker(label, selection: Binding(get: { zone ?? "" }, set: { save(.timeZone($0.isEmpty ? nil : $0)) })) {
                Text(zone == nil ? "Automatic (\(SettingWords.zone(snapshot.effectiveTimeZone)))" : "Automatic, from this iPhone").tag("")
                ForEach(snapshot.timeZones, id: \.self) { Text(SettingWords.zone($0)).tag($0) }
            }
            .pickerStyle(.navigationLink)
        case let .clock(clock):
            Picker(label, selection: Binding(get: { clock }, set: { save(.clock($0)) })) {
                Text("Automatic").tag(AccountClockDto.automatic)
                Text("12-hour (1:30 PM)").tag(AccountClockDto.twelveHour)
                Text("24-hour (13:30)").tag(AccountClockDto.twentyFourHour)
            }
            .pickerStyle(.navigationLink)
        case let .weekday(day):
            Picker(label, selection: Binding(get: { day }, set: { save(.weekday($0)) })) {
                ForEach(SettingWords.weekdays, id: \.0) { Text($0.1).tag($0.0) }
            }
            .pickerStyle(.navigationLink)
        case let .weekdays(days):
            VStack(alignment: .leading) {
                Text(label)
                ForEach(SettingWords.weekdays, id: \.0) { day, name in
                    Toggle(name, isOn: Binding(get: { days.contains(day) }, set: { on in
                        save(.weekdays(SettingWords.weekdays.map(\.0).filter { $0 == day ? on : days.contains($0) }))
                    }))
                    .disabled(!days.contains(day) && days.count >= 6)
                }
            }
        case let .timeOfDay(time):
            TimePicker(label, minutesAfterMidnight: time.minutesAfterMidnight) { save(.timeOfDay(AccountTimeOfDayValue(minutesAfterMidnight: $0))) }
        case let .minutes(minutes):
            if case let .minutes(min, max, step) = setting.kind {
                let value = Binding(get: { Int(minutes) }, set: { save(.minutes(UInt32($0))) })
                Stepper(value: value, in: Int(min)...Int(max), step: Int(step)) {
                    LabeledContent(label, value: "\(minutes) minutes")
                }
                .accessibilityRepresentation {
                    Stepper(label, value: value, in: Int(min)...Int(max), step: Int(step))
                        .accessibilityValue("\(minutes) minutes")
                }
            }
        case let .holidays(holidays):
            HolidayPicker(label: label, holidays: holidays, snapshot: snapshot, save: { save(.holidays($0)) })
        case let .onOff(on):
            Toggle(label, isOn: Binding(get: { on }, set: { save(.onOff($0)) }))
        case let .accountDeletion(state):
            AccountDeletionSection(session: session, state: state)
        }
    }
}

struct HolidayPicker: View {
    let label: String
    let holidays: AccountHolidaysDto
    let snapshot: AccountSettingsDto
    let save: (AccountHolidaysDto) -> Void

    private var regions: [AccountHolidayRegionDto] { snapshot.holidayRegions }
    private var countries: [AccountHolidayRegionDto] { regions.filter { $0.parentCode == nil }.sorted { $0.name < $1.name } }

    private var selected: AccountHolidaysDto {
        switch holidays {
        case .off, .automatic: holidays
        case let .region(code): .region(region: regions.first { $0.code == code }?.parentCode ?? code)
        }
    }

    private var country: String? {
        guard case let .region(code) = selected else { return nil }
        return code
    }

    private var automaticName: String? {
        guard let code = snapshot.automaticHolidayRegion, let region = regions.first(where: { $0.code == code }) else { return nil }
        return region.parentCode.flatMap { parent in regions.first { $0.code == parent }?.name } ?? region.name
    }

    var body: some View {
        Picker(label, selection: Binding(get: { selected }, set: { save($0) })) {
            Text(automaticName.map { "Automatic (\($0))" } ?? "Automatic").tag(AccountHolidaysDto.automatic)
            Text("Off").tag(AccountHolidaysDto.off)
            ForEach(countries, id: \.code) { Text($0.name).tag(AccountHolidaysDto.region(region: $0.code)) }
        }
        .pickerStyle(.navigationLink)
        let subregions = (country.map { country in regions.filter { $0.parentCode == country } } ?? []).sorted { $0.name < $1.name }
        if !subregions.isEmpty, let country, case let .region(code) = holidays {
            Picker("Region", selection: Binding(get: { code }, set: { save(.region(region: $0)) })) {
                Text("Whole country").tag(country)
                ForEach(subregions, id: \.code) { Text($0.name).tag($0.code) }
            }
            .pickerStyle(.navigationLink)
        }
    }
}

enum SettingWords {
    static let weekdays: [(AccountWeekdayDto, String)] = [
        (.monday, "Monday"), (.tuesday, "Tuesday"), (.wednesday, "Wednesday"), (.thursday, "Thursday"),
        (.friday, "Friday"), (.saturday, "Saturday"), (.sunday, "Sunday"),
    ]

    static func zone(_ zone: String) -> String {
        zone.replacingOccurrences(of: "_", with: " ").replacingOccurrences(of: "/", with: " / ")
    }

    static func label(_ key: AccountSettingKeyDto) -> String {
        switch key {
        case .timeZone: "Time zone"
        case .clock: "Clock"
        case .weekStart: "Week starts on"
        case .weekendDays: "Weekend"
        case .dayStart: "Day starts at"
        case .defaultNotificationTime: "Reminder time"
        case .defaultEventLength: "Event length"
        case .morning: "Morning"
        case .afternoon: "Afternoon"
        case .evening: "Evening"
        case .tonight: "Tonight"
        case .afterWork: "After work"
        case .breakfast: "Breakfast"
        case .brunch: "Brunch"
        case .lunch: "Lunch"
        case .afternoonTea: "Afternoon tea"
        case .dinner: "Dinner"
        case .drinks: "Drinks"
        case .holidays: "Holiday calendar"
        case .sounds: "Sounds"
        case .deleteAccount: "Delete account"
        }
    }

    static func help(_ key: AccountSettingKeyDto) -> String? {
        switch key {
        case .timeZone: "Captures are read, and times are shown, in this time zone."
        case .clock: "How times are shown, and how a bare hour like “at 7” is read."
        case .weekStart: "The first day of each week in the calendar."
        case .weekendDays: "Days that are not working days."
        case .dayStart: "If you are up past midnight, “tomorrow” keeps meaning the day after the one you are still in until this time."
        case .defaultNotificationTime: "When you are reminded about something that has a date but no time."
        case .defaultEventLength: "How long an event lasts when you do not give an end."
        case .holidays: "Holidays from this calendar count as days off."
        case .deleteAccount: "Deletes your Facets account and backups, and signs out all your devices. What’s on this iPhone stays readable here until you start over."
        default: nil
        }
    }
}
