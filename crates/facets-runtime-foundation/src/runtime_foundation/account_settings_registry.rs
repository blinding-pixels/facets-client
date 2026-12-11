use std::collections::BTreeMap;

use chrono::{NaiveTime, Weekday};
use facets_capture_parser::{
    capture_holiday_setting_for_region, capture_timezone_is_known, CaptureClock,
    CaptureHolidaySetting, CaptureSettings,
};
use facets_store::{
    AccountSettingsStore, ShellMutationRequest, ShellMutationScope, StoreError,
    StoredAccountSetting,
};
use serde::{Deserialize, Serialize};

use crate::runtime_foundation::host_mutations::{
    load_replayed_host_mutation_generation, new_applied_host_mutation_entry,
    validate_host_client_mutation_id,
};

pub const ACCOUNT_SETTING_MUTATION_KIND: &str = "account.settings.set";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccountSetting {
    TimeZone,
    Clock,
    WeekStart,
    WeekendDays,
    DayStart,
    DefaultNotificationTime,
    DefaultEventLength,
    Morning,
    Afternoon,
    Evening,
    Tonight,
    AfterWork,
    Breakfast,
    Brunch,
    Lunch,
    AfternoonTea,
    Dinner,
    Drinks,
    Holidays,
    Sounds,
    DeleteAccount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSettingsSection {
    DateAndTime,
    RemindersAndEvents,
    TimesOfDay,
    MealTimes,
    Holidays,
    Sounds,
    Account,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSettingKind {
    TimeZone,
    Clock,
    Weekday,
    Weekdays,
    TimeOfDay,
    Minutes { min: u32, max: u32, step: u32 },
    Holidays,
    OnOff,
    Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountSettingDefinition {
    pub section: AccountSettingsSection,
    pub kind: AccountSettingKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccountClock {
    Automatic,
    TwelveHour,
    TwentyFourHour,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccountWeekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AccountTimeOfDay {
    pub minutes_after_midnight: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", content = "region", rename_all = "kebab-case")]
pub enum AccountHolidays {
    Off,
    Automatic,
    Region(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "kebab-case")]
pub enum AccountSettingValue {
    TimeZone(Option<String>),
    Clock(AccountClock),
    Weekday(AccountWeekday),
    Weekdays(Vec<AccountWeekday>),
    TimeOfDay(AccountTimeOfDay),
    Minutes(u32),
    Holidays(AccountHolidays),
    OnOff(bool),
    Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSettingValueRefusal {
    WrongKind,
    TimeZoneUnknown,
    TimeOfDayInvalid,
    WeekdaysRepeated,
    MinutesOutOfRange,
    HolidayRegionUnknown,
}

impl AccountSetting {
    pub const ALL: [AccountSetting; 21] = [
        AccountSetting::TimeZone,
        AccountSetting::Clock,
        AccountSetting::WeekStart,
        AccountSetting::WeekendDays,
        AccountSetting::DayStart,
        AccountSetting::DefaultNotificationTime,
        AccountSetting::DefaultEventLength,
        AccountSetting::Morning,
        AccountSetting::Afternoon,
        AccountSetting::Evening,
        AccountSetting::Tonight,
        AccountSetting::AfterWork,
        AccountSetting::Breakfast,
        AccountSetting::Brunch,
        AccountSetting::Lunch,
        AccountSetting::AfternoonTea,
        AccountSetting::Dinner,
        AccountSetting::Drinks,
        AccountSetting::Holidays,
        AccountSetting::Sounds,
        AccountSetting::DeleteAccount,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            AccountSetting::TimeZone => "time-zone",
            AccountSetting::Clock => "clock",
            AccountSetting::WeekStart => "week-start",
            AccountSetting::WeekendDays => "weekend-days",
            AccountSetting::DayStart => "day-start",
            AccountSetting::DefaultNotificationTime => "default-notification-time",
            AccountSetting::DefaultEventLength => "default-event-length",
            AccountSetting::Morning => "morning",
            AccountSetting::Afternoon => "afternoon",
            AccountSetting::Evening => "evening",
            AccountSetting::Tonight => "tonight",
            AccountSetting::AfterWork => "after-work",
            AccountSetting::Breakfast => "breakfast",
            AccountSetting::Brunch => "brunch",
            AccountSetting::Lunch => "lunch",
            AccountSetting::AfternoonTea => "afternoon-tea",
            AccountSetting::Dinner => "dinner",
            AccountSetting::Drinks => "drinks",
            AccountSetting::Holidays => "holidays",
            AccountSetting::Sounds => "sounds",
            AccountSetting::DeleteAccount => "delete-account",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|setting| setting.key() == key)
    }

    pub const fn definition(self) -> AccountSettingDefinition {
        use AccountSettingKind as Kind;
        use AccountSettingsSection as Section;
        let (section, kind) = match self {
            AccountSetting::TimeZone => (Section::DateAndTime, Kind::TimeZone),
            AccountSetting::Clock => (Section::DateAndTime, Kind::Clock),
            AccountSetting::WeekStart => (Section::DateAndTime, Kind::Weekday),
            AccountSetting::WeekendDays => (Section::DateAndTime, Kind::Weekdays),
            AccountSetting::DayStart => (Section::DateAndTime, Kind::TimeOfDay),
            AccountSetting::DefaultNotificationTime => {
                (Section::RemindersAndEvents, Kind::TimeOfDay)
            }
            AccountSetting::DefaultEventLength => (
                Section::RemindersAndEvents,
                Kind::Minutes {
                    min: 5,
                    max: 720,
                    step: 5,
                },
            ),
            AccountSetting::Morning
            | AccountSetting::Afternoon
            | AccountSetting::Evening
            | AccountSetting::Tonight
            | AccountSetting::AfterWork => (Section::TimesOfDay, Kind::TimeOfDay),
            AccountSetting::Breakfast
            | AccountSetting::Brunch
            | AccountSetting::Lunch
            | AccountSetting::AfternoonTea
            | AccountSetting::Dinner
            | AccountSetting::Drinks => (Section::MealTimes, Kind::TimeOfDay),
            AccountSetting::Holidays => (Section::Holidays, Kind::Holidays),
            AccountSetting::Sounds => (Section::Sounds, Kind::OnOff),
            AccountSetting::DeleteAccount => (Section::Account, Kind::Action),
        };
        AccountSettingDefinition { section, kind }
    }

    pub fn default_value(self) -> AccountSettingValue {
        let time = |hour: u16| {
            AccountSettingValue::TimeOfDay(AccountTimeOfDay {
                minutes_after_midnight: hour * 60,
            })
        };
        match self {
            AccountSetting::TimeZone => AccountSettingValue::TimeZone(None),
            AccountSetting::Clock => AccountSettingValue::Clock(AccountClock::Automatic),
            AccountSetting::WeekStart => AccountSettingValue::Weekday(AccountWeekday::Monday),
            AccountSetting::WeekendDays => AccountSettingValue::Weekdays(vec![
                AccountWeekday::Saturday,
                AccountWeekday::Sunday,
            ]),
            AccountSetting::DayStart => time(0),
            AccountSetting::DefaultNotificationTime => time(9),
            AccountSetting::DefaultEventLength => AccountSettingValue::Minutes(60),
            AccountSetting::Morning => time(9),
            AccountSetting::Afternoon => time(14),
            AccountSetting::Evening => time(19),
            AccountSetting::Tonight => time(20),
            AccountSetting::AfterWork => time(18),
            AccountSetting::Breakfast => time(8),
            AccountSetting::Brunch => time(11),
            AccountSetting::Lunch => time(12),
            AccountSetting::AfternoonTea => time(15),
            AccountSetting::Dinner => time(18),
            AccountSetting::Drinks => time(21),
            AccountSetting::Holidays => AccountSettingValue::Holidays(AccountHolidays::Automatic),
            AccountSetting::Sounds => AccountSettingValue::OnOff(true),
            AccountSetting::DeleteAccount => AccountSettingValue::Action,
        }
    }

    pub fn validate_account_setting_value(
        self,
        value: &AccountSettingValue,
    ) -> Result<(), AccountSettingValueRefusal> {
        use AccountSettingKind as Kind;
        use AccountSettingValue as Value;
        match (self.definition().kind, value) {
            (Kind::TimeZone, Value::TimeZone(None)) => Ok(()),
            (Kind::TimeZone, Value::TimeZone(Some(zone))) => {
                if zone.trim() == zone && capture_timezone_is_known(zone) && !zone.is_empty() {
                    Ok(())
                } else {
                    Err(AccountSettingValueRefusal::TimeZoneUnknown)
                }
            }
            (Kind::Clock, Value::Clock(_))
            | (Kind::Weekday, Value::Weekday(_))
            | (Kind::OnOff, Value::OnOff(_)) => Ok(()),
            (Kind::Weekdays, Value::Weekdays(days)) => {
                let mut seen = days.iter().map(|day| *day as u8).collect::<Vec<_>>();
                seen.sort_unstable();
                seen.dedup();
                if seen.len() == days.len() && days.len() < 7 {
                    Ok(())
                } else {
                    Err(AccountSettingValueRefusal::WeekdaysRepeated)
                }
            }
            (Kind::TimeOfDay, Value::TimeOfDay(time)) => {
                if time.minutes_after_midnight < 24 * 60 {
                    Ok(())
                } else {
                    Err(AccountSettingValueRefusal::TimeOfDayInvalid)
                }
            }
            (Kind::Minutes { min, max, step }, Value::Minutes(minutes)) => {
                if (min..=max).contains(minutes) && minutes % step == 0 {
                    Ok(())
                } else {
                    Err(AccountSettingValueRefusal::MinutesOutOfRange)
                }
            }
            (Kind::Holidays, Value::Holidays(AccountHolidays::Region(code))) => {
                capture_holiday_setting_for_region(code)
                    .map(|_| ())
                    .ok_or(AccountSettingValueRefusal::HolidayRegionUnknown)
            }
            (Kind::Holidays, Value::Holidays(_)) => Ok(()),
            _ => Err(AccountSettingValueRefusal::WrongKind),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountSettings {
    values: BTreeMap<AccountSetting, AccountSettingValue>,
}

impl AccountSettings {
    pub fn from_stored(rows: Vec<StoredAccountSetting>) -> Result<Self, StoreError> {
        let mut values = BTreeMap::new();
        for row in rows {
            let setting = AccountSetting::from_key(&row.setting).ok_or({
                StoreError::Validation(facets_store::StoreValidationFailure::AccountSettingUnknown)
            })?;
            let value =
                serde_json::from_str::<AccountSettingValue>(&row.value_json).map_err(|_| {
                    StoreError::Serialization(
                        facets_store::StoreSerializationFailure::AccountSettingValueDecode,
                    )
                })?;
            setting
                .validate_account_setting_value(&value)
                .map_err(|_| {
                    StoreError::Validation(
                        facets_store::StoreValidationFailure::AccountSettingValueValidate,
                    )
                })?;
            values.insert(setting, value);
        }
        Ok(Self { values })
    }

    pub fn account_setting_value(&self, setting: AccountSetting) -> AccountSettingValue {
        self.values
            .get(&setting)
            .cloned()
            .unwrap_or_else(|| setting.default_value())
    }

    pub fn account_setting_is_default(&self, setting: AccountSetting) -> bool {
        !self.values.contains_key(&setting)
    }

    pub fn time_zone(&self) -> Option<String> {
        match self.account_setting_value(AccountSetting::TimeZone) {
            AccountSettingValue::TimeZone(zone) => zone,
            _ => None,
        }
    }

    pub fn effective_time_zone(&self, device_time_zone: &str) -> String {
        self.time_zone()
            .unwrap_or_else(|| device_time_zone.to_string())
    }

    pub fn alert_clock(
        &self,
        device_time_zone: &str,
        device_twenty_four_hour: bool,
    ) -> super::notification_gateway::AlertClock {
        super::notification_gateway::AlertClock {
            time_zone: self.effective_time_zone(device_time_zone),
            twenty_four_hour: match self.account_setting_value(AccountSetting::Clock) {
                AccountSettingValue::Clock(AccountClock::TwentyFourHour) => true,
                AccountSettingValue::Clock(AccountClock::TwelveHour) => false,
                _ => device_twenty_four_hour,
            },
        }
    }

    pub fn capture_settings(&self) -> CaptureSettings {
        let time = |setting| match self.account_setting_value(setting) {
            AccountSettingValue::TimeOfDay(time) => time.naive_time(),
            _ => NaiveTime::MIN,
        };
        let defaults = CaptureSettings::default();
        let notification = time(AccountSetting::DefaultNotificationTime);
        CaptureSettings {
            clock: match self.account_setting_value(AccountSetting::Clock) {
                AccountSettingValue::Clock(AccountClock::TwentyFourHour) => {
                    CaptureClock::TwentyFourHour
                }
                _ => CaptureClock::TwelveHour,
            },
            week_start: match self.account_setting_value(AccountSetting::WeekStart) {
                AccountSettingValue::Weekday(day) => day.chrono_weekday(),
                _ => defaults.week_start,
            },
            weekend: match self.account_setting_value(AccountSetting::WeekendDays) {
                AccountSettingValue::Weekdays(days) => days
                    .into_iter()
                    .map(AccountWeekday::chrono_weekday)
                    .collect(),
                _ => defaults.weekend.clone(),
            },
            day_start: time(AccountSetting::DayStart),
            morning: time(AccountSetting::Morning),
            afternoon: time(AccountSetting::Afternoon),
            evening: time(AccountSetting::Evening),
            tonight: time(AccountSetting::Tonight),
            after_work: time(AccountSetting::AfterWork),
            reminder_default: notification,
            default_notification_time: notification,
            breakfast: time(AccountSetting::Breakfast),
            brunch: time(AccountSetting::Brunch),
            lunch: time(AccountSetting::Lunch),
            afternoon_tea: time(AccountSetting::AfternoonTea),
            dinner: time(AccountSetting::Dinner),
            drinks: time(AccountSetting::Drinks),
            default_event_minutes: match self
                .account_setting_value(AccountSetting::DefaultEventLength)
            {
                AccountSettingValue::Minutes(minutes) => minutes,
                _ => defaults.default_event_minutes,
            },
            holidays: match self.account_setting_value(AccountSetting::Holidays) {
                AccountSettingValue::Holidays(AccountHolidays::Off) => CaptureHolidaySetting::Off,
                AccountSettingValue::Holidays(AccountHolidays::Region(code)) => {
                    capture_holiday_setting_for_region(&code).unwrap_or(CaptureHolidaySetting::Auto)
                }
                _ => CaptureHolidaySetting::Auto,
            },
            ..defaults
        }
    }
}

impl AccountWeekday {
    pub const fn chrono_weekday(self) -> Weekday {
        match self {
            AccountWeekday::Monday => Weekday::Mon,
            AccountWeekday::Tuesday => Weekday::Tue,
            AccountWeekday::Wednesday => Weekday::Wed,
            AccountWeekday::Thursday => Weekday::Thu,
            AccountWeekday::Friday => Weekday::Fri,
            AccountWeekday::Saturday => Weekday::Sat,
            AccountWeekday::Sunday => Weekday::Sun,
        }
    }
}

impl AccountTimeOfDay {
    pub fn naive_time(self) -> NaiveTime {
        NaiveTime::from_hms_opt(
            u32::from(self.minutes_after_midnight / 60),
            u32::from(self.minutes_after_midnight % 60),
            0,
        )
        .unwrap_or(NaiveTime::MIN)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSettingWrite {
    Applied { generation: u64 },
    Replayed { generation: u64 },
    Refused(AccountSettingValueRefusal),
}

pub fn load_account_settings<S: AccountSettingsStore + ?Sized>(
    store: &mut S,
) -> Result<AccountSettings, StoreError> {
    AccountSettings::from_stored(store.list_account_settings()?)
}

pub fn write_account_setting(
    store: &mut dyn crate::LocalRuntimeStore,
    setting: AccountSetting,
    value: Option<&AccountSettingValue>,
    client_mutation_id: &str,
) -> Result<AccountSettingWrite, StoreError> {
    let request = ShellMutationRequest::new(
        ShellMutationScope::Account,
        validate_host_client_mutation_id(client_mutation_id)?,
        ACCOUNT_SETTING_MUTATION_KIND,
        serde_json::json!([setting.key(), value]),
    );
    if let Some(generation) = load_replayed_host_mutation_generation(store, &request)? {
        return Ok(AccountSettingWrite::Replayed { generation });
    }
    let value_json = match value {
        Some(value) => {
            if let Err(refusal) = setting.validate_account_setting_value(value) {
                return Ok(AccountSettingWrite::Refused(refusal));
            }
            Some(serde_json::to_string(value).map_err(|_| {
                StoreError::Serialization(
                    facets_store::StoreSerializationFailure::AccountSettingValueEncode,
                )
            })?)
        }
        None => None,
    };
    let entry = new_applied_host_mutation_entry(request)?;
    let generation = entry.shell_state_generation;
    store.write_account_setting(setting.key(), value_json.as_deref(), &entry)?;
    Ok(AccountSettingWrite::Applied { generation })
}
