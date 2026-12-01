#![deny(unreachable_pub)]
mod capture_date_settings_vocabulary;
mod capture_submit_schedule;

pub use capture_date_settings_vocabulary::{
    capture_holiday_region_for_zone, capture_holiday_regions, capture_holiday_setting_for_region,
    capture_time_zone_names, CaptureHolidayRegion,
};

pub use capture_submit_schedule::{
    capture_timezone_is_known, end_after_start_moves, keep_picked_time, preview_event_schedule,
    preview_moment_utc_instant, preview_reminder_trigger_utc_instant, preview_task_due,
    resolve_event_end, resolve_event_schedule, resolve_reminder_trigger, resolve_task_due,
    CaptureEventSchedule, CaptureScheduleError, CaptureTaskDue, DateParseFailure,
};
pub use kalandar::{
    CaptureParserError, CapturePreviewCalendarEventDraft, CapturePreviewCandidate,
    CapturePreviewRecurrenceException, CapturePreviewReminderDraft,
    CapturePreviewReminderRecurrence, CapturePreviewRequest, CapturePreviewResult,
    CapturePreviewTaskDraft, CapturePreviewWarning,
};
pub use kalandar_dates::capture::{
    Clock as CaptureClock, HolidaySetting as CaptureHolidaySetting, PreviewMoment, PreviewSchedule,
    Settings as CaptureSettings,
};

use std::path::PathBuf;

pub const TRUSTED_CAPTURE_PARSER_MANIFEST_SHA256: &str =
    "c90dd12c907a20419ceae7029a6bae58f38c1f53d9f4038f8af77c8518030d9b";

#[derive(Debug, Clone)]
pub struct CaptureParser {
    #[cfg(feature = "onnx")]
    kalandar: kalandar::CaptureParser,
}

impl CaptureParser {
    #[cfg(feature = "onnx")]
    pub fn new(resource_root: impl Into<PathBuf>) -> Result<Self, CaptureParserError> {
        kalandar::CaptureParser::with_manifest_sha256(
            resource_root,
            TRUSTED_CAPTURE_PARSER_MANIFEST_SHA256,
        )
        .map(|kalandar| Self { kalandar })
    }

    #[cfg(not(feature = "onnx"))]
    pub fn new(resource_root: impl Into<PathBuf>) -> Result<Self, CaptureParserError> {
        drop(resource_root.into());
        Ok(Self {})
    }

    pub fn preview_capture(&self, request: CapturePreviewRequest) -> CapturePreviewResult {
        if !capture_timezone_is_known(&request.timezone) {
            return CapturePreviewResult::unsupported(
                "capture-timezone-invalid",
                "Capture preview needs a known time zone.",
            );
        }
        #[cfg(feature = "onnx")]
        return self.kalandar.preview_capture(request);
        #[cfg(not(feature = "onnx"))]
        kalandar::preview_capture_rules(request)
    }
}
