use std::time::Duration;

use super::{SpaceSyncStep, SyncProgressCoordinator, SyncProgressTransportProvider};

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    pub(super) async fn publish_account_sealed_record<P: SyncProgressTransportProvider>(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        now_unix_ms: u64,
        provider: &P,
        remaining: Duration,
    ) -> Option<SpaceSyncStep> {
        let step_key = kind.slug();
        let retry = self
            .runtime
            .with_lane_exchange_attempts(|store| {
                store
                    .load_sync_step_retry(facets_store::SyncStepKind::AccountSealedRecord, step_key)
            })
            .flatten();
        let waiting = retry.is_some()
            && self
                .runtime
                .with_lane_exchange_attempts(|store| {
                    store.sync_step_retry_waiting(
                        facets_store::SyncStepKind::AccountSealedRecord,
                        step_key,
                        now_unix_ms,
                    )
                })
                .unwrap_or(true);
        if waiting || (retry.is_none() && !publishes_every_pass(kind)) {
            return None;
        }
        let provided = match provider.product_transport() {
            Ok(provided) => provided,
            Err(handoff) => return Some(SpaceSyncStep::Handoff(handoff)),
        };
        let mut transport = provided.transport;
        let publication = match provided.cloud_session_fence {
            Some(fence) => {
                let mut fenced = crate::CloudSessionFencedTransport::new(
                    self.runtime.cloud_session_authority,
                    fence,
                    transport,
                );
                facets_clock_entropy::timeout(
                    remaining,
                    self.runtime.host.publish_account_sealed_record_async(
                        kind,
                        &mut fenced,
                        now_unix_ms,
                    ),
                )
                .await
            }
            None => {
                facets_clock_entropy::timeout(
                    remaining,
                    self.runtime.host.publish_account_sealed_record_async(
                        kind,
                        &mut transport,
                        now_unix_ms,
                    ),
                )
                .await
            }
        };
        let attempts = retry.map_or(0, |retry| retry.attempt_count);
        match publication {
            Ok(Ok(crate::AccountRecordPublished::Settled)) => {
                let marked_again = retry.is_some_and(|retry| {
                    self.runtime.with_lane_exchange_attempts(|store| {
                        store.settle_published_account_record(step_key, retry.owed_mark)
                    }) == Some(false)
                });
                marked_again.then_some(SpaceSyncStep::Progressed { follow_up: true })
            }
            Ok(Ok(crate::AccountRecordPublished::RelayMoved)) => {
                self.runtime.with_lane_exchange_attempts(|store| {
                    store.save_sync_step_retry(
                        facets_store::SyncStepKind::AccountSealedRecord,
                        step_key,
                        attempts,
                        None,
                    )
                });
                Some(SpaceSyncStep::Progressed { follow_up: true })
            }
            Ok(Ok(crate::AccountRecordPublished::WaitingToHandOver)) => {
                self.save_account_sealed_record_retry(step_key, attempts, now_unix_ms);
                Some(SpaceSyncStep::Settled)
            }
            Ok(Err(error)) => {
                self.record_account_sealed_record_failure(kind, &error);
                self.save_account_sealed_record_retry(step_key, attempts, now_unix_ms);
                Some(SpaceSyncStep::Settled)
            }
            Err(elapsed) => {
                self.record_account_sealed_record_timeout(kind, elapsed);
                self.save_account_sealed_record_retry(step_key, attempts, now_unix_ms);
                Some(SpaceSyncStep::Settled)
            }
        }
    }

    fn save_account_sealed_record_retry(&self, step_key: &str, attempts: u64, now_unix_ms: u64) {
        let next_attempt_unix_ms = facets_sync::settle_attempt(
            facets_sync::AttemptReport::RelayUnreachable,
            attempts,
            now_unix_ms,
        )
        .and_then(|settlement| settlement.next_attempt_unix_ms);
        self.runtime.with_lane_exchange_attempts(|store| {
            store.save_sync_step_retry(
                facets_store::SyncStepKind::AccountSealedRecord,
                step_key,
                attempts.saturating_add(1),
                next_attempt_unix_ms,
            )
        });
    }

    fn record_account_sealed_record_timeout(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        _: facets_clock_entropy::Elapsed,
    ) {
        super::record_sync_progress_fixed_cause(
            &self.runtime,
            crate::account_sealed_record_publication_stage(kind),
            crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
            true,
        );
    }

    fn record_account_sealed_record_failure(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        error: &crate::AccountSealedRecordPublicationError,
    ) {
        let stage = crate::account_sealed_record_publication_stage(kind);
        let diagnostic = match error {
            crate::AccountSealedRecordPublicationError::Store(error) => {
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "product-sync",
                    stage,
                    error.diagnostic_class(),
                    error.diagnostic_retryable(),
                )
            }
            crate::AccountSealedRecordPublicationError::Relay(error) => {
                crate::diagnostics::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                    "product-sync",
                    stage,
                    error,
                )
            }
            crate::AccountSealedRecordPublicationError::ContentsUnreadable
            | crate::AccountSealedRecordPublicationError::LocalRootUnavailable => {
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "product-sync",
                    stage,
                    crate::RuntimeDiagnosticErrorClass::RELAY_ERROR_RESPONSE_INVALID,
                    true,
                )
            }
        };
        crate::runtime_capabilities::RuntimeSyncProgressReportingAccess::record_runtime_operation_error(
            &self.runtime,
            diagnostic,
        );
    }
}

fn publishes_every_pass(kind: facets_crypto::AccountSealedRecordKind) -> bool {
    matches!(
        kind,
        facets_crypto::AccountSealedRecordKind::SpaceDirectory
            | facets_crypto::AccountSealedRecordKind::QuickThoughts
            | facets_crypto::AccountSealedRecordKind::Notices
    )
}
