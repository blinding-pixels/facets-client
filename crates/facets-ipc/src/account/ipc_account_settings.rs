use facets_capture_parser::{
    capture_holiday_region_for_zone, capture_holiday_regions, capture_time_zone_names,
};
use facets_runtime::account_settings_registry::{
    AccountClock, AccountHolidays, AccountSetting, AccountSettingKind, AccountSettingValue,
    AccountSettingValueRefusal, AccountSettingWrite, AccountSettings, AccountSettingsSection,
    AccountTimeOfDay, AccountWeekday, ACCOUNT_SETTING_MUTATION_KIND,
};
use facets_runtime::{
    AccountDeletionProgress, AccountDeletionRequestError, AccountDeletionRequestOutcome,
    FacetsRuntime, RuntimeStoreAccessError,
};
use serde::{Deserialize, Serialize};

use crate::HostMutationGenerationDto;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountSettingKeyDto {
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

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountSettingsSectionDto {
    DateAndTime,
    RemindersAndEvents,
    TimesOfDay,
    MealTimes,
    Holidays,
    Sounds,
    Account,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountSettingKindDto {
    TimeZone,
    Clock,
    Weekday,
    Weekdays,
    TimeOfDay,
    #[serde(rename_all = "camelCase")]
    Minutes {
        min: u32,
        max: u32,
        step: u32,
    },
    Holidays,
    OnOff,
    Action,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountClockDto {
    Automatic,
    TwelveHour,
    TwentyFourHour,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountWeekdayDto {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountHolidaysDto {
    Off,
    Automatic,
    Region { region: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountTimeOfDayValue {
    pub minutes_after_midnight: u16,
}

impl Serialize for AccountTimeOfDayValue {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!(
            "{:02}:{:02}",
            self.minutes_after_midnight / 60,
            self.minutes_after_midnight % 60
        ))
    }
}

impl<'de> Deserialize<'de> for AccountTimeOfDayValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        time_of_day(&text)
            .map(|minutes_after_midnight| Self {
                minutes_after_midnight,
            })
            .ok_or_else(|| serde::de::Error::custom("a time of day is written HH:MM"))
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountSettingValueDto {
    TimeZone(Option<String>),
    Clock(AccountClockDto),
    Weekday(AccountWeekdayDto),
    Weekdays(Vec<AccountWeekdayDto>),
    TimeOfDay(#[cfg_attr(feature = "specta-types", specta(type = String))] AccountTimeOfDayValue),
    Minutes(u32),
    Holidays(AccountHolidaysDto),
    OnOff(bool),
    AccountDeletion(AccountDeletionStateDto),
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountDeletionStatusDto {
    NotLinked,
    Available,
    Blocked,
    Deleting,
    RelayRefused,
    Deleted,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountDeletionSpaceRoleDto {
    Owner,
    Member,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountDeletionBlockingSpaceDto {
    pub space_id: String,
    pub name: String,
    pub role: AccountDeletionSpaceRoleDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountDeletionStateDto {
    pub status: AccountDeletionStatusDto,
    pub blocking_spaces: Vec<AccountDeletionBlockingSpaceDto>,
    pub still_billing: AccountDeletionStillBillingDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountDeletionStillBillingDto {
    pub personal_storage: bool,
    pub space_names: Vec<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountSettingDto {
    pub setting: AccountSettingKeyDto,
    pub section: AccountSettingsSectionDto,
    pub kind: AccountSettingKindDto,
    pub value: AccountSettingValueDto,
    pub default_value: AccountSettingValueDto,
    pub is_default: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountHolidayRegionDto {
    pub code: String,
    pub name: String,
    pub parent_code: Option<String>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountSettingsStatusDto {
    Available,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountSettingsDto {
    pub status: AccountSettingsStatusDto,
    pub settings: Vec<AccountSettingDto>,
    pub effective_time_zone: String,
    pub automatic_holiday_region: Option<String>,
    pub time_zones: Vec<String>,
    pub holiday_regions: Vec<AccountHolidayRegionDto>,
    pub unavailable_reason: Option<crate::SpaceRefusalReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryAccountSettingsRequestDto {
    pub device_time_zone: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SetAccountSettingRequestDto {
    pub setting: AccountSettingKeyDto,
    pub value: Option<AccountSettingValueDto>,
    pub client_mutation_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountSettingMutationStatusDto {
    Applied,
    Replayed,
    Denied,
    Unavailable,
}

pub use crate::host_refusals::AccountSettingDeniedReasonDto;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SetAccountSettingResponseDto {
    pub status: AccountSettingMutationStatusDto,
    pub client_mutation_id: String,
    pub mutation_kind: String,
    pub generation: Option<HostMutationGenerationDto>,
    pub denial_reason: Option<AccountSettingDeniedReasonDto>,
    pub unavailable_reason: Option<crate::SpaceRefusalReasonDto>,
}

pub fn ipc_query_account_settings(
    runtime: &FacetsRuntime,
    request: QueryAccountSettingsRequestDto,
) -> AccountSettingsDto {
    match runtime.query_account_settings().and_then(|settings| {
        Ok((
            settings,
            runtime.query_account_deletion()?,
            runtime.account_deletion_still_billing()?,
        ))
    }) {
        Ok((settings, deletion, still_billing)) => account_settings_dto(
            &settings,
            &account_deletion_state_dto(deletion, still_billing),
            &request.device_time_zone,
        ),
        Err(error) => AccountSettingsDto {
            status: AccountSettingsStatusDto::Unavailable,
            settings: Vec::new(),
            effective_time_zone: request.device_time_zone,
            automatic_holiday_region: None,
            time_zones: Vec::new(),
            holiday_regions: Vec::new(),
            unavailable_reason: Some(account_settings_unavailable_reason(runtime, &error)),
        },
    }
}

pub fn ipc_set_account_setting(
    runtime: &FacetsRuntime,
    request: SetAccountSettingRequestDto,
) -> SetAccountSettingResponseDto {
    let setting = account_setting(request.setting);
    let response = |status, generation: Option<u64>, denial_reason, unavailable_reason| {
        SetAccountSettingResponseDto {
            status,
            client_mutation_id: request.client_mutation_id.clone(),
            mutation_kind: ACCOUNT_SETTING_MUTATION_KIND.to_string(),
            generation: generation.map(|generation| HostMutationGenerationDto { generation }),
            denial_reason,
            unavailable_reason,
        }
    };
    let value = match request
        .value
        .clone()
        .map(account_setting_value_from_dto)
        .transpose()
    {
        Ok(value) => value,
        Err(reason) => {
            return response(
                AccountSettingMutationStatusDto::Denied,
                None,
                Some(reason),
                None,
            )
        }
    };
    match runtime.set_account_setting(setting, value.as_ref(), &request.client_mutation_id) {
        Ok(AccountSettingWrite::Applied { generation }) => response(
            AccountSettingMutationStatusDto::Applied,
            Some(generation),
            None,
            None,
        ),
        Ok(AccountSettingWrite::Replayed { generation }) => response(
            AccountSettingMutationStatusDto::Replayed,
            Some(generation),
            None,
            None,
        ),
        Ok(AccountSettingWrite::Refused(refusal)) => response(
            AccountSettingMutationStatusDto::Denied,
            None,
            Some(denied_reason(refusal)),
            None,
        ),
        Err(error) => response(
            AccountSettingMutationStatusDto::Unavailable,
            None,
            None,
            Some(account_settings_unavailable_reason(runtime, &error)),
        ),
    }
}

fn account_settings_dto(
    settings: &AccountSettings,
    deletion: &AccountDeletionStateDto,
    device_time_zone: &str,
) -> AccountSettingsDto {
    let effective_time_zone = settings.effective_time_zone(device_time_zone);
    AccountSettingsDto {
        status: AccountSettingsStatusDto::Available,
        settings: AccountSetting::ALL
            .into_iter()
            .map(|setting| {
                let definition = setting.definition();
                AccountSettingDto {
                    setting: account_setting_key_dto(setting),
                    section: section_dto(definition.section),
                    kind: kind_dto(definition.kind),
                    value: value_dto(settings.account_setting_value(setting), deletion),
                    default_value: value_dto(setting.default_value(), deletion),
                    is_default: settings.account_setting_is_default(setting),
                }
            })
            .collect(),
        automatic_holiday_region: capture_holiday_region_for_zone(&effective_time_zone),
        effective_time_zone,
        time_zones: capture_time_zone_names().map(str::to_string).collect(),
        holiday_regions: capture_holiday_regions()
            .into_iter()
            .map(|region| AccountHolidayRegionDto {
                code: region.code,
                name: region.name,
                parent_code: region.parent_code,
            })
            .collect(),
        unavailable_reason: None,
    }
}

pub const ACCOUNT_DELETION_MUTATION_KIND: &str = "account.delete";

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DeleteAccountRequestDto {
    pub client_mutation_id: String,
    #[serde(default)]
    pub confirm_with: Option<AccountDeletionConfirmationDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountDeletionConfirmationDto {
    TouchId,
    RecoveryPhrase,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum AccountDeletionDeniedReasonDto {
    SpacesRemain,
    NotLinked,
    VaultKeyRequired,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DeleteAccountResponseDto {
    pub status: AccountSettingMutationStatusDto,
    pub client_mutation_id: String,
    pub mutation_kind: String,
    pub deletion: Option<AccountDeletionStateDto>,
    pub denial_reason: Option<AccountDeletionDeniedReasonDto>,
    pub unavailable_reason: Option<crate::SpaceRefusalReasonDto>,
}

pub fn ipc_delete_account(
    runtime: &FacetsRuntime,
    request: DeleteAccountRequestDto,
    vault_key_proof: Option<&facets_runtime::RuntimeRecoveryPhraseFreshProof>,
) -> DeleteAccountResponseDto {
    let Ok(client_mutation_id) =
        facets_crypto::ClientMutationId::parse(&request.client_mutation_id)
    else {
        return delete_account_unavailable(&request, crate::SpaceRefusalReasonDto::Unavailable);
    };
    let outcome = match runtime.request_account_deletion(&client_mutation_id, vault_key_proof) {
        Ok(outcome) => outcome,
        Err(AccountDeletionRequestError::Store(error)) => {
            return delete_account_unavailable(
                &request,
                account_settings_unavailable_reason(runtime, &error),
            )
        }
        Err(AccountDeletionRequestError::Signing(_) | AccountDeletionRequestError::Account(_)) => {
            return delete_account_unavailable(&request, crate::SpaceRefusalReasonDto::Unavailable)
        }
    };
    let (status, progress, denial_reason) = match outcome {
        AccountDeletionRequestOutcome::Requested(stored) => (
            AccountSettingMutationStatusDto::Applied,
            AccountDeletionProgress::of(&stored),
            None,
        ),
        AccountDeletionRequestOutcome::Replayed(stored) => (
            AccountSettingMutationStatusDto::Replayed,
            AccountDeletionProgress::of(&stored),
            None,
        ),
        AccountDeletionRequestOutcome::Blocked(spaces) => (
            AccountSettingMutationStatusDto::Denied,
            AccountDeletionProgress::Blocked(spaces),
            Some(AccountDeletionDeniedReasonDto::SpacesRemain),
        ),
        AccountDeletionRequestOutcome::NotLinked => (
            AccountSettingMutationStatusDto::Denied,
            AccountDeletionProgress::NotLinked,
            Some(AccountDeletionDeniedReasonDto::NotLinked),
        ),
        AccountDeletionRequestOutcome::VaultKeyRequired => (
            AccountSettingMutationStatusDto::Denied,
            AccountDeletionProgress::Available,
            Some(AccountDeletionDeniedReasonDto::VaultKeyRequired),
        ),
    };
    let still_billing = if progress == AccountDeletionProgress::Available {
        match runtime.account_deletion_still_billing() {
            Ok(still_billing) => still_billing,
            Err(error) => {
                return delete_account_unavailable(
                    &request,
                    account_settings_unavailable_reason(runtime, &error),
                )
            }
        }
    } else {
        facets_runtime::AccountDeletionStillBilling::default()
    };
    DeleteAccountResponseDto {
        status,
        client_mutation_id: request.client_mutation_id,
        mutation_kind: ACCOUNT_DELETION_MUTATION_KIND.to_string(),
        deletion: Some(account_deletion_state_dto(progress, still_billing)),
        denial_reason,
        unavailable_reason: None,
    }
}

pub fn delete_account_unavailable(
    request: &DeleteAccountRequestDto,
    reason: crate::SpaceRefusalReasonDto,
) -> DeleteAccountResponseDto {
    DeleteAccountResponseDto {
        status: AccountSettingMutationStatusDto::Unavailable,
        client_mutation_id: request.client_mutation_id.clone(),
        mutation_kind: ACCOUNT_DELETION_MUTATION_KIND.to_string(),
        deletion: None,
        denial_reason: None,
        unavailable_reason: Some(reason),
    }
}

fn account_deletion_state_dto(
    progress: AccountDeletionProgress,
    still_billing: facets_runtime::AccountDeletionStillBilling,
) -> AccountDeletionStateDto {
    let (status, spaces) = match progress {
        AccountDeletionProgress::NotLinked => (AccountDeletionStatusDto::NotLinked, Vec::new()),
        AccountDeletionProgress::Available => (AccountDeletionStatusDto::Available, Vec::new()),
        AccountDeletionProgress::Blocked(spaces) => (AccountDeletionStatusDto::Blocked, spaces),
        AccountDeletionProgress::Pending {
            relay_refused: true,
            ..
        } => (AccountDeletionStatusDto::RelayRefused, Vec::new()),
        AccountDeletionProgress::Pending { .. } => (AccountDeletionStatusDto::Deleting, Vec::new()),
        AccountDeletionProgress::Deleted => (AccountDeletionStatusDto::Deleted, Vec::new()),
    };
    AccountDeletionStateDto {
        status,
        blocking_spaces: spaces
            .into_iter()
            .map(|space| AccountDeletionBlockingSpaceDto {
                space_id: space.space_id.as_str().to_string(),
                name: space.display_name,
                role: if space.owned {
                    AccountDeletionSpaceRoleDto::Owner
                } else {
                    AccountDeletionSpaceRoleDto::Member
                },
            })
            .collect(),
        still_billing: AccountDeletionStillBillingDto {
            personal_storage: still_billing.personal_storage,
            space_names: still_billing.space_names,
        },
    }
}

fn account_settings_unavailable_reason(
    runtime: &facets_runtime::FacetsRuntime,
    error: &RuntimeStoreAccessError,
) -> crate::SpaceRefusalReasonDto {
    crate::errors::space_authority_refusal(runtime, error).reason()
}

const fn denied_reason(refusal: AccountSettingValueRefusal) -> AccountSettingDeniedReasonDto {
    match refusal {
        AccountSettingValueRefusal::WrongKind => AccountSettingDeniedReasonDto::ValueKindMismatch,
        AccountSettingValueRefusal::TimeZoneUnknown => {
            AccountSettingDeniedReasonDto::TimeZoneUnknown
        }
        AccountSettingValueRefusal::TimeOfDayInvalid => {
            AccountSettingDeniedReasonDto::TimeOfDayInvalid
        }
        AccountSettingValueRefusal::WeekdaysRepeated => {
            AccountSettingDeniedReasonDto::WeekdaysRepeated
        }
        AccountSettingValueRefusal::MinutesOutOfRange => {
            AccountSettingDeniedReasonDto::MinutesOutOfRange
        }
        AccountSettingValueRefusal::HolidayRegionUnknown => {
            AccountSettingDeniedReasonDto::HolidayRegionUnknown
        }
    }
}

const fn account_setting(key: AccountSettingKeyDto) -> AccountSetting {
    match key {
        AccountSettingKeyDto::TimeZone => AccountSetting::TimeZone,
        AccountSettingKeyDto::Clock => AccountSetting::Clock,
        AccountSettingKeyDto::WeekStart => AccountSetting::WeekStart,
        AccountSettingKeyDto::WeekendDays => AccountSetting::WeekendDays,
        AccountSettingKeyDto::DayStart => AccountSetting::DayStart,
        AccountSettingKeyDto::DefaultNotificationTime => AccountSetting::DefaultNotificationTime,
        AccountSettingKeyDto::DefaultEventLength => AccountSetting::DefaultEventLength,
        AccountSettingKeyDto::Morning => AccountSetting::Morning,
        AccountSettingKeyDto::Afternoon => AccountSetting::Afternoon,
        AccountSettingKeyDto::Evening => AccountSetting::Evening,
        AccountSettingKeyDto::Tonight => AccountSetting::Tonight,
        AccountSettingKeyDto::AfterWork => AccountSetting::AfterWork,
        AccountSettingKeyDto::Breakfast => AccountSetting::Breakfast,
        AccountSettingKeyDto::Brunch => AccountSetting::Brunch,
        AccountSettingKeyDto::Lunch => AccountSetting::Lunch,
        AccountSettingKeyDto::AfternoonTea => AccountSetting::AfternoonTea,
        AccountSettingKeyDto::Dinner => AccountSetting::Dinner,
        AccountSettingKeyDto::Drinks => AccountSetting::Drinks,
        AccountSettingKeyDto::Holidays => AccountSetting::Holidays,
        AccountSettingKeyDto::Sounds => AccountSetting::Sounds,
        AccountSettingKeyDto::DeleteAccount => AccountSetting::DeleteAccount,
    }
}

const fn account_setting_key_dto(setting: AccountSetting) -> AccountSettingKeyDto {
    match setting {
        AccountSetting::TimeZone => AccountSettingKeyDto::TimeZone,
        AccountSetting::Clock => AccountSettingKeyDto::Clock,
        AccountSetting::WeekStart => AccountSettingKeyDto::WeekStart,
        AccountSetting::WeekendDays => AccountSettingKeyDto::WeekendDays,
        AccountSetting::DayStart => AccountSettingKeyDto::DayStart,
        AccountSetting::DefaultNotificationTime => AccountSettingKeyDto::DefaultNotificationTime,
        AccountSetting::DefaultEventLength => AccountSettingKeyDto::DefaultEventLength,
        AccountSetting::Morning => AccountSettingKeyDto::Morning,
        AccountSetting::Afternoon => AccountSettingKeyDto::Afternoon,
        AccountSetting::Evening => AccountSettingKeyDto::Evening,
        AccountSetting::Tonight => AccountSettingKeyDto::Tonight,
        AccountSetting::AfterWork => AccountSettingKeyDto::AfterWork,
        AccountSetting::Breakfast => AccountSettingKeyDto::Breakfast,
        AccountSetting::Brunch => AccountSettingKeyDto::Brunch,
        AccountSetting::Lunch => AccountSettingKeyDto::Lunch,
        AccountSetting::AfternoonTea => AccountSettingKeyDto::AfternoonTea,
        AccountSetting::Dinner => AccountSettingKeyDto::Dinner,
        AccountSetting::Drinks => AccountSettingKeyDto::Drinks,
        AccountSetting::Holidays => AccountSettingKeyDto::Holidays,
        AccountSetting::Sounds => AccountSettingKeyDto::Sounds,
        AccountSetting::DeleteAccount => AccountSettingKeyDto::DeleteAccount,
    }
}

const fn section_dto(section: AccountSettingsSection) -> AccountSettingsSectionDto {
    match section {
        AccountSettingsSection::DateAndTime => AccountSettingsSectionDto::DateAndTime,
        AccountSettingsSection::RemindersAndEvents => AccountSettingsSectionDto::RemindersAndEvents,
        AccountSettingsSection::TimesOfDay => AccountSettingsSectionDto::TimesOfDay,
        AccountSettingsSection::MealTimes => AccountSettingsSectionDto::MealTimes,
        AccountSettingsSection::Holidays => AccountSettingsSectionDto::Holidays,
        AccountSettingsSection::Sounds => AccountSettingsSectionDto::Sounds,
        AccountSettingsSection::Account => AccountSettingsSectionDto::Account,
    }
}

const fn kind_dto(kind: AccountSettingKind) -> AccountSettingKindDto {
    match kind {
        AccountSettingKind::TimeZone => AccountSettingKindDto::TimeZone,
        AccountSettingKind::Clock => AccountSettingKindDto::Clock,
        AccountSettingKind::Weekday => AccountSettingKindDto::Weekday,
        AccountSettingKind::Weekdays => AccountSettingKindDto::Weekdays,
        AccountSettingKind::TimeOfDay => AccountSettingKindDto::TimeOfDay,
        AccountSettingKind::Minutes { min, max, step } => {
            AccountSettingKindDto::Minutes { min, max, step }
        }
        AccountSettingKind::Holidays => AccountSettingKindDto::Holidays,
        AccountSettingKind::OnOff => AccountSettingKindDto::OnOff,
        AccountSettingKind::Action => AccountSettingKindDto::Action,
    }
}

fn value_dto(
    value: AccountSettingValue,
    deletion: &AccountDeletionStateDto,
) -> AccountSettingValueDto {
    match value {
        AccountSettingValue::Action => AccountSettingValueDto::AccountDeletion(deletion.clone()),
        AccountSettingValue::TimeZone(zone) => AccountSettingValueDto::TimeZone(zone),
        AccountSettingValue::OnOff(on) => AccountSettingValueDto::OnOff(on),
        AccountSettingValue::Clock(AccountClock::Automatic) => {
            AccountSettingValueDto::Clock(AccountClockDto::Automatic)
        }
        AccountSettingValue::Clock(AccountClock::TwelveHour) => {
            AccountSettingValueDto::Clock(AccountClockDto::TwelveHour)
        }
        AccountSettingValue::Clock(AccountClock::TwentyFourHour) => {
            AccountSettingValueDto::Clock(AccountClockDto::TwentyFourHour)
        }
        AccountSettingValue::Weekday(day) => AccountSettingValueDto::Weekday(weekday_dto(day)),
        AccountSettingValue::Weekdays(days) => {
            AccountSettingValueDto::Weekdays(days.into_iter().map(weekday_dto).collect())
        }
        AccountSettingValue::TimeOfDay(time) => {
            AccountSettingValueDto::TimeOfDay(AccountTimeOfDayValue {
                minutes_after_midnight: time.minutes_after_midnight,
            })
        }
        AccountSettingValue::Minutes(minutes) => AccountSettingValueDto::Minutes(minutes),
        AccountSettingValue::Holidays(AccountHolidays::Off) => {
            AccountSettingValueDto::Holidays(AccountHolidaysDto::Off)
        }
        AccountSettingValue::Holidays(AccountHolidays::Automatic) => {
            AccountSettingValueDto::Holidays(AccountHolidaysDto::Automatic)
        }
        AccountSettingValue::Holidays(AccountHolidays::Region(region)) => {
            AccountSettingValueDto::Holidays(AccountHolidaysDto::Region { region })
        }
    }
}

fn account_setting_value_from_dto(
    value: AccountSettingValueDto,
) -> Result<AccountSettingValue, AccountSettingDeniedReasonDto> {
    Ok(match value {
        AccountSettingValueDto::TimeZone(zone) => AccountSettingValue::TimeZone(zone),
        AccountSettingValueDto::Clock(AccountClockDto::Automatic) => {
            AccountSettingValue::Clock(AccountClock::Automatic)
        }
        AccountSettingValueDto::Clock(AccountClockDto::TwelveHour) => {
            AccountSettingValue::Clock(AccountClock::TwelveHour)
        }
        AccountSettingValueDto::Clock(AccountClockDto::TwentyFourHour) => {
            AccountSettingValue::Clock(AccountClock::TwentyFourHour)
        }
        AccountSettingValueDto::Weekday(day) => AccountSettingValue::Weekday(weekday(day)),
        AccountSettingValueDto::Weekdays(days) => {
            AccountSettingValue::Weekdays(days.into_iter().map(weekday).collect())
        }
        AccountSettingValueDto::TimeOfDay(time) => {
            AccountSettingValue::TimeOfDay(AccountTimeOfDay {
                minutes_after_midnight: time.minutes_after_midnight,
            })
        }
        AccountSettingValueDto::Minutes(minutes) => AccountSettingValue::Minutes(minutes),
        AccountSettingValueDto::OnOff(on) => AccountSettingValue::OnOff(on),
        AccountSettingValueDto::Holidays(AccountHolidaysDto::Off) => {
            AccountSettingValue::Holidays(AccountHolidays::Off)
        }
        AccountSettingValueDto::Holidays(AccountHolidaysDto::Automatic) => {
            AccountSettingValue::Holidays(AccountHolidays::Automatic)
        }
        AccountSettingValueDto::Holidays(AccountHolidaysDto::Region { region }) => {
            AccountSettingValue::Holidays(AccountHolidays::Region(region))
        }
        AccountSettingValueDto::AccountDeletion(_) => {
            return Err(AccountSettingDeniedReasonDto::ValueKindMismatch)
        }
    })
}

fn time_of_day(text: &str) -> Option<u16> {
    let (hour, minute) = text.split_once(':')?;
    if hour.len() != 2 || minute.len() != 2 {
        return None;
    }
    let hour = match hour.parse::<u16>() {
        Ok(hour) => Some(hour),
        Err(std::num::ParseIntError { .. }) => None,
    }?;
    let minute = match minute.parse::<u16>() {
        Ok(minute) => Some(minute),
        Err(std::num::ParseIntError { .. }) => None,
    }
    .filter(|minute| *minute < 60)?;
    Some(hour * 60 + minute)
}

const fn weekday(day: AccountWeekdayDto) -> AccountWeekday {
    match day {
        AccountWeekdayDto::Monday => AccountWeekday::Monday,
        AccountWeekdayDto::Tuesday => AccountWeekday::Tuesday,
        AccountWeekdayDto::Wednesday => AccountWeekday::Wednesday,
        AccountWeekdayDto::Thursday => AccountWeekday::Thursday,
        AccountWeekdayDto::Friday => AccountWeekday::Friday,
        AccountWeekdayDto::Saturday => AccountWeekday::Saturday,
        AccountWeekdayDto::Sunday => AccountWeekday::Sunday,
    }
}

const fn weekday_dto(day: AccountWeekday) -> AccountWeekdayDto {
    match day {
        AccountWeekday::Monday => AccountWeekdayDto::Monday,
        AccountWeekday::Tuesday => AccountWeekdayDto::Tuesday,
        AccountWeekday::Wednesday => AccountWeekdayDto::Wednesday,
        AccountWeekday::Thursday => AccountWeekdayDto::Thursday,
        AccountWeekday::Friday => AccountWeekdayDto::Friday,
        AccountWeekday::Saturday => AccountWeekdayDto::Saturday,
        AccountWeekday::Sunday => AccountWeekdayDto::Sunday,
    }
}
