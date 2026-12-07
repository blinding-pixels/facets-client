import type {
  CaptureSubmitRequestDto,
  CaptureSubmitResponseDto,
} from "../generated/capture";

export type {
  CaptureAssigneeChoiceDto,
  CaptureAssigneeMemberDto,
  CaptureCalendarEventDraftDto,
  CaptureEditableDraftDto,
  CaptureEditableKindDto,
  CaptureEditablePreviewDraftDto,
  CaptureEventEndDto,
  CaptureEventEndRequestDto,
  CaptureEventScheduleDto,
  CaptureIntentCandidateDto,
  CapturePreviewRequestDto,
  CapturePreviewResultDto,
  CapturePreviewWarningDto,
  CaptureResolveWarningDto,
  CapturePreviewWarningSeverityDto,
  CaptureRecurrenceDto,
  CaptureRecurrenceExceptionDto,
  CaptureRecurrenceWeekdayDto,
  CaptureReminderDraftDto,
  CaptureReminderFrequencyDto,
  CaptureReminderRecurrenceDto,
  CaptureResolvableDraftDto,
  CaptureResolveRequestDto,
  CaptureResolveResponseDto,
  CaptureResolveStatusDto,
  CaptureSubmitRequestDto,
  CaptureSubmitResponseDto,
  CaptureSubmitStatusDto,
  CaptureSurfaceScopeDto,
  CaptureTaskDraftDto,
  CaptureTaskDueDto,
  CaptureTaskPriorityDto,
  CaptureThoughtDraftDto,
  RecordCaptureSpaceRequestDto,
  ResolvedCaptureDraftDto,
  ResolvedCaptureDto,
} from "../generated/capture";

export const FACETS_CAPTURE_COMMANDS = {
  preview: "facets_preview_capture",
  warmParser: "facets_warm_capture_parser",
  eventEndAfterStartMoves: "facets_event_end_after_start_moves",
  resolve: "facets_resolve_capture",
  recordSpace: "facets_record_capture_space",
  submit: "facets_submit_capture",
  applyViaShell: "facets_capture_apply_via_shell",
  applyViaShellResult: "facets_capture_apply_via_shell_result",
} as const;

export const FACETS_CAPTURE_EVENTS = {
  applyRequest: "facets://capture-apply-request",
} as const;

export interface CaptureApplyRequestEventDto {
  requestId: string;
  captureApplyCapability: string;
  request: CaptureSubmitRequestDto;
}

export interface CaptureApplyResultRequestDto {
  requestId: string;
  response: CaptureSubmitResponseDto;
}
