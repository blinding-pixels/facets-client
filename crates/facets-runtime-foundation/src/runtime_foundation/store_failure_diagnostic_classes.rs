use facets_store::{StoreFilesystemOperation, StoreIoFailure, StoreValidationFailure};

pub(super) fn store_validation_failure_diagnostic_class(
    failure: StoreValidationFailure,
) -> crate::RuntimeDiagnosticErrorClass {
    match failure {
        StoreValidationFailure::Required(field) => crate::StoreFieldFailureSite::Required.class(field),
        StoreValidationFailure::ContainsNull(field) => crate::StoreFieldFailureSite::ContainsNull.class(field),
        StoreValidationFailure::Malformed(field) => crate::StoreFieldFailureSite::Malformed.class(field),
        StoreValidationFailure::TooLong(field) => crate::StoreFieldFailureSite::TooLong.class(field),
        StoreValidationFailure::NotificationTimestampRequired(field) => crate::StoreFieldFailureSite::NotificationTimestampRequired.class(field),
        StoreValidationFailure::NotificationTimestampForbidden(field) => crate::StoreFieldFailureSite::NotificationTimestampForbidden.class(field),
        StoreValidationFailure::AccountDeletionPending => crate::RuntimeDiagnosticErrorClass::ACCOUNT_DELETION_PENDING,
        StoreValidationFailure::ActiveMembershipForgetDenied => crate::RuntimeDiagnosticErrorClass::ACTIVE_MEMBERSHIP_FORGET_DENIED,
        StoreValidationFailure::SpaceCleanupInProgress => crate::RuntimeDiagnosticErrorClass::SPACE_CLEANUP_IN_PROGRESS,
        StoreValidationFailure::AccountSettingUnknown => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_ACCOUNT_SETTING_UNKNOWN,
        StoreValidationFailure::AccountSettingValueValidate => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_ACCOUNT_SETTING_VALUE_VALIDATE,
        StoreValidationFailure::BackgroundReminderIntentSpaceMismatch => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_BACKGROUND_REMINDER_INTENT_SPACE_MISMATCH,
        StoreValidationFailure::CancelledAtIsRequiredForThisNotificationState => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CANCELLED_AT_IS_REQUIRED_FOR_THIS_NOTIFICATION_STATE,
        StoreValidationFailure::CaptureDefaultSpaceUnknown => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CAPTURE_DEFAULT_SPACE_UNKNOWN,
        StoreValidationFailure::CaptureKindRequiresSpaceTarget => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CAPTURE_KIND_REQUIRES_SPACE_TARGET,
        StoreValidationFailure::CaptureNowInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CAPTURE_NOW_INVALID,
        StoreValidationFailure::CapturePriorityInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CAPTURE_PRIORITY_INVALID,
        StoreValidationFailure::CaptureScheduleTextNotUnderstood => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CAPTURE_SCHEDULE_TEXT_NOT_UNDERSTOOD,
        StoreValidationFailure::CaptureTextRequired => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CAPTURE_TEXT_REQUIRED,
        StoreValidationFailure::CaptureTimestampInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CAPTURE_TIMESTAMP_INVALID,
        StoreValidationFailure::CaptureTimestampRequired => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CAPTURE_TIMESTAMP_REQUIRED,
        StoreValidationFailure::ChildReorderMustIncludeEveryRecord => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CHILD_REORDER_MUST_INCLUDE_EVERY_RECORD,
        StoreValidationFailure::CreateProjectReplayPayloadMissing => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CREATE_PROJECT_REPLAY_PAYLOAD_MISSING,
        StoreValidationFailure::CreateSpaceReplayPayloadMissing => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_CREATE_SPACE_REPLAY_PAYLOAD_MISSING,
        StoreValidationFailure::DeliveredAtMustBeEmptyForThisNotificationState => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_DELIVERED_AT_MUST_BE_EMPTY_FOR_THIS_NOTIFICATION_STATE,
        StoreValidationFailure::DeniedSpaceInviteIntentConflict => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_DENIED_SPACE_INVITE_INTENT_CONFLICT,
        StoreValidationFailure::DocumentSearchBindingInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_DOCUMENT_SEARCH_BINDING_INVALID,
        StoreValidationFailure::DuplicateChildIdInReorder => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_DUPLICATE_CHILD_ID_IN_REORDER,
        StoreValidationFailure::FileSearchRowFileMismatch => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_FILE_SEARCH_ROW_FILE_MISMATCH,
        StoreValidationFailure::FileSearchRowSpaceMismatch => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_FILE_SEARCH_ROW_SPACE_MISMATCH,
        StoreValidationFailure::ForeignChildInReorderSet => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_FOREIGN_CHILD_IN_REORDER_SET,
        StoreValidationFailure::HostClientMutationIdRequired => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_HOST_CLIENT_MUTATION_ID_REQUIRED,
        StoreValidationFailure::InvalidBackgroundCleanupMarkerKind => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_INVALID_BACKGROUND_CLEANUP_MARKER_KIND,
        StoreValidationFailure::InvalidBackgroundNotificationState => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_INVALID_BACKGROUND_NOTIFICATION_STATE,
        StoreValidationFailure::InvalidReminderScheduleRegistrationState => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_INVALID_REMINDER_SCHEDULE_REGISTRATION_STATE,
        StoreValidationFailure::InvalidSyncOutboxClaimOwnerId => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_INVALID_SYNC_OUTBOX_CLAIM_OWNER_ID,
        StoreValidationFailure::LocalStorePathMustIncludeAFileName => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_LOCAL_STORE_PATH_MUST_INCLUDE_A_FILE_NAME,
        StoreValidationFailure::MembershipReconciliationJobIdIsRequired => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_MEMBERSHIP_RECONCILIATION_JOB_ID_IS_REQUIRED,
        StoreValidationFailure::MutationScopeMismatch => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_MUTATION_SCOPE_MISMATCH,
        StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid { .. } => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_OPAQUE_UPDATE_BASELINE_PREFIX_INVALID,
        StoreValidationFailure::OpaqueUpdateBaselineSequenceInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_OPAQUE_UPDATE_BASELINE_SEQUENCE_INVALID,
        StoreValidationFailure::OpaqueUpdateBaselineSequenceMissing => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_OPAQUE_UPDATE_BASELINE_SEQUENCE_MISSING,
        StoreValidationFailure::OpaqueUpdateBaselineShapeInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_OPAQUE_UPDATE_BASELINE_SHAPE_INVALID,
        StoreValidationFailure::OperationalScheduleDateParse => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_OPERATIONAL_SCHEDULE_DATE_PARSE,
        StoreValidationFailure::OperationalSearchRowsAreOwnedByTheSpaceOperationalReindex => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_OPERATIONAL_SEARCH_ROWS_ARE_OWNED_BY_THE_SPACE_OPERATIONAL_REINDEX,
        StoreValidationFailure::PendingSpaceInviteIntentConflict => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_PENDING_SPACE_INVITE_INTENT_CONFLICT,
        StoreValidationFailure::PreAdmittedSpaceInviteIntentConflict => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_PRE_ADMITTED_SPACE_INVITE_INTENT_CONFLICT,
        StoreValidationFailure::ReminderDeliveryTimestampInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_DELIVERY_TIMESTAMP_INVALID,
        StoreValidationFailure::ReminderExceptionDateParse => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_EXCEPTION_DATE_PARSE,
        StoreValidationFailure::ReminderExceptionTimezoneInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_EXCEPTION_TIMEZONE_INVALID,
        StoreValidationFailure::ReminderExpansionLimit => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_EXPANSION_LIMIT,
        StoreValidationFailure::ReminderRuleParse => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_RULE_PARSE,
        StoreValidationFailure::ReminderRuleValidate => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_RULE_VALIDATE,
        StoreValidationFailure::ReminderTimestampParse => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_TIMESTAMP_PARSE,
        StoreValidationFailure::ReminderTimezoneParse => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_TIMEZONE_PARSE,
        StoreValidationFailure::ReminderUntilDateParse => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_UNTIL_DATE_PARSE,
        StoreValidationFailure::ReminderUntilTimeInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_UNTIL_TIME_INVALID,
        StoreValidationFailure::ReminderUntilTimezoneInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_REMINDER_UNTIL_TIMEZONE_INVALID,
        StoreValidationFailure::RoutePathIsRequired => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_ROUTE_PATH_IS_REQUIRED,
        StoreValidationFailure::SearchMetadataRowSpaceMismatch => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SEARCH_METADATA_ROW_SPACE_MISMATCH,
        StoreValidationFailure::SearchMetadataRowTitleOrBodyIsRequired => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SEARCH_METADATA_ROW_TITLE_OR_BODY_IS_REQUIRED,
        StoreValidationFailure::SearchQueryContextRouteKindIsInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SEARCH_QUERY_CONTEXT_ROUTE_KIND_IS_INVALID,
        StoreValidationFailure::SearchQueryLimitIsRequired => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SEARCH_QUERY_LIMIT_IS_REQUIRED,
        StoreValidationFailure::ShellNotificationAccountRequired => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SHELL_NOTIFICATION_ACCOUNT_REQUIRED,
        StoreValidationFailure::ShellNotificationNotFound => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SHELL_NOTIFICATION_NOT_FOUND,
        StoreValidationFailure::ShellQuickThoughtNotFound => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SHELL_QUICK_THOUGHT_NOT_FOUND,
        StoreValidationFailure::SpaceInviteClientMutationIdIsExpired => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SPACE_INVITE_CLIENT_MUTATION_ID_IS_EXPIRED,
        StoreValidationFailure::SpaceInviteClientMutationIdIsInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SPACE_INVITE_CLIENT_MUTATION_ID_IS_INVALID,
        StoreValidationFailure::SpaceInviteClientMutationIdIsNoLongerPending => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SPACE_INVITE_CLIENT_MUTATION_ID_IS_NO_LONGER_PENDING,
        StoreValidationFailure::SpaceInviteEmailIsInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SPACE_INVITE_EMAIL_IS_INVALID,
        StoreValidationFailure::SpaceMembershipClientMutationIdIsInvalid => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SPACE_MEMBERSHIP_CLIENT_MUTATION_ID_IS_INVALID,
        StoreValidationFailure::SpaceOperationalSearchRowsMustBeATaskEventOrReminder => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_SPACE_OPERATIONAL_SEARCH_ROWS_MUST_BE_A_TASK_EVENT_OR_REMINDER,
        StoreValidationFailure::ThoughtIdAlreadyExists => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_THOUGHT_ID_ALREADY_EXISTS,
        StoreValidationFailure::UnknownChildIdInReorder => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_UNKNOWN_CHILD_ID_IN_REORDER,
        StoreValidationFailure::UnknownSyncOutboxStatus => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_UNKNOWN_SYNC_OUTBOX_STATUS,
        StoreValidationFailure::UnknownSyncOutboxWaitCause => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_UNKNOWN_SYNC_OUTBOX_WAIT_CAUSE,
    }
}

pub(super) fn store_filesystem_failure_diagnostic_class(
    operation: StoreFilesystemOperation,
    failure: StoreIoFailure,
) -> crate::RuntimeDiagnosticErrorClass {
    let site = match operation {
        StoreFilesystemOperation::AcquireStoreLock => {
            crate::IoFailureSite::StoreFilesystemAcquireStoreLock
        }
        StoreFilesystemOperation::CanonicalizeStore => {
            crate::IoFailureSite::StoreFilesystemCanonicalizeStore
        }
        StoreFilesystemOperation::CanonicalizeStoreParent => {
            crate::IoFailureSite::StoreFilesystemCanonicalizeStoreParent
        }
        StoreFilesystemOperation::CreateMainStore => {
            crate::IoFailureSite::StoreFilesystemCreateMainStore
        }
        StoreFilesystemOperation::CreateStoreParent => {
            crate::IoFailureSite::StoreFilesystemCreateStoreParent
        }
        StoreFilesystemOperation::CreateVaultBootstrapStore => {
            crate::IoFailureSite::StoreFilesystemCreateVaultBootstrapStore
        }
        StoreFilesystemOperation::OpenStoreLock => {
            crate::IoFailureSite::StoreFilesystemOpenStoreLock
        }
        StoreFilesystemOperation::RemoveDatabaseFile => {
            crate::IoFailureSite::StoreFilesystemRemoveDatabaseFile
        }
    };
    site.class(failure)
}
