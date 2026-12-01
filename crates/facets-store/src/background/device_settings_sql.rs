use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::{params, Connection, OptionalExtension, ToSql};

use crate::StoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceLockAfter {
    Immediately,
    OneMinute,
    FiveMinutes,
    FifteenMinutes,
    OneHour,
}

impl DeviceLockAfter {
    pub const fn seconds(self) -> u32 {
        match self {
            Self::Immediately => 0,
            Self::OneMinute => 60,
            Self::FiveMinutes => 300,
            Self::FifteenMinutes => 900,
            Self::OneHour => 3600,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceNotificationShow {
    Content,
    NameOnly,
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceSettings {
    pub lock_after: DeviceLockAfter,
    pub notification_show: DeviceNotificationShow,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self {
            lock_after: DeviceLockAfter::FiveMinutes,
            notification_show: DeviceNotificationShow::Content,
        }
    }
}

const LOCK_AFTER: [DeviceLockAfter; 5] = [
    DeviceLockAfter::Immediately,
    DeviceLockAfter::OneMinute,
    DeviceLockAfter::FiveMinutes,
    DeviceLockAfter::FifteenMinutes,
    DeviceLockAfter::OneHour,
];

impl FromSql for DeviceLockAfter {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let seconds = value.as_i64()?;
        LOCK_AFTER
            .into_iter()
            .find(|choice| i64::from(choice.seconds()) == seconds)
            .ok_or(FromSqlError::OutOfRange(seconds))
    }
}

impl ToSql for DeviceLockAfter {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(i64::from(self.seconds())))
    }
}

impl DeviceNotificationShow {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Content => "content",
            Self::NameOnly => "name-only",
            Self::Nothing => "nothing",
        }
    }
}

impl FromSql for DeviceNotificationShow {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let text = value.as_str()?;
        [Self::Content, Self::NameOnly, Self::Nothing]
            .into_iter()
            .find(|choice| choice.as_str() == text)
            .ok_or(FromSqlError::InvalidType)
    }
}

impl ToSql for DeviceNotificationShow {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self.as_str()))
    }
}

pub(crate) fn device_settings_from_connection(
    connection: &Connection,
) -> Result<DeviceSettings, StoreError> {
    Ok(connection
        .query_row(
            "SELECT lock_after_seconds, notification_show FROM device_settings WHERE singleton = 1",
            [],
            |row| {
                Ok(DeviceSettings {
                    lock_after: row.get(0)?,
                    notification_show: row.get(1)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

pub(crate) fn save_device_settings_in_connection(
    connection: &Connection,
    settings: DeviceSettings,
) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO device_settings (singleton, lock_after_seconds, notification_show)
         VALUES (1, ?1, ?2)
         ON CONFLICT (singleton) DO UPDATE SET
           lock_after_seconds = excluded.lock_after_seconds,
           notification_show = excluded.notification_show",
        params![settings.lock_after, settings.notification_show],
    )?;
    Ok(())
}
