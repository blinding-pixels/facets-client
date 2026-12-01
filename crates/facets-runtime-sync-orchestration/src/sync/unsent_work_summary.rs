pub use facets_runtime_foundation::runtime_foundation::sync_unsent_work_summary_vocabulary::RuntimeUnsentWorkCounts;
use facets_store::FileUploadJobState;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeUnsentWork {
    pub changes: u64,
    pub invite_recipient_emails: Vec<Option<String>>,
    pub invites_awaiting_recipient_emails: Vec<String>,
    pub membership_steps: u64,
    pub uploads: Vec<RuntimeUnsentUpload>,
    pub space_sends: Vec<crate::RuntimeJoinBundleSendActivity>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeUnsentUpload {
    pub display_name: String,
    pub percent: Option<u8>,
}

impl RuntimeUnsentWork {
    pub fn counts(&self) -> RuntimeUnsentWorkCounts {
        RuntimeUnsentWorkCounts {
            changes: self.changes,
            invites: self.invite_recipient_emails.len() as u64,
            membership_steps: self.membership_steps,
            uploads: (self.uploads.len() + self.space_sends.len()) as u64,
        }
    }
}

impl<H: crate::sync::CourierServiceRuntimeHost> crate::sync::RuntimeCourierService<'_, H> {
    pub fn next_due_work_unix_ms(
        &self,
        now_unix_ms: u64,
        after_unix_ms: Option<u64>,
    ) -> Option<u64> {
        if !self.store.is_unlocked() {
            return None;
        }
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return None;
        };
        let next = match after_unix_ms {
            Some(after_unix_ms) => {
                store.next_sync_work_attention_after_unix_ms(now_unix_ms, after_unix_ms)
            }
            None => store.next_sync_work_attention_unix_ms(now_unix_ms),
        };
        match next {
            Ok(next) => next,
            Err(error) => {
                self.diagnostics.record_store_error_causes(
                    crate::RuntimeDiagnosticStage::CANONICAL_DURABLE_WORK,
                    &error,
                );
                None
            }
        }
    }

    pub fn unsent_work(&self) -> Result<RuntimeUnsentWork, crate::RuntimeDiagnosticErrorClass> {
        if !self.store.is_unlocked() {
            return Ok(RuntimeUnsentWork::default());
        }
        let summary = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?
            .summarize_unsent_sync_work()
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_UNSENT_WORK_SUMMARY, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false); crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE })?;
        let mut uploads = Vec::new();
        for job in self
            .host
            .list_file_upload_jobs()
            .map_err(|error| error.diagnostic_class())?
        {
            if matches!(
                job.state,
                FileUploadJobState::Completed | FileUploadJobState::FailedClosed
            ) {
                continue;
            }
            let display_name = self
                .host
                .load_file_manifest_row(&job.file_id)
                .map_err(|error| error.diagnostic_class())?
                .map(|manifest| manifest.display_name)
                .unwrap_or_default();
            uploads.push(RuntimeUnsentUpload {
                display_name,
                percent: self.host.file_upload_progress_percent(&job),
            });
        }
        Ok(RuntimeUnsentWork {
            changes: summary.changes,
            invite_recipient_emails: summary
                .invite_recipient_claim_handles
                .into_iter()
                .map(|handle| {
                    handle.and_then(|handle| handle.strip_prefix("email:").map(str::to_string))
                })
                .collect(),
            invites_awaiting_recipient_emails: summary
                .invites_awaiting_recipient_claim_handles
                .into_iter()
                .filter_map(|handle| handle.strip_prefix("email:").map(str::to_string))
                .collect(),
            membership_steps: summary.membership_steps,
            uploads,
            space_sends: self.host.join_bundle_send_activity().map_err(|error| {
                self.diagnostics.record_store_error_causes(
                    crate::RuntimeDiagnosticStage::JOIN_BUNDLE_SEND,
                    &error,
                );
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?,
        })
    }

    pub fn has_unsent_retryable_work(&self) -> bool {
        self.unsent_work()
            .map_or(true, |work| !work.counts().is_empty())
    }

    pub fn record_unsent_retryable_work(&self) {
        if let Ok(work) = self.unsent_work() {
            self.sync.record_product_service_unsent_work(work.counts());
        }
    }
}
