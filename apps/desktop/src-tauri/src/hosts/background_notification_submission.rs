pub(crate) type SubmissionConfirmation = Box<dyn FnOnce() -> Result<(), &'static str> + Send>;

#[cfg(target_os = "macos")]
mod native {
    use super::SubmissionConfirmation;
    use block2::RcBlock;
    use facets_runtime::{
        RuntimeDiagnosticErrorClass as Class, RuntimeDiagnosticStage, RuntimeDiagnosticsRecorder,
    };
    use objc2_foundation::{NSArray, NSError, NSString};
    use objc2_user_notifications::{
        UNErrorCode, UNErrorDomain, UNNotificationRequest, UNUserNotificationCenter,
    };
    use std::sync::mpsc;
    use std::sync::Arc;
    use std::time::Duration as StdDuration;

    pub(crate) fn submit_notification(
        _handoff: &facets_runtime::NativeHostHandoffLease<'_>,
        center: &UNUserNotificationCenter,
        request: &UNNotificationRequest,
        diagnostics: Arc<RuntimeDiagnosticsRecorder>,
    ) -> SubmissionConfirmation {
        let (schedule_tx, schedule_rx) = mpsc::channel();
        let callback_diagnostics = Arc::clone(&diagnostics);
        let completion = RcBlock::new(move |error: *mut NSError| {
            let result = if error.is_null() {
                Ok(())
            } else {
                let cause = notification_provider_causes(unsafe { &*error }).1;
                record_submission_failure(&callback_diagnostics, cause);
                Err(cause.as_str())
            };
            if schedule_tx.send(result).is_err() {
                record_submission_failure(
                    &callback_diagnostics,
                    Class::NOTIFICATION_SUBMIT_RESULT_CHANNEL_CLOSED,
                );
            }
        });
        center.addNotificationRequest_withCompletionHandler(request, Some(&completion));
        Box::new(
            move || match schedule_rx.recv_timeout(StdDuration::from_secs(5)) {
                Ok(result) => result,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let cause = Class::NOTIFICATION_SUBMIT_CONFIRMATION_TIMEOUT;
                    record_submission_failure(&diagnostics, cause);
                    Err(cause.as_str())
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    let cause = Class::NOTIFICATION_SUBMIT_CONFIRMATION_DISCONNECTED;
                    record_submission_failure(&diagnostics, cause);
                    Err(cause.as_str())
                }
            },
        )
    }

    fn record_submission_failure(diagnostics: &RuntimeDiagnosticsRecorder, cause: Class) {
        diagnostics.record_runtime_local_failure(
            "native-notification-submit",
            RuntimeDiagnosticStage::NATIVE_NOTIFICATION_SUBMIT,
            cause,
            false,
        );
    }

    pub(crate) fn record_authorization_failure(
        diagnostics: &RuntimeDiagnosticsRecorder,
        cause: Class,
    ) {
        diagnostics.record_runtime_local_failure(
            "native-notification-authorize",
            RuntimeDiagnosticStage::NATIVE_NOTIFICATION_AUTHORIZE,
            cause,
            false,
        );
    }

    pub(crate) fn notification_provider_causes(error: &NSError) -> (Class, Class) {
        if !unsafe { UNErrorDomain }.is_some_and(|domain| error.domain().isEqualToString(domain)) {
            return (
                Class::NOTIFICATION_AUTHORIZE_DOMAIN_UNKNOWN,
                Class::NOTIFICATION_SUBMIT_DOMAIN_UNKNOWN,
            );
        }
        [
            (
                UNErrorCode::NotificationsNotAllowed,
                (
                    Class::NOTIFICATION_AUTHORIZE_NOT_ALLOWED,
                    Class::NOTIFICATION_SUBMIT_NOT_ALLOWED,
                ),
            ),
            (
                UNErrorCode::AttachmentInvalidURL,
                (
                    Class::NOTIFICATION_AUTHORIZE_ATTACHMENT_INVALID_URL,
                    Class::NOTIFICATION_SUBMIT_ATTACHMENT_INVALID_URL,
                ),
            ),
            (
                UNErrorCode::AttachmentUnrecognizedType,
                (
                    Class::NOTIFICATION_AUTHORIZE_ATTACHMENT_UNRECOGNIZED_TYPE,
                    Class::NOTIFICATION_SUBMIT_ATTACHMENT_UNRECOGNIZED_TYPE,
                ),
            ),
            (
                UNErrorCode::AttachmentInvalidFileSize,
                (
                    Class::NOTIFICATION_AUTHORIZE_ATTACHMENT_INVALID_FILE_SIZE,
                    Class::NOTIFICATION_SUBMIT_ATTACHMENT_INVALID_FILE_SIZE,
                ),
            ),
            (
                UNErrorCode::AttachmentNotInDataStore,
                (
                    Class::NOTIFICATION_AUTHORIZE_ATTACHMENT_NOT_IN_DATA_STORE,
                    Class::NOTIFICATION_SUBMIT_ATTACHMENT_NOT_IN_DATA_STORE,
                ),
            ),
            (
                UNErrorCode::AttachmentMoveIntoDataStoreFailed,
                (
                    Class::NOTIFICATION_AUTHORIZE_ATTACHMENT_MOVE_FAILED,
                    Class::NOTIFICATION_SUBMIT_ATTACHMENT_MOVE_FAILED,
                ),
            ),
            (
                UNErrorCode::AttachmentCorrupt,
                (
                    Class::NOTIFICATION_AUTHORIZE_ATTACHMENT_CORRUPT,
                    Class::NOTIFICATION_SUBMIT_ATTACHMENT_CORRUPT,
                ),
            ),
            (
                UNErrorCode::NotificationInvalidNoDate,
                (
                    Class::NOTIFICATION_AUTHORIZE_NO_DATE,
                    Class::NOTIFICATION_SUBMIT_NO_DATE,
                ),
            ),
            (
                UNErrorCode::NotificationInvalidNoContent,
                (
                    Class::NOTIFICATION_AUTHORIZE_NO_CONTENT,
                    Class::NOTIFICATION_SUBMIT_NO_CONTENT,
                ),
            ),
            (
                UNErrorCode::ContentProvidingObjectNotAllowed,
                (
                    Class::NOTIFICATION_AUTHORIZE_CONTENT_PROVIDER_OBJECT_NOT_ALLOWED,
                    Class::NOTIFICATION_SUBMIT_CONTENT_PROVIDER_OBJECT_NOT_ALLOWED,
                ),
            ),
            (
                UNErrorCode::ContentProvidingInvalid,
                (
                    Class::NOTIFICATION_AUTHORIZE_CONTENT_PROVIDER_INVALID,
                    Class::NOTIFICATION_SUBMIT_CONTENT_PROVIDER_INVALID,
                ),
            ),
            (
                UNErrorCode::BadgeInputInvalid,
                (
                    Class::NOTIFICATION_AUTHORIZE_BADGE_INVALID,
                    Class::NOTIFICATION_SUBMIT_BADGE_INVALID,
                ),
            ),
        ]
        .into_iter()
        .find_map(|(code, causes)| (error.code() == code.0).then_some(causes))
        .unwrap_or((
            Class::NOTIFICATION_AUTHORIZE_CODE_UNKNOWN,
            Class::NOTIFICATION_SUBMIT_CODE_UNKNOWN,
        ))
    }

    pub(crate) fn clear_notification(center: &UNUserNotificationCenter, notification_id: &str) {
        let identifiers = NSArray::from_slice(&[&*NSString::from_str(notification_id)]);
        center.removePendingNotificationRequestsWithIdentifiers(&identifiers);
        center.removeDeliveredNotificationsWithIdentifiers(&identifiers);
    }
}

#[cfg(target_os = "macos")]
pub(crate) use native::{
    clear_notification, notification_provider_causes, record_authorization_failure,
    submit_notification,
};
