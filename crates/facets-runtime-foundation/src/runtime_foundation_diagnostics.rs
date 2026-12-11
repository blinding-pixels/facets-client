use crate::RuntimeStoreAccessError;
macro_rules! failure_sites {
    ($site_ty:ident, $cause_ty:ty, $causes:tt, { $($site:ident => $prefix:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum $site_ty {
            $($site),+
        }

        impl $site_ty {
            const ALL: &'static [Self] = &[$(Self::$site),+];
            const CAUSES: &'static [$cause_ty] = failure_sites!(@causes $causes);

            pub const fn code(self, cause: $cause_ty) -> &'static str {
                match self {
                    $(Self::$site => failure_sites!(@code cause, $prefix, $causes)),+
                }
            }

            pub fn has_code(code: &str) -> bool {
                Self::ALL
                    .iter()
                    .any(|site| Self::CAUSES.iter().any(|cause| site.code(*cause) == code))
            }
        }
    };
    (@causes { $($cause:path => $suffix:literal),+ $(,)? }) => {
        &[$($cause),+]
    };
    (@code $cause:ident, $prefix:literal, { $($variant:path => $suffix:literal),+ $(,)? }) => {
        match $cause {
            $($variant => concat!($prefix, "-", $suffix)),+
        }
    };
}

macro_rules! diagnostic_codes {
    ($module:ident, $ty:ident, $registry:ident, { $($name:ident => $value:literal),+ $(,)? }) => {
        diagnostic_codes!($module, $ty, $registry, { $($name => $value),+ }, sites {}, owned {});
    };
    ($module:ident, $ty:ident, $registry:ident, { $($name:ident => $value:literal),+ $(,)? }, sites { $($family:ident($site:ident, $cause:ty)),* $(,)? }, owned { $($owner:ident($owned:ty)),* $(,)? }) => {
        mod $module {
            #[derive(Clone, Copy, PartialEq, Eq)]
            #[allow(
                non_camel_case_types,
                reason = "diagnostic variants preserve the canonical uppercase code names"
            )]
            pub enum $ty {
                $($name,)+
                $($family(super::$site, $cause),)*
                $($owner($owned),)*
            }

            impl $ty {
                pub const fn as_str(self) -> &'static str {
                    match self {
                        $(Self::$name => $value,)+
                        $(Self::$family(site, cause) => site.code(cause),)*
                        $(Self::$owner(code) => code.as_str(),)*
                    }
                }

                pub fn is_registered(code: &str) -> bool {
                    $registry.contains(&code)
                        $(|| super::$site::has_code(code))*
                        $(|| <$owned>::ALL.iter().any(|owned| owned.as_str() == code))*
                }
            }

            impl Ord for $ty {
                fn cmp(&self, other: &Self) -> std::cmp::Ordering {
                    self.as_str().cmp(other.as_str())
                }
            }

            impl PartialOrd for $ty {
                fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
                    Some(self.cmp(other))
                }
            }

            impl serde::Serialize for $ty {
                fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                    serializer.serialize_str(self.as_str())
                }
            }

            impl std::fmt::Debug for $ty {
                fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    std::fmt::Debug::fmt(&self.as_str(), f)
                }
            }

            pub const $registry: &[&str] = &[$($value),+];
        }

        pub use $module::{$registry, $ty};
    };
}

diagnostic_codes!(stage_codes, RuntimeDiagnosticStage, RUNTIME_DIAGNOSTIC_STAGES, {
    NATIVE_NOTIFICATION_WORKER => "native-notification-worker",
    NATIVE_NOTIFICATION_INIT => "native-notification-init",
    NATIVE_NOTIFICATION_SUBMIT => "native-notification-submit",
    NATIVE_NOTIFICATION_AUTHORIZE => "native-notification-authorize",
    DESKTOP_TASK => "desktop-task",
    DESKTOP_UPDATER_SETUP => "desktop-updater-setup",
    DESKTOP_UPDATER_CHECK => "desktop-updater-check",
    DESKTOP_UPDATER_INSTALL => "desktop-updater-install",
    DISPATCH_HANDLER => "dispatch-handler",
    BRIDGE_RESPONSE_CHECK => "bridge-response-check",
    BRIDGE_AUTHORITY_CHECK => "bridge-authority-check",
    AUTHORING_CATCHUP_HEAD => "authoring-catchup-head",
    SCOPE_CLOSED_NOTICE_TIMEOUT => "scope-closed-notice-timeout",
    SPACE_DIRECTORY_PUBLICATION => "space-directory-publication",
    QUICK_THOUGHTS_PUBLICATION => "quick-thoughts-publication",
    DEVICE_LIST_PUBLICATION => "device-list-publication",
    TRUST_DECISIONS_PUBLICATION => "trust-decisions-publication",
    ACCOUNT_INVITES_PUBLICATION => "account-invites-publication",
    PROFILE_PUBLICATION => "profile-publication",
    NOTICES_PUBLICATION => "notices-publication",
    MEMBER_PROFILE_FETCH => "member-profile-fetch",
    SCOPE_CLOSED_NOTICE_READ => "scope-closed-notice-read",
    SCOPE_CLOSED_NOTICE_SUBMIT => "scope-closed-notice-submit",
    ACCOUNT_DELETION_READ => "account-deletion-read",
    ACCOUNT_DELETION_SUBMIT => "account-deletion-submit",
    ACCOUNT_DELETION_TIMEOUT => "account-deletion-timeout",
    DOCUMENT_EDITOR_SELECTION_FAULT => "document-editor-selection-fault",
    ADMISSION_REJECTION_DEVICE => "admission-rejection-device",
    ADMISSION_REJECTION_ENVELOPE => "admission-rejection-envelope",
    ADMISSION_REJECTION_SIGN => "admission-rejection-sign",
    ADMISSION_REJECTION_STORE => "admission-rejection-store",
    ADMISSION_REJECTION_VERIFY => "admission-rejection-verify",
    ACCOUNT_AUTH => "account-auth",
    ACCOUNT_AUTHORITY => "account-authority",
    ACCOUNT_BOOTSTRAP_RECORD => "account-bootstrap-record",
    UNLOCK_KEY_BINDING_MANIFEST_LOAD => "unlock-key-binding-manifest-load",
    ONBOARDING_PROFILE_MANIFEST_LOAD => "onboarding-profile-manifest-load",
    RECOVERY_WRAP_MANIFEST_LOAD => "recovery-wrap-manifest-load",
    RECOVERY_WRAP_STAGE => "recovery-wrap-stage",
    BACKGROUND_WRAP => "background-wrap",
    RECOVERY_WRAP_ACCOUNT_SAVE => "recovery-wrap-account-save",
    RECOVERY_WRAP_APPLIED => "recovery-wrap-applied",
    RECOVERY_WRAP_COMMIT => "recovery-wrap-commit",
    VAULT_UNLOCK_ROUTING => "vault-unlock-routing",
    ACCOUNT_PACKAGE_LIST => "account-package-list",
    DISCOVERY_ATTEMPTED_AT => "discovery-attempted-at",
    ACKNOWLEDGEMENT_DECODE => "acknowledgement-decode",
    ACKNOWLEDGEMENT_REQUEST => "acknowledgement-request",
    ACKNOWLEDGEMENT_RESPONSE => "acknowledgement-response",
    APP_RUNTIME_HOME_READ => "app-runtime-home-read",
    APP_RUNTIME_PROFILE_READ => "app-runtime-profile-read",
    APP_RUNTIME_SPACES_READ => "app-runtime-spaces-read",
    ARTIFACT_READ => "artifact-read",
    ATOMIC_INTENT_COMMIT => "atomic-intent-commit",
    ATTENTION_MEMBERSHIP_GRANT => "attention-membership-grant",
    ATTENTION_MEMBERSHIP_INVENTORY => "attention-membership-inventory",
    AUTHENTICATED_CREDENTIAL_INVALID => "authenticated-credential-invalid",
    AUTHENTICATED_EPOCH_COORDINATE => "authenticated-epoch-coordinate",
    AUTHENTICATED_SENDER_MISSING => "authenticated-sender-missing",
    LOGICAL_STREAM_AUTHORITY => "logical-stream-authority",
    AUTHORITY_CONTROL_PENDING => "authority-control-pending",
    AUTHORITY_CONTROL_REPLAY => "authority-control-replay",
    AUTHORITY_READ => "authority-read",
    AUTHORITY_TRANSITION => "authority-transition",
    AUTHORITY_REPLAY => "authority-replay",
    BUNDLE_VALIDATE => "bundle-validate",
    BRIDGE_INPUT_READY => "bridge-input-ready",
    CALLBACK_CLAIM => "callback-claim",
    CANDIDATE_AUTHORSHIP => "candidate-authorship",
    CANDIDATE_DISCARD => "candidate-discard",
    CANDIDATE_PROMOTION => "candidate-promotion",
    CANDIDATE_STAGING => "candidate-staging",
    CANONICAL_ADMISSION_WORK => "canonical-admission-work",
    CANONICAL_DURABLE_WORK => "canonical-durable-work",
    CANONICAL_MEMBERSHIP_OBSERVATION => "canonical-membership-observation",
    CANONICAL_OBSERVATION => "canonical-observation",
    CANONICAL_SPACE_AUTHORITY_ROUTE => "canonical-space-authority-route",
    CANONICAL_SPACE_GRANT => "canonical-space-grant",
    CATCHUP_OPENMLS_REPLAY_CONTEXT => "catchup-openmls-replay-context",
    CATCHUP_PERSISTED_GRANT_AUTHORITY => "catchup-persisted-grant-authority",
    CATCHUP_PERSISTED_SPACE_CAPABILITY => "catchup-persisted-space-capability",
    CATCHUP_SYNC_GATES => "catchup-sync-gates",
    CHALLENGE_STAGE => "challenge-stage",
    CLAIM_HANDLE_PACKAGE_LIST => "claim-handle-package-list",
    CLAIM_LIFECYCLE => "claim-lifecycle",
    CLAIM_PACKAGE_FETCH => "claim-package-fetch",
    CLAIM_PACKAGE_ISSUANCE => "claim-package-issuance",
    CLAIMANT_ASSERTION => "claimant-assertion",
    CLAIMED_INVITE_JOIN_ATTENTION => "claimed-invite-join-attention",
    CLOUD_SESSION_AUTHORITY => "cloud-session-authority",
    COMPLETION_AUTHORITY => "completion-authority",
    COMPLETION_DECODE => "completion-decode",
    COMPLETION_REQUEST => "completion-request",
    COMPLETION_RESPONSE => "completion-response",
    CONTENT_NOT_APPLICATION => "content-not-application",
    CONFLICT_NOTIFICATION => "conflict-notification",
    CREDENTIAL_LEAF_KEY_MISMATCH => "credential-leaf-key-mismatch",
    CREDENTIAL_TYPE_INVALID => "credential-type-invalid",
    DECRYPT_AUTHENTICATION => "decrypt-authentication",
    DECRYPT_GENERATION_TOO_DISTANT_FUTURE => "decrypt-generation-too-distant-future",
    DECRYPT_GENERATION_TOO_DISTANT_PAST => "decrypt-generation-too-distant-past",
    DECRYPT_GENERATION_UNAVAILABLE => "decrypt-generation-unavailable",
    DECRYPT_MALFORMED_CONTENT => "decrypt-malformed-content",
    DECRYPT_OWN_MESSAGE => "decrypt-own-message",
    DECRYPT_PAST_EPOCH_UNAVAILABLE => "decrypt-past-epoch-unavailable",
    DECRYPT_SECRET_TREE => "decrypt-secret-tree",
    DECRYPT_WIRE_FORMAT => "decrypt-wire-format",
    DELIVERED_INVITE_DISCOVERY => "delivered-invite-discovery",
    DELIVERED_MATERIAL => "delivered-material",
    DELIVERED_PACKAGE => "delivered-package",
    DEVICE_AUTHORITY => "device-authority",
    DEVICE_KEY_REFRESH => "device-key-refresh",
    DEVICE_RELINK => "device-relink",
    DISCOVERY_SNAPSHOT => "discovery-snapshot",
    DOCUMENT_ADMISSION_PHASE => "document-admission-phase",
    DOCUMENT_LANE_AUTHORSHIP => "document-lane-authorship",
    DOCUMENT_LANE_EAGER_PUBLISH => "document-lane-eager-publish",
    DOCUMENT_LANE_OUTBOX_PUBLISH => "document-lane-outbox-publish",
    DOCUMENT_LANE_REPLAY => "document-lane-replay",
    DOCUMENT_LANE_PUSHED_ROW_PAGE => "document-lane-pushed-row-page",
    DOCUMENT_LANE_SELF_PUBLISH_RECEIPT => "document-lane-self-publish-receipt",
    DOCUMENT_FRESH_REJOIN_RESET => "document-fresh-rejoin-reset",
    ENVELOPE_CONSUME => "envelope-consume",
    ENVELOPE_VERIFICATION => "envelope-verification",
    ENTITLED_REPLAY_COMPLETE => "entitled-replay-complete",
    ENTITLED_REPLAY_PENDING => "entitled-replay-pending",
    EMPTY_APPLICATION => "empty-application",
    EMPTY_MESSAGE => "empty-message",
    EXISTING_INTENT => "existing-intent",
    EXPORTER_SECRET => "exporter-secret",
    EXTERNAL_OPEN => "external-open",
    FILE_EXPORT => "file-export",
    FILE_PREVIEW_POLICY => "file-preview-policy",
    FILE_CLEANUP_DRAIN => "file-cleanup-drain",
    FILE_UPLOAD_DRAIN => "file-upload-drain",
    FILES_BASELINE_ADOPTION => "files-baseline-adoption",
    FILES_TREE_ADMISSION => "files-tree-admission",
    FILES_TREE_OPERATION_BOUND => "files-tree-operation-bound",
    FILE_TREE_OPERATION_AUTHOR_SIGNATURE => "file-tree-operation-author-signature",
    FILES_TREE_PROJECTION => "files-tree-projection",
    FILES_TREE_PUBLICATION => "files-tree-publication",
    FILES_SEARCH_RECONCILE => "files-search-reconcile",
    FILES_MUTATION_LEDGER => "files-mutation-ledger",
    PERMANENT_DELETE_PUBLICATION => "permanent-delete-publication",
    IDENTITY_PUBLICATION_INTENT => "identity-publication-intent",
    INVITE_NOTIFICATION_ENQUEUE => "invite-notification-enqueue",
    AUTHORITY_PROJECTION => "authority-projection",
    TARGET_RESOLUTION => "target-resolution",
    MLS_REVOCATION => "mls-revocation",
    MLS_ROLE_CHANGE => "mls-role-change",
    FINALIZE => "finalize",
    FRESHNESS_PROOF_READY => "freshness-proof-ready",
    GROUP_STATE => "group-state",
    GROUP_STATE_LOAD => "group-state-load",
    GROUP_STATE_PERSIST => "group-state-persist",
    HEAD_ATTESTATION_BINDING => "head-attestation-binding",
    HEAD_ATTESTATION_COORDINATE => "head-attestation-coordinate",
    HEAD_ATTESTATION_DIGEST => "head-attestation-digest",
    INTERMEDIATE_FRONTIER_APPLIED => "intermediate-frontier-applied",
    INVITE_AUTHORITY => "invite-authority",
    INVITE_ISSUANCE_ADMISSION => "invite-issuance-admission",
    INVITE_UPLOAD_SNAPSHOT => "invite-upload-snapshot",
    INVITE_UPLOAD_WORKER_JOIN => "invite-upload-worker-join",
    INVALID_COMMIT => "invalid-commit",
    INVITER_ASSERTION => "inviter-assertion",
    INVITER_ENVELOPE_SOURCE_LOAD => "inviter-envelope-source-load",
    INVITER_ENVELOPE_SOURCE_VALIDATE => "inviter-envelope-source-validate",
    KEY_PACKAGE_GENERATION => "key-package-generation",
    JOINER_AUTHENTICATED_EPOCH_COORDINATE => "joiner-authenticated-epoch-coordinate",
    JOINER_CONTROL_KIND_COORDINATE => "joiner-control-kind-coordinate",
    JOINER_PAYLOAD_DECODING => "joiner-payload-decoding",
    LIVE_SESSION_CONNECT => "live-session-connect",
    LIVE_WAKE_DRAIN => "live-wake-drain",
    LOCAL_MEMBERSHIP_EPOCH_COMMIT => "local-membership-epoch-commit",
    LOCAL_SAVE => "local-save",
    LOCAL_STORE => "local-store",
    MEMBER_REMOVAL => "member-removal",
    MEMBERSHIP_CANDIDATE_LOOKUP => "membership-candidate-lookup",
    MEMBERSHIP_RECONCILIATION_TIMEOUT => "membership-reconciliation-timeout",
    MEMBERSHIP_DECISION => "membership-decision",
    MEMBERSHIP_RELAY_CLIENT_CREATE => "membership-relay-client-create",
    MEMBERSHIP_ROSTER_SETTLEMENT => "membership-roster-settlement",
    MAIN_DISPATCH_ENTERED => "main-dispatch-entered",
    MESSAGE_DECODING => "message-decoding",
    MLS_ARTIFACT_READ => "mls-artifact-read",
    OPENMLS_LIBRARY => "openmls-library",
    OWN_LEAF_CHANGED => "own-leaf-changed",
    OUTBOX_DEFER_BATCH_CAP => "outbox-defer-batch-cap",
    OUTBOX_DEFER_EPOCH_REAUTHOR => "outbox-defer-epoch-reauthor",
    OUTBOX_DEFER_GENERATION_CHANGE => "outbox-defer-generation-change",
    OUTBOX_DEFER_LANE_WINDOW_EXHAUSTED => "outbox-defer-lane-window-exhausted",
    OUTBOX_DEFER_LIVE_GENERATION_CHANGE => "outbox-defer-live-generation-change",
    OUTBOX_PUBLISH_RELAY_CONFLICT => "outbox-publish-relay-conflict",
    OUTBOX_PUBLISH => "outbox-publish",
    PACKAGE_SUBMIT => "package-submit",
    POST_GRANT_SURFACE_RECONCILE => "post-grant-surface-reconcile",
    PROTOCOL_MESSAGE_CONVERSION => "protocol-message-conversion",
    PROVIDER_STORAGE => "provider-storage",
    PROVIDER_DOWNLOAD => "provider-download",
    PROVIDER_UPLOAD => "provider-upload",
    PROVIDER_VERIFY => "provider-verify",
    PREFLIGHT => "preflight",
    PRE_ADMITTED_ACCEPTANCE => "pre-admitted-acceptance",
    PRE_ADMITTED_INVITE_EXPIRY => "pre-admitted-invite-expiry",
    PRE_ARTIFACT_CONTEXT => "pre-artifact-context",
    PUBLISH => "publish",
    RECIPIENT_BINDING => "recipient-binding",
    RECONCILE => "reconcile",
    RELAY_CLIENT_CREATE => "relay-client-create",
    RELAY_FRONTIER_AHEAD => "relay-frontier-ahead",
    RELAY_HEALTH => "relay-health",
    RELAY_PREFLIGHT => "relay-preflight",
    RELAY_SUBMIT => "relay-submit",
    REPLAY_ACCOUNT_AUTHORITY => "replay-account-authority",
    REPLAY_AUTHORITY_CONTROL_COMMIT_HASH => "replay-authority-control-commit-hash",
    REPLAY_AUTHORITY_PUBLIC_DATA => "replay-authority-public-data",
    REPLAY_APPLICATION_AUTHORITY => "replay-application-authority",
    REPLAY_AUTHORITY_COORDINATE => "replay-authority-coordinate",
    REPLAY_AUTHORITY_LOAD => "replay-authority-load",
    REPLAY_CONTROL_COMMIT => "replay-control-commit",
    REPLAY_CONTROL_CURSOR => "replay-control-cursor",
    REPLAY_CURSOR_COMMIT => "replay-cursor-commit",
    REPLAY_DELETED_STREAM_CHECK => "replay-deleted-stream-check",
    REPLAY_FILES_TREE_COMMIT => "replay-files-tree-commit",
    REPLAY_GENERATION_CHECK => "replay-generation-check",
    REPLAY_HISTORY_GENERATION => "replay-history-generation",
    REPLAY_NATIVE_HEAD_CONTINUITY => "replay-native-head-continuity",
    REPLAY_DOCUMENT_HEAD_CONTINUITY => "replay-document-head-continuity",
    REPLAY_KEYING_EPOCH_CHECK => "replay-keying-epoch-check",
    REPLAY_LANE_CARRIER_REFUSED => "replay-lane-carrier-refused",
    REPLAY_LANE_HELD => "replay-lane-held",
    REPLAY_LANE_WITHHELD_POSITION => "replay-lane-withheld-position",
    REPLAY_LOCAL_PUBLISH_RECEIPT => "replay-local-publish-receipt",
    REPLAY_DOCUMENT_ROW_REFUSED => "replay-document-row-refused",
    REPLAY_REMOVAL_CUTOFF_REQUIRED => "replay-removal-cutoff-required",
    REPLAY_PROJECTION_COMMIT => "replay-projection-commit",
    REPLAY_SINK_REJECTED => "replay-sink-rejected",
    REPLAY_SKIP_FRONTIER => "replay-skip-frontier",
    REPLAY_UPDATE_COMMIT => "replay-update-commit",
    REMOVAL_ARTIFACT_PENDING => "removal-artifact-pending",
    REMOVAL_CANDIDATE_AUTHORSHIP => "removal-candidate-authorship",
    REMOVED_MEMBER_CATCHUP_AUTHORITY_REPLAY_REQUEST => "removed-member-catchup-authority-replay-request",
    REMOVED_MEMBER_CATCHUP_ENTITLED_REPLAY_REQUEST => "removed-member-catchup-entitled-replay-request",
    REMOVED_MEMBER_CATCHUP_PASS_OUTCOME => "removed-member-catchup-pass-outcome",
    REMOVED_MEMBER_CATCHUP_PASS_START => "removed-member-catchup-pass-start",
    REMOTE_UPDATES_APPLIED => "remote-updates-applied",
    REVOKED_SCOPE_PLAINTEXT_CLEANUP => "revoked-scope-plaintext-cleanup",
    REPLAY => "replay",
    REQUEST_PACKAGE_CONSUME => "request-package-consume",
    REQUEST_PACKAGE_LIST => "request-package-list",
    REQUEST_VALIDATION => "request-validation",
    ROLE_CHANGE => "role-change",
    ROSTER_REFRESH => "roster-refresh",
    RUNTIME_AUTHORITY => "runtime-authority",
    SPACE_GRANT_AUTHORITY => "space-grant-authority",
    SCOPE_SUBSCRIBED => "scope-subscribed",
    SCOPED_INVITE_UPLOAD_WORKER_JOIN => "scoped-invite-upload-worker-join",
    SCOPED_CATCH_UP => "scoped-catch-up",
    SENDER_NOT_MEMBER => "sender-not-member",
    SENDER_DEVICE_EPOCH_AUTHORITY => "sender-device-epoch-authority",
    SENDER_DEVICE_EPOCH_AUTHORITY_AMBIGUOUS => "sender-device-epoch-authority-ambiguous",
    SENDER_DEVICE_SIGNATURE_KEY_AUTHORITY => "sender-device-signature-key-authority",
    SENDER_PARTICIPANT_EPOCH_AUTHORITY => "sender-participant-epoch-authority",
    SELF_REMOVAL_APPLIED => "self-removal-applied",
    SELF_REMOVAL_RUNTIME_SELECTION => "self-removal-runtime-selection",
    SIGNED_PAYLOAD_RELAY_COORDINATE => "signed-payload-relay-coordinate",
    SIGNED_PAYLOAD_VERIFICATION => "signed-payload-verification",
    SYNC_CONTEXT_UNAVAILABLE => "sync-context-unavailable",
    SYNC_ORDERED_PRODUCT_CYCLE_TIMEOUT => "sync-ordered-product-cycle-timeout",
    SYNC_ORDERED_AUTHORITY_FRONTIER_TIMEOUT => "sync-ordered-authority-frontier-timeout",
    SYNC_RECOVERY_AUTHORITY_FRONTIER_TIMEOUT => "sync-recovery-authority-frontier-timeout",
    SYNC_RECOVERY_REMOVED_MEMBER_CATCHUP_TIMEOUT => "sync-recovery-removed-member-catchup-timeout",
    TICK_WAKE => "tick-wake",
    TRANSITION_GATE_ACQUIRED => "transition-gate-acquired",
    TRANSITION_GATE_REQUESTED => "transition-gate-requested",
    TREE_MUTATION => "tree-mutation",
    TRIGGERING_GRANT => "triggering-grant",
    UNAUTHORIZED_EXTERNAL_APPLICATION => "unauthorized-external-application",
    UNAUTHORIZED_EXTERNAL_COMMIT => "unauthorized-external-commit",
    UNSUPPORTED_PROPOSAL => "unsupported-proposal",
    UPLOAD_INTENT => "upload-intent",
    VALIDATION_NON_MEMBER_APPLICATION => "validation-non-member-application",
    VALIDATION_OTHER => "validation-other",
    VALIDATION_SIGNATURE => "validation-signature",
    VALIDATION_UNENCRYPTED_APPLICATION => "validation-unencrypted-application",
    VALIDATION_UNKNOWN_MEMBER => "validation-unknown-member",
    VALIDATION_WIRE_FORMAT => "validation-wire-format",
    VALIDATION_WRONG_EPOCH => "validation-wrong-epoch",
    VALIDATION_WRONG_GROUP => "validation-wrong-group",
    VAULT_MATERIAL_READY => "vault-material-ready",
    WELCOME_PROCESSING => "welcome-processing",
    WINDOW_CONTROLLER_READY => "window-controller-ready",
    WINDOW_CALL_ENTERED => "window-call-entered",
    WINDOW_CALL_RETURNED => "window-call-returned",
    WINDOW_SHOW_ENTERED => "window-show-entered",
    WINDOW_SHOW_RETURNED => "window-show-returned",
    WINDOW_WORKER_DISPATCHED => "window-worker-dispatched",
    WORKSPACE_GRANT_UNAVAILABLE => "workspace-grant-unavailable",
    WORKSPACE_GRANT_OBSERVATION => "workspace-grant-observation",
    ACCEPTED_EPOCH_KEYING_MISSING => "accepted-epoch-keying-missing",
    ACCEPTED_LATEST_KEYING_DIVERGED => "accepted-latest-keying-diverged",
    ACCEPTED_KEYING_INVALID => "accepted-keying-invalid",
    AUTHORITY_KEY_DERIVATION_INVALID => "authority-key-derivation-invalid",
    KEYING_AHEAD_OF_AUTHORITY => "keying-ahead-of-authority",
    KEYING_BEHIND_AUTHORITY => "keying-behind-authority",
    KEYING_DIAGNOSTIC_UNAVAILABLE => "keying-diagnostic-unavailable",
    LATEST_KEYING_MISSING => "latest-keying-missing",
    WIRE_FORMAT_POLICY => "wire-format-policy",
    JOINER_CONTROL_ADMISSION => "joiner-control-admission",
    INVITER_DISPLAY_PROFILE => "inviter-display-profile",
    PROFILE_AVATAR_ACCOUNT => "profile-avatar-account",
    PROFILE_AVATAR_STATUS => "profile-avatar-status",
    PAID_SPACE_BILLING_STATUS => "paid-space-billing-status",
    SPACE_STORAGE_USAGE => "space-storage-usage",
    CLOUD_BACKUP_LISTING => "cloud-backup-listing",
    ACCOUNT_BILLING_STATUS => "account-billing-status",
    MEMBERSHIP_LIFECYCLE_STALLED => "membership-lifecycle-stalled",
    KEY_PACKAGE_REPLENISHMENT => "key-package-replenishment",
    ADMISSION_SYNC_RESERVATION => "admission-sync-reservation",
    ADMISSION_STAGED_SETTLEMENT => "admission-staged-settlement",
    ADMISSION_REJECTION_RETENTION => "admission-rejection-retention",
    ADMISSION_EPOCH_RESERVE => "admission-epoch-reserve",
    ADMISSION_FROZEN_HEAD_AHEAD => "admission-frozen-head-ahead",
    ADMISSION_CRYPTO_TRANSITION => "admission-crypto-transition",
    CONTROL_ENVELOPE_AUTHORING => "control-envelope-authoring",
    SPACE_CLOSURE_CONTROL_PREPARATION => "space-closure-control-preparation",
    SPACE_CLOSURE_CONTROL_AUTHORIZATION => "space-closure-control-authorization",
    SPACE_CLOSURE_CANDIDATE_STAGING => "space-closure-candidate-staging",
    CANDIDATE => "candidate",
    KEYING_PROBE => "keying-probe",
    KEYING_LOAD => "keying-load",
    INVITE_SPACE_CLOSED_SETTLEMENT => "invite-space-closed-settlement",
    INVITE_SENT_TO_OLD_DEVICE_SETTLEMENT => "invite-sent-to-old-device-settlement",
    POOL_CONSUMPTION_RECORD => "pool-consumption-record",
    FRESH_REJOIN_RESET => "fresh-rejoin-reset",
    AUTHORITY_BOOTSTRAP_PERSIST => "authority-bootstrap-persist",
    ALREADY_APPLIED_CHECK => "already-applied-check",
    REMOVAL_AUTHORIZATION => "removal-authorization",
    REMOVAL_MANIFEST_VALIDATION => "removal-manifest-validation",
    REMOVAL_FRONTIER_PRECHECK => "removal-frontier-precheck",
    REMOVAL_BOUNDARY_REPLAY => "removal-boundary-replay",
    PRUNED_HISTORY_CROSSING => "pruned-history-crossing",
    PRUNED_HISTORY_PROBE => "pruned-history-probe",
    NATIVE_PULL_AFTER_EPOCH_CATCHUP => "native-pull-after-epoch-catchup",
    REMOVAL_FRONTIER_POSTCHECK => "removal-frontier-postcheck",
    WELCOME_TARGET_VALIDATION => "welcome-target-validation",
    WELCOME_KEY_PACKAGE_LOAD => "welcome-key-package-load",
    WELCOME_KEY_PACKAGE_VALIDATION => "welcome-key-package-validation",
    WELCOME_INSTALL_RECORD => "welcome-install-record",
    ADMISSION_COMPENSATION => "admission-compensation",
    CLAIMED_INVITE_ADMISSION => "claimed-invite-admission",
    CLAIMED_INVITE_JOIN_COMPLETION => "claimed-invite-join-completion",
    ENVELOPE_ACKNOWLEDGE => "envelope-acknowledge",
    JOINER_BOOTSTRAP_SURFACE_RECONCILE => "joiner-bootstrap-surface-reconcile",
    REMOVAL_PENDING_STATE => "removal-pending-state",
    REPLAY_HEAD_BOUND => "replay-head-bound",
    REPLAY_HISTORY_CONTIGUITY => "replay-history-contiguity",
    YDOC_LOCAL_COMPACTION => "ydoc-local-compaction",
    YDOC_LOCAL_COMPOSITION_QUARANTINE => "ydoc-local-composition-quarantine",
    AUTHENTICATED_CREDENTIAL_UNSUPPORTED => "authenticated-credential-unsupported",
    GROUP_STATE_COORDINATES => "group-state-coordinates",
    MESSAGE_TRAILING_DATA => "message-trailing-data",
    MESSAGE_TRUNCATED => "message-truncated",
    ADMITTED_PARTICIPANT_ASSERTION => "admitted-participant-assertion",
    NOTICE_SYNC => "notice-sync",
    NOTICE_CONFIRM => "notice-confirm",
    WRAP_UPLOAD => "wrap-upload",
    COUNTERSIGNATURE => "countersignature",
    TRANSITION_CONTROL_READ => "transition-control-read",
    CANONICAL_DOCUMENT_BASELINE_WORK => "canonical-document-baseline-work",
    CANONICAL_DOCUMENT_ROUTE => "canonical-document-route",
    DEVICE_ADMISSION => "device-admission",
    RELAY_CLAIM_PROCESSING => "relay-claim-processing",
    REPLAY_DELETED_STREAM_COMMIT => "replay-deleted-stream-commit",
    REPLAY_HISTORY_WITHHELD_POSITION => "replay-history-withheld-position",
    REPLAY_SINK_HELD => "replay-sink-held",
    PUBLISHED_STATE_PERSISTENCE => "published-state-persistence",
    GUARDED_MUTATION => "guarded-mutation",
    RETRY_ACTION_RESOLUTION => "retry-action-resolution",
    COUNTERSIGNATURE_REQUEST => "countersignature-request",
    MEASUREMENT_STORE => "store",
    MEASUREMENT_ASSEMBLY => "assembly",
    MEASUREMENT_NATIVE_TOTAL => "native_total",
    MEASUREMENT_SERIALIZATION => "serialization",
    MEASUREMENT_IPC_ROUNDTRIP => "ipc_roundtrip",
    MEASUREMENT_REQUEST_TO_COMMIT => "request_to_commit",
    MEASUREMENT_RECEIPT_TO_COMMIT => "receipt_to_commit",
    MEASUREMENT_RECEIPT_TO_PAINT => "receipt_to_paint",
    MEASUREMENT_REQUEST_TO_PAINT => "request_to_paint",
    MEASUREMENT_STARTUP_NATIVE => "startup_native",
    MEASUREMENT_PROCESS_TO_LOCKED_UPPER_BOUND => "process_to_locked_upper_bound",
    MEASUREMENT_PROCESS_TO_READY_UPPER_BOUND => "process_to_ready_upper_bound",
    MEASUREMENT_STARTUP_TO_LOCKED => "startup_to_locked",
    MEASUREMENT_STARTUP_TO_READY => "startup_to_ready",
    MEASUREMENT_UNLOCK_TO_READY => "unlock_to_ready",
    MEASUREMENT_ADMISSION_TOTAL => "admission_total",
    MEASUREMENT_RESERVE => "reserve",
    MEASUREMENT_PREPARATION => "preparation",
    MEASUREMENT_AUTHOR_SEAL => "author_seal",
    MEASUREMENT_SETTLEMENT => "settlement",
    MEASUREMENT_ACCEPTED => "accepted",
    MEASUREMENT_OUTBOX_PUBLICATION => "outbox_publication",
    MEASUREMENT_OUTBOX_ATTEMPT => "outbox_attempt",
    MEASUREMENT_CHECKPOINT => "checkpoint",
    MEASUREMENT_NATIVE_CHECKPOINT => "native_checkpoint",
    MEASUREMENT_OVERHEAD => "overhead",
    CALLBACK_VERIFY => "callback-verify",
    JOIN_BUNDLE_SEND => "join-bundle-send",
});

diagnostic_codes!(error_class_codes, RuntimeDiagnosticErrorClass, RUNTIME_SYNC_DIAGNOSTIC_ERROR_CLASSES, {
    STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_PAYLOAD_LABEL_UTF8_INVALID => "store-envelope-files-operation-payload-encode-payload-label-utf8-invalid",
    STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_PAYLOAD_LABEL_UTF8_INCOMPLETE => "store-envelope-files-operation-payload-encode-payload-label-utf8-incomplete",
    STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_PAYLOAD_LABEL_UTF8_INVALID => "store-envelope-files-operation-rebind-payload-decode-payload-label-utf8-invalid",
    STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_PAYLOAD_LABEL_UTF8_INCOMPLETE => "store-envelope-files-operation-rebind-payload-decode-payload-label-utf8-incomplete",
    STORE_OUTBOX_INSERT_INSPECTION_FAILED => "store-outbox-insert-inspection-failed",
    STORE_OUTBOX_INSERT_WRITE_FAILED => "store-outbox-insert-write-failed",
    STORE_OUTBOX_INSERT_DUPLICATE_AFTER_FAILURE => "store-outbox-insert-duplicate-after-failure",
    STORE_UNAVAILABLE_SQLITE_BUSY => "store-unavailable-sqlite-busy",
    STORE_UNAVAILABLE_SQLITE_LOCKED => "store-unavailable-sqlite-locked",
    STORE_INVITE_ADMIN_NEW_INVITE_SNAPSHOT => "store-invite-admin-new-invite-snapshot",
    STORE_INVITE_ADMIN_NEW_DEVICE_APPROVAL_SNAPSHOT => "store-invite-admin-new-device-approval-snapshot",
    STORE_INVITE_STATE_PENDING_CLAIM_HANDLES => "store-invite-state-pending-claim-handles",
    STORE_INVITE_STATE_LOADED_PROVENANCE => "store-invite-state-loaded-provenance",
    STORE_INVITE_STATE_LOADED_INVITE => "store-invite-state-loaded-invite",
    STORE_INVITE_STATE_PRUNED_KEY_PACKAGE_HASH => "store-invite-state-pruned-key-package-hash",
    STORE_INVITE_STATE_PRUNED_ASSERTION_HASH => "store-invite-state-pruned-assertion-hash",
    STORE_INVITE_STATE_CLAIMED_SUMMARY_HANDLE => "store-invite-state-claimed-summary-handle",
    STORE_INVITE_STATE_LOADED_REQUEST => "store-invite-state-loaded-request",
    STORE_INVITE_STATE_LOADED_APPROVAL => "store-invite-state-loaded-approval",
    STORE_INVITE_CLAIM_EPOCH_AUTHORITY_UNAVAILABLE => "store-invite-claim-epoch-authority-unavailable",
    STORE_INVITE_CLAIM_EPOCH_EPOCH_REJECTED => "store-invite-claim-epoch-epoch-rejected",
    STORE_INVITE_CLAIM_EPOCH_REQUESTED_DEVICE_REVOKED => "store-invite-claim-epoch-requested-device-revoked",
    STORE_INVITE_INVALID_VALIDATE_CLAIMANT_IDENTITY_FOR_INVITE_REFUSAL1 => "store-invite-invalid-validate-claimant-identity-for-invite-refusal1",
    STORE_INVITE_INVALID_VALIDATE_VERIFIED_DELIVERED_INVITE_RECORD_REFUSAL1 => "store-invite-invalid-validate-verified-delivered-invite-record-refusal1",
    STORE_INVITE_INVALID_VALIDATE_VERIFIED_DELIVERED_INVITE_RECORD_REFUSAL2 => "store-invite-invalid-validate-verified-delivered-invite-record-refusal2",
    STORE_INVITE_INVALID_SAVE_INVITE_AUTHORITY_RECORD_WITH_RELAY_PACKAGE_UPLOAD_TO_CONNECTION_REFUSAL1 => "store-invite-invalid-save-invite-authority-record-with-relay-package-upload-to-connection-refusal1",
    STORE_INVITE_INVALID_SAVE_INVITE_AUTHORITY_RECORD_WITH_RELAY_PACKAGE_UPLOAD_TO_CONNECTION_REFUSAL2 => "store-invite-invalid-save-invite-authority-record-with-relay-package-upload-to-connection-refusal2",
    STORE_INVITE_INVALID_RECORD_VERIFIED_DELIVERED_INVITE_ACCEPTANCE_INTENT_TO_CONNECTION_REFUSAL1 => "store-invite-invalid-record-verified-delivered-invite-acceptance-intent-to-connection-refusal1",
    STORE_INVITE_INVALID_RECORD_VERIFIED_DELIVERED_INVITE_ACCEPTANCE_INTENT_TO_CONNECTION_REFUSAL2 => "store-invite-invalid-record-verified-delivered-invite-acceptance-intent-to-connection-refusal2",
    STORE_INVITE_INVALID_SAVE_VERIFIED_DELIVERED_INVITE_AUTHORITY_RECORD_WITH_RELAY_MATERIAL_TO_CONNECTION_REFUSAL1 => "store-invite-invalid-save-verified-delivered-invite-authority-record-with-relay-material-to-connection-refusal1",
    STORE_INVITE_INVALID_SAVE_INVITE_AUTHORITY_RECORD_IN_CONNECTION_WITH_AUTHORIZATION_REFUSAL1 => "store-invite-invalid-save-invite-authority-record-in-connection-with-authorization-refusal1",
    STORE_INVITE_INVALID_SAVE_INVITE_AUTHORITY_RECORD_IN_CONNECTION_WITH_AUTHORIZATION_REFUSAL2 => "store-invite-invalid-save-invite-authority-record-in-connection-with-authorization-refusal2",
    STORE_INVITE_INVALID_CLASSIFY_PRE_ADMITTED_RESEND_REFUSAL1 => "store-invite-invalid-classify-pre-admitted-resend-refusal1",
    STORE_INVITE_INVALID_CLASSIFY_PRE_ADMITTED_RESEND_REFUSAL2 => "store-invite-invalid-classify-pre-admitted-resend-refusal2",
    STORE_INVITE_INVALID_CLASSIFY_PRE_ADMITTED_RESEND_REFUSAL3 => "store-invite-invalid-classify-pre-admitted-resend-refusal3",
    STORE_INVITE_INVALID_SIGNED_INVITE_ISSUED_AT_UNIX_MS_REFUSAL1 => "store-invite-invalid-signed-invite-issued-at-unix-ms-refusal1",
    STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL1 => "store-invite-invalid-validate-claimed-invite-key-package-chain-in-connection-refusal1",
    STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL2 => "store-invite-invalid-validate-claimed-invite-key-package-chain-in-connection-refusal2",
    STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL3 => "store-invite-invalid-validate-claimed-invite-key-package-chain-in-connection-refusal3",
    STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL4 => "store-invite-invalid-validate-claimed-invite-key-package-chain-in-connection-refusal4",
    STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL5 => "store-invite-invalid-validate-claimed-invite-key-package-chain-in-connection-refusal5",
    STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL6 => "store-invite-invalid-validate-claimed-invite-key-package-chain-in-connection-refusal6",
    STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL7 => "store-invite-invalid-validate-claimed-invite-key-package-chain-in-connection-refusal7",
    STORE_INVITE_INVALID_CLAIM_INVITE_AUTHORITY_IN_TRANSACTION_REFUSAL1 => "store-invite-invalid-claim-invite-authority-in-transaction-refusal1",
    STORE_INVITE_INVALID_INVITE_CLAIM_AUTHORIZATION_FOR_RECIPIENT_ADMISSION_REFUSAL1 => "store-invite-invalid-invite-claim-authorization-for-recipient-admission-refusal1",
    STORE_INVITE_INVALID_VALIDATE_VERIFIED_DELIVERED_INVITE_ACCEPTANCE_INTENT_REFUSAL1 => "store-invite-invalid-validate-verified-delivered-invite-acceptance-intent-refusal1",
    STORE_INVITE_INVALID_BIND_INVITE_CANONICAL_PAYLOAD_REFUSAL1 => "store-invite-invalid-bind-invite-canonical-payload-refusal1",
    STORE_INVITE_INVALID_BIND_INVITE_CANONICAL_PAYLOAD_REFUSAL2 => "store-invite-invalid-bind-invite-canonical-payload-refusal2",
    STORE_INVITE_INVALID_BIND_INVITE_CANONICAL_PAYLOAD_REFUSAL3 => "store-invite-invalid-bind-invite-canonical-payload-refusal3",
    STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL1 => "store-invite-invalid-normalize-optional-claim-handle-refusal1",
    STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL2 => "store-invite-invalid-normalize-optional-claim-handle-refusal2",
    STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL3 => "store-invite-invalid-normalize-optional-claim-handle-refusal3",
    STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL4 => "store-invite-invalid-normalize-optional-claim-handle-refusal4",
    STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL5 => "store-invite-invalid-normalize-optional-claim-handle-refusal5",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL1 => "store-invite-invalid-validate-invite-record-refusal1",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL2 => "store-invite-invalid-validate-invite-record-refusal2",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL3 => "store-invite-invalid-validate-invite-record-refusal3",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL4 => "store-invite-invalid-validate-invite-record-refusal4",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL5 => "store-invite-invalid-validate-invite-record-refusal5",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL6 => "store-invite-invalid-validate-invite-record-refusal6",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL7 => "store-invite-invalid-validate-invite-record-refusal7",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL8 => "store-invite-invalid-validate-invite-record-refusal8",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL9 => "store-invite-invalid-validate-invite-record-refusal9",
    STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL10 => "store-invite-invalid-validate-invite-record-refusal10",
    STORE_INVITE_INVALID_VALIDATE_SPACE_SNAPSHOT_FOR_INVITE_REFUSAL1 => "store-invite-invalid-validate-space-snapshot-for-invite-refusal1",
    STORE_INVITE_INVALID_VALIDATE_SPACE_SNAPSHOT_FOR_INVITE_REFUSAL3 => "store-invite-invalid-validate-space-snapshot-for-invite-refusal3",
    STORE_INVITE_INVALID_VALIDATE_SPACE_SNAPSHOT_FOR_INVITE_REFUSAL4 => "store-invite-invalid-validate-space-snapshot-for-invite-refusal4",
    STORE_INVITE_INVALID_MAP_INVITE_TERMINAL_REFUSAL1 => "store-invite-invalid-map-invite-terminal-refusal1",
    IPC_MEMBERSHIP_WORK_JOIN_CANCELLED => "ipc-membership-work-join-cancelled",
    IPC_MEMBERSHIP_WORK_JOIN_PANICKED => "ipc-membership-work-join-panicked",
    IPC_MEMBERSHIP_WORK_JOIN_UNKNOWN => "ipc-membership-work-join-unknown",
    DESKTOP_SPACES_RESPONSE_JSON_IO => "desktop-spaces-response-json-io",
    DESKTOP_SPACES_RESPONSE_JSON_SYNTAX => "desktop-spaces-response-json-syntax",
    DESKTOP_SPACES_RESPONSE_JSON_DATA => "desktop-spaces-response-json-data",
    DESKTOP_SPACES_RESPONSE_JSON_EOF => "desktop-spaces-response-json-eof",
    DESKTOP_LINK_EXPIRY_INSUFFICIENT_INFORMATION => "desktop-link-expiry-insufficient-information",
    DESKTOP_LINK_EXPIRY_COMPONENT_RANGE => "desktop-link-expiry-component-range",
    DESKTOP_LINK_EXPIRY_LITERAL => "desktop-link-expiry-literal",
    DESKTOP_LINK_EXPIRY_YEAR => "desktop-link-expiry-year",
    DESKTOP_LINK_EXPIRY_MONTH => "desktop-link-expiry-month",
    DESKTOP_LINK_EXPIRY_DAY => "desktop-link-expiry-day",
    DESKTOP_LINK_EXPIRY_ORDINAL => "desktop-link-expiry-ordinal",
    DESKTOP_LINK_EXPIRY_WEEK_NUMBER => "desktop-link-expiry-week-number",
    DESKTOP_LINK_EXPIRY_WEEKDAY => "desktop-link-expiry-weekday",
    DESKTOP_LINK_EXPIRY_HOUR => "desktop-link-expiry-hour",
    DESKTOP_LINK_EXPIRY_MINUTE => "desktop-link-expiry-minute",
    DESKTOP_LINK_EXPIRY_SECOND => "desktop-link-expiry-second",
    DESKTOP_LINK_EXPIRY_SUBSECOND => "desktop-link-expiry-subsecond",
    DESKTOP_LINK_EXPIRY_OFFSET_HOUR => "desktop-link-expiry-offset-hour",
    DESKTOP_LINK_EXPIRY_OFFSET_MINUTE => "desktop-link-expiry-offset-minute",
    DESKTOP_LINK_EXPIRY_OFFSET_SECOND => "desktop-link-expiry-offset-second",
    DESKTOP_LINK_EXPIRY_PERIOD => "desktop-link-expiry-period",
    DESKTOP_LINK_EXPIRY_UNIX_TIMESTAMP => "desktop-link-expiry-unix-timestamp",
    DESKTOP_LINK_EXPIRY_TRAILING_CHARACTERS => "desktop-link-expiry-trailing-characters",
    DESKTOP_LINK_EXPIRY_UNRECOGNIZED => "desktop-link-expiry-unrecognized",
    DESKTOP_LINK_SIGNED_AT_FORMAT_UNCLOSED_BRACKET => "desktop-link-signed-at-format-unclosed-bracket",
    DESKTOP_LINK_SIGNED_AT_FORMAT_INVALID_COMPONENT => "desktop-link-signed-at-format-invalid-component",
    DESKTOP_LINK_SIGNED_AT_FORMAT_INVALID_MODIFIER => "desktop-link-signed-at-format-invalid-modifier",
    DESKTOP_LINK_SIGNED_AT_FORMAT_MISSING_COMPONENT => "desktop-link-signed-at-format-missing-component",
    DESKTOP_LINK_SIGNED_AT_FORMAT_MISSING_MODIFIER => "desktop-link-signed-at-format-missing-modifier",
    DESKTOP_LINK_SIGNED_AT_FORMAT_EXPECTED => "desktop-link-signed-at-format-expected",
    DESKTOP_LINK_SIGNED_AT_FORMAT_UNSUPPORTED => "desktop-link-signed-at-format-unsupported",
    DESKTOP_LINK_SIGNED_AT_FORMAT_UNRECOGNIZED => "desktop-link-signed-at-format-unrecognized",
    DESKTOP_LINK_SIGNED_AT_RENDER_INSUFFICIENT_INFORMATION => "desktop-link-signed-at-render-insufficient-information",
    DESKTOP_LINK_SIGNED_AT_RENDER_INVALID_COMPONENT => "desktop-link-signed-at-render-invalid-component",
    DESKTOP_LINK_SIGNED_AT_RENDER_COMPONENT_RANGE => "desktop-link-signed-at-render-component-range",
    DESKTOP_LINK_SIGNED_AT_RENDER_UNRECOGNIZED => "desktop-link-signed-at-render-unrecognized",
    DESKTOP_MARKDOWN_UTF8_INVALID => "desktop-markdown-utf8-invalid",
    DESKTOP_MARKDOWN_UTF8_TRUNCATED => "desktop-markdown-utf8-truncated",
    DESKTOP_BILLING_BASE_URL_NOT_UNICODE => "desktop-billing-base-url-not-unicode",
    DESKTOP_LINK_SIGNED_AT_RANGE => "desktop-link-signed-at-range",
    DESKTOP_EMBED_RESPONSE_HEADER_VALUE => "desktop-embed-response-header-value",
    DESKTOP_EMBED_RESPONSE_UNRECOGNIZED => "desktop-embed-response-unrecognized",
    DESKTOP_LINK_ACK_REQUEST_TIMEOUT => "desktop-link-ack-request-timeout",
    DESKTOP_LINK_ACK_REQUEST_CONNECT => "desktop-link-ack-request-connect",
    DESKTOP_LINK_ACK_REQUEST_REDIRECT => "desktop-link-ack-request-redirect",
    DESKTOP_LINK_ACK_REQUEST_BODY => "desktop-link-ack-request-body",
    DESKTOP_LINK_ACK_REQUEST_DECODE => "desktop-link-ack-request-decode",
    DESKTOP_LINK_ACK_REQUEST_REQUEST => "desktop-link-ack-request-request",
    DESKTOP_LINK_ACK_REQUEST_BUILDER => "desktop-link-ack-request-builder",
    DESKTOP_LINK_ACK_REQUEST_STATUS => "desktop-link-ack-request-status",
    DESKTOP_LINK_ACK_REQUEST_OTHER => "desktop-link-ack-request-other",
    DESKTOP_LINK_ACK_DECODE_TIMEOUT => "desktop-link-ack-decode-timeout",
    DESKTOP_LINK_ACK_DECODE_CONNECT => "desktop-link-ack-decode-connect",
    DESKTOP_LINK_ACK_DECODE_REDIRECT => "desktop-link-ack-decode-redirect",
    DESKTOP_LINK_ACK_DECODE_BODY => "desktop-link-ack-decode-body",
    DESKTOP_LINK_ACK_DECODE_DECODE => "desktop-link-ack-decode-decode",
    DESKTOP_LINK_ACK_DECODE_REQUEST => "desktop-link-ack-decode-request",
    DESKTOP_LINK_ACK_DECODE_BUILDER => "desktop-link-ack-decode-builder",
    DESKTOP_LINK_ACK_DECODE_STATUS => "desktop-link-ack-decode-status",
    DESKTOP_LINK_ACK_DECODE_OTHER => "desktop-link-ack-decode-other",
    DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_TIMEOUT => "desktop-link-countersignature-request-timeout",
    DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_CONNECT => "desktop-link-countersignature-request-connect",
    DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_REDIRECT => "desktop-link-countersignature-request-redirect",
    DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_BODY => "desktop-link-countersignature-request-body",
    DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_DECODE => "desktop-link-countersignature-request-decode",
    DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_REQUEST => "desktop-link-countersignature-request-request",
    DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_BUILDER => "desktop-link-countersignature-request-builder",
    DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_STATUS => "desktop-link-countersignature-request-status",
    DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_OTHER => "desktop-link-countersignature-request-other",
    DESKTOP_MEMBERSHIP_RETRY_UNAVAILABLE => "desktop-membership-retry-unavailable",
    DESKTOP_MEMBERSHIP_RETRY_UNEXPECTED_REASON => "desktop-membership-retry-unexpected-reason",
    DESKTOP_BOOTSTRAP_RESOURCE_DIR => "desktop-bootstrap-resource-dir",
    DESKTOP_BOOTSTRAP_APP_DATA_DIR => "desktop-bootstrap-app-data-dir",
    DESKTOP_BRIDGE_APP_DATA_DIR => "desktop-bridge-app-data-dir",
    DESKTOP_BOOTSTRAP_ENV_NOT_UNICODE => "desktop-bootstrap-env-not-unicode",
    NATIVE_MANUAL_REQUEST_SERIALIZATION => "native-manual-request-serialization",
    NATIVE_MANUAL_REQUEST_NUL => "native-manual-request-nul",
    NATIVE_MANUAL_WINDOW_UNAVAILABLE => "native-manual-window-unavailable",
    NATIVE_DEVICE_LINK_REQUEST_SERIALIZATION => "native-device-link-request-serialization",
    NATIVE_DEVICE_LINK_REQUEST_NUL => "native-device-link-request-nul",
    NATIVE_DEVICE_LINK_WORKER => "native-device-link-worker",
    NATIVE_RECOVERY_REVEAL_REQUEST_SERIALIZATION => "native-recovery-reveal-request-serialization",
    NATIVE_RECOVERY_RESTORE_REQUEST_SERIALIZATION => "native-recovery-restore-request-serialization",
    NATIVE_RECOVERY_CEREMONY_COUNTER_EXHAUSTED => "native-recovery-ceremony-counter-exhausted",
    NATIVE_RECOVERY_AUTHORITY_POISONED => "native-recovery-authority-poisoned",
    NATIVE_RECOVERY_BROWSER_OPEN => "native-recovery-browser-open",
    NATIVE_RECOVERY_RESTORE_WORKER => "native-recovery-restore-worker",
    NATIVE_RECOVERY_REVEAL_WORKER => "native-recovery-reveal-worker",
    DESKTOP_VAULT_CRYPTO_WORKER => "desktop-vault-crypto-worker",
    PROCESS_EXIT_PENDING => "process-exit-pending",
    NATIVE_MANUAL_RESPONSE_JSON => "native-manual-response-json",
    NATIVE_RECOVERY_REVEAL_RESPONSE_JSON => "native-recovery-reveal-response-json",
    NATIVE_RECOVERY_RESTORE_RESPONSE_JSON => "native-recovery-restore-response-json",
    DESKTOP_MANUAL_VERIFICATION_WORKER => "desktop-manual-verification-worker",
    DESKTOP_NOTIFICATION_ROUTE_LOOKUP => "desktop-notification-route-lookup",
    DESKTOP_NOTIFICATION_ROUTE_WINDOW_OPEN => "desktop-notification-route-window-open",
    DESKTOP_NOTIFICATION_ROUTE_WINDOW_FOCUS => "desktop-notification-route-window-focus",
    DESKTOP_NOTIFICATION_ROUTE_EMIT => "desktop-notification-route-emit",
    CAPTURE_APPLY_DURABLE_SAVE_PENDING_LOCK_POISONED => "capture-apply-durable-save-pending-lock-poisoned",
    BRIDGE_GRANT_UID_PARSE_INT_EMPTY => "bridge-grant-uid-parse-int-empty",
    BRIDGE_GRANT_UID_PARSE_INT_INVALID_DIGIT => "bridge-grant-uid-parse-int-invalid-digit",
    BRIDGE_GRANT_UID_PARSE_INT_POS_OVERFLOW => "bridge-grant-uid-parse-int-pos-overflow",
    BRIDGE_GRANT_UID_PARSE_INT_NEG_OVERFLOW => "bridge-grant-uid-parse-int-neg-overflow",
    BRIDGE_GRANT_UID_PARSE_INT_ZERO => "bridge-grant-uid-parse-int-zero",
    BRIDGE_GRANT_UID_PARSE_INT_NON_EXHAUSTIVE_UNKNOWN => "bridge-grant-uid-parse-int-non-exhaustive-unknown",
    BRIDGE_GRANT_GID_PARSE_INT_EMPTY => "bridge-grant-gid-parse-int-empty",
    BRIDGE_GRANT_GID_PARSE_INT_INVALID_DIGIT => "bridge-grant-gid-parse-int-invalid-digit",
    BRIDGE_GRANT_GID_PARSE_INT_POS_OVERFLOW => "bridge-grant-gid-parse-int-pos-overflow",
    BRIDGE_GRANT_GID_PARSE_INT_NEG_OVERFLOW => "bridge-grant-gid-parse-int-neg-overflow",
    BRIDGE_GRANT_GID_PARSE_INT_ZERO => "bridge-grant-gid-parse-int-zero",
    BRIDGE_GRANT_GID_PARSE_INT_NON_EXHAUSTIVE_UNKNOWN => "bridge-grant-gid-parse-int-non-exhaustive-unknown",
    BRIDGE_GRANT_PID_PARSE_INT_EMPTY => "bridge-grant-pid-parse-int-empty",
    BRIDGE_GRANT_PID_PARSE_INT_INVALID_DIGIT => "bridge-grant-pid-parse-int-invalid-digit",
    BRIDGE_GRANT_PID_PARSE_INT_POS_OVERFLOW => "bridge-grant-pid-parse-int-pos-overflow",
    BRIDGE_GRANT_PID_PARSE_INT_NEG_OVERFLOW => "bridge-grant-pid-parse-int-neg-overflow",
    BRIDGE_GRANT_PID_PARSE_INT_ZERO => "bridge-grant-pid-parse-int-zero",
    BRIDGE_GRANT_PID_PARSE_INT_NON_EXHAUSTIVE_UNKNOWN => "bridge-grant-pid-parse-int-non-exhaustive-unknown",
    BRIDGE_PEER_UNSUPPORTED => "bridge-peer-unsupported",
    BRIDGE_PEER_EXECUTABLE_UTF8_INVALID => "bridge-peer-executable-utf8-invalid",
    BRIDGE_PEER_EXECUTABLE_UTF8_INCOMPLETE => "bridge-peer-executable-utf8-incomplete",
    BRIDGE_INTERACTION_CANCEL_MISSING => "bridge-interaction-cancel-missing",
    BRIDGE_INTERACTION_CANCEL_TERMINAL => "bridge-interaction-cancel-terminal",
    BRIDGE_INTERACTION_CANCEL_INVALID_TRANSITION => "bridge-interaction-cancel-invalid-transition",
    BRIDGE_FRAME_ENVELOPE_SHORT_READ => "bridge-frame-envelope-short-read",
    BRIDGE_FRAME_BODY_SHORT_READ => "bridge-frame-body-short-read",

    STORE_AUTHORITY_MLS_ATOMIC_ADMISSION_COMMIT_PACKAGE => "store-authority-mls-atomic-admission-commit-package",
    STORE_AUTHORITY_MLS_SPACE_CLOSURE_COMMIT_PACKAGE => "store-authority-mls-space-closure-commit-package",
    STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_DUPLICATE_GRANT => "store-sync-authority-device-grant-history-duplicate-grant",
    STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_ACCOUNT_MISMATCH => "store-sync-authority-device-grant-history-account-mismatch",
    STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_BINDING_MISMATCH => "store-sync-authority-device-grant-history-binding-mismatch",
    STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_DEVICE_INTERVALS_OVERLAP => "store-sync-authority-device-grant-history-device-intervals-overlap",
    STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_BINDING_INTERVALS_OVERLAP => "store-sync-authority-device-grant-history-binding-intervals-overlap",
    STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_SIGNING_KEY_INTERVALS_OVERLAP => "store-sync-authority-device-grant-history-signing-key-intervals-overlap",
    STORE_SPACE_AUTHORITY_DEVICE_GRANT_HISTORY => "store-space-authority-device-grant-history",
    STORE_SPACE_AUTHORITY_SNAPSHOT_SYNC_LINK => "store-space-authority-snapshot-sync-link",
    STORE_RESTORED_YDOC_APPLY_HISTORY => "store-restored-ydoc-apply-history",
    STORE_RESTORED_YDOC_WRITER_IDENTITY_HISTORY => "store-restored-ydoc-writer-identity-history",
    STORE_ENVELOPE_FILES_METADATA_VALIDATE => "store-envelope-files-metadata-validate",
    STORE_ENVELOPE_FILES_METADATA_MANIFEST_BINDING => "store-envelope-files-metadata-manifest-binding",
    STORE_ENVELOPE_JOIN_BUNDLE_STRUCTURE_ENCODE => "store-envelope-join-bundle-structure-encode",
    STORE_ENVELOPE_DERIVED_STRUCTURE_CARRIER_DECODE => "store-envelope-derived-structure-carrier-decode",
    STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_INVALID_FILES_TREE_SCOPE => "store-envelope-files-operation-payload-encode-invalid-files-tree-scope",
    STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_INVALID_RELAY_SEQUENCE => "store-envelope-files-operation-payload-encode-invalid-relay-sequence",
    STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_EMPTY_OPAQUE_PAYLOAD => "store-envelope-files-operation-payload-encode-empty-opaque-payload",
    STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_MALFORMED_FILES_TREE_PAYLOAD => "store-envelope-files-operation-payload-encode-malformed-files-tree-payload",
    STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_UNKNOWN_FILES_TREE_ENVELOPE_KIND => "store-envelope-files-operation-payload-encode-unknown-files-tree-envelope-kind",
    STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_PAYLOAD_ENVELOPE_MISMATCH => "store-envelope-files-operation-payload-encode-payload-envelope-mismatch",
    STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_ENVELOPE_KIND_MISMATCH => "store-envelope-files-operation-payload-encode-envelope-kind-mismatch",
    STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_INVALID_FILES_TREE_SCOPE => "store-envelope-files-operation-rebind-payload-decode-invalid-files-tree-scope",
    STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_INVALID_RELAY_SEQUENCE => "store-envelope-files-operation-rebind-payload-decode-invalid-relay-sequence",
    STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_EMPTY_OPAQUE_PAYLOAD => "store-envelope-files-operation-rebind-payload-decode-empty-opaque-payload",
    STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_MALFORMED_FILES_TREE_PAYLOAD => "store-envelope-files-operation-rebind-payload-decode-malformed-files-tree-payload",
    STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_UNKNOWN_FILES_TREE_ENVELOPE_KIND => "store-envelope-files-operation-rebind-payload-decode-unknown-files-tree-envelope-kind",
    STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_PAYLOAD_ENVELOPE_MISMATCH => "store-envelope-files-operation-rebind-payload-decode-payload-envelope-mismatch",
    STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_ENVELOPE_KIND_MISMATCH => "store-envelope-files-operation-rebind-payload-decode-envelope-kind-mismatch",
    STORE_ENVELOPE_JOIN_BUNDLE_SEAL_CONTEXT => "store-envelope-join-bundle-seal-context",
    STORE_ENVELOPE_SNAPSHOT_SURFACE_BINDING_VALIDATION_CONTEXT => "store-envelope-snapshot-surface-binding-validation-context",
    STORE_ENVELOPE_SPACE_STRUCTURE_REPLAY_VALIDATION_CONTEXT => "store-envelope-space-structure-replay-validation-context",
    STRUCTURE_SNAPSHOT_CODEC_WRONG_SCHEMA => "structure-snapshot-codec-wrong-schema",
    STRUCTURE_SNAPSHOT_CODEC_SCOPE_MISMATCH => "structure-snapshot-codec-scope-mismatch",
    STRUCTURE_SNAPSHOT_CODEC_ZERO_EPOCH => "structure-snapshot-codec-zero-epoch",
    STRUCTURE_SNAPSHOT_CODEC_EPOCH_MISMATCH => "structure-snapshot-codec-epoch-mismatch",
    STRUCTURE_SNAPSHOT_CODEC_INVALID_GENERATION => "structure-snapshot-codec-invalid-generation",
    STRUCTURE_SNAPSHOT_CODEC_INVALID_PROJECT => "structure-snapshot-codec-invalid-project",
    STRUCTURE_SNAPSHOT_CODEC_INVALID_BINDING => "structure-snapshot-codec-invalid-binding",
    STRUCTURE_SNAPSHOT_CODEC_DUPLICATE_BINDING => "structure-snapshot-codec-duplicate-binding",
    STRUCTURE_SNAPSHOT_CODEC_INVALID_DOCUMENT_SET => "structure-snapshot-codec-invalid-document-set",
    STRUCTURE_SNAPSHOT_CODEC_MALFORMED_DIRECT => "structure-snapshot-codec-malformed-direct",
    STORE_ENVELOPE_BOUNDED_YDOC_READ_CLIENT_ID_TOO_LARGE => "store-envelope-bounded-ydoc-read-client-id-too-large",
    STORE_ENVELOPE_BOUNDED_YDOC_READ_DELETE_SET_CLIENT_ID_TOO_LARGE => "store-envelope-bounded-ydoc-read-delete-set-client-id-too-large",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_MALFORMED => "store-envelope-structure-publication-fold-malformed",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_WRONG_SCHEMA => "store-envelope-structure-publication-fold-wrong-schema",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_SCOPE_MISMATCH => "store-envelope-structure-publication-fold-scope-mismatch",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_ZERO_EPOCH => "store-envelope-structure-publication-fold-zero-epoch",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_EPOCH_MISMATCH => "store-envelope-structure-publication-fold-epoch-mismatch",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_INVALID_GENERATION => "store-envelope-structure-publication-fold-invalid-generation",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_INVALID_PROJECT => "store-envelope-structure-publication-fold-invalid-project",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_INVALID_BINDING => "store-envelope-structure-publication-fold-invalid-binding",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_DUPLICATE_BINDING => "store-envelope-structure-publication-fold-duplicate-binding",
    STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_INVALID_DOCUMENT_SET => "store-envelope-structure-publication-fold-invalid-document-set",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_MALFORMED => "store-envelope-installed-structure-carrier-malformed",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_WRONG_SCHEMA => "store-envelope-installed-structure-carrier-wrong-schema",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_SCOPE_MISMATCH => "store-envelope-installed-structure-carrier-scope-mismatch",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_ZERO_EPOCH => "store-envelope-installed-structure-carrier-zero-epoch",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_EPOCH_MISMATCH => "store-envelope-installed-structure-carrier-epoch-mismatch",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_INVALID_GENERATION => "store-envelope-installed-structure-carrier-invalid-generation",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_INVALID_PROJECT => "store-envelope-installed-structure-carrier-invalid-project",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_INVALID_BINDING => "store-envelope-installed-structure-carrier-invalid-binding",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_DUPLICATE_BINDING => "store-envelope-installed-structure-carrier-duplicate-binding",
    STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_INVALID_DOCUMENT_SET => "store-envelope-installed-structure-carrier-invalid-document-set",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_MALFORMED => "store-envelope-retained-projection-carrier-malformed",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_WRONG_SCHEMA => "store-envelope-retained-projection-carrier-wrong-schema",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_SCOPE_MISMATCH => "store-envelope-retained-projection-carrier-scope-mismatch",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_ZERO_EPOCH => "store-envelope-retained-projection-carrier-zero-epoch",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_EPOCH_MISMATCH => "store-envelope-retained-projection-carrier-epoch-mismatch",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_INVALID_GENERATION => "store-envelope-retained-projection-carrier-invalid-generation",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_INVALID_PROJECT => "store-envelope-retained-projection-carrier-invalid-project",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_INVALID_BINDING => "store-envelope-retained-projection-carrier-invalid-binding",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_DUPLICATE_BINDING => "store-envelope-retained-projection-carrier-duplicate-binding",
    STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_INVALID_DOCUMENT_SET => "store-envelope-retained-projection-carrier-invalid-document-set",
    STORE_ENVELOPE_ROUTE_RECEIPT_BODY_CANONICAL => "store-envelope-route-receipt-body-canonical",
    STORE_ENVELOPE_ROUTE_RECEIPT_CONTENT_IDENTITY => "store-envelope-route-receipt-content-identity",
    STORE_ENVELOPE_CONFIRM_LANE_CONTENT_IDENTITY => "store-envelope-confirm-lane-content-identity",
    MLS_COMMIT_PACKAGING_REJECTED_SPACE_ID_EMPTY => "mls-commit-packaging-rejected-space-id-empty",
    MLS_COMMIT_PACKAGING_REJECTED_SCOPE_ID_EMPTY => "mls-commit-packaging-rejected-scope-id-empty",
    MLS_COMMIT_PACKAGING_REJECTED_STREAM_ID_EMPTY => "mls-commit-packaging-rejected-stream-id-empty",
    MLS_COMMIT_PACKAGING_REJECTED_EPOCH_ZERO => "mls-commit-packaging-rejected-epoch-zero",
    MLS_COMMIT_PACKAGING_REJECTED_COMMIT_BYTES_EMPTY => "mls-commit-packaging-rejected-commit-bytes-empty",
    MLS_COMMIT_PACKAGING_REJECTED_WELCOME_TARGET_DEVICE_ID_EMPTY => "mls-commit-packaging-rejected-welcome-target-device-id-empty",
    MLS_COMMIT_PACKAGING_REJECTED_WELCOME_BYTES_EMPTY => "mls-commit-packaging-rejected-welcome-bytes-empty",
    MLS_COMMIT_PACKAGING_REJECTED_REMOVAL_MANIFEST_BYTES_EMPTY => "mls-commit-packaging-rejected-removal-manifest-bytes-empty",
    STORE_AUTHORITY_FILES_TREE_SYNC_SNAPSHOT => "store-authority-files-tree-sync-snapshot",
    STORE_AUTHORITY_FILES_TREE_REPAIR_PROJECTION => "store-authority-files-tree-repair-projection",
    STORE_AUTHORITY_FILES_JOIN_ADOPTION => "store-authority-files-join-adoption",
    SYNC_SOURCE_STORE_AUTHORITY_MLS_KEY_TRUST_BINDING => "sync-source-store-authority-mls-key-trust-binding",
    SYNC_SOURCE_STORE_AUTHORITY_MLS_APPLICATION_NATIVE_STREAM => "sync-source-store-authority-mls-application-native-stream",
    STORE_AUTHORITY_MLS_SELF_COMMIT_PACKAGE => "store-authority-mls-self-commit-package",
    STORE_AUTHORITY_MLS_REMOVAL_COMMIT_PACKAGE => "store-authority-mls-removal-commit-package",
    STORE_AUTHORITY_CONFIRMED_FILE_TREE_DECODE => "store-authority-confirmed-file-tree-decode",
    SYNC_SOURCE_STORE_AUTHORITY_REPLAY_CONTROL_JSON_ENCODE => "sync-source-store-authority-replay-control-json-encode",
    STORE_AUTHORITY_HEAD_ATTESTATION_VALIDATE => "store-authority-head-attestation-validate",
    STORE_OPAQUE_BASELINE_SEQUENCE_MISSING => "store-opaque-baseline-sequence-missing",
    STORE_OPAQUE_BASELINE_SEQUENCE_EMPTY => "store-opaque-baseline-sequence-empty",
    STORE_OPAQUE_BASELINE_SEQUENCE_INVALID_DIGIT => "store-opaque-baseline-sequence-invalid-digit",
    STORE_OPAQUE_BASELINE_SEQUENCE_POSITIVE_OVERFLOW => "store-opaque-baseline-sequence-positive-overflow",
    STORE_OPAQUE_BASELINE_SEQUENCE_NEGATIVE_OVERFLOW => "store-opaque-baseline-sequence-negative-overflow",
    STORE_OPAQUE_BASELINE_SEQUENCE_PARSE_ZERO => "store-opaque-baseline-sequence-parse-zero",
    STORE_OPAQUE_BASELINE_SEQUENCE_UNKNOWN_PARSE => "store-opaque-baseline-sequence-unknown-parse",
    STORE_OPAQUE_BASELINE_SEQUENCE_ZERO => "store-opaque-baseline-sequence-zero",
    SYNC_SOURCE_LIVE_SPAWN_HANDLE => "sync-source-live-spawn-handle",
    SYNC_CAUSE_TOKIO_CONTEXT_MISSING => "sync-cause-tokio-context-missing",
    SYNC_CAUSE_TOKIO_THREAD_LOCAL_DESTROYED => "sync-cause-tokio-thread-local-destroyed",
    SYNC_SOURCE_MLS_HEAD_ATTESTATION_VALIDATE => "sync-source-mls-head-attestation-validate",
    SYNC_SOURCE_RECIPIENT_POOL_STATUS => "sync-source-recipient-pool-status",
    SYNC_SOURCE_RECIPIENT_POOL_PUBLISH => "sync-source-recipient-pool-publish",
    SYNC_SOURCE_MLS_HEAD_ATTESTATION_BINDING_DIGEST => "sync-source-mls-head-attestation-binding-digest",
    SYNC_SOURCE_INVITE_RELAY_NORMALIZE_URL => "sync-source-invite-relay-normalize-url",
    SYNC_SOURCE_INVITE_RELAY_RECIPIENT_IDENTITY_URL => "sync-source-invite-relay-recipient-identity-url",
    SYNC_SOURCE_INVITE_RELAY_ENVELOPE_CLAIM_HANDLE_URL => "sync-source-invite-relay-envelope-claim-handle-url",
    SYNC_SOURCE_INVITE_RELAY_ENVELOPE_CURRENT_ACCOUNT_URL => "sync-source-invite-relay-envelope-current-account-url",
    SYNC_SOURCE_INVITE_RELAY_MARK_CONSUMED_URL => "sync-source-invite-relay-mark-consumed-url",
    SYNC_SOURCE_INVITE_RELAY_DELETE_ENVELOPE_URL => "sync-source-invite-relay-delete-envelope-url",
    SYNC_SOURCE_INVITE_RELAY_RELEASE_OPEN_INVITE_SEAT_URL => "sync-source-invite-relay-release-open-invite-seat-url",
    SYNC_SOURCE_INVITE_RELAY_CLAIM_PACKAGE_LIST_URL => "sync-source-invite-relay-claim-package-list-url",
    SYNC_SOURCE_INVITE_RELAY_ERROR_BODY_READ => "sync-source-invite-relay-error-body-read",
    SYNC_SOURCE_MLS_REMOVAL_MANIFEST_SIGNATURE_VERIFY => "sync-source-mls-removal-manifest-signature-verify",
    SYNC_SOURCE_MEMBERSHIP_CANDIDATE_REMOVAL_MANIFEST_DECODE => "sync-source-membership-candidate-removal-manifest-decode",
    SYNC_SOURCE_MEMBERSHIP_CANDIDATE_WELCOME_ENCODE => "sync-source-membership-candidate-welcome-encode",
    SYNC_SOURCE_LIVE_PAGE_GENERATION => "sync-source-live-page-generation",
    SYNC_SOURCE_PRUNED_PROBE_TIMEOUT => "sync-source-pruned-probe-timeout",
    SYNC_SOURCE_PRUNED_PROBE_ERROR => "sync-source-pruned-probe-error",
    SYNC_SOURCE_JOIN_INSTALL_TIMEOUT => "sync-source-join-install-timeout",
    SYNC_SOURCE_JOIN_INSTALL_ERROR => "sync-source-join-install-error",
    SYNC_SOURCE_JOIN_INSTALL_ATTEMPT => "sync-source-join-install-attempt",
    SYNC_SOURCE_JOIN_PUBLICATION_OVERDUE => "sync-source-join-publication-overdue",
    SYNC_SOURCE_SURFACE_KEYING_ALIGNMENT => "sync-source-surface-keying-alignment",
    SYNC_SOURCE_PRODUCT_SERVICE_GATES_LOCATOR => "sync-source-product-service-gates-locator",
    SYNC_SOURCE_PRODUCT_CONTEXT_LATEST_KEYING => "sync-source-product-context-latest-keying",
    SYNC_SOURCE_REPLAY_LOCAL_ADMISSION_BINDING => "sync-source-replay-local-admission-binding",
    SYNC_SOURCE_REPLAY_REFUSED_ROW_HEADER => "sync-source-replay-refused-row-header",
    SYNC_SOURCE_OUTBOX_DOCUMENT_REAUTHOR => "sync-source-outbox-document-reauthor",
    SYNC_SOURCE_OUTBOX_ENVELOPE_PREPARATION => "sync-source-outbox-envelope-preparation",
    SYNC_SOURCE_OUTBOX_AUTHORITY_VERDICT => "sync-source-outbox-authority-verdict",
    SYNC_OWN_REQUEST_INVALID => "sync-own-request-invalid",
    SYNC_SOURCE_OLDER_EPOCH_AUTHORITY_VERDICT => "sync-source-older-epoch-authority-verdict",
    SYNC_SOURCE_OLDER_EPOCH_DOCUMENT_RESEAL => "sync-source-older-epoch-document-reseal",
    SYNC_SOURCE_RECIPIENT_POOL_TRANSPORT_CONFIG => "sync-source-recipient-pool-transport-config",
    SYNC_SOURCE_RECIPIENT_POOL_PUBLISHED_COUNT => "sync-source-recipient-pool-published-count",
    SYNC_SOURCE_RECIPIENT_POOL_IDENTITY_PUBLICATION => "sync-source-recipient-pool-identity-publication",
    SYNC_SOURCE_RECIPIENT_POOL_KEY_PACKAGE_IDENTITY => "sync-source-recipient-pool-key-package-identity",
    SYNC_SOURCE_UNSENT_WORK_SUMMARY => "sync-source-unsent-work-summary",
    SYNC_SOURCE_DOCUMENT_LANE_BINDING_CONTEXT => "sync-source-document-lane-binding-context",
    SYNC_CAUSE_COMMAND_REASON_MISSING => "sync-cause-command-reason-missing",
    SYNC_SOURCE_MLS_BACKUP_SIGNER_PARSE => "sync-source-mls-backup-signer-parse",
    SYNC_SOURCE_MLS_DEVICE_IDENTITY_SIGNER_GENERATE => "sync-source-mls-device-identity-signer-generate",
    SYNC_SOURCE_MLS_DEVICE_IDENTITY_SIGNER_PARSE => "sync-source-mls-device-identity-signer-parse",
    SYNC_SOURCE_MLS_DEVICE_LEAF_SIGNER_GENERATE => "sync-source-mls-device-leaf-signer-generate",
    SYNC_SOURCE_SEARCH_STALE_TARGETS_LOAD => "sync-source-search-stale-targets-load",
    SYNC_SOURCE_SEARCH_DOCUMENT_TARGET_REINDEX => "sync-source-search-document-target-reindex",
    SYNC_SOURCE_AUTHORITY_PAUSED_GRANTS_OPEN => "sync-source-authority-paused-grants-open",
    SYNC_SOURCE_AUTHORITY_PAUSED_GRANTS_LOAD => "sync-source-authority-paused-grants-load",
    SYNC_SOURCE_AUTHORITY_INVITE_AUTHORITY_NOTIFICATION_LOAD => "sync-source-authority-invite-authority-notification-load",
    SYNC_SOURCE_AUTHORITY_INVITE_NOTIFICATION_RELAY_MATERIAL_LOAD => "sync-source-authority-invite-notification-relay-material-load",
    SYNC_SOURCE_AUTHORITY_INVITE_RECEIVED_NOTIFICATION_RELAY_MATERIAL_LOAD => "sync-source-authority-invite-received-notification-relay-material-load",
    SYNC_SOURCE_AUTHORITY_INVITE_NOTIFICATION_SPACE_LOAD => "sync-source-authority-invite-notification-space-load",
    SYNC_SOURCE_AUTHORITY_FILES_PROVIDER_CONTEXT => "sync-source-authority-files-provider-context",
    SYNC_SOURCE_AUTHORITY_FILES_GRANT_RECORD_LOAD => "sync-source-authority-files-grant-record-load",
    SYNC_SOURCE_AUTHORITY_FILES_SPACE_RECORD_LOAD => "sync-source-authority-files-space-record-load",
    SYNC_SOURCE_AUTHORITY_FILES_MEMBER_RECORD_LOAD => "sync-source-authority-files-member-record-load",
    SYNC_SOURCE_AUTHORITY_FILES_DEVICE_RECORD_LOAD => "sync-source-authority-files-device-record-load",
    SYNC_SOURCE_AUTHORITY_KEYING_ALIGNMENT => "sync-source-authority-keying-alignment",
    SYNC_SOURCE_MLS_JOINER_BOOTSTRAP_TREE_LOAD => "sync-source-mls-joiner-bootstrap-tree-load",
    SYNC_SOURCE_MLS_MEMBER_RETURN_KEY_PACKAGE_IDENTITY => "sync-source-mls-member-return-key-package-identity",
    SYNC_SOURCE_MLS_ADDED_DEVICE_ACCOUNT_BINDING => "sync-source-mls-added-device-account-binding",
    SYNC_SOURCE_MLS_ADDED_DEVICE_IDENTITY => "sync-source-mls-added-device-identity",
    SYNC_SOURCE_ACCOUNT_PICTURE_JPEG_ENCODE => "sync-source-account-picture-jpeg-encode",
    SYNC_CAUSE_FILES_TREE_ADMISSION_INVALID_SCOPE => "sync-cause-files-tree-admission-invalid-scope",
    SYNC_CAUSE_FILES_TREE_ADMISSION_INVALID_RELAY_SEQUENCE => "sync-cause-files-tree-admission-invalid-relay-sequence",
    SYNC_CAUSE_FILES_TREE_ADMISSION_EMPTY_OPAQUE_PAYLOAD => "sync-cause-files-tree-admission-empty-opaque-payload",
    SYNC_CAUSE_FILES_TREE_ADMISSION_MALFORMED_PAYLOAD => "sync-cause-files-tree-admission-malformed-payload",
    SYNC_CAUSE_FILES_TREE_ADMISSION_LABEL_UTF8_INVALID => "sync-cause-files-tree-admission-label-utf8-invalid",
    SYNC_CAUSE_FILES_TREE_ADMISSION_LABEL_UTF8_INCOMPLETE => "sync-cause-files-tree-admission-label-utf8-incomplete",
    SYNC_CAUSE_FILES_TREE_ADMISSION_UNKNOWN_ENVELOPE_KIND => "sync-cause-files-tree-admission-unknown-envelope-kind",
    SYNC_CAUSE_FILES_TREE_ADMISSION_PAYLOAD_ENVELOPE_MISMATCH => "sync-cause-files-tree-admission-payload-envelope-mismatch",
    SYNC_CAUSE_FILES_TREE_ADMISSION_ENVELOPE_KIND_MISMATCH => "sync-cause-files-tree-admission-envelope-kind-mismatch",
    SYNC_SOURCE_FILES_TREE_ADMISSION_PAYLOAD => "sync-source-files-tree-admission-payload",
    SYNC_SOURCE_FILES_TREE_REBIND_PAYLOAD => "sync-source-files-tree-rebind-payload",
    RELAY_HTTP_BODY_READ_NOT_FOUND => "relay-http-body-read-not-found",
    RELAY_HTTP_BODY_READ_PERMISSION_DENIED => "relay-http-body-read-permission-denied",
    RELAY_HTTP_BODY_READ_CONNECTION_REFUSED => "relay-http-body-read-connection-refused",
    RELAY_HTTP_BODY_READ_CONNECTION_RESET => "relay-http-body-read-connection-reset",
    RELAY_HTTP_BODY_READ_HOST_UNREACHABLE => "relay-http-body-read-host-unreachable",
    RELAY_HTTP_BODY_READ_NETWORK_UNREACHABLE => "relay-http-body-read-network-unreachable",
    RELAY_HTTP_BODY_READ_CONNECTION_ABORTED => "relay-http-body-read-connection-aborted",
    RELAY_HTTP_BODY_READ_NOT_CONNECTED => "relay-http-body-read-not-connected",
    RELAY_HTTP_BODY_READ_ADDR_IN_USE => "relay-http-body-read-addr-in-use",
    RELAY_HTTP_BODY_READ_ADDR_NOT_AVAILABLE => "relay-http-body-read-addr-not-available",
    RELAY_HTTP_BODY_READ_NETWORK_DOWN => "relay-http-body-read-network-down",
    RELAY_HTTP_BODY_READ_BROKEN_PIPE => "relay-http-body-read-broken-pipe",
    RELAY_HTTP_BODY_READ_ALREADY_EXISTS => "relay-http-body-read-already-exists",
    RELAY_HTTP_BODY_READ_WOULD_BLOCK => "relay-http-body-read-would-block",
    RELAY_HTTP_BODY_READ_NOT_ADIRECTORY => "relay-http-body-read-not-adirectory",
    RELAY_HTTP_BODY_READ_IS_ADIRECTORY => "relay-http-body-read-is-adirectory",
    RELAY_HTTP_BODY_READ_DIRECTORY_NOT_EMPTY => "relay-http-body-read-directory-not-empty",
    RELAY_HTTP_BODY_READ_READ_ONLY_FILESYSTEM => "relay-http-body-read-read-only-filesystem",
    RELAY_HTTP_BODY_READ_STALE_NETWORK_FILE_HANDLE => "relay-http-body-read-stale-network-file-handle",
    RELAY_HTTP_BODY_READ_INVALID_INPUT => "relay-http-body-read-invalid-input",
    RELAY_HTTP_BODY_READ_INVALID_DATA => "relay-http-body-read-invalid-data",
    RELAY_HTTP_BODY_READ_TIMED_OUT => "relay-http-body-read-timed-out",
    RELAY_HTTP_BODY_READ_WRITE_ZERO => "relay-http-body-read-write-zero",
    RELAY_HTTP_BODY_READ_STORAGE_FULL => "relay-http-body-read-storage-full",
    RELAY_HTTP_BODY_READ_NOT_SEEKABLE => "relay-http-body-read-not-seekable",
    RELAY_HTTP_BODY_READ_QUOTA_EXCEEDED => "relay-http-body-read-quota-exceeded",
    RELAY_HTTP_BODY_READ_FILE_TOO_LARGE => "relay-http-body-read-file-too-large",
    RELAY_HTTP_BODY_READ_RESOURCE_BUSY => "relay-http-body-read-resource-busy",
    RELAY_HTTP_BODY_READ_EXECUTABLE_FILE_BUSY => "relay-http-body-read-executable-file-busy",
    RELAY_HTTP_BODY_READ_DEADLOCK => "relay-http-body-read-deadlock",
    RELAY_HTTP_BODY_READ_CROSSES_DEVICES => "relay-http-body-read-crosses-devices",
    RELAY_HTTP_BODY_READ_TOO_MANY_LINKS => "relay-http-body-read-too-many-links",
    RELAY_HTTP_BODY_READ_INVALID_FILENAME => "relay-http-body-read-invalid-filename",
    RELAY_HTTP_BODY_READ_ARGUMENT_LIST_TOO_LONG => "relay-http-body-read-argument-list-too-long",
    RELAY_HTTP_BODY_READ_INTERRUPTED => "relay-http-body-read-interrupted",
    RELAY_HTTP_BODY_READ_UNSUPPORTED => "relay-http-body-read-unsupported",
    RELAY_HTTP_BODY_READ_UNEXPECTED_EOF => "relay-http-body-read-unexpected-eof",
    RELAY_HTTP_BODY_READ_OUT_OF_MEMORY => "relay-http-body-read-out-of-memory",
    RELAY_HTTP_BODY_READ_OTHER => "relay-http-body-read-other",
    RELAY_HTTP_BODY_READ_UNKNOWN => "relay-http-body-read-unknown",
    RELAY_WS_CONNECT_WAIT_TIMEOUT => "relay-ws-connect-wait-timeout",
    RELAY_WS_CONNECT_WAIT_DISCONNECTED => "relay-ws-connect-wait-disconnected",
    SYNC_SOURCE_REPLAY_AUTHORITY_VERDICT => "sync-source-replay-authority-verdict",
    DOCUMENT_REFUSAL_HEADER_JSON_IO => "document-refusal-header-json-io",
    DOCUMENT_REFUSAL_HEADER_JSON_SYNTAX => "document-refusal-header-json-syntax",
    DOCUMENT_REFUSAL_HEADER_JSON_DATA => "document-refusal-header-json-data",
    DOCUMENT_REFUSAL_HEADER_JSON_EOF => "document-refusal-header-json-eof",
    SYNC_SOURCE_MLS_OPENED_CONTROL_CONTENT_IDENTITY => "sync-source-mls-opened-control-content-identity",
    SYNC_SOURCE_MLS_APPLICATION_NATIVE_STREAM_LOAD => "sync-source-mls-application-native-stream-load",
    SYNC_SOURCE_MLS_APPLICATION_HEAD_DIGEST => "sync-source-mls-application-head-digest",
    SYNC_SOURCE_SPACES_INVITE_CANONICAL_BINDING => "sync-source-spaces-invite-canonical-binding",
    SYNC_SOURCE_SPACES_UNSELECTED_READ_GRANT => "sync-source-spaces-unselected-read-grant",
    INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_DECRYPTION_FAILED => "invites-recipient-display-seal-crypto-decryption-failed",
    INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_ENCRYPTION_FAILED => "invites-recipient-display-seal-crypto-encryption-failed",
    INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_INVALID_REQUEST => "invites-recipient-display-seal-crypto-invalid-request",
    INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_MALFORMED_ENCODING => "invites-recipient-display-seal-crypto-malformed-encoding",
    INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_WRONG_RECIPIENT => "invites-recipient-display-seal-crypto-wrong-recipient",
    INVITES_CROSS_ACCOUNT_CLAIM_MALFORMED_ENCODING => "invites-cross-account-claim-malformed-encoding",
    INVITES_CROSS_ACCOUNT_CLAIM_UNSUPPORTED_VERSION => "invites-cross-account-claim-unsupported-version",
    INVITES_CROSS_ACCOUNT_CLAIM_EMPTY_FIELD => "invites-cross-account-claim-empty-field",
    INVITES_CROSS_ACCOUNT_CLAIM_SIGNATURE_INVALID => "invites-cross-account-claim-signature-invalid",
    AVATAR_COMMIT_ASSET_SAVE => "avatar-commit-asset-save",
    AVATAR_IMAGE_DECODER_CREATE => "avatar-image-decoder-create",
    AVATAR_IMAGE_FORMAT_GUESS => "avatar-image-format-guess",
    AVATAR_IMAGE_ORIENTATION_READ => "avatar-image-orientation-read",
    AVATAR_IMAGE_PIXELS_DECODE => "avatar-image-pixels-decode",
    AVATAR_PICK_FILE_METADATA => "avatar-pick-file-metadata",
    AVATAR_PICK_FILE_READ => "avatar-pick-file-read",
    AVATAR_PREVIEW_JPEG_ENCODE => "avatar-preview-jpeg-encode",
    AVATAR_RECROP_ASSET_READ => "avatar-recrop-asset-read",
    AVATAR_REMOVE_ASSET_DELETE => "avatar-remove-asset-delete",
    AVATAR_STATUS_ACCOUNT_READ => "avatar-status-account-read",
    AVATAR_STATUS_ASSET_READ => "avatar-status-asset-read",
    CLOUD_SESSION_COMPLETION_REQUEST_SEND => "cloud-session-completion-request-send",
    CLOUD_SESSION_COMPLETION_RESPONSE_DECODE => "cloud-session-completion-response-decode",
    CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_BODY => "cloud-session-completion-response-decode-body",
    CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_CONNECT => "cloud-session-completion-response-decode-connect",
    CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_DECODE => "cloud-session-completion-response-decode-decode",
    CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_OTHER => "cloud-session-completion-response-decode-other",
    CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_REDIRECT => "cloud-session-completion-response-decode-redirect",
    CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_REQUEST => "cloud-session-completion-response-decode-request",
    CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_TIMEOUT => "cloud-session-completion-response-decode-timeout",
    CLOUD_SESSION_INSTALL_AUTHORITY_TRANSITION => "cloud-session-install-authority-transition",
    CLOUD_SESSION_INSTALL_HEADERS => "cloud-session-install-headers",
    CLOUD_SESSION_INSTALL_RELAY_CONFIG => "cloud-session-install-relay-config",
    CLOUD_SESSION_MEMBERSHIP_BASE_URL_PARSE => "cloud-session-membership-base-url-parse",
    CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ => "cloud-session-membership-response-body-read",
    CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_BODY => "cloud-session-membership-response-body-read-transport-body",
    CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_CONNECT => "cloud-session-membership-response-body-read-transport-connect",
    CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_DECODE => "cloud-session-membership-response-body-read-transport-decode",
    CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_OTHER => "cloud-session-membership-response-body-read-transport-other",
    CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_REDIRECT => "cloud-session-membership-response-body-read-transport-redirect",
    CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_REQUEST => "cloud-session-membership-response-body-read-transport-request",
    CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_TIMEOUT => "cloud-session-membership-response-body-read-transport-timeout",
    CLOUD_SESSION_REFRESH_RELAY_CONFIG => "cloud-session-refresh-relay-config",
    CLOUD_SESSION_RESTORE_HEADERS => "cloud-session-restore-headers",
    CLOUD_SESSION_RESTORE_RELAY_CONFIG => "cloud-session-restore-relay-config",
    IDENTITY_PUBLICATION_ATTACH_COUNTERSIGNATURE => "identity-publication-attach-countersignature",
    IDENTITY_PUBLICATION_BASE_URL_PARSE => "identity-publication-base-url-parse",
    IDENTITY_PUBLICATION_EXTRACT_COUNTERSIGNATURE => "identity-publication-extract-countersignature",
    IDENTITY_PUBLICATION_EXTRACT_ISSUER => "identity-publication-extract-issuer",
    IDENTITY_PUBLICATION_FETCH_URL_PARSE => "identity-publication-fetch-url-parse",
    IDENTITY_PUBLICATION_ISSUE_SELF_SIGNED => "identity-publication-issue-self-signed",
    IDENTITY_PUBLICATION_MARK_FAILED_STORE_WRITE => "identity-publication-mark-failed-store-write",
    IDENTITY_PUBLICATION_MARK_PUBLISHED_STORE_WRITE => "identity-publication-mark-published-store-write",
    IDENTITY_PUBLICATION_PUBLISH_URL_PARSE => "identity-publication-publish-url-parse",
    IDENTITY_PUBLICATION_RESOLVE_URL_PARSE => "identity-publication-resolve-url-parse",
    IDENTITY_PUBLICATION_SNAPSHOT_STORE_READ => "identity-publication-snapshot-store-read",
    IDENTITY_PUBLICATION_VERIFY_ARCHIVED_FALLBACK => "identity-publication-verify-archived-fallback",
    INVITES_CLAIMED_PROCESS_EVENT_ID => "invites-claimed-process-event-id",
    INVITES_CLAIM_AWAITING_LOAD => "invites-claim-awaiting-load",
    INVITES_CLAIM_PROCESS_EVENT_ID => "invites-claim-process-event-id",
    INVITES_COMPLETED_JOIN_CONTEXT => "invites-completed-join-context",
    INVITES_COMPLETED_JOIN_DEVICE => "invites-completed-join-device",
    INVITES_DELIVERED_CLAIM_PARSE => "invites-delivered-claim-parse",
    INVITES_DELIVERED_CLAIM_SIBLINGS_PARSE => "invites-delivered-claim-siblings-parse",
    INVITES_DISCOVERY_ACCOUNT_LIST => "invites-discovery-account-list",
    INVITES_DISCOVERY_CLAIM_HANDLE_LIST => "invites-discovery-claim-handle-list",
    INVITES_DISCOVERY_ENVELOPE_ACK => "invites-discovery-envelope-ack",
    INVITES_DISCOVERY_RELAY_CREATE => "invites-discovery-relay-create",
    INVITES_EXPIRY_INVITES_LOAD => "invites-expiry-invites-load",
    INVITES_EXPIRY_INVITE_EXPIRE => "invites-expiry-invite-expire",
    INVITES_EXPIRY_JOB_LIST => "invites-expiry-job-list",
    INVITES_EXPIRY_LAPSED_LOAD => "invites-expiry-lapsed-load",
    INVITES_EXPIRY_ROSTER_AUTHORITY => "invites-expiry-roster-authority",
    INVITE_UPLOAD_ISSUANCE_EXISTING_INVITE_LOAD => "invite-upload-issuance-existing-invite-load",
    INVITE_UPLOAD_ISSUANCE_OPTIONAL_TRANSPORT => "invite-upload-issuance-optional-transport",
    INVITE_UPLOAD_ISSUANCE_SCOPE_ENTER => "invite-upload-issuance-scope-enter",
    INVITES_JOIN_ATTENTION_RETRY => "invites-join-attention-retry",
    INVITES_JOIN_CANDIDATE_KEY_PACKAGE => "invites-join-candidate-key-package",
    INVITES_JOIN_REGISTRATION_PACKAGE_PARSE => "invites-join-registration-package-parse",
    INVITES_NEXT_CLAIM_INVITE_LOAD => "invites-next-claim-invite-load",
    INVITES_PENDING_RECIPIENT_MATERIAL_LOAD => "invites-pending-recipient-material-load",
    INVITES_PENDING_RECIPIENT_PARSE => "invites-pending-recipient-parse",
    INVITE_UPLOAD_PRE_ADMITTED_CLAIM_SAVE => "invite-upload-pre-admitted-claim-save",
    INVITES_PRE_ADMITTED_DEVICE_LOOKUP => "invites-pre-admitted-device-lookup",
    INVITES_PRE_ADMITTED_READER_CREATE => "invites-pre-admitted-reader-create",
    INVITE_UPLOAD_RECIPIENT_ACCOUNT_RESOLVE => "invite-upload-recipient-account-resolve",
    INVITE_UPLOAD_RECIPIENT_ASSERTION_VERIFY => "invite-upload-recipient-assertion-verify",
    INVITES_RECIPIENT_CLAIM_ISSUE => "invites-recipient-claim-issue",
    INVITES_RECIPIENT_CLAIM_UPLOAD_LIST => "invites-recipient-claim-upload-list",
    INVITES_RECIPIENT_DELIVERED_PARSE => "invites-recipient-delivered-parse",
    INVITES_RECIPIENT_DISPLAY_SEAL => "invites-recipient-display-seal",
    INVITES_RECIPIENT_EXISTING_INTENT => "invites-recipient-existing-intent",
    INVITES_RECIPIENT_EXISTING_KEY_IDENTITY => "invites-recipient-existing-key-identity",
    INVITES_RECIPIENT_EXISTING_MATERIAL_LOAD => "invites-recipient-existing-material-load",
    INVITES_RECIPIENT_INVITER_PIN_LOAD => "invites-recipient-inviter-pin-load",
    INVITES_RECIPIENT_INVITE_LOAD => "invites-recipient-invite-load",
    INVITE_UPLOAD_RECIPIENT_KEY_CONSUME => "invite-upload-recipient-key-consume",
    INVITES_RECIPIENT_KEY_GENERATE => "invites-recipient-key-generate",
    INVITES_RECIPIENT_KEY_PACKAGE_LOAD => "invites-recipient-key-package-load",
    INVITES_RECIPIENT_POOL_KEY_IDENTITY => "invites-recipient-pool-key-identity",
    INVITES_RECIPIENT_PROFILE_LOAD => "invites-recipient-profile-load",
    INVITES_RECIPIENT_SCOPE_INVITE_LOAD => "invites-recipient-scope-invite-load",
    INVITES_RETURNING_MEMBER_KEY_PACKAGE => "invites-returning-member-key-package",
    INVITES_SETTLEMENT_ACCEPTANCE_VALIDATE => "invites-settlement-acceptance-validate",
    INVITES_SETTLEMENT_ADMISSION_INVITE_LOAD => "invites-settlement-admission-invite-load",
    INVITES_SETTLEMENT_COMPETING_CANDIDATE_LOAD => "invites-settlement-competing-candidate-load",
    INVITES_SETTLEMENT_COMPETING_JOBS_LOAD => "invites-settlement-competing-jobs-load",
    INVITES_SETTLEMENT_REJECTED_INVITE_LOAD => "invites-settlement-rejected-invite-load",
    INVITES_SETTLEMENT_REJECTION_LOAD => "invites-settlement-rejection-load",
    INVITES_SETTLEMENT_STAGED_INVITE_LOAD => "invites-settlement-staged-invite-load",
    SYNC_CAUSE_AUTHORING_EPOCH_MISMATCH => "sync-cause-authoring-epoch-mismatch",
    SYNC_CAUSE_AUTHORING_LANE_SEQUENCE_ZERO => "sync-cause-authoring-lane-sequence-zero",
    SYNC_CAUSE_AUTHORING_LOGICAL_SEQUENCE_ZERO => "sync-cause-authoring-logical-sequence-zero",
    SYNC_CAUSE_AUTHORING_SCOPE_MISMATCH => "sync-cause-authoring-scope-mismatch",
    SYNC_CAUSE_AUTHORING_SEQUENCE_ZERO => "sync-cause-authoring-sequence-zero",
    SYNC_CAUSE_AUTHORING_STREAM_MISMATCH => "sync-cause-authoring-stream-mismatch",
    SYNC_CAUSE_RECEIVE_DERIVED_SPACE_MISMATCH => "sync-cause-receive-derived-space-mismatch",
    SYNC_CAUSE_RECEIVE_DERIVED_STREAM_MISMATCH => "sync-cause-receive-derived-stream-mismatch",
    SYNC_CAUSE_RECEIVE_EXPECTED_SPACE_EMPTY => "sync-cause-receive-expected-space-empty",
    SYNC_CAUSE_RECEIVE_LANE_SPACE_MISMATCH => "sync-cause-receive-lane-space-mismatch",
    SYNC_CAUSE_RECEIVE_NATIVE_STREAM_ALIAS => "sync-cause-receive-native-stream-alias",
    SYNC_CAUSE_RECEIVE_STORED_SCOPE_MISMATCH => "sync-cause-receive-stored-scope-mismatch",
    SYNC_CAUSE_RECEIVE_STORED_SPACE_MISMATCH => "sync-cause-receive-stored-space-mismatch",
    SYNC_CAUSE_RECEIVE_STORED_STREAM_MISMATCH => "sync-cause-receive-stored-stream-mismatch",
    SYNC_CAUSE_SELECTED_GRANT_ROUTE_UNBOUND => "sync-cause-selected-grant-route-unbound",
    SYNC_CAUSE_SELECTED_GRANT_SCOPE_MISMATCH => "sync-cause-selected-grant-scope-mismatch",
    SYNC_CAUSE_SPACE_AUTHORITY_ABSENT => "sync-cause-space-authority-absent",

    SYNC_SOURCE_MLS_RECEIPT_LOCAL_PUBLISH_RECEIPT_1 => "sync-source-mls-receipt-local-publish-receipt-1",
    SYNC_SOURCE_DOCUMENT_RESULT_DOCUMENT_HEAD_CONTINUITY_1 => "sync-source-document-result-document-head-continuity-1",
    SYNC_SOURCE_DOCUMENT_RESULT_DOCUMENT_LANE_SELF_PUBLISH_RECEIPT_1 => "sync-source-document-result-document-lane-self-publish-receipt-1",
    SYNC_SOURCE_PERSIST_RESULT_KEYING_EPOCH_CHECK_1 => "sync-source-persist-result-keying-epoch-check-1",
    SYNC_SOURCE_PERSIST_RESULT_AUTHORITY_LOAD_1 => "sync-source-persist-result-authority-load-1",
    SYNC_SOURCE_PERSIST_RESULT_CONTROL_CURSOR_1 => "sync-source-persist-result-control-cursor-1",
    SYNC_SOURCE_PERSIST_RESULT_APPLICATION_AUTHORITY_1 => "sync-source-persist-result-application-authority-1",
    SYNC_SOURCE_PERSIST_RESULT_CONTROL_COMMIT_1 => "sync-source-persist-result-control-commit-1",
    SYNC_SOURCE_PERSIST_RESULT_APPLICATION_AUTHORITY_2 => "sync-source-persist-result-application-authority-2",
    SYNC_SOURCE_PERSIST_RESULT_DELETED_STREAM_CHECK_1 => "sync-source-persist-result-deleted-stream-check-1",
    SYNC_SOURCE_PERSIST_RESULT_DELETED_STREAM_COMMIT_1 => "sync-source-persist-result-deleted-stream-commit-1",
    SYNC_SOURCE_PERSIST_RESULT_REMOVAL_CUTOFF_REQUIRED_1 => "sync-source-persist-result-removal-cutoff-required-1",
    SYNC_SOURCE_PERSIST_RESULT_REMOVAL_CUTOFF_REQUIRED_2 => "sync-source-persist-result-removal-cutoff-required-2",
    SYNC_SOURCE_PERSIST_RESULT_FILES_TREE_COMMIT_1 => "sync-source-persist-result-files-tree-commit-1",
    SYNC_SOURCE_PERSIST_RESULT_PROJECTION_COMMIT_1 => "sync-source-persist-result-projection-commit-1",
    SYNC_SOURCE_PERSIST_RESULT_UPDATE_COMMIT_1 => "sync-source-persist-result-update-commit-1",
    SYNC_SOURCE_FETCH_RESULT_NATIVE_HEAD_CONTINUITY_1 => "sync-source-fetch-result-native-head-continuity-1",
    SYNC_SOURCE_FETCH_RESULT_HISTORY_GENERATION_1 => "sync-source-fetch-result-history-generation-1",
    SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_1 => "sync-source-fetch-result-generation-check-1",
    SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_2 => "sync-source-fetch-result-generation-check-2",
    SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_5 => "sync-source-fetch-result-generation-check-5",
    SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_3 => "sync-source-fetch-result-generation-check-3",
    SYNC_SOURCE_FETCH_RESULT_HISTORY_GENERATION_2 => "sync-source-fetch-result-history-generation-2",
    SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_4 => "sync-source-fetch-result-generation-check-4",
    SYNC_SOURCE_FETCH_RESULT_ACCOUNT_AUTHORITY_1 => "sync-source-fetch-result-account-authority-1",
    SYNC_SOURCE_FETCH_RESULT_AUTHORITY_COORDINATE_1 => "sync-source-fetch-result-authority-coordinate-1",
    SYNC_SOURCE_REPLAY_NATIVE_AUTHOR_OPEN => "sync-source-replay-native-author-open",
    SYNC_SOURCE_REPLAY_RETAINED_AUTHOR_AUTHENTICATE => "sync-source-replay-retained-author-authenticate",
    SYNC_SOURCE_INVITE_PROGRESS_OBSERVE_WORK => "sync-source-invite-progress-observe-work",


    SYNC_CAUSE_LIVE_SESSION_DISCONNECTED => "sync-cause-live-session-disconnected",
    SYNC_SOURCE_EAGER_LIVE_SESSION_DISCONNECTED => "sync-source-eager-live-session-disconnected",
    SYNC_SOURCE_EAGER_LIVE_ACTOR_UNAVAILABLE => "sync-source-eager-live-actor-unavailable",
    SYNC_SOURCE_EAGER_LOAD_AUTHORITY => "sync-source-eager-load-authority",
    SYNC_SOURCE_EAGER_AUTHOR_GRANT => "sync-source-eager-author-grant",
    SYNC_SOURCE_EAGER_CLAIM_CLOCK => "sync-source-eager-claim-clock",
    SYNC_CAUSE_CLAIM_ROW_UNAVAILABLE => "sync-cause-claim-row-unavailable",
    SYNC_SOURCE_EAGER_CLAIM_NOT_AVAILABLE => "sync-source-eager-claim-not-available",
    SYNC_SOURCE_EAGER_REFUSED_SETTLEMENT => "sync-source-eager-refused-settlement",
    SYNC_SOURCE_EAGER_ACKNOWLEDGED_SETTLEMENT => "sync-source-eager-acknowledged-settlement",
    SYNC_SOURCE_EAGER_LOST_PUBLISH_SETTLEMENT => "sync-source-eager-lost-publish-settlement",
    SYNC_SOURCE_EAGER_WAIT_SETTLEMENT => "sync-source-eager-wait-settlement",
    SYNC_CAUSE_EAGER_SETTLEMENT_FAILED => "sync-cause-eager-settlement-failed",
    SYNC_SOURCE_EAGER_CONFIRMATION_UNSETTLED => "sync-source-eager-confirmation-unsettled",
    SYNC_CAUSE_EAGER_TRANSMISSION_UNSETTLED => "sync-cause-eager-transmission-unsettled",
    SYNC_SOURCE_EAGER_TRANSMISSION_UNSETTLED => "sync-source-eager-transmission-unsettled",
    SYNC_SOURCE_EAGER_SENDER_STATE_READ => "sync-source-eager-sender-state-read",
    SYNC_SOURCE_EAGER_CLAIM_STORE => "sync-source-eager-claim-store",
    SYNC_SOURCE_EAGER_FENCE_BEFORE_TRANSPORT => "sync-source-eager-fence-before-transport",
    SYNC_SOURCE_EAGER_FENCE_AFTER_TRANSPORT_CHECKOUT => "sync-source-eager-fence-after-transport-checkout",
    SYNC_SOURCE_EAGER_FENCE_AFTER_PUBLISH => "sync-source-eager-fence-after-publish",
    SYNC_SOURCE_EAGER_PREPARE_TRANSMISSION_STORE => "sync-source-eager-prepare-transmission-store",
    SYNC_CAUSE_TRANSMISSION_PREPARATION_REFUSED => "sync-cause-transmission-preparation-refused",
    SYNC_CAUSE_TRANSMISSION_PREPARATION_UNAVAILABLE => "sync-cause-transmission-preparation-unavailable",
    SYNC_SOURCE_EAGER_PREPARATION_UNSETTLED => "sync-source-eager-preparation-unsettled",
    SYNC_CAUSE_SETTLEMENT_RESOLUTION_ABSENT => "sync-cause-settlement-resolution-absent",
    SYNC_SOURCE_EAGER_SETTLEMENT_RESOLUTION_ABSENT => "sync-source-eager-settlement-resolution-absent",
    SYNC_SOURCE_EAGER_SETTLEMENT_STORE => "sync-source-eager-settlement-store",
    SYNC_CAUSE_CLOUD_MISSING => "sync-cause-cloud-missing",
    SYNC_CAUSE_CLOUD_EXPIRED => "sync-cause-cloud-expired",
    SYNC_CAUSE_CLOUD_REFRESH_UNAVAILABLE => "sync-cause-cloud-refresh-unavailable",
    SYNC_CAUSE_CLOUD_HARD_DENIED => "sync-cause-cloud-hard-denied",
    SYNC_CAUSE_CLOUD_ACCOUNT_LINK_REQUIRED => "sync-cause-cloud-account-link-required",
    SYNC_CAUSE_CLOUD_VERIFICATION_REQUIRED => "sync-cause-cloud-verification-required",
    SYNC_CAUSE_CLOUD_INVALID_CREDENTIAL => "sync-cause-cloud-invalid-credential",
    SYNC_CAUSE_CLOUD_STALE_REFRESH => "sync-cause-cloud-stale-refresh",
    SYNC_CAUSE_CLOUD_STALE_REQUEST => "sync-cause-cloud-stale-request",

    SYNC_CAUSE_START_LOCAL_STORE_NOT_OPEN => "sync-cause-start-local-store-not-open",
    SYNC_CAUSE_START_INVALID_SYNC_LOCATOR => "sync-cause-start-invalid-sync-locator",
    SYNC_CAUSE_START_ACCOUNT_BINDING_REQUIRED => "sync-cause-start-account-binding-required",
    SYNC_CAUSE_START_SPACE_GRANT_REQUIRED => "sync-cause-start-space-grant-required",
    SYNC_CAUSE_START_SPACE_CAPABILITY_REQUIRED => "sync-cause-start-space-capability-required",
    SYNC_CAUSE_START_RUNTIME_MATERIAL_REQUIRED => "sync-cause-start-runtime-material-required",
    SYNC_CAUSE_START_SPACE_GRANT_MISMATCH => "sync-cause-start-space-grant-mismatch",
    SYNC_CAUSE_START_SPACE_CAPABILITY_MISMATCH => "sync-cause-start-space-capability-mismatch",
    SYNC_CAUSE_START_RUNTIME_MATERIAL_MISMATCH => "sync-cause-start-runtime-material-mismatch",
    SYNC_CAUSE_START_SYNC_KEYING_STATE_MISMATCH => "sync-cause-start-sync-keying-state-mismatch",
    SYNC_CAUSE_START_SYNC_AUTHORITY_REQUIRED => "sync-cause-start-sync-authority-required",
    SYNC_CAUSE_START_ACCEPTED_EPOCH_MISMATCH => "sync-cause-start-accepted-epoch-mismatch",
    SYNC_CAUSE_START_RUNTIME_PAUSED => "sync-cause-start-runtime-paused",
    SYNC_CAUSE_START_SCOPE_SYNC_BUSY => "sync-cause-start-scope-sync-busy",
    SYNC_CAUSE_START_ACCOUNT_VERIFICATION_REQUIRED => "sync-cause-start-account-verification-required",
    SYNC_CAUSE_START_ACCOUNT_VERIFICATION_UNAVAILABLE => "sync-cause-start-account-verification-unavailable",
    SYNC_CAUSE_START_ACCOUNT_FROZEN => "sync-cause-start-account-frozen",
    SYNC_CAUSE_START_ACCOUNT_SESSION_INVALID => "sync-cause-start-account-session-invalid",
    SYNC_CAUSE_START_ACCOUNT_SESSION_EXPIRED => "sync-cause-start-account-session-expired",
    SYNC_CAUSE_ACCOUNT_BINDING_POISONED => "sync-cause-account-binding-poisoned",
    SYNC_SOURCE_SPACE_AUTHORIZED_STRUCTURE_MUTATION_CONTEXT_ACCOUNT_BINDING_POISONED_1 => "sync-source-space-authorized-structure-mutation-context-account-binding-poisoned-1",
    SYNC_CAUSE_SPACE_GRANT_ABSENT => "sync-cause-space-grant-absent",
    SYNC_SOURCE_SPACE_RECONCILE_SURFACE_BINDINGS_FOR_SPACE_INNER_SPACE_GRANT_ABSENT_1 => "sync-source-space-reconcile-surface-bindings-for-space-inner-space-grant-absent-1",
    SYNC_CAUSE_ACCOUNT_BINDING_ABSENT => "sync-cause-account-binding-absent",
    SYNC_SOURCE_SPACE_AUTHORIZED_STRUCTURE_MUTATION_CONTEXT_ACCOUNT_BINDING_ABSENT_1 => "sync-source-space-authorized-structure-mutation-context-account-binding-absent-1",
    SYNC_SOURCE_SPACE_VALIDATE_STRUCTURE_PUBLISH_CONTEXT_SPACE_GRANT_ABSENT_1 => "sync-source-space-validate-structure-publish-context-space-grant-absent-1",
    SYNC_SOURCE_MLS_LOCAL_AUTHORIZE_LOCAL_PUBLISH_FOR_GRANT_ACCOUNT_BINDING_POISONED_1 => "sync-source-mls-local-authorize-local-publish-for-grant-account-binding-poisoned-1",
    SYNC_CAUSE_SELECTION_POISONED => "sync-cause-selection-poisoned",
    SYNC_SOURCE_MLS_LOCAL_SELECT_GRANT_SELECTION_POISONED_1 => "sync-source-mls-local-select-grant-selection-poisoned-1",
    SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_CRYPTO_AUTHORING_1 => "sync-source-mls-local-author-application-crypto-authoring-1",
    SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_CRYPTO_AUTHORING_2 => "sync-source-mls-local-author-application-crypto-authoring-2",
    SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_BOUND_LEAF_APPLICATION_1 => "sync-source-mls-local-author-application-bound-leaf-application-1",
    SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_HEADER_JSON_1 => "sync-source-mls-local-author-application-header-json-1",
    SYNC_SOURCE_MLS_LOCAL_AUTHORIZE_LOCAL_PUBLISH_FOR_GRANT_ACCOUNT_BINDING_ABSENT_1 => "sync-source-mls-local-authorize-local-publish-for-grant-account-binding-absent-1",
    SYNC_SOURCE_MLS_LOCAL_TRANSPORT_GRANT_FOR_LOCAL_UPDATE_SPACE_GRANT_ABSENT_1 => "sync-source-mls-local-transport-grant-for-local-update-space-grant-absent-1",
    SYNC_SOURCE_MLS_LOCAL_NATIVE_STREAM_AUTHORITY_ABSENT_1 => "sync-source-mls-local-native-stream-authority-absent-1",
    SYNC_CAUSE_SELECTED_GRANT_ABSENT => "sync-cause-selected-grant-absent",
    SYNC_SOURCE_MLS_LOCAL_SELECT_GRANT_SELECTED_GRANT_ABSENT_1 => "sync-source-mls-local-select-grant-selected-grant-absent-1",
    SYNC_SOURCE_MLS_LOCAL_SELECT_GRANT_SELECTED_GRANT_SCOPE_OR_ROUTE_MISMATCH_1 => "sync-source-mls-local-select-grant-selected-grant-scope-or-route-mismatch-1",
    SYNC_CAUSE_REQUESTED_SCOPE_MISMATCH => "sync-cause-requested-scope-mismatch",
    SYNC_SOURCE_MLS_LOCAL_TRANSPORT_GRANT_FOR_LOCAL_UPDATE_REQUESTED_SCOPE_MISMATCH_1 => "sync-source-mls-local-transport-grant-for-local-update-requested-scope-mismatch-1",
    SYNC_CAUSE_PUBLISH_GRANT_ABSENT => "sync-cause-publish-grant-absent",
    SYNC_SOURCE_MLS_LOCAL_PREPARE_UPDATE_PUBLISH_GRANT_ABSENT_1 => "sync-source-mls-local-prepare-update-publish-grant-absent-1",
    SYNC_SOURCE_MLS_LOCAL_PREPARE_ENVELOPE_COORDINATE_REFUSAL_1 => "sync-source-mls-local-prepare-envelope-coordinate-refusal-1",
    SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_COORDINATE_REFUSAL_1 => "sync-source-mls-local-author-application-coordinate-refusal-1",
    SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_COORDINATE_REFUSAL_2 => "sync-source-mls-local-author-application-coordinate-refusal-2",
    SYNC_SOURCE_MLS_CONTROL_PREPARE_EPOCH_ACCOUNT_BINDING_POISONED_1 => "sync-source-mls-control-prepare-epoch-account-binding-poisoned-1",
    SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_ACCOUNT_BINDING_POISONED_1 => "sync-source-mls-control-author-runtime-control-envelope-account-binding-poisoned-1",
    SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_CRYPTO_AUTHORING_1 => "sync-source-mls-control-author-runtime-control-envelope-crypto-authoring-1",
    SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_CRYPTO_AUTHORING_2 => "sync-source-mls-control-author-runtime-control-envelope-crypto-authoring-2",
    SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_CRYPTO_AUTHORING_3 => "sync-source-mls-control-author-runtime-control-envelope-crypto-authoring-3",
    SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_HEADER_JSON_1 => "sync-source-mls-control-author-runtime-control-envelope-header-json-1",
    SYNC_SOURCE_MLS_CONTROL_PREPARE_EPOCH_ACCOUNT_BINDING_ABSENT_1 => "sync-source-mls-control-prepare-epoch-account-binding-absent-1",
    SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_ACCOUNT_BINDING_ABSENT_1 => "sync-source-mls-control-author-runtime-control-envelope-account-binding-absent-1",
    SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_COORDINATE_REFUSAL_1 => "sync-source-mls-control-author-runtime-control-envelope-coordinate-refusal-1",
    SYNC_SOURCE_REPLAY_APPLY_SCHEDULED_NATIVE_REPLAY_ENVELOPE_CAPABILITY_AUTHORIZATION_1 => "sync-source-replay-apply-scheduled-native-replay-envelope-capability-authorization-1",
    SYNC_SOURCE_REPLAY_PLAN_NATIVE_LANE_CAPABILITY_AUTHORIZATION_1 => "sync-source-replay-plan-native-lane-capability-authorization-1",
    SYNC_SOURCE_REPLAY_AFTER_KEYING_CATCHUP_CAPABILITY_AUTHORIZATION_1 => "sync-source-replay-after-keying-catchup-capability-authorization-1",
    SYNC_SOURCE_REPLAY_AFTER_KEYING_CATCHUP_OUTER_STREAM_LOOKUP_1 => "sync-source-replay-after-keying-catchup-outer-stream-lookup-1",
    SYNC_SOURCE_CYCLE_RUN_ORDERED_SYNC_CYCLE_IN_SCOPE_ASYNC_OUTER_STREAM_LOOKUP_1 => "sync-source-cycle-run-ordered-sync-cycle-in-scope-async-outer-stream-lookup-1",
    SYNC_SOURCE_OUTBOX_DRAIN_GENERATION_CAPABILITY_AUTHORIZATION_1 => "sync-source-outbox-drain-generation-capability-authorization-1",
    SYNC_SOURCE_DOCUMENT_REPLAY_FOR_GENERATION_CAPABILITY_AUTHORIZATION_1 => "sync-source-document-replay-for-generation-capability-authorization-1",
    SYNC_SOURCE_DOCUMENT_REPLAY_RECEIVE_AUTHORITY_CAPABILITY_AUTHORIZATION_1 => "sync-source-document-replay-receive-authority-capability-authorization-1",
    SYNC_SOURCE_DOCUMENT_REPLAY_RECEIVE_AUTHORITY_COORDINATE_REFUSAL_1 => "sync-source-document-replay-receive-authority-coordinate-refusal-1",
    SYNC_SOURCE_DOCUMENT_REPLAY_RECEIVE_AUTHORITY_COORDINATE_REFUSAL_2 => "sync-source-document-replay-receive-authority-coordinate-refusal-2",
    SYNC_SOURCE_DOCUMENT_REPLAY_RECEIVE_AUTHORITY_COORDINATE_REFUSAL_3 => "sync-source-document-replay-receive-authority-coordinate-refusal-3",

    SYNC_CAUSE_ACCOUNT_KEY_ABSENT => "sync-cause-account-key-absent",
    SYNC_CAUSE_ACCOUNT_KEY_EMPTY => "sync-cause-account-key-empty",
    SYNC_CAUSE_INITIAL_EPOCH_MISMATCH => "sync-cause-initial-epoch-mismatch",
    SYNC_CAUSE_POSITIVE_CLOCK_UNAVAILABLE => "sync-cause-positive-clock-unavailable",
    SYNC_SOURCE_CONTROL_RECEIVED_CODEC_DECODE => "sync-source-control-received-codec-decode",
    SYNC_SOURCE_MLS_CONTROL_CODEC_ENCODE => "sync-source-mls-control-codec-encode",
    SYNC_SOURCE_MLS_INSTALLED_KEYING_CODEC_DECODE => "sync-source-mls-installed-keying-codec-decode",
    SYNC_SOURCE_MLS_JOINER_CODEC_DECODE => "sync-source-mls-joiner-codec-decode",
    SYNC_SOURCE_MLS_RECEIVED_EPOCH_CODEC_DECODE => "sync-source-mls-received-epoch-codec-decode",
    SYNC_SOURCE_SPACE_ACCOUNT_KEY_ABSENT => "sync-source-space-account-key-absent",
    SYNC_SOURCE_SPACE_ACCOUNT_KEY_EMPTY => "sync-source-space-account-key-empty",
    SYNC_SOURCE_SPACE_ACCOUNT_KEY_READ => "sync-source-space-account-key-read",
    SYNC_SOURCE_SPACE_APPLICATION_MESSAGE => "sync-source-space-application-message",
    SYNC_SOURCE_SPACE_CONTROL_CODEC_ENCODE => "sync-source-space-control-codec-encode",
    SYNC_SOURCE_SPACE_CONTROL_ENCODE => "sync-source-space-control-encode",
    SYNC_SOURCE_SPACE_FRONTIER_BOOTSTRAP => "sync-source-space-frontier-bootstrap",
    SYNC_SOURCE_SPACE_FRONTIER_DIGEST => "sync-source-space-frontier-digest",
    SYNC_SOURCE_SPACE_FRONTIER_METADATA => "sync-source-space-frontier-metadata",
    SYNC_SOURCE_SPACE_HEADER_JSON => "sync-source-space-header-json",
    SYNC_SOURCE_SPACE_HEAD_DIGEST => "sync-source-space-head-digest",
    SYNC_SOURCE_SPACE_INITIAL_EPOCH_CRYPTO => "sync-source-space-initial-epoch-crypto",
    SYNC_SOURCE_SPACE_INITIAL_EPOCH_MISMATCH => "sync-source-space-initial-epoch-mismatch",
    SYNC_SOURCE_SPACE_ISSUED_AT_CLOCK => "sync-source-space-issued-at-clock",
    SYNC_SOURCE_SPACE_PAYLOAD_ISSUE => "sync-source-space-payload-issue",
    SYNC_SOURCE_SPACE_PROFILE_KEY => "sync-source-space-profile-key",
    STORE_CLERK_KEY_HISTORY_DIRECT_SNAPSHOT_EMPTY => "store-clerk-key-history-direct-snapshot-empty",
    STORE_CLERK_KEY_HISTORY_LOADED_CREATION_TIME_INVALID => "store-clerk-key-history-loaded-creation-time-invalid",
    STORE_CLERK_KEY_HISTORY_LOADED_JWK_FIELDS_INVALID => "store-clerk-key-history-loaded-jwk-fields-invalid",
    STORE_CLERK_KEY_HISTORY_DIGEST_SHAPE_INVALID => "store-clerk-key-history-digest-shape-invalid",
    STORE_CLERK_KEY_HISTORY_DIGEST_UPPERCASE => "store-clerk-key-history-digest-uppercase",
    STORE_CLERK_KEY_HISTORY_ENTRY_FIELDS_INVALID => "store-clerk-key-history-entry-fields-invalid",
    STORE_CLERK_KEY_HISTORY_ENTRY_ID_CONFLICT => "store-clerk-key-history-entry-id-conflict",
    STORE_CLERK_KEY_HISTORY_SNAPSHOT_HASH_CONFLICT => "store-clerk-key-history-snapshot-hash-conflict",
    STORE_CLERK_KEY_HISTORY_INSERTED_ENTRY_MISSING => "store-clerk-key-history-inserted-entry-missing",
    STORE_CLERK_KEY_HISTORY_DIRECT_TRUST_KEYS_EMPTY => "store-clerk-key-history-direct-trust-keys-empty",
    STORE_CLERK_KEY_HISTORY_DIRECT_TRUST_MARKER_MISMATCH => "store-clerk-key-history-direct-trust-marker-mismatch",
    STORE_CLERK_KEY_HISTORY_ISSUER_INVALID => "store-clerk-key-history-issuer-invalid",
    STORE_CLERK_KEY_HISTORY_PRESENTED_SNAPSHOT_BINDING_INVALID => "store-clerk-key-history-presented-snapshot-binding-invalid",
    STORE_CLERK_KEY_HISTORY_LOOKUP_ENTRY_ID_INVALID => "store-clerk-key-history-lookup-entry-id-invalid",
    STORE_CLERK_KEY_HISTORY_SNAPSHOT_KEYS_MISSING => "store-clerk-key-history-snapshot-keys-missing",
    STORE_CLERK_KEY_HISTORY_SNAPSHOT_KEY_ID_MISSING => "store-clerk-key-history-snapshot-key-id-missing",
    STORE_CLERK_KEY_HISTORY_SNAPSHOT_DUPLICATE_KEY_ID => "store-clerk-key-history-snapshot-duplicate-key-id",
    STORE_CLERK_KEY_HISTORY_LOOKUP_ISSUER_OR_KEY_ID_INVALID => "store-clerk-key-history-lookup-issuer-or-key-id-invalid",

    STORE_SCHEMA_HISTORY_JOURNAL_SQL_MISSING => "store-schema-history-journal-sql-missing",
    STORE_SCHEMA_HISTORY_JOURNAL_SCHEMA_INVALID => "store-schema-history-journal-schema-invalid",
    STORE_SCHEMA_HISTORY_MIGRATION_UNKNOWN => "store-schema-history-migration-unknown",
    STORE_SCHEMA_HISTORY_VERSION_OR_DIGEST_MISMATCH => "store-schema-history-version-or-digest-mismatch",
    STORE_SCHEMA_HISTORY_APPLIED_PREFIX_EMPTY => "store-schema-history-applied-prefix-empty",

    STORE_SQLCIPHER_CIPHER_VERSION_EMPTY => "store-sqlcipher-cipher-version-empty",

    INVITE_UPLOAD_PIN_CLAIM_LOAD_PINS => "invite-upload-pin-claim-load-pins",
    INVITE_UPLOAD_PIN_CLAIM_EVIDENCE_STORE_FAILED => "invite-upload-pin-claim-evidence-store-failed",
    INVITE_UPLOAD_PIN_CLAIM_EVIDENCE_UNVERIFIABLE => "invite-upload-pin-claim-evidence-unverifiable",
    INVITE_UPLOAD_PIN_CLAIM_TRUST_QUARANTINED => "invite-upload-pin-claim-trust-quarantined",
    INVITE_UPLOAD_PIN_CLAIM_TRUST_HISTORY_UNREADABLE => "invite-upload-pin-claim-trust-history-unreadable",
    INVITE_UPLOAD_PIN_CLAIM_ACCOUNT_AMBIGUOUS => "invite-upload-pin-claim-account-ambiguous",
    INVITE_UPLOAD_PIN_CLAIM_EVIDENCE_NOT_IDENTITY => "invite-upload-pin-claim-evidence-not-identity",
    INVITE_UPLOAD_PIN_SEAL_INTENDED_ACCOUNT_MISMATCH => "invite-upload-pin-seal-intended-account-mismatch",
    INVITE_UPLOAD_PIN_SEAL_ACCOUNT_MISMATCH => "invite-upload-pin-seal-account-mismatch",
    INVITE_UPLOAD_PIN_SEAL_TRUST_QUARANTINED => "invite-upload-pin-seal-trust-quarantined",
    INVITE_UPLOAD_PIN_SEAL_TRUST_HISTORY_UNREADABLE => "invite-upload-pin-seal-trust-history-unreadable",
    INVITE_UPLOAD_PIN_SEAL_LOAD_PIN_FAILED => "invite-upload-pin-seal-load-pin-failed",
    INVITE_UPLOAD_PIN_SEAL_BINDING_KEY_MISMATCH => "invite-upload-pin-seal-binding-key-mismatch",
    INVITE_UPLOAD_CONSUMED_TIME_OUT_OF_RANGE => "invite-upload-consumed-time-out-of-range",
    INVITE_UPLOAD_STORE_STATE_LOCKED => "invite-upload-store-state-locked",
    INVITE_UPLOAD_STORE_STATE_UNLOCKED => "invite-upload-store-state-unlocked",
    INVITE_UPLOAD_STORE_STATE_ACCOUNT_BOUND => "invite-upload-store-state-account-bound",
    INVITE_UPLOAD_STORE_STATE_SPACE_GRANTED => "invite-upload-store-state-space-granted",
    INVITE_UPLOAD_STORE_STATE_LOCAL_STORE_OPEN => "invite-upload-store-state-local-store-open",
    INVITE_UPLOAD_STORE_STATE_SYNC_ENROLLED => "invite-upload-store-state-sync-enrolled",
    INVITE_UPLOAD_STORE_STATE_RUNTIME_MATERIAL_READY => "invite-upload-store-state-runtime-material-ready",
    INVITE_UPLOAD_STORE_STATE_PAUSED => "invite-upload-store-state-paused",
    INVITE_UPLOAD_STORE_STATE_OFFLINE => "invite-upload-store-state-offline",
    INVITE_UPLOAD_STORE_STATE_ERROR => "invite-upload-store-state-error",
    INVITE_UPLOAD_STORE_TRANSITION_LOCK_POISONED => "invite-upload-store-transition-lock-poisoned",
    INVITE_UPLOAD_STORE_PROVIDER_REFUSED => "invite-upload-store-provider-refused",
    INVITE_UPLOAD_STORE_STATE_REFUSED => "invite-upload-store-state-refused",
    INVITE_UPLOAD_LOCAL_IDENTITY_VERIFY_FAILED => "invite-upload-local-identity-verify-failed",
    CLERK_JWKS_URL_SCHEME_REFUSED => "clerk-jwks-url-scheme-refused",
    CLERK_JWKS_URL_USERNAME_REFUSED => "clerk-jwks-url-username-refused",
    CLERK_JWKS_URL_PASSWORD_REFUSED => "clerk-jwks-url-password-refused",
    CLERK_JWKS_URL_HOST_MISSING => "clerk-jwks-url-host-missing",
    CLERK_JWKS_URL_QUERY_REFUSED => "clerk-jwks-url-query-refused",
    CLERK_JWKS_URL_FRAGMENT_REFUSED => "clerk-jwks-url-fragment-refused",
    CLERK_JWKS_URL_CRLF_REFUSED => "clerk-jwks-url-crlf-refused",
    CLERK_JWKS_KEYS_MISSING => "clerk-jwks-keys-missing",
    CLERK_JWKS_KEYS_NOT_ARRAY => "clerk-jwks-keys-not-array",
    CLERK_JWKS_KEYS_EMPTY => "clerk-jwks-keys-empty",
    CLERK_JWKS_CONFIGURED_ISSUER_NORMALIZE => "clerk-jwks-configured-issuer-normalize",
    CLERK_JWKS_ASSERTED_ISSUER_NORMALIZE => "clerk-jwks-asserted-issuer-normalize",
    CLERK_JWKS_ARCHIVE_ISSUER_NORMALIZE => "clerk-jwks-archive-issuer-normalize",
    CLERK_JWKS_CONFIGURATION_ISSUER_NORMALIZE => "clerk-jwks-configuration-issuer-normalize",
    CLERK_JWKS_ARCHIVE_ISSUER_INVALID => "clerk-jwks-archive-issuer-invalid",
    CLERK_JWKS_FETCH_SHAPE => "clerk-jwks-fetch-shape",
    CLERK_JWKS_PRESENTED_SHAPE => "clerk-jwks-presented-shape",
    CLERK_JWKS_DIRECTLY_FETCHED_SHAPE => "clerk-jwks-directly-fetched-shape",
    CLERK_JWKS_FETCH_INVALID => "clerk-jwks-fetch-invalid",
    CLERK_JWKS_CONFIGURATION_MISSING => "clerk-jwks-configuration-missing",
    CLERK_JWKS_BUILD_CONFIGURATION_MISSING => "clerk-jwks-build-configuration-missing",
    CLERK_JWKS_RUNTIME_CONFIGURATION_EMPTY => "clerk-jwks-runtime-configuration-empty",
    CLERK_JWKS_RUNTIME_CONFIGURATION_ABSENT => "clerk-jwks-runtime-configuration-absent",
    CLERK_JWKS_RUNTIME_CONFIGURATION_NON_UNICODE => "clerk-jwks-runtime-configuration-non-unicode",
    CLERK_JWKS_BUILD_CONFIGURATION_ABSENT => "clerk-jwks-build-configuration-absent",
    CLERK_JWKS_BUILD_CONFIGURATION_EMPTY => "clerk-jwks-build-configuration-empty",
    CLERK_JWKS_ORIGIN_MISMATCH => "clerk-jwks-origin-mismatch",
    CLERK_JWKS_ENDPOINT_PARSE_FAILED => "clerk-jwks-endpoint-parse-failed",
    CLERK_JWKS_SEND_FAILED => "clerk-jwks-send-failed",
    CLERK_JWKS_STATUS_REFUSED => "clerk-jwks-status-refused",
    CLERK_JWKS_ADVERTISED_LIMIT => "clerk-jwks-advertised-limit",
    CLERK_JWKS_BODY_READ_FAILED => "clerk-jwks-body-read-failed",
    CLERK_JWKS_ACTUAL_LIMIT => "clerk-jwks-actual-limit",
    CLERK_JWKS_ARCHIVE_ENTRY_ID_EMPTY => "clerk-jwks-archive-entry-id-empty",
    CLERK_JWKS_ARCHIVE_CAPTURE_TIME_ZERO => "clerk-jwks-archive-capture-time-zero",
    CLERK_JWKS_ARCHIVE_ASSERTION_VERIFY_FAILED => "clerk-jwks-archive-assertion-verify-failed",
    CLERK_JWKS_ARCHIVE_STORE_APPEND_FAILED => "clerk-jwks-archive-store-append-failed",
    CLERK_JWKS_SIGNING_KID_UNOBSERVED => "clerk-jwks-signing-kid-unobserved",
    CLERK_JWKS_SIGNING_KEY_MISSING => "clerk-jwks-signing-key-missing",
    CLERK_JWKS_SIGNING_KEY_DUPLICATE => "clerk-jwks-signing-key-duplicate",
    CLERK_JWKS_SIGNING_SNAPSHOT_ENCODE_FAILED => "clerk-jwks-signing-snapshot-encode-failed",
    CLERK_JWKS_LOOKUP_KEY_ENCODE_FAILED => "clerk-jwks-lookup-key-encode-failed",
    INVITE_UPLOAD_OPEN_SEAT_LABEL_INVALID => "invite-upload-open-seat-label-invalid",
    INVITE_UPLOAD_RECIPIENT_ACCOUNT_MISMATCH => "invite-upload-recipient-account-mismatch",
    INVITE_UPLOAD_RECIPIENT_CLAIM_MISMATCH => "invite-upload-recipient-claim-mismatch",
    INVITE_UPLOAD_SUBMIT_RECIPIENT_BINDING => "invite-upload-submit-recipient-binding",
    INVITE_UPLOAD_ISSUANCE_RECIPIENT_BINDING => "invite-upload-issuance-recipient-binding",
    INVITE_UPLOAD_RENEWED_RECIPIENT_BINDING => "invite-upload-renewed-recipient-binding",
    INVITE_UPLOAD_CAPSULE_INVALID_REQUEST => "invite-upload-capsule-invalid-request",
    INVITE_UPLOAD_CAPSULE_MALFORMED_ENCODING => "invite-upload-capsule-malformed-encoding",
    INVITE_UPLOAD_CAPSULE_WRONG_RECIPIENT => "invite-upload-capsule-wrong-recipient",
    INVITE_UPLOAD_CAPSULE_ENCRYPTION_FAILED => "invite-upload-capsule-encryption-failed",
    INVITE_UPLOAD_CAPSULE_DECRYPTION_FAILED => "invite-upload-capsule-decryption-failed",
    INVITE_UPLOAD_MARK_TERMINAL_STORE_WRITE_1 => "invite-upload-mark-terminal-store-write-1",
    INVITE_UPLOAD_MARK_AWAITING_RECIPIENT_STORE_WRITE_1 => "invite-upload-mark-awaiting-recipient-store-write-1",
    INVITE_UPLOAD_MARK_RETRYABLE_STORE_WRITE_1 => "invite-upload-mark-retryable-store-write-1",
    INVITE_UPLOAD_MARK_ACCEPTED_STORE_WRITE_1 => "invite-upload-mark-accepted-store-write-1",
    INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_WRITE_1 => "invite-upload-wait-initial-control-store-write-1",
    INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_WRITE_2 => "invite-upload-wait-initial-control-store-write-2",
    INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_WRITE_3 => "invite-upload-wait-initial-control-store-write-3",
    INVITE_UPLOAD_DRAIN_CLAIM_STORE_WRITE_1 => "invite-upload-drain-claim-store-write-1",
    INVITE_UPLOAD_DRAIN_CLAIM_STORE_WRITE_2 => "invite-upload-drain-claim-store-write-2",
    INVITE_UPLOAD_DRAIN_CLAIM_STORE_WRITE_3 => "invite-upload-drain-claim-store-write-3",
    INVITE_UPLOAD_WAIT_INITIAL_CONTROL_MISSING_SPACE_AUTHORITY_REQUIRED_1 => "invite-upload-wait-initial-control-missing-space-authority-required-1",
    INVITE_UPLOAD_WAIT_INITIAL_CONTROL_MISSING_INVITE_INVALID_1 => "invite-upload-wait-initial-control-missing-invite-invalid-1",
    INVITE_UPLOAD_SEAL_AUTHORITY_MAIN_STORE_READ_1 => "invite-upload-seal-authority-main-store-read-1",
    INVITE_UPLOAD_EXPIRY_STORE_UNAVAILABLE_1 => "invite-upload-expiry-store-unavailable-1",
    INVITE_UPLOAD_EXPIRY_STORE_READ_1 => "invite-upload-expiry-store-read-1",
    INVITE_UPLOAD_SUBMIT_MAIN_STORE_READ_1 => "invite-upload-submit-main-store-read-1",
    INVITE_UPLOAD_WORKER_BUILD_LOCAL_STORE_NOT_OPEN_1 => "invite-upload-worker-build-local-store-not-open-1",
    INVITE_UPLOAD_WORKER_BUILD_LOCAL_STORE_NOT_OPEN_2 => "invite-upload-worker-build-local-store-not-open-2",
    INVITE_UPLOAD_DRAIN_CLAIM_STORE_UNAVAILABLE_1 => "invite-upload-drain-claim-store-unavailable-1",
    INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_UNAVAILABLE_1 => "invite-upload-wait-initial-control-store-unavailable-1",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_1 => "invite-upload-submit-protocol-1",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_2 => "invite-upload-submit-protocol-2",
    INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_1 => "invite-upload-submit-local-retry-1",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_3 => "invite-upload-submit-protocol-3",
    INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_2 => "invite-upload-submit-local-retry-2",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_4 => "invite-upload-submit-protocol-4",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_5 => "invite-upload-submit-protocol-5",
    INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_3 => "invite-upload-submit-local-retry-3",
    INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_4 => "invite-upload-submit-local-retry-4",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_6 => "invite-upload-submit-protocol-6",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_7 => "invite-upload-submit-protocol-7",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_8 => "invite-upload-submit-protocol-8",
    INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_5 => "invite-upload-submit-local-retry-5",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_9 => "invite-upload-submit-protocol-9",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_10 => "invite-upload-submit-protocol-10",
    INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_6 => "invite-upload-submit-local-retry-6",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_11 => "invite-upload-submit-protocol-11",
    INVITE_UPLOAD_SUBMIT_PROTOCOL_12 => "invite-upload-submit-protocol-12",
    INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_7 => "invite-upload-submit-local-retry-7",
    INVITE_UPLOAD_MARK_ACCEPTED_STORE_UNAVAILABLE_1 => "invite-upload-mark-accepted-store-unavailable-1",
    INVITE_UPLOAD_MARK_RETRYABLE_STORE_UNAVAILABLE_1 => "invite-upload-mark-retryable-store-unavailable-1",
    INVITE_UPLOAD_MARK_AWAITING_RECIPIENT_STORE_UNAVAILABLE_1 => "invite-upload-mark-awaiting-recipient-store-unavailable-1",
    INVITE_UPLOAD_MARK_TERMINAL_STORE_UNAVAILABLE_1 => "invite-upload-mark-terminal-store-unavailable-1",
    INVITE_UPLOAD_CONSUME_AFTER_CLAIM_STORE_UNAVAILABLE_1 => "invite-upload-consume-after-claim-store-unavailable-1",
    INVITE_UPLOAD_CONSUME_AFTER_CLAIM_STORE_UNAVAILABLE_2 => "invite-upload-consume-after-claim-store-unavailable-2",
    INVITE_UPLOAD_CONSUME_AFTER_CLAIM_INVITE_INVALID_1 => "invite-upload-consume-after-claim-invite-invalid-1",
    FILES_METADATA_MATERIALIZE_FILE_WITH_AUTHORITY_1 => "files-metadata-materialize-file-with-authority-1",
    FILES_METADATA_WITHDRAW_FILE_UPLOAD_MUTATION_1 => "files-metadata-withdraw-file-upload-mutation-1",
    FILES_METADATA_DELETE_FILE_PERMANENTLY_1 => "files-metadata-delete-file-permanently-1",
    FILES_METADATA_DELETE_FILE_PERMANENTLY_WITH_RELAY_CONFIG_1 => "files-metadata-delete-file-permanently-with-relay-config-1",
    FILES_METADATA_WRITE_FILE_PLAINTEXT_TO_WRITER_1 => "files-metadata-write-file-plaintext-to-writer-1",
    FILES_METADATA_RUNTIME_FILES_MATERIALIZE_FILE_1 => "files-metadata-runtime-files-materialize-file-1",
    FILES_METADATA_RUNTIME_FILES_ENSURE_FILE_MATERIALIZED_1 => "files-metadata-runtime-files-ensure-file-materialized-1",
    FILES_METADATA_LOAD_FILE_ENCRYPTION_FRAMES_1 => "files-metadata-load-file-encryption-frames-1",
    FILES_METADATA_FILE_PREVIEW_DECISION_INNER_1 => "files-metadata-file-preview-decision-inner-1",
    FILES_METADATA_READ_FILE_EMBED_BYTES_1 => "files-metadata-read-file-embed-bytes-1",
    FILES_METADATA_WRITE_FILE_EMBED_ORIGINAL_WITH_RELAY_1 => "files-metadata-write-file-embed-original-with-relay-1",
    FILES_METADATA_UPLOAD_JOB_MANIFEST_1 => "files-metadata-upload-job-manifest-1",
    FILES_METADATA_BUILD_FILES_INDEX_ENTRY_1 => "files-metadata-build-files-index-entry-1",
    FILES_METADATA_PREPARE_FILES_INDEX_TREE_UPDATE_1 => "files-metadata-prepare-files-index-tree-update-1",
    FILES_METADATA_PREPARE_PERMANENT_FILE_DELETE_PROJECTION_1 => "files-metadata-prepare-permanent-file-delete-projection-1",
    FILES_METADATA_FILES_RUNTIME_MATERIALIZE_FILE_1 => "files-metadata-files-runtime-materialize-file-1",
    FILES_METADATA_PREPARE_FAILED_FILE_INGEST_ABANDON_BEFORE_PROVIDER_BYTES_1 => "files-metadata-prepare-failed-file-ingest-abandon-before-provider-bytes-1",
    FILES_METADATA_VALIDATED_FILE_MANIFEST_FOR_PLAINTEXT_READ_1 => "files-metadata-validated-file-manifest-for-plaintext-read-1",
    FILES_METADATA_ENSURE_FILE_ACTION_PERMITTED_1 => "files-metadata-ensure-file-action-permitted-1",
    FILES_METADATA_FILES_RUNTIME_FILE_PREVIEW_DECISION_1 => "files-metadata-files-runtime-file-preview-decision-1",
    FILES_METADATA_VALIDATE_FILE_PROJECT_ASSOCIATION_TARGET_1 => "files-metadata-validate-file-project-association-target-1",
    FILES_METADATA_PREPARE_FILE_PROJECT_ASSOCIATION_PROJECTION_1 => "files-metadata-prepare-file-project-association-projection-1",
    FILES_METADATA_MATERIALIZED_ARTIFACT_FROM_HANDLE_1 => "files-metadata-materialized-artifact-from-handle-1",
    FILES_METADATA_PREPARE_FILE_CREATE_WITH_OBJECT_BINDING_1 => "files-metadata-prepare-file-create-with-object-binding-1",
    FILES_METADATA_PERMANENT_DELETE_CONFIRMATION_CANDIDATE_1 => "files-metadata-permanent-delete-confirmation-candidate-1",
    FILES_METADATA_PERMANENT_DELETE_CANDIDATE_1 => "files-metadata-permanent-delete-candidate-1",
    FILES_METADATA_CREATE_FILE_IN_SPACE_1 => "files-metadata-create-file-in-space-1",
    FILES_METADATA_CREATE_FILE_IN_SPACE_2 => "files-metadata-create-file-in-space-2",
    FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_1 => "files-authority-ensure-file-materialization-authority-for-revision-1",
    FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_2 => "files-authority-ensure-file-materialization-authority-for-revision-2",
    FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_3 => "files-authority-ensure-file-materialization-authority-for-revision-3",
    FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_4 => "files-authority-ensure-file-materialization-authority-for-revision-4",
    FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_5 => "files-authority-ensure-file-materialization-authority-for-revision-5",
    FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_BINDING_1 => "files-authority-ensure-file-materialization-authority-binding-1",
    FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_BINDING_2 => "files-authority-ensure-file-materialization-authority-binding-2",
    FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_BINDING_3 => "files-authority-ensure-file-materialization-authority-binding-3",
    FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_1 => "files-authority-ensure-file-download-materialization-authority-1",
    FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_2 => "files-authority-ensure-file-download-materialization-authority-2",
    FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_3 => "files-authority-ensure-file-download-materialization-authority-3",
    FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_4 => "files-authority-ensure-file-download-materialization-authority-4",
    FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_5 => "files-authority-ensure-file-download-materialization-authority-5",
    FILES_AUTHORITY_FILE_SCOPE_ID_1 => "files-authority-file-scope-id-1",
    FILES_AUTHORITY_FILE_SCOPE_ID_2 => "files-authority-file-scope-id-2",
    FILES_AUTHORITY_FILE_PREVIEW_AUTHORITY_STATE_1 => "files-authority-file-preview-authority-state-1",
    FILES_AUTHORITY_ENSURE_MATERIALIZED_FILE_ACCESS_AUTHORITY_1 => "files-authority-ensure-materialized-file-access-authority-1",
    FILES_AUTHORITY_ENSURE_MATERIALIZED_FILE_ACCESS_AUTHORITY_2 => "files-authority-ensure-materialized-file-access-authority-2",
    FILES_AUTHORITY_ENSURE_MATERIALIZED_FILE_ACCESS_AUTHORITY_3 => "files-authority-ensure-materialized-file-access-authority-3",
    FILES_AUTHORITY_PERSIST_FILE_AUTHORITY_CONTEXT_1 => "files-authority-persist-file-authority-context-1",
    FILES_AUTHORITY_FILES_RUNTIME_LOAD_FILE_AUTHORITY_RECORD_1 => "files-authority-files-runtime-load-file-authority-record-1",
    FILES_AUTHORITY_FILES_RUNTIME_LOAD_FILE_AUTHORITY_RECORD_2 => "files-authority-files-runtime-load-file-authority-record-2",
    FILES_AUTHORITY_CLEAR_FILE_RESTORE_PENDING_REVALIDATION_1 => "files-authority-clear-file-restore-pending-revalidation-1",
    FILES_EMBED_DECRYPT_LOCAL_RENDITION_FRAME_LOAD => "files-embed-decrypt-local-rendition-frame-load",
    FILES_TREE_RESPONSE_CREATE_FILE_FOLDER => "files-tree-response-create-file-folder",
    FILES_TREE_RESPONSE_RENAME_FILE_NODE => "files-tree-response-rename-file-node",
    FILES_TREE_RESPONSE_MOVE_FILE_NODE => "files-tree-response-move-file-node",
    FILES_TREE_RESPONSE_MOVE_FILE_NODE_TO_TRASH => "files-tree-response-move-file-node-to-trash",
    FILES_TREE_RESPONSE_RESTORE_FILE_NODE_FROM_TRASH => "files-tree-response-restore-file-node-from-trash",
    FILES_PROVIDER_CLEANUP_OBJECT_BROKER_TRANSPORT_NEW_OBJECT_BROKER_CLIENT_1_PROVIDER_CONFIGURATION => "files-provider-cleanup-object-broker-transport-new-object-broker-client-1-provider-configuration",
    FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_PREPARE_SPACE_CLEANUP_REQUEST_1_AUTHORITY_DENIED => "files-provider-cleanup-provider-cleanup-signing-prepare-space-cleanup-request-1-authority-denied",
    FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_EXPECTED_REVISION_OBJECT_KEY_1_PROVIDER_CONFIGURATION => "files-provider-cleanup-provider-cleanup-signing-expected-revision-object-key-1-provider-configuration",
    FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_SIGN_PROVIDER_CLEANUP_1_AUTHORITY_DENIED => "files-provider-cleanup-provider-cleanup-signing-sign-provider-cleanup-1-authority-denied",
    FILES_PROVIDER_CLEANUP_PROVIDER_CLEANUP_SIGNING_CLEANUP_ACCOUNT_ID_1_AUTHORITY_DENIED => "files-provider-cleanup-provider-cleanup-signing-cleanup-account-id-1-authority-denied",
    FILES_PROVIDER_CLEANUP_REVISION_DELETE_PURGE_TOMBSTONE_CLEANUP_OBJECTS_1_PROVIDER_CONFIGURATION => "files-provider-cleanup-revision-delete-purge-tombstone-cleanup-objects-1-provider-configuration",
    FILES_PROVIDER_CLEANUP_REVISION_DELETE_DISPATCH_PROVIDER_CLEANUP_TOMBSTONE_4_PROVIDER_CONFIGURATION => "files-provider-cleanup-revision-delete-dispatch-provider-cleanup-tombstone-4-provider-configuration",
    FILES_PROVIDER_CLEANUP_REVISION_DELETE_DISPATCH_PROVIDER_CLEANUP_TOMBSTONE_3_PROVIDER_CONFIGURATION => "files-provider-cleanup-revision-delete-dispatch-provider-cleanup-tombstone-3-provider-configuration",
    FILES_PROVIDER_CLEANUP_REVISION_DELETE_DISPATCH_PROVIDER_CLEANUP_TOMBSTONE_2_AUTHORITY_DENIED => "files-provider-cleanup-revision-delete-dispatch-provider-cleanup-tombstone-2-authority-denied",
    FILES_PROVIDER_CLEANUP_REVISION_DELETE_DISPATCH_PROVIDER_CLEANUP_TOMBSTONE_1_AUTHORITY_DENIED => "files-provider-cleanup-revision-delete-dispatch-provider-cleanup-tombstone-1-authority-denied",
    FILES_CLEANUP_SIGNING_ACCOUNT_BINDING_POISONED => "files-cleanup-signing-account-binding-poisoned",
    FILES_CLEANUP_SIGNING_SIGN_ROOT_UNAVAILABLE => "files-cleanup-signing-sign-root-unavailable",
    FILES_CLEANUP_SIGNING_ENVELOPE_SERIALIZE => "files-cleanup-signing-envelope-serialize",
    FILES_CLEANUP_SIGNING_OBJECT_KEY_ROOT_UNAVAILABLE => "files-cleanup-signing-object-key-root-unavailable",
    FILES_CLEANUP_SIGNING_TRANSITION_REFUSED => "files-cleanup-signing-transition-refused",
    FILES_CLEANUP_SIGNING_SPACE_OWNERSHIP_FAILED => "files-cleanup-signing-space-ownership-failed",
    TEST_HOST_CONTROL_TEXT_UTF8_INVALID => "test-host-control-text-utf8-invalid",
    TEST_HOST_CONTROL_TEXT_UTF8_TRUNCATED => "test-host-control-text-utf8-truncated",
    TEST_HOST_LINK_COUNTERSIGNATURE_ISSUER_ENV_MISSING => "test-host-link-countersignature-issuer-env-missing",
    TEST_HOST_LINK_COUNTERSIGNATURE_ISSUER_ENV_NOT_UNICODE => "test-host-link-countersignature-issuer-env-not-unicode",
    FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_DRAIN_PENDING_FILE_UPLOADS_AGAINST_CONFIGURED_RELAY_1 => "files-remote-config-files-cloud-lifecycle-operations-drain-pending-file-uploads-against-configured-relay-1",
    FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_UPLOAD_PROJECT_FILE_AGAINST_CONFIGURED_RELAY_IF_AVAILABLE_1 => "files-remote-config-files-cloud-lifecycle-operations-upload-project-file-against-configured-relay-if-available-1",
    FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_FETCH_EMBEDDED_FILE_PREVIEWS_1 => "files-remote-config-files-cloud-lifecycle-operations-fetch-embedded-file-previews-1",
    FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_MATERIALIZE_FILE_AGAINST_CONFIGURED_RELAY_IF_AVAILABLE_1 => "files-remote-config-files-cloud-lifecycle-operations-materialize-file-against-configured-relay-if-available-1",
    FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_DRAIN_PENDING_FILE_DELETES_AGAINST_CONFIGURED_RELAY_IF_AVAILABLE_1 => "files-remote-config-files-cloud-lifecycle-operations-drain-pending-file-deletes-against-configured-relay-if-available-1",
    FILES_REMOTE_CONFIG_FILES_DOCUMENT_EMBED_OPERATIONS_WRITE_FILE_EMBED_ORIGINAL_TO_WRITER_1 => "files-remote-config-files-document-embed-operations-write-file-embed-original-to-writer-1",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_1 => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-1",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_2 => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-2",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3 => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-3",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_4 => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-4",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5 => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-5",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1 => "files-remote-files-broker-upload-orchestration-begin-upload-session-1",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_EXTEND_UPLOAD_SESSION_1 => "files-remote-files-broker-upload-orchestration-extend-upload-session-1",
    FILES_REMOTE_FILES_PLAINTEXT_INGEST_PIPELINE_PREPARE_FAILED_FILE_INGEST_ABANDON_BEFORE_PROVIDER_BYTES_1 => "files-remote-files-plaintext-ingest-pipeline-prepare-failed-file-ingest-abandon-before-provider-bytes-1",
    FILES_REMOTE_BROKER_REPLY_RATE_LIMITED => "files-remote-broker-reply-rate-limited",
    FILES_REMOTE_BROKER_REPLY_TEMPORARILY_UNAVAILABLE => "files-remote-broker-reply-temporarily-unavailable",
    FILES_REMOTE_BROKER_REPLY_NOT_FOUND => "files-remote-broker-reply-not-found",
    FILES_REMOTE_BROKER_REPLY_OBJECT_UNAVAILABLE => "files-remote-broker-reply-object-unavailable",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_BODY => "files-remote-broker-retry-status-relay-transport-body",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_CONNECT => "files-remote-broker-retry-status-relay-transport-connect",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_DECODE => "files-remote-broker-retry-status-relay-transport-decode",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT => "files-remote-broker-retry-status-relay-transport",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_REDIRECT => "files-remote-broker-retry-status-relay-transport-redirect",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_REQUEST => "files-remote-broker-retry-status-relay-transport-request",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_TIMEOUT => "files-remote-broker-retry-status-relay-transport-timeout",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_CONFIG_INVALID => "files-remote-broker-retry-status-relay-config-invalid",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_PATH_INVALID => "files-remote-broker-retry-status-relay-path-invalid",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_ENVELOPE_INVALID => "files-remote-broker-retry-status-relay-envelope-invalid",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_PAYLOAD_TOO_LARGE => "files-remote-broker-retry-status-relay-payload-too-large",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_ERROR_RESPONSE_INVALID => "files-remote-broker-retry-status-relay-error-response-invalid",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_RESPONSE_DECODE => "files-remote-broker-retry-status-relay-response-decode",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_PROTOCOL => "files-remote-broker-retry-status-relay-protocol",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_DISCONNECTED => "files-remote-broker-retry-status-relay-disconnected",
    FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_REQUEST_INVALIDATED => "files-remote-broker-retry-status-relay-request-invalidated",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_FILE_ID_INVALID => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-3-file-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_FILE_REVISION_ID_INVALID => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-3-file-revision-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_UPLOAD_SESSION_ID_INVALID => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-3-upload-session-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_OBJECT_ID_INVALID => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-3-object-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3_MISSING_PARTS_INVALID => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-3-missing-parts-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5_FILE_ID_INVALID => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-5-file-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5_FILE_REVISION_ID_INVALID => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-5-file-revision-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5_OBJECT_ID_INVALID => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-5-object-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5_CIPHERTEXT_SIZE_BYTES_INVALID => "files-remote-files-broker-upload-orchestration-upload-file-job-with-broker-5-ciphertext-size-bytes-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_FILE_ID_INVALID => "files-remote-files-broker-upload-orchestration-begin-upload-session-1-file-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_FILE_REVISION_ID_INVALID => "files-remote-files-broker-upload-orchestration-begin-upload-session-1-file-revision-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_QUOTA_RESERVATION_ID_INVALID => "files-remote-files-broker-upload-orchestration-begin-upload-session-1-quota-reservation-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_UPLOAD_SESSION_ID_INVALID => "files-remote-files-broker-upload-orchestration-begin-upload-session-1-upload-session-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_OBJECT_ID_INVALID => "files-remote-files-broker-upload-orchestration-begin-upload-session-1-object-id-invalid",
    FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1_PARTS_INVALID => "files-remote-files-broker-upload-orchestration-begin-upload-session-1-parts-invalid",
    FILES_CLOUD_SESSION_FENCE_MISSING => "files-cloud-session-fence-missing",
    FILES_CLOUD_SESSION_FENCE_EXPIRED => "files-cloud-session-fence-expired",
    FILES_CLOUD_SESSION_FENCE_REFRESH_UNAVAILABLE => "files-cloud-session-fence-refresh-unavailable",
    FILES_CLOUD_SESSION_FENCE_HARD_DENIED => "files-cloud-session-fence-hard-denied",
    FILES_CLOUD_SESSION_FENCE_ACCOUNT_LINK_REQUIRED => "files-cloud-session-fence-account-link-required",
    FILES_CLOUD_SESSION_FENCE_VERIFICATION_REQUIRED => "files-cloud-session-fence-verification-required",
    FILES_CLOUD_SESSION_FENCE_INVALID_CREDENTIAL => "files-cloud-session-fence-invalid-credential",
    FILES_CLOUD_SESSION_FENCE_STALE_REFRESH => "files-cloud-session-fence-stale-refresh",
    FILES_CLOUD_SESSION_FENCE_STALE_REQUEST => "files-cloud-session-fence-stale-request",
    FILES_FRAME_FILE_CONTENT_DECRYPT_FILE_FRAME_LAYOUTS_INVALID_1 => "files-frame-file-content-decrypt-file-frame-layouts-invalid-1",
    FILES_FRAME_FILE_CONTENT_DECRYPT_FILE_FRAME_LAYOUTS_INVALID_2 => "files-frame-file-content-decrypt-file-frame-layouts-invalid-2",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_1 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-1",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_2 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-2",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_3 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-3",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_4 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-4",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_5 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-5",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_6 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-6",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_7 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-7",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_8 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-8",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_9 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-9",
    FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_10 => "files-frame-file-content-decrypt-decrypt-file-frames-to-writer-invalid-10",
    FILES_FRAME_DOCUMENT_FILE_EMBEDS_DECRYPT_LOCAL_RENDITION_TO_WRITER_CONTRACT_1 => "files-frame-document-file-embeds-decrypt-local-rendition-to-writer-contract-1",
    FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_CONTRACT_1 => "files-frame-files-broker-upload-orchestration-upload-file-job-with-broker-contract-1",
    FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_CONTRACT_2 => "files-frame-files-broker-upload-orchestration-upload-file-job-with-broker-contract-2",
    FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_CONTRACT_3 => "files-frame-files-broker-upload-orchestration-upload-file-job-with-broker-contract-3",
    FILES_FRAME_REMOTE_MATERIALIZATION_DOWNLOAD_PREVIEW_FRAMES_WITH_BROKER_CONTRACT_1 => "files-frame-remote-materialization-download-preview-frames-with-broker-contract-1",
    FILES_FRAME_REMOTE_MATERIALIZATION_VALIDATED_FRAME_LAYOUTS_CONTRACT_1 => "files-frame-remote-materialization-validated-frame-layouts-contract-1",
    FILES_FRAME_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_CONTRACT_1 => "files-frame-remote-materialization-download-frame-record-contract-1",
    FILES_FRAME_REVISION_DELETE_PREPARE_FILE_REVISION_DELETE_WITH_BROKER_CONTRACT_1 => "files-frame-revision-delete-prepare-file-revision-delete-with-broker-contract-1",
    FILES_FRAME_FILES_PLAINTEXT_INGEST_PIPELINE_DECRYPT_LOCAL_FILE_FRAMES_TO_WRITER_INVALID_2 => "files-frame-files-plaintext-ingest-pipeline-decrypt-local-file-frames-to-writer-invalid-2",
    FILES_FRAME_DOCUMENT_FILE_EMBEDS_DECRYPT_LOCAL_RENDITION_TO_WRITER_INVALID_1 => "files-frame-document-file-embeds-decrypt-local-rendition-to-writer-invalid-1",
    FILES_FRAME_LOCAL_ORIGINAL_DECRYPT_FAILED => "files-frame-local-original-decrypt-failed",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_STREAM_REMOTE_ORIGINAL_TO_WRITER_OBJECT_BINDING_1 => "files-materialization-remote-materialization-stream-remote-original-to-writer-object-binding-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_STREAM_REMOTE_ORIGINAL_TO_WRITER_CONTENT_KEY_UNAVAILABLE_1 => "files-materialization-remote-materialization-stream-remote-original-to-writer-content-key-unavailable-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_STREAM_REMOTE_ORIGINAL_TO_WRITER_CIPHERTEXT_BINDING_1 => "files-materialization-remote-materialization-stream-remote-original-to-writer-ciphertext-binding-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_PREVIEW_FRAMES_WITH_BROKER_CIPHERTEXT_BINDING_1 => "files-materialization-remote-materialization-download-preview-frames-with-broker-ciphertext-binding-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_DOWNLOAD_CAPABILITY_1 => "files-materialization-remote-materialization-download-frame-record-download-capability-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_DOWNLOAD_CAPABILITY_2 => "files-materialization-remote-materialization-download-frame-record-download-capability-2",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_OBJECT_BINDING_1 => "files-materialization-remote-materialization-download-frame-record-object-binding-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_CIPHERTEXT_INTEGRITY_1 => "files-materialization-remote-materialization-download-frame-record-ciphertext-integrity-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_EXPECTED_OBJECT_SIZE_1 => "files-materialization-remote-materialization-validate-frame-download-capability-expected-object-size-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_FILE_ID_INVALID_1 => "files-materialization-remote-materialization-validate-frame-download-capability-file-id-invalid-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_FILE_REVISION_ID_INVALID_1 => "files-materialization-remote-materialization-validate-frame-download-capability-file-revision-id-invalid-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_OBJECT_ID_INVALID_1 => "files-materialization-remote-materialization-validate-frame-download-capability-object-id-invalid-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_LEASE_ID_INVALID_1 => "files-materialization-remote-materialization-validate-frame-download-capability-lease-id-invalid-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_FRAME_INDEX_INVALID_1 => "files-materialization-remote-materialization-validate-frame-download-capability-frame-index-invalid-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_RANGE_START_BYTES_INVALID_1 => "files-materialization-remote-materialization-validate-frame-download-capability-range-start-bytes-invalid-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_RANGE_LENGTH_BYTES_INVALID_1 => "files-materialization-remote-materialization-validate-frame-download-capability-range-length-bytes-invalid-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_OBJECT_SIZE_BYTES_INVALID_1 => "files-materialization-remote-materialization-validate-frame-download-capability-object-size-bytes-invalid-1",
    FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_RANGE_START_BYTES_INVALID_2 => "files-materialization-remote-materialization-validate-frame-download-capability-range-start-bytes-invalid-2",
    FILES_FRAME_FILES_PLAINTEXT_INGEST_PIPELINE_DECRYPT_LOCAL_FILE_FRAMES_TO_WRITER_INVALID_3_FILE_ID => "files-frame-files-plaintext-ingest-pipeline-decrypt-local-file-frames-to-writer-invalid-3-file-id",
    FILES_FRAME_FILES_PLAINTEXT_INGEST_PIPELINE_DECRYPT_LOCAL_FILE_FRAMES_TO_WRITER_INVALID_3_REVISION_ID => "files-frame-files-plaintext-ingest-pipeline-decrypt-local-file-frames-to-writer-invalid-3-revision-id",
    FILES_FRAME_FILES_PLAINTEXT_INGEST_PIPELINE_DECRYPT_LOCAL_FILE_FRAMES_TO_WRITER_INVALID_3_FRAME_INDEX => "files-frame-files-plaintext-ingest-pipeline-decrypt-local-file-frames-to-writer-invalid-3-frame-index",
    FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_JOB_MANIFEST_CONTRACT_1_REVISION_ID => "files-frame-files-broker-upload-orchestration-upload-job-manifest-contract-1-revision-id",
    FILES_FRAME_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_JOB_MANIFEST_CONTRACT_1_SCOPE_ID => "files-frame-files-broker-upload-orchestration-upload-job-manifest-contract-1-scope-id",
    FILES_BROKER_SIGNED_URL_PARSE => "files-broker-signed-url-parse",
    FILES_BROKER_SIGNER_MISSING => "files-broker-signer-missing",
    FILES_BROKER_BASE_URL_PARSE => "files-broker-base-url-parse",
    FILES_BROKER_BASE_URL_POLICY => "files-broker-base-url-policy",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_FILE_OBJECT_EDGE_BYTE_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_INVALID_RANGE_1 => "files-edge-object-edge-transport-file-object-edge-byte-source-object-edge-byte-source-read-range-invalid-range-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_FILE_OBJECT_EDGE_BYTE_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_INVALID_RANGE_2 => "files-edge-object-edge-transport-file-object-edge-byte-source-object-edge-byte-source-read-range-invalid-range-2",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_FILE_OBJECT_EDGE_BYTE_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_NUMERIC_RANGE_1 => "files-edge-object-edge-transport-file-object-edge-byte-source-object-edge-byte-source-read-range-numeric-range-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_FILE_OBJECT_EDGE_BYTE_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_LOCK_UNAVAILABLE_1 => "files-edge-object-edge-transport-file-object-edge-byte-source-object-edge-byte-source-read-range-lock-unavailable-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_UPLOAD_BOUND_BYTES_THROUGH_EDGE_LOCK_UNAVAILABLE_1 => "files-edge-object-edge-transport-upload-bound-bytes-through-edge-lock-unavailable-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_SHA1TRAILER_READER_SHA1_TRAILER_READER_REFILL_INVALID_RANGE_1 => "files-edge-object-edge-transport-sha1trailer-reader-sha1-trailer-reader-refill-invalid-range-1",
    FILES_EDGE_OBJECT_BROKER_TRANSPORT_STORED_REVISION_CIPHERTEXT_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_LOCK_UNAVAILABLE_1 => "files-edge-object-broker-transport-stored-revision-ciphertext-source-object-edge-byte-source-read-range-lock-unavailable-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_CANDIDATE_PARSE_1 => "files-edge-object-edge-transport-resolve-edge-url-candidate-parse-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_ORIGIN_PARSE_1 => "files-edge-object-edge-transport-resolve-edge-url-origin-parse-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_SCHEME_1 => "files-edge-object-edge-transport-resolve-edge-url-scheme-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_ORIGIN_MISMATCH_1 => "files-edge-object-edge-transport-resolve-edge-url-origin-mismatch-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_ORIGIN_PARSE_1 => "files-edge-object-edge-transport-normalize-edge-origin-origin-parse-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_SCHEME_1 => "files-edge-object-edge-transport-normalize-edge-origin-scheme-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_1 => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_2 => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-2",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_SHA1TRAILER_READER_NEW_SHA1_TRAILER_READER_INVALID_BINDING_1 => "files-edge-object-edge-transport-sha1trailer-reader-new-sha1-trailer-reader-invalid-binding-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_THROUGH_EDGE_NUMERIC_RANGE_1 => "files-edge-object-edge-transport-download-bound-range-through-edge-numeric-range-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INVALID_BINDING_1 => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-invalid-binding-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_NUMERIC_RANGE_1 => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-numeric-range-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INVALID_BINDING_2 => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-invalid-binding-2",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INTEGRITY_MISMATCH_1 => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-integrity-mismatch-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INVALID_BINDING_3 => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-invalid-binding-3",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INVALID_BINDING_4 => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-invalid-binding-4",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_1 => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_UPLOAD_BOUND_BYTES_THROUGH_EDGE_REJECTED_1 => "files-edge-object-edge-transport-upload-bound-bytes-through-edge-rejected-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_REJECTED_1 => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-rejected-1",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INTEGRITY_MISMATCH_2_CHECK_1_PREDICATE => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-integrity-mismatch-2-check-1-predicate",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INTEGRITY_MISMATCH_2_CHECK_2_RANGE_LENGTH_BYTES => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-integrity-mismatch-2-check-2-range-length-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INTEGRITY_MISMATCH_2_CHECK_3_EXPECTED_CIPHERTEXT_SHA256 => "files-edge-object-edge-transport-download-bound-range-to-writer-through-edge-integrity-mismatch-2-check-3-expected-ciphertext-sha256",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_1_RESOURCE_ID => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-1-resource-id",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_2_UPLOAD_SESSION_ID => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-2-upload-session-id",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_3_PART_NUMBER => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-3-part-number",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_4_STORED_SIZE_BYTES => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-4-stored-size-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_5_PREDICATE => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-5-predicate",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_6_RESOURCE_ID => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-6-resource-id",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_7_UPLOAD_SESSION_ID => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-7-upload-session-id",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_8_PART_NUMBER => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-8-part-number",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_9_STORED_SIZE_BYTES => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-9-stored-size-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_10_WIRE_SIZE_BYTES => "files-edge-object-edge-transport-validate-edge-upload-binding-invalid-binding-3-check-10-wire-size-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_1_RESOURCE_ID => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-1-resource-id",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_2_OBJECT_SIZE_BYTES => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-2-object-size-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_3_RANGE_LENGTH_BYTES => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-3-range-length-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_4_RANGE_LENGTH_BYTES => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-4-range-length-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_5_OBJECT_SIZE_BYTES => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-5-object-size-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_6_RESOURCE_ID => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-6-resource-id",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_7_LEASE_ID => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-7-lease-id",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_8_EDGE_GRANT => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-8-edge-grant",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_9_OBJECT_SIZE_BYTES => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-9-object-size-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_10_RANGE_START_BYTES => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-10-range-start-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_11_RANGE_LENGTH_BYTES => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-11-range-length-bytes",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_12_EXPECTED_CIPHERTEXT_SHA256 => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-12-expected-ciphertext-sha256",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_13_EXPECTED_CIPHERTEXT_SHA256 => "files-edge-object-edge-transport-validate-edge-download-binding-invalid-binding-2-check-13-expected-ciphertext-sha256",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_SHA1TRAILER_READER_NEW_SHA1_TRAILER_READER_INVALID_BINDING_2_CHECK_1_PREDICATE => "files-edge-object-edge-transport-sha1trailer-reader-new-sha1-trailer-reader-invalid-binding-2-check-1-predicate",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_SHA1TRAILER_READER_NEW_SHA1_TRAILER_READER_INVALID_BINDING_2_CHECK_2_PREDICATE => "files-edge-object-edge-transport-sha1trailer-reader-new-sha1-trailer-reader-invalid-binding-2-check-2-predicate",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_CREDENTIALS_1_CHECK_1_USERNAME => "files-edge-object-edge-transport-resolve-edge-url-credentials-1-check-1-username",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_CREDENTIALS_1_CHECK_2_PASSWORD => "files-edge-object-edge-transport-resolve-edge-url-credentials-1-check-2-password",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_CREDENTIALS_1_CHECK_1_USERNAME => "files-edge-object-edge-transport-normalize-edge-origin-credentials-1-check-1-username",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_CREDENTIALS_1_CHECK_2_PASSWORD => "files-edge-object-edge-transport-normalize-edge-origin-credentials-1-check-2-password",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_BASE_SHAPE_1_CHECK_1_CANNOT_BE_A_BASE => "files-edge-object-edge-transport-normalize-edge-origin-base-shape-1-check-1-cannot-be-a-base",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_BASE_SHAPE_1_CHECK_2_QUERY => "files-edge-object-edge-transport-normalize-edge-origin-base-shape-1-check-2-query",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_BASE_SHAPE_1_CHECK_3_FRAGMENT => "files-edge-object-edge-transport-normalize-edge-origin-base-shape-1-check-3-fragment",
    FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_BASE_SHAPE_1_CHECK_4_PATH => "files-edge-object-edge-transport-normalize-edge-origin-base-shape-1-check-4-path",
    FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_EMPTY => "files-cleanup-edge-retry-after-integer-empty",
    FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_INVALID_DIGIT => "files-cleanup-edge-retry-after-integer-invalid-digit",
    FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_POS_OVERFLOW => "files-cleanup-edge-retry-after-integer-pos-overflow",
    FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_NEG_OVERFLOW => "files-cleanup-edge-retry-after-integer-neg-overflow",
    FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_ZERO => "files-cleanup-edge-retry-after-integer-zero",
    FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_OTHER => "files-cleanup-edge-retry-after-integer-other",
    FILES_CLEANUP_EDGE_REQUEST_URL_PARSE => "files-cleanup-edge-request-url-parse",
    FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_PATH => "files-cleanup-edge-request-url-binding-path",
    FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_QUERY => "files-cleanup-edge-request-url-binding-query",
    FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_FRAGMENT => "files-cleanup-edge-request-url-binding-fragment",
    FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_USERNAME => "files-cleanup-edge-request-url-binding-username",
    FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_PASSWORD => "files-cleanup-edge-request-url-binding-password",
    FILES_CLEANUP_EDGE_RETRY_AFTER_HEADER_ENCODING => "files-cleanup-edge-retry-after-header-encoding",
    FILES_CLEANUP_EDGE_RESPONSE_BODY_LIMIT => "files-cleanup-edge-response-body-limit",
    FILES_CLEANUP_EDGE_CALL_DRAIN_OWNED_SPACE_CLEANUPS => "files-cleanup-edge-call-drain-owned-space-cleanups",
    FILES_CLEANUP_EDGE_CALL_DRAIN_ACCOUNT_BACKUP_CLEANUP => "files-cleanup-edge-call-drain-account-backup-cleanup",
    FILES_CLEANUP_EDGE_CALL_SEND_SIGNED_PROVIDER_CLEANUP => "files-cleanup-edge-call-send-signed-provider-cleanup",
    FILES_CLEANUP_EDGE_CALL_DRAIN_SPACE_CLEANUP_REQUESTS => "files-cleanup-edge-call-drain-space-cleanup-requests",
    FILES_UPLOAD_STOP_CONTINUE_CANCEL_REQUESTED => "files-upload-stop-continue-cancel-requested",
    FILES_UPLOAD_STOP_CONTINUE_CLAIM_GENERATION_CLOSED => "files-upload-stop-continue-claim-generation-closed",
    FILES_UPLOAD_STOP_TICKET_STORE_GENERATION_CLOSED => "files-upload-stop-ticket-store-generation-closed",
    FILES_UPLOAD_STOP_COMPLETION_CLAIM_REFUSED => "files-upload-stop-completion-claim-refused",
    FILES_UPLOAD_STOP_OBSERVER_CANCEL_REQUESTED => "files-upload-stop-observer-cancel-requested",
    FILES_UPLOAD_STOP_OBSERVER_TRANSFER_GENERATION_CLOSED => "files-upload-stop-observer-transfer-generation-closed",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_1 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-ensure-upload-continues-1",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_1 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-upload-store-ticket-1",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_2 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-ensure-upload-continues-2",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_2 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-upload-store-ticket-2",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_3 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-ensure-upload-continues-3",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_4 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-ensure-upload-continues-4",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_5 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-ensure-upload-continues-5",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_COMPLETION_CLAIMED_1 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-ensure-upload-completion-claimed-1",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_3 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-upload-store-ticket-3",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_COMPLETION_CLAIMED_2 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-ensure-upload-completion-claimed-2",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_6 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-ensure-upload-continues-6",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_4 => "files-upload-stop-call-files-broker-upload-orchestration-upload-file-job-with-broker-upload-store-ticket-4",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_ENSURE_UPLOAD_CONTINUES_1 => "files-upload-stop-call-files-broker-upload-orchestration-begin-upload-session-ensure-upload-continues-1",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_UPLOAD_STORE_TICKET_1 => "files-upload-stop-call-files-broker-upload-orchestration-begin-upload-session-upload-store-ticket-1",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_WAIT_FOR_ACCOUNT_UPLOAD_SLOT_ENSURE_UPLOAD_CONTINUES_1 => "files-upload-stop-call-files-broker-upload-orchestration-wait-for-account-upload-slot-ensure-upload-continues-1",
    FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_WAIT_FOR_ACCOUNT_UPLOAD_SLOT_ENSURE_UPLOAD_CONTINUES_2 => "files-upload-stop-call-files-broker-upload-orchestration-wait-for-account-upload-slot-ensure-upload-continues-2",
    FILES_UPLOAD_STOP_CALL_FILES_CLOUD_LIFECYCLE_OPERATIONS_DRAIN_PENDING_FILE_UPLOADS_WITH_BROKER_UPLOAD_STORE_TICKET_1 => "files-upload-stop-call-files-cloud-lifecycle-operations-drain-pending-file-uploads-with-broker-upload-store-ticket-1",
    FILES_UPLOAD_STOP_CALL_FILES_CLOUD_LIFECYCLE_OPERATIONS_UPLOAD_PROJECT_FILE_WITH_BROKER_UPLOAD_STORE_TICKET_1 => "files-upload-stop-call-files-cloud-lifecycle-operations-upload-project-file-with-broker-upload-store-ticket-1",
    FILES_UPLOAD_STOP_CALL_FILES_CLOUD_LIFECYCLE_OPERATIONS_UPLOAD_FILE_JOB_WITH_AUTHORITY_UPLOAD_STORE_TICKET_1 => "files-upload-stop-call-files-cloud-lifecycle-operations-upload-file-job-with-authority-upload-store-ticket-1",
    FILES_UPLOAD_STOP_OBSERVER_CONTEXT => "files-upload-stop-observer-context",
    FILES_UPLOAD_STOP_STORED_SOURCE_CONTEXT => "files-upload-stop-stored-source-context",
    FILES_UPLOAD_STOP_STORED_SOURCE_STORE_GENERATION_CLOSED => "files-upload-stop-stored-source-store-generation-closed",
    FILES_UPLOAD_STOP_RUNTIME_ENTRY_CONTEXT => "files-upload-stop-runtime-entry-context",
    FILES_EXTERNAL_OPEN_MACOS_EXIT_UNSUCCESSFUL => "files-external-open-macos-exit-unsuccessful",
    FILES_EXTERNAL_OPEN_UNIX_DESKTOP_EXIT_UNSUCCESSFUL => "files-external-open-unix-desktop-exit-unsuccessful",
    FILES_EXTERNAL_OPEN_WINDOWS_EXIT_UNSUCCESSFUL => "files-external-open-windows-exit-unsuccessful",
    FILES_EXTERNAL_OPEN_IOS_UNAVAILABLE => "files-external-open-ios-unavailable",
    NATIVE_DOCUMENT_EDITOR_REQUEST_INVALID => "native-document-editor-request-invalid",
    NATIVE_DOCUMENT_EDITOR_RESPONSE_SERIALIZATION => "native-document-editor-response-serialization",
    FILES_QUARANTINE_PLATFORM_UNSUPPORTED => "files-quarantine-platform-unsupported",
    FILES_QUARANTINE_OPEN_EXTERNAL_CONTEXT => "files-quarantine-open-external-context",
    FILES_QUARANTINE_EXPORT_CONTEXT => "files-quarantine-export-context",
    FILES_SCOPE_PLAINTEXT_CLEANUP_FAILED => "files-scope-plaintext-cleanup-failed",
    FILES_DEFERRED_CLEANUP_RECOVER_REVOKED_SCOPE_PLAINTEXT_1 => "files-deferred-cleanup-recover-revoked-scope-plaintext-1",
    FILES_DEFERRED_CLEANUP_CLEANUP_FILE_PLAINTEXT_FOR_SCOPE_AND_GRANT_1 => "files-deferred-cleanup-cleanup-file-plaintext-for-scope-and-grant-1",
    FILES_DEFERRED_CLEANUP_CLEANUP_FILE_PLAINTEXT_FOR_SCOPE_AND_GRANT_2 => "files-deferred-cleanup-cleanup-file-plaintext-for-scope-and-grant-2",
    FILES_DEFERRED_CLEANUP_CLEANUP_FILE_PLAINTEXT_FOR_SCOPE_AND_GRANT_3 => "files-deferred-cleanup-cleanup-file-plaintext-for-scope-and-grant-3",
    FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_1 => "files-deferred-cleanup-recover-file-materializations-1",
    FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_2 => "files-deferred-cleanup-recover-file-materializations-2",
    FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_3 => "files-deferred-cleanup-recover-file-materializations-3",
    FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_4 => "files-deferred-cleanup-recover-file-materializations-4",
    FILES_DEFERRED_CLEANUP_DRAIN_RECOVERED_ACCESS_SESSION_1 => "files-deferred-cleanup-drain-recovered-access-session-1",
    FILES_CLEANUP_SETTLEMENT_RETRY_LIMIT => "files-cleanup-settlement-retry-limit",
    FILES_CLEANUP_AUTHORITY_UPDATE_MISSING => "files-cleanup-authority-update-missing",
    FILES_INGEST_PROJECT_ID_EMPTY => "files-ingest-project-id-empty",
    FILES_INGEST_SOURCE_EMPTY => "files-ingest-source-empty",
    FILES_INGEST_RESTORED_BINDING_SPACE_ID => "files-ingest-restored-binding-space-id",
    FILES_INGEST_RESTORED_BINDING_ORIGIN_PROJECT_ID => "files-ingest-restored-binding-origin-project-id",
    FILES_INGEST_RESTORED_BINDING_REVISION_ID => "files-ingest-restored-binding-revision-id",
    FILES_INGEST_RESTORED_BINDING_DISPLAY_NAME => "files-ingest-restored-binding-display-name",
    FILES_INGEST_RESTORED_BINDING_MEDIA_TYPE => "files-ingest-restored-binding-media-type",
    FILES_INGEST_RESTORED_BINDING_PLAINTEXT_SIZE => "files-ingest-restored-binding-plaintext-size",
    FILES_INGEST_CIPHER_ENCRYPT => "files-ingest-cipher-encrypt",
    FILES_INGEST_CIPHER_CREATE => "files-ingest-cipher-create",
    FILES_INGEST_PLAINTEXT_SIZE_OVERFLOW => "files-ingest-plaintext-size-overflow",
    FILES_INGEST_PLAINTEXT_EXCEEDS_DECLARED_SIZE => "files-ingest-plaintext-exceeds-declared-size",
    FILES_INGEST_NONCE_DRAW_EXHAUSTED => "files-ingest-nonce-draw-exhausted",
    FILES_INGEST_CIPHERTEXT_TOTAL_SIZE_OVERFLOW => "files-ingest-ciphertext-total-size-overflow",
    FILES_INGEST_FRAME_PADDING_UNAVAILABLE => "files-ingest-frame-padding-unavailable",
    FILES_INGEST_FRAME_COUNT_EMPTY => "files-ingest-frame-count-empty",
    FILES_INGEST_FINAL_PLAINTEXT_SIZE_MISMATCH => "files-ingest-final-plaintext-size-mismatch",
    FILES_INGEST_FINAL_CIPHERTEXT_SIZE_MISMATCH => "files-ingest-final-ciphertext-size-mismatch",
    FILES_INGEST_CIPHERTEXT_EMPTY => "files-ingest-ciphertext-empty",
    FILES_INGEST_FRAME_RECORD_LIMIT => "files-ingest-frame-record-limit",
    FILES_INGEST_FRAME_RECORD_SIZE_RANGE => "files-ingest-frame-record-size-range",
    FILES_INGEST_CONTENT_KEY_MISSING => "files-ingest-content-key-missing",
    FILES_INGEST_STORED_FRAME_COUNT_MISMATCH => "files-ingest-stored-frame-count-mismatch",
    FILES_INGEST_PICKED_SOURCE_NOT_REGULAR => "files-ingest-picked-source-not-regular",
    FILES_RENDITION_IMAGE_READER_CREATE => "files-rendition-image-reader-create",
    FILES_RENDITION_IMAGE_ORIENTATION_READ => "files-rendition-image-orientation-read",
    FILES_RENDITION_IMAGE_PIXELS_DECODE => "files-rendition-image-pixels-decode",
    FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_HIERARCHICAL => "files-rendition-jpeg-header-read-unsupported-hierarchical",
    FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_ARITHMETIC_ENTROPY_CODING => "files-rendition-jpeg-header-read-unsupported-arithmetic-entropy-coding",
    FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_SAMPLE_PRECISION => "files-rendition-jpeg-header-read-unsupported-sample-precision",
    FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_COMPONENT_COUNT => "files-rendition-jpeg-header-read-unsupported-component-count",
    FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_DNL => "files-rendition-jpeg-header-read-unsupported-dnl",
    FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_SUBSAMPLING_RATIO => "files-rendition-jpeg-header-read-unsupported-subsampling-ratio",
    FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_NON_INTEGER_SUBSAMPLING_RATIO => "files-rendition-jpeg-header-read-unsupported-non-integer-subsampling-ratio",
    FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_COLOR_TRANSFORM => "files-rendition-jpeg-header-read-unsupported-color-transform",
    FILES_RENDITION_JPEG_HEADER_READ_FORMAT => "files-rendition-jpeg-header-read-format",
    FILES_RENDITION_JPEG_HEADER_READ_INTERNAL => "files-rendition-jpeg-header-read-internal",
    FILES_RENDITION_JPEG_HEADER_READ => "files-rendition-jpeg-header-read",
    FILES_RENDITION_JPEG_HEADER_MISSING => "files-rendition-jpeg-header-missing",
    FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_HIERARCHICAL => "files-rendition-jpeg-scale-select-unsupported-hierarchical",
    FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_ARITHMETIC_ENTROPY_CODING => "files-rendition-jpeg-scale-select-unsupported-arithmetic-entropy-coding",
    FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_SAMPLE_PRECISION => "files-rendition-jpeg-scale-select-unsupported-sample-precision",
    FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_COMPONENT_COUNT => "files-rendition-jpeg-scale-select-unsupported-component-count",
    FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_DNL => "files-rendition-jpeg-scale-select-unsupported-dnl",
    FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_SUBSAMPLING_RATIO => "files-rendition-jpeg-scale-select-unsupported-subsampling-ratio",
    FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_NON_INTEGER_SUBSAMPLING_RATIO => "files-rendition-jpeg-scale-select-unsupported-non-integer-subsampling-ratio",
    FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_COLOR_TRANSFORM => "files-rendition-jpeg-scale-select-unsupported-color-transform",
    FILES_RENDITION_JPEG_SCALE_SELECT_FORMAT => "files-rendition-jpeg-scale-select-format",
    FILES_RENDITION_JPEG_SCALE_SELECT_INTERNAL => "files-rendition-jpeg-scale-select-internal",
    FILES_RENDITION_JPEG_SCALE_SELECT => "files-rendition-jpeg-scale-select",
    FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_HIERARCHICAL => "files-rendition-jpeg-pixels-decode-unsupported-hierarchical",
    FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_ARITHMETIC_ENTROPY_CODING => "files-rendition-jpeg-pixels-decode-unsupported-arithmetic-entropy-coding",
    FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_SAMPLE_PRECISION => "files-rendition-jpeg-pixels-decode-unsupported-sample-precision",
    FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_COMPONENT_COUNT => "files-rendition-jpeg-pixels-decode-unsupported-component-count",
    FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_DNL => "files-rendition-jpeg-pixels-decode-unsupported-dnl",
    FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_SUBSAMPLING_RATIO => "files-rendition-jpeg-pixels-decode-unsupported-subsampling-ratio",
    FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_NON_INTEGER_SUBSAMPLING_RATIO => "files-rendition-jpeg-pixels-decode-unsupported-non-integer-subsampling-ratio",
    FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_COLOR_TRANSFORM => "files-rendition-jpeg-pixels-decode-unsupported-color-transform",
    FILES_RENDITION_JPEG_PIXELS_DECODE_FORMAT => "files-rendition-jpeg-pixels-decode-format",
    FILES_RENDITION_JPEG_PIXELS_DECODE_INTERNAL => "files-rendition-jpeg-pixels-decode-internal",
    FILES_RENDITION_JPEG_PIXELS_DECODE => "files-rendition-jpeg-pixels-decode",
    FILES_RENDITION_JPEG_LUMA_BUFFER_INVALID => "files-rendition-jpeg-luma-buffer-invalid",
    FILES_RENDITION_JPEG_RGB_BUFFER_INVALID => "files-rendition-jpeg-rgb-buffer-invalid",
    FILES_RENDITION_JPEG_CMYK_BUFFER_INVALID => "files-rendition-jpeg-cmyk-buffer-invalid",
    FILES_RENDITION_JPEG_SIXTEEN_BIT_UNSUPPORTED => "files-rendition-jpeg-sixteen-bit-unsupported",
    FILES_RENDITION_JPEG_DIMENSION_LIMIT => "files-rendition-jpeg-dimension-limit",
    FILES_RENDITION_JPEG_ALLOCATION_LIMIT => "files-rendition-jpeg-allocation-limit",
    FILES_RENDITION_IMAGE_WIDTH_EMPTY => "files-rendition-image-width-empty",
    FILES_RENDITION_IMAGE_HEIGHT_EMPTY => "files-rendition-image-height-empty",
    FILES_RENDITION_PDF_SOURCE_READ => "files-rendition-pdf-source-read",
    FILES_RENDITION_PDF_RESULT_SEND_DISCONNECTED => "files-rendition-pdf-result-send-disconnected",
    FILES_RENDITION_PDF_THREAD_SPAWN => "files-rendition-pdf-thread-spawn",
    FILES_RENDITION_PDF_WAIT_TIMEOUT => "files-rendition-pdf-wait-timeout",
    FILES_RENDITION_PDF_WAIT_DISCONNECTED => "files-rendition-pdf-wait-disconnected",
    FILES_RENDITION_PDF_DEADLINE_UNAVAILABLE => "files-rendition-pdf-deadline-unavailable",
    FILES_RENDITION_PDF_LOAD_DECRYPTION_MISSING_ID_ENTRY => "files-rendition-pdf-load-decryption-missing-id-entry",
    FILES_RENDITION_PDF_LOAD_DECRYPTION_PASSWORD_PROTECTED => "files-rendition-pdf-load-decryption-password-protected",
    FILES_RENDITION_PDF_LOAD_DECRYPTION_INVALID_ENCRYPTION => "files-rendition-pdf-load-decryption-invalid-encryption",
    FILES_RENDITION_PDF_LOAD_DECRYPTION_UNSUPPORTED_ALGORITHM => "files-rendition-pdf-load-decryption-unsupported-algorithm",
    FILES_RENDITION_PDF_LOAD_INVALID => "files-rendition-pdf-load-invalid",
    FILES_RENDITION_PDF_LOAD => "files-rendition-pdf-load",
    FILES_RENDITION_PDF_PAGE_COUNT_RANGE => "files-rendition-pdf-page-count-range",
    FILES_RENDITION_PDF_WIDTH_NONFINITE => "files-rendition-pdf-width-nonfinite",
    FILES_RENDITION_PDF_HEIGHT_NONFINITE => "files-rendition-pdf-height-nonfinite",
    FILES_RENDITION_PDF_WIDTH_NONPOSITIVE => "files-rendition-pdf-width-nonpositive",
    FILES_RENDITION_PDF_HEIGHT_NONPOSITIVE => "files-rendition-pdf-height-nonpositive",
    FILES_RENDITION_PDF_RGBA_BUFFER_INVALID => "files-rendition-pdf-rgba-buffer-invalid",
    FILES_RENDITION_JPEG_OUTPUT_ENCODE => "files-rendition-jpeg-output-encode",
    FILES_RENDITION_JPEG_OUTPUT_EMPTY => "files-rendition-jpeg-output-empty",
    FILES_RENDITION_JPEG_OUTPUT_OVER_LIMIT => "files-rendition-jpeg-output-over-limit",
    FILES_RENDITION_JPEG_OUTPUT_LIMIT_EXHAUSTED => "files-rendition-jpeg-output-limit-exhausted",
    BOOTSTRAP_BOTH_STORE_PATHS_MISSING => "bootstrap-both-store-paths-missing",
    BOOTSTRAP_MAIN_STORE_PATH_MISSING => "bootstrap-main-store-path-missing",
    BOOTSTRAP_VAULT_STORE_PATH_MISSING => "bootstrap-vault-store-path-missing",
    BOOTSTRAP_CONFIG_REQUIRED_PATH_UNKNOWN => "bootstrap-config-required-path-unknown",
    BOOTSTRAP_APP_DATA_DIR_MISSING => "bootstrap-app-data-dir-missing",
    BOOTSTRAP_MAIN_STORE_PATH_RELATIVE => "bootstrap-main-store-path-relative",
    BOOTSTRAP_VAULT_STORE_PATH_RELATIVE => "bootstrap-vault-store-path-relative",
    DESKTOP_TAURI_RUNTIME => "desktop-tauri-runtime",
    DESKTOP_TAURI_WINDOW_LABEL_ALREADY_EXISTS => "desktop-tauri-window-label-already-exists",
    DESKTOP_TAURI_WEBVIEW_LABEL_ALREADY_EXISTS => "desktop-tauri-webview-label-already-exists",
    DESKTOP_TAURI_ASSET_NOT_FOUND => "desktop-tauri-asset-not-found",
    DESKTOP_TAURI_SETUP => "desktop-tauri-setup",
    DESKTOP_TAURI_PLUGIN_INITIALIZATION => "desktop-tauri-plugin-initialization",
    DESKTOP_TAURI_INVALID_URL => "desktop-tauri-invalid-url",
    DESKTOP_TAURI_INVALID_WEBVIEW_URL => "desktop-tauri-invalid-webview-url",
    DESKTOP_TAURI_GLOB_PATTERN => "desktop-tauri-glob-pattern",
    DESKTOP_TAURI_MENU => "desktop-tauri-menu",
    DESKTOP_TAURI_BAD_MENU_ICON => "desktop-tauri-bad-menu-icon",
    DESKTOP_TAURI_BAD_RESOURCE_ID => "desktop-tauri-bad-resource-id",
    DESKTOP_TAURI_ANYHOW => "desktop-tauri-anyhow",
    DESKTOP_TAURI_CANNOT_DESERIALIZE_SCOPE => "desktop-tauri-cannot-deserialize-scope",
    DESKTOP_TAURI_RAW_HANDLE_ERROR => "desktop-tauri-raw-handle-error",
    DESKTOP_TAURI_CSPRNG => "desktop-tauri-csprng",
    DESKTOP_TAURI_ILLEGAL_EVENT_NAME => "desktop-tauri-illegal-event-name",
    DESKTOP_TAURI_CANNOT_REPARENT_WEBVIEW_WINDOW => "desktop-tauri-cannot-reparent-webview-window",
    DESKTOP_TAURI_INVALID_WINDOW_HANDLE => "desktop-tauri-invalid-window-handle",
    DESKTOP_TAURI_FAILED_TO_RECEIVE_MESSAGE => "desktop-tauri-failed-to-receive-message",
    DESKTOP_TAURI_NO_PARENT => "desktop-tauri-no-parent",
    DESKTOP_TAURI_NO_EXTENSION => "desktop-tauri-no-extension",
    DESKTOP_TAURI_NO_BASENAME => "desktop-tauri-no-basename",
    DESKTOP_TAURI_UNKNOWN_PATH => "desktop-tauri-unknown-path",
    DESKTOP_TAURI_WINDOW_NOT_FOUND => "desktop-tauri-window-not-found",
    DESKTOP_TAURI_WEBVIEW_NOT_FOUND => "desktop-tauri-webview-not-found",
    DESKTOP_TAURI_UNSTABLE_FEATURE_NOT_SUPPORTED => "desktop-tauri-unstable-feature-not-supported",
    DESKTOP_TAURI_INVOKE_KEY => "desktop-tauri-invoke-key",
    DESKTOP_TAURI_UNKNOWN_VARIANT => "desktop-tauri-unknown-variant",
    DESKTOP_REVEAL_PHRASE_REFRESH => "desktop-reveal-phrase-refresh",
    DESKTOP_CONFIRM_VERIFICATION_REFRESH => "desktop-confirm-verification-refresh",
    DESKTOP_MUTATION_ALL_SURFACES_REFRESH => "desktop-mutation-all-surfaces-refresh",
    DESKTOP_MEMBERSHIP_CHANGE_REFRESH => "desktop-membership-change-refresh",
    DESKTOP_BRIDGE_UNLOCK_REFRESH => "desktop-bridge-unlock-refresh",
    BRIDGE_LOCAL_CHANGE_REFRESH => "bridge-local-change-refresh",
    DESKTOP_REMINDER_RECONCILE_RETRY => "desktop-reminder-reconcile-retry",
    DESKTOP_CAPTURE_PARSER_RESOURCE_ROOT => "desktop-capture-parser-resource-root",
    DESKTOP_UPDATER_EMPTY_ENDPOINTS => "desktop-updater-empty-endpoints",
    DESKTOP_UPDATER_IO => "desktop-updater-io",
    DESKTOP_UPDATER_SEMVER => "desktop-updater-semver",
    DESKTOP_UPDATER_SERIALIZATION => "desktop-updater-serialization",
    DESKTOP_UPDATER_RELEASE_NOT_FOUND => "desktop-updater-release-not-found",
    DESKTOP_UPDATER_UNSUPPORTED_ARCH => "desktop-updater-unsupported-arch",
    DESKTOP_UPDATER_UNSUPPORTED_OS => "desktop-updater-unsupported-os",
    DESKTOP_UPDATER_EXTRACT_PATH => "desktop-updater-extract-path",
    DESKTOP_UPDATER_URL_PARSE => "desktop-updater-url-parse",
    DESKTOP_UPDATER_REQUEST => "desktop-updater-request",
    DESKTOP_UPDATER_TARGET_NOT_FOUND => "desktop-updater-target-not-found",
    DESKTOP_UPDATER_TARGETS_NOT_FOUND => "desktop-updater-targets-not-found",
    DESKTOP_UPDATER_NETWORK => "desktop-updater-network",
    DESKTOP_UPDATER_MINISIGN => "desktop-updater-minisign",
    DESKTOP_UPDATER_BASE64 => "desktop-updater-base64",
    DESKTOP_UPDATER_SIGNATURE_UTF8 => "desktop-updater-signature-utf8",
    DESKTOP_UPDATER_EXTRACT => "desktop-updater-extract",
    DESKTOP_UPDATER_TEMP_DIR_MOUNT => "desktop-updater-temp-dir-mount",
    DESKTOP_UPDATER_BINARY_NOT_IN_ARCHIVE => "desktop-updater-binary-not-in-archive",
    DESKTOP_UPDATER_TEMP_DIR_NOT_FOUND => "desktop-updater-temp-dir-not-found",
    DESKTOP_UPDATER_AUTHENTICATION => "desktop-updater-authentication",
    DESKTOP_UPDATER_DEB_INSTALL => "desktop-updater-deb-install",
    DESKTOP_UPDATER_PACKAGE_INSTALL => "desktop-updater-package-install",
    DESKTOP_UPDATER_INVALID_FORMAT => "desktop-updater-invalid-format",
    DESKTOP_UPDATER_HTTP => "desktop-updater-http",
    DESKTOP_UPDATER_INVALID_HEADER_VALUE => "desktop-updater-invalid-header-value",
    DESKTOP_UPDATER_INVALID_HEADER_NAME => "desktop-updater-invalid-header-name",
    DESKTOP_UPDATER_FORMAT_DATE => "desktop-updater-format-date",
    DESKTOP_UPDATER_INSECURE_TRANSPORT => "desktop-updater-insecure-transport",
    DESKTOP_UPDATER_UNKNOWN_VARIANT => "desktop-updater-unknown-variant",
    DESKTOP_MAIN_WINDOW_PRESENTATION => "desktop-main-window-presentation",
    FEEDBACK_OFFLINE => "feedback-offline",
    FEEDBACK_TOO_LARGE => "feedback-too-large",
    FEEDBACK_REJECTED => "feedback-rejected",
    FEEDBACK_UNAVAILABLE => "feedback-unavailable",
    FEEDBACK_PRODUCT_ENCODE => "feedback-product-encode",
    FEEDBACK_BUNDLE_DECODE => "feedback-bundle-decode",
    FEEDBACK_ENDPOINT_PARSE => "feedback-endpoint-parse",
    FEEDBACK_ENDPOINT_JOIN => "feedback-endpoint-join",
    FEEDBACK_CLIENT_BUILD => "feedback-client-build",
    FEEDBACK_RECEIPT_DECODE => "feedback-receipt-decode",
    FEEDBACK_HTTP_SEND => "feedback-http-send",
    FEEDBACK_HTTP_READ => "feedback-http-read",
    FEEDBACK_HTTP_BUILDER => "feedback-http-builder",
    FEEDBACK_HTTP_CONNECT => "feedback-http-connect",
    FEEDBACK_HTTP_TIMEOUT => "feedback-http-timeout",
    FEEDBACK_HTTP_REDIRECT => "feedback-http-redirect",
    FEEDBACK_HTTP_STATUS => "feedback-http-status",
    FEEDBACK_HTTP_BODY => "feedback-http-body",
    FEEDBACK_HTTP_DECODE => "feedback-http-decode",
    FEEDBACK_HTTP_REQUEST => "feedback-http-request",
    FEEDBACK_HTTP_OTHER => "feedback-http-other",
    DESKTOP_FEEDBACK_WINDOW_FOCUS => "desktop-feedback-window-focus",
    DESKTOP_FEEDBACK_WINDOW_OPEN => "desktop-feedback-window-open",
    DESKTOP_FEEDBACK_EVENT_EMIT => "desktop-feedback-event-emit",
    DESKTOP_LEGAL_NOTICES_EVENT_EMIT => "desktop-legal-notices-event-emit",
    DESKTOP_MENU_SHORTCUT_WINDOW_OPEN => "desktop-menu-shortcut-window-open",
    DESKTOP_MENU_SHORTCUT_WINDOW_FOCUS => "desktop-menu-shortcut-window-focus",
    DESKTOP_MENU_SHORTCUT_EVENT_EMIT => "desktop-menu-shortcut-event-emit",
    DESKTOP_MENU_SHORTCUT_ENABLE => "desktop-menu-shortcut-enable",
    DESKTOP_DOCUMENT_PDF_WEBVIEW => "desktop-document-pdf-webview",
    DESKTOP_WORD_IMAGE_DECODE => "desktop-word-image-decode",
    DESKTOP_WORD_PACKAGE_WRITE => "desktop-word-package-write",
    DESKTOP_MAIN_WINDOW_RESTORE => "desktop-main-window-restore",
    DESKTOP_OUTBOX_RESTART_RECONCILIATION => "desktop-outbox-restart-reconciliation",
    DESKTOP_BACKGROUND_RESTART_RECONCILIATION => "desktop-background-restart-reconciliation",
    SYNC_MEMBERSHIP_LIFECYCLE_OBSERVATION_FAILED => "sync-membership-lifecycle-observation-failed",
    SYNC_UNSENT_WORK_REDUCTION_TASK_FAILED => "sync-unsent-work-reduction-task-failed",
    SYNC_ROUND_PRESENTATION_FAILED => "sync-round-presentation-failed",
    BOOTSTRAP_STORE_PAIR_CHANGED_AFTER_SECRET => "bootstrap-store-pair-changed-after-secret",
    BOOTSTRAP_MINTED_SECRET_MISSING => "bootstrap-minted-secret-missing",
    BOOTSTRAP_SECRET_EMPTY => "bootstrap-secret-empty",
    DESKTOP_WINDOW_SHOW => "desktop-window-show",
    DESKTOP_WINDOW_UNMINIMIZE => "desktop-window-unminimize",
    DESKTOP_WINDOW_SET_FOCUS => "desktop-window-set-focus",
    DESKTOP_REVEAL_PHRASE_REFRESH_UNEXPECTED_REASON => "desktop-reveal-phrase-refresh-unexpected-reason",
    DESKTOP_CONFIRM_VERIFICATION_REFRESH_UNEXPECTED_REASON => "desktop-confirm-verification-refresh-unexpected-reason",
    DESKTOP_MUTATION_ALL_SURFACES_REFRESH_UNEXPECTED_REASON => "desktop-mutation-all-surfaces-refresh-unexpected-reason",
    DESKTOP_MEMBERSHIP_CHANGE_REFRESH_UNEXPECTED_REASON => "desktop-membership-change-refresh-unexpected-reason",
    DESKTOP_BRIDGE_UNLOCK_REFRESH_UNEXPECTED_REASON => "desktop-bridge-unlock-refresh-unexpected-reason",
    BRIDGE_LOCAL_CHANGE_REFRESH_UNEXPECTED_REASON => "bridge-local-change-refresh-unexpected-reason",
    SYNC_ROUND_PRESENTATION_UNEXPECTED_REASON => "sync-round-presentation-unexpected-reason",
    BOOTSTRAP_SECRET_LOAD_CANONICAL => "bootstrap-secret-load-canonical",
    BOOTSTRAP_SECRET_ADD_CANONICAL => "bootstrap-secret-add-canonical",
    BOOTSTRAP_SECRET_DELETE_CANONICAL => "bootstrap-secret-delete-canonical",
    COMMAND_BINDINGS_WRITE_OR_CHECK_GENERATED_REFUSED_1 => "command-bindings-write-or-check-generated-refused-1",
    COMMAND_BINDINGS_RENDER_COMMAND_MAP_REFUSED_1 => "command-bindings-render-command-map-refused-1",
    COMMAND_BINDINGS_REJECT_UNREGISTERED_COMMAND_DTOS_REFUSED_1 => "command-bindings-reject-unregistered-command-dtos-refused-1",
    COMMAND_BINDINGS_REJECT_ORPHAN_DTO_DECLARATIONS_REFUSED_1 => "command-bindings-reject-orphan-dto-declarations-refused-1",
    COMMAND_BINDINGS_BINDING_SOURCE_MODULE_IDENTITIES_REFUSED_1 => "command-bindings-binding-source-module-identities-refused-1",
    COMMAND_BINDINGS_SOURCE_MODULE_PATH_REFUSED_1 => "command-bindings-source-module-path-refused-1",
    COMMAND_BINDINGS_SOURCE_MODULE_PATH_REFUSED_2 => "command-bindings-source-module-path-refused-2",
    COMMAND_BINDINGS_SOURCE_MODULE_PATH_REFUSED_3 => "command-bindings-source-module-path-refused-3",
    COMMAND_BINDINGS_RENDER_DESKTOP_OWNED_TYPES_REFUSED_1 => "command-bindings-render-desktop-owned-types-refused-1",
    COMMAND_BINDINGS_RENDER_COMMAND_DATATYPE_REFUSED_1 => "command-bindings-render-command-datatype-refused-1",
    COMMAND_BINDINGS_RENDER_COMMAND_DATATYPE_REFUSED_2 => "command-bindings-render-command-datatype-refused-2",
    COMMAND_BINDINGS_RENDER_DESKTOP_OWNED_TYPES_PROVIDER_1 => "command-bindings-render-desktop-owned-types-provider-1",
    RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_1 => "response-validators-zod-emitter-schema-refused-1",
    RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_2 => "response-validators-zod-emitter-schema-refused-2",
    RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_3 => "response-validators-zod-emitter-schema-refused-3",
    RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_4 => "response-validators-zod-emitter-schema-refused-4",
    RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_5 => "response-validators-zod-emitter-schema-refused-5",
    RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_6 => "response-validators-zod-emitter-schema-refused-6",
    RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_7 => "response-validators-zod-emitter-schema-refused-7",
    RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_8 => "response-validators-zod-emitter-schema-refused-8",
    RESPONSE_VALIDATORS_STRICT_OBJECT_REFUSED_1 => "response-validators-strict-object-refused-1",
    RESPONSE_VALIDATORS_RENDER_RESPONSE_VALIDATORS_PROVIDER_1 => "response-validators-render-response-validators-provider-1",
    RESPONSE_VALIDATORS_RENDER_RESPONSE_VALIDATORS_PROVIDER_2 => "response-validators-render-response-validators-provider-2",
    RESPONSE_VALIDATORS_JSON_STRING_PROVIDER_1 => "response-validators-json-string-provider-1",
    BOOTSTRAP_KEYCHAIN_LOAD_SERVICE_NAME_PREFIX_INVALID => "bootstrap-keychain-load-service-name-prefix-invalid",
    BOOTSTRAP_KEYCHAIN_LOAD_SERVICE_NAME_CHARACTERS_INVALID => "bootstrap-keychain-load-service-name-characters-invalid",
    BOOTSTRAP_KEYCHAIN_LOAD_ACCOUNT_NAME_PREFIX_INVALID => "bootstrap-keychain-load-account-name-prefix-invalid",
    BOOTSTRAP_KEYCHAIN_LOAD_ACCOUNT_NAME_CHARACTERS_INVALID => "bootstrap-keychain-load-account-name-characters-invalid",
    BOOTSTRAP_KEYCHAIN_LOAD_DISABLED_IN_TESTS => "bootstrap-keychain-load-disabled-in-tests",
    BOOTSTRAP_KEYCHAIN_ADD_SERVICE_NAME_PREFIX_INVALID => "bootstrap-keychain-add-service-name-prefix-invalid",
    BOOTSTRAP_KEYCHAIN_ADD_SERVICE_NAME_CHARACTERS_INVALID => "bootstrap-keychain-add-service-name-characters-invalid",
    BOOTSTRAP_KEYCHAIN_ADD_ACCOUNT_NAME_PREFIX_INVALID => "bootstrap-keychain-add-account-name-prefix-invalid",
    BOOTSTRAP_KEYCHAIN_ADD_ACCOUNT_NAME_CHARACTERS_INVALID => "bootstrap-keychain-add-account-name-characters-invalid",
    BOOTSTRAP_KEYCHAIN_ADD_DISABLED_IN_TESTS => "bootstrap-keychain-add-disabled-in-tests",
    BOOTSTRAP_KEYCHAIN_DELETE_SERVICE_NAME_PREFIX_INVALID => "bootstrap-keychain-delete-service-name-prefix-invalid",
    BOOTSTRAP_KEYCHAIN_DELETE_SERVICE_NAME_CHARACTERS_INVALID => "bootstrap-keychain-delete-service-name-characters-invalid",
    BOOTSTRAP_KEYCHAIN_DELETE_ACCOUNT_NAME_PREFIX_INVALID => "bootstrap-keychain-delete-account-name-prefix-invalid",
    BOOTSTRAP_KEYCHAIN_DELETE_ACCOUNT_NAME_CHARACTERS_INVALID => "bootstrap-keychain-delete-account-name-characters-invalid",
    BOOTSTRAP_KEYCHAIN_DELETE_DISABLED_IN_TESTS => "bootstrap-keychain-delete-disabled-in-tests",
    BOOTSTRAP_KEYCHAIN_FIND_UNSUPPORTED_PLATFORM => "bootstrap-keychain-find-unsupported-platform",
    BOOTSTRAP_KEYCHAIN_ADD_UNSUPPORTED_PLATFORM => "bootstrap-keychain-add-unsupported-platform",
    BOOTSTRAP_KEYCHAIN_DELETE_UNSUPPORTED_PLATFORM => "bootstrap-keychain-delete-unsupported-platform",
    BOOTSTRAP_DPAPI_LOCAL_APP_DATA_MISSING => "bootstrap-dpapi-local-app-data-missing",
    BOOTSTRAP_DPAPI_BLOB_TOO_LARGE => "bootstrap-dpapi-blob-too-large",
    BOOTSTRAP_DPAPI_PROTECT => "bootstrap-dpapi-protect",
    BOOTSTRAP_DPAPI_UNPROTECT => "bootstrap-dpapi-unprotect",
    BOOTSTRAP_STORE_PAIR_INCONSISTENT => "bootstrap-store-pair-inconsistent",
    BOOTSTRAP_BOOTSTRAP_SECRET_MISSING => "bootstrap-bootstrap-secret-missing",
    BOOTSTRAP_BOOTSTRAP_SECRET_MISMATCH => "bootstrap-bootstrap-secret-mismatch",
    BOOTSTRAP_LOCAL_VAULT_OPENABLE => "bootstrap-local-vault-openable",

    SCOPE_CLOSED => "scope-closed",
    MEMBER_REMOVED => "member-removed",
    ACCOUNT_BINDING_MISMATCH => "account-binding-mismatch",
    ACCOUNT_BINDING_REQUIRED => "account-binding-required",
    ACCOUNT_BOOTSTRAP_REQUIRED => "account-bootstrap-required",
    ACCOUNT_DELETED => "account-deleted",
    START_OVER_DEVICE_NOT_RETIRED => "start-over-device-not-retired",
    ACCOUNT_FROZEN => "account-frozen",
    ACCOUNT_MISMATCH => "account-mismatch",
    ACCOUNT_SESSION_EXPIRED => "account-session-expired",
    ACCOUNT_SESSION_INVALID => "account-session-invalid",
    ACCOUNT_VERIFICATION_REQUIRED => "account-verification-required",
    ACCOUNT_VERIFICATION_UNAVAILABLE => "account-verification-unavailable",
    ADMISSION_BASELINE_PENDING => "admission-baseline-pending",
    BINDING_STATEMENT_REQUIRED => "binding-statement-required",
    CAPTURE_DEFAULT_SPACE_UNAVAILABLE => "capture-default-space-unavailable",
    CAPTURE_THOUGHT_IS_NOT_SPACE_SCOPED => "capture-thought-is-not-space-scoped",
    CLI_GRANT_STALE => "cli-grant-stale",
    CLIENT_MUTATION_CONFLICT => "client-mutation-conflict",
    CLOUD_SESSION_FAILED => "cloud-session-failed",
    CONNECTION_REQUIRED => "connection-required",
    DELETED_SURFACE_STREAM => "deleted-surface-stream",
    DEVICE_ADMISSION_KEY_PACKAGE_ENCODING_INVALID => "device-admission-key-package-encoding-invalid",
    DEVICE_ADMISSION_PACKAGE_JSON_INVALID => "device-admission-package-json-invalid",
    DEVICE_ADMISSION_SIGNING_KEY_ENCODING_INVALID => "device-admission-signing-key-encoding-invalid",
    DEVICE_RELINK_REQUIRED => "device-relink-required",
    DEVICE_SIGNED_OUT_OF_ACCOUNT => "device-signed-out-of-account",
    DEVICE_SIGNING_KEY_UNAVAILABLE => "device-signing-key-unavailable",
    DOCUMENT_ADMISSION_NATIVE_STRUCTURE_PENDING => "document-admission-native-structure-pending",
    DOCUMENT_LANE_BASELINE_PART_INVALID => "document-lane-baseline-part-invalid",
    DOCUMENT_LANE_BASELINE_AUTHORITY_CHANGED => "document-lane-baseline-authority-changed",
    DOCUMENT_LANE_BASELINE_AUTHORITY_UNAVAILABLE => "document-lane-baseline-authority-unavailable",
    DOCUMENT_LANE_BASELINE_ALREADY_SETTLED => "document-lane-baseline-already-settled",
    DOCUMENT_LANE_BODY_AUTHENTICATION_FAILED => "document-lane-body-authentication-failed",
    DOCUMENT_LANE_BODY_CANONICALIZATION_INVALID => "document-lane-body-canonicalization-invalid",
    DOCUMENT_LANE_BODY_KIND_UNSUPPORTED => "document-lane-body-kind-unsupported",
    DOCUMENT_LANE_BODY_REQUIRES_DOCUMENT_ROUTE => "document-lane-body-requires-document-route",
    DOCUMENT_LANE_BODY_SEAL_FAILED => "document-lane-body-seal-failed",
    DOCUMENT_LANE_CONTENT_IDENTITY_INVALID => "document-lane-content-identity-invalid",
    DOCUMENT_LANE_COORDINATE_REQUIRED => "document-lane-coordinate-required",
    DOCUMENT_LANE_EAGER_CLAIM_UNAVAILABLE => "document-lane-eager-claim-unavailable",
    DOCUMENT_LANE_EAGER_CONFIRMATION_FAILED => "document-lane-eager-confirmation-failed",
    DOCUMENT_LANE_EAGER_DEVICE_LIMIT => "document-lane-eager-device-limit",
    DOCUMENT_LANE_EAGER_LIVE_SESSION_UNAVAILABLE => "document-lane-eager-live-session-unavailable",
    DOCUMENT_LANE_EAGER_ROW_AWAITING_REAUTHOR => "document-lane-eager-row-awaiting-reauthor",
    DOCUMENT_LANE_EAGER_SPAWN_UNAVAILABLE => "document-lane-eager-spawn-unavailable",
    DOCUMENT_LANE_EAGER_SUBSCRIPTION_INACTIVE => "document-lane-eager-subscription-inactive",
    DOCUMENT_LANE_EAGER_TRANSPORT_UNAVAILABLE => "document-lane-eager-transport-unavailable",
    DOCUMENT_LANE_ENVELOPE_OVERSIZED => "document-lane-envelope-oversized",
    DOCUMENT_LANE_ENVELOPE_SHAPE_INVALID => "document-lane-envelope-shape-invalid",
    DOCUMENT_LANE_EPOCH_KEY_DERIVATION_FAILED => "document-lane-epoch-key-derivation-failed",
    DOCUMENT_LANE_EPOCH_MISMATCH => "document-lane-epoch-mismatch",
    DOCUMENT_LANE_EPOCH_SUPERSEDED => "document-lane-epoch-superseded",
    DOCUMENT_LANE_INELIGIBLE_BODY => "document-lane-ineligible-body",
    DOCUMENT_LANE_PROFILE_REQUIRED => "document-lane-profile-required",
    DOCUMENT_LANE_RELAY_POSITION_REQUIRED => "document-lane-relay-position-required",
    DOCUMENT_LANE_REMOVED_AUTHOR_ROW => "document-lane-removed-author-row",
    DOCUMENT_LANE_UNBOUND_DOCUMENT => "document-lane-unbound-document",
    NATIVE_REMOVED_AUTHOR_ROW_REFUSED => "native-removed-author-row-refused",
    STRUCTURE_BINDING_PROJECT_MISSING => "structure-binding-project-missing",
    PROJECT_OUTSIDE_SPACE => "project-outside-space",
    DOCUMENT_LANE_RECEIPT_ENVELOPE_SHAPE_INVALID => "document-lane-receipt-envelope-shape-invalid",
    DOCUMENT_LANE_RECEIPT_RETAINED_PUBLICATION_INVALID => "document-lane-receipt-retained-publication-invalid",
    DOCUMENT_LANE_MULTIPART_AUTHORITY_REFUSED => "document-lane-multipart-authority-refused",
    DOCUMENT_LANE_MULTIPART_DOCUMENT_TOMBSTONED => "document-lane-multipart-document-tombstoned",
    DOCUMENT_LANE_MULTIPART_IDENTITY_CONFLICT => "document-lane-multipart-identity-conflict",
    DOCUMENT_LANE_UPDATE_PART_COUNT_INVALID => "document-lane-update-part-count-invalid",
    DOCUMENT_LANE_UPDATE_PART_INVALID => "document-lane-update-part-invalid",
    DOCUMENTS_NOT_YET_AVAILABLE => "documents-not-yet-available",
    DUPLICATE_LOCATOR => "duplicate-locator",
    EMPTY_ACCOUNT_SUBJECT => "empty-account-subject",
    EMPTY_CLIENT_MUTATION_ID => "empty-client-mutation-id",
    EMPTY_DEVICE_BINDING_ID => "empty-device-binding-id",
    EMPTY_DEVICE_ID => "empty-device-id",
    EMPTY_ENCRYPTION_KEY => "empty-encryption-key",
    FILE_CLEANUP_WORKER_JOIN_FAILED => "file-cleanup-worker-join-failed",
    FILE_AUTHORITY_ACCOUNT_MISMATCH => "file-authority-account-mismatch",
    FILE_AUTHORITY_DEVICE_MISMATCH => "file-authority-device-mismatch",
    FILE_AUTHORITY_REVISION_MISMATCH => "file-authority-revision-mismatch",
    FILE_AUTHORITY_ROUTING_MISMATCH => "file-authority-routing-mismatch",
    EMPTY_FILE_ID => "empty-file-id",
    EMPTY_PARTICIPANT_ID => "empty-participant-id",
    EMPTY_REVISION_ID => "empty-revision-id",
    EMPTY_SCOPE_ID => "empty-scope-id",
    EMPTY_SPACE_ID => "empty-space-id",
    EMPTY_STREAM_ID => "empty-stream-id",
    EMPTY_UPDATE => "empty-update",
    EMPTY_VAULT_ID => "empty-vault-id",
    EMPTY_WRAP_ID => "empty-wrap-id",
    EMPTY_WRAPPED_ROOT => "empty-wrapped-root",
    ENCRYPTION_UNAVAILABLE => "encryption-unavailable",
    GRANT_REVOKED => "grant-revoked",
    HEAD_ATTESTATION_COVERAGE_EXCEEDED => "head-attestation-coverage-exceeded",
    IDENTITY_ASSERTION_INVALID => "identity-assertion-invalid",
    IDENTITY_ASSERTION_PUBLICATION_UNAVAILABLE => "identity-assertion-publication-unavailable",
    IDENTITY_ASSERTION_REQUIRED => "identity-assertion-required",
    IDENTITY_ASSERTION_UNAUTHORIZED_PARTY => "identity-assertion-unauthorized-party",
    IDENTITY_ASSERTION_VERIFIED_EMAIL_UNAVAILABLE => "identity-assertion-verified-email-unavailable",
    NOTIFICATION_AUTHORIZE_NOT_ALLOWED => "notification-authorize-not-allowed",
    NOTIFICATION_AUTHORIZE_ATTACHMENT_INVALID_URL => "notification-authorize-attachment-invalid-url",
    NOTIFICATION_AUTHORIZE_ATTACHMENT_UNRECOGNIZED_TYPE => "notification-authorize-attachment-unrecognized-type",
    NOTIFICATION_AUTHORIZE_ATTACHMENT_INVALID_FILE_SIZE => "notification-authorize-attachment-invalid-file-size",
    NOTIFICATION_AUTHORIZE_ATTACHMENT_NOT_IN_DATA_STORE => "notification-authorize-attachment-not-in-data-store",
    NOTIFICATION_AUTHORIZE_ATTACHMENT_MOVE_FAILED => "notification-authorize-attachment-move-failed",
    NOTIFICATION_AUTHORIZE_ATTACHMENT_CORRUPT => "notification-authorize-attachment-corrupt",
    NOTIFICATION_AUTHORIZE_NO_DATE => "notification-authorize-no-date",
    NOTIFICATION_AUTHORIZE_NO_CONTENT => "notification-authorize-no-content",
    NOTIFICATION_AUTHORIZE_CONTENT_PROVIDER_OBJECT_NOT_ALLOWED => "notification-authorize-content-provider-object-not-allowed",
    NOTIFICATION_AUTHORIZE_CONTENT_PROVIDER_INVALID => "notification-authorize-content-provider-invalid",
    NOTIFICATION_AUTHORIZE_BADGE_INVALID => "notification-authorize-badge-invalid",
    NOTIFICATION_AUTHORIZE_PLATFORM_UNSUPPORTED => "notification-authorize-platform-unsupported",
    NOTIFICATION_AUTHORIZE_EXECUTABLE_UNAVAILABLE => "notification-authorize-executable-unavailable",
    NOTIFICATION_AUTHORIZE_NOT_APP_BUNDLE => "notification-authorize-not-app-bundle",
    NOTIFICATION_AUTHORIZE_WINDOWS_TOAST_SETTING_UNAVAILABLE => "notification-authorize-windows-toast-setting-unavailable",
    NOTIFICATION_WINDOWS_TOAST_ACTIVATOR_UNAVAILABLE => "notification-windows-toast-activator-unavailable",
    NOTIFICATION_SUBMIT_PLATFORM_UNSUPPORTED => "notification-submit-platform-unsupported",
    NOTIFICATION_SUBMIT_EXECUTABLE_UNAVAILABLE => "notification-submit-executable-unavailable",
    NOTIFICATION_SUBMIT_NOT_APP_BUNDLE => "notification-submit-not-app-bundle",
    NOTIFICATION_SUBMIT_WINDOWS_TOAST_FAILED => "notification-submit-windows-toast-failed",
    NOTIFICATION_WORKER_WAKEUPS_POISONED => "notification-worker-wakeups-poisoned",
    NOTIFICATION_WORKER_WAKEUP_CHANNEL_CLOSED => "notification-worker-wakeup-channel-closed",
    NOTIFICATION_AUTHORIZE_CALLBACK_OBSERVATION_POISONED => "notification-authorize-callback-observation-poisoned",
    NOTIFICATION_AUTHORIZE_ANSWER_OBSERVATION_POISONED => "notification-authorize-answer-observation-poisoned",
    NOTIFICATION_STORE_PERSIST_SPACE_REMINDER_INTENTS => "notification-store-persist-space-reminder-intents",
    NOTIFICATION_STORE_REMINDER_INTENT_IS_CURRENT => "notification-store-reminder-intent-is-current",
    NOTIFICATION_STORE_LIST_ALL_BACKGROUND_REMINDER_INTENTS => "notification-store-list-all-background-reminder-intents",
    NOTIFICATION_STORE_LIST_REMINDER_SPACE_NAMES => "notification-store-list-reminder-space-names",
    NOTIFICATION_STORE_LIST_ALL_REMINDER_SCHEDULE_REGISTRATIONS => "notification-store-list-all-reminder-schedule-registrations",
    NOTIFICATION_STORE_SCHEDULE_BACKGROUND_REMINDER_OCCURRENCE => "notification-store-schedule-background-reminder-occurrence",
    NOTIFICATION_STORE_UPSERT_BACKGROUND_NOTIFICATION_RECORD => "notification-store-upsert-background-notification-record",
    NOTIFICATION_STORE_UPSERT_BACKGROUND_NOTIFICATION_RECORD_WITH_ACCOUNT_NOTIFICATION => "notification-store-upsert-background-notification-record-with-account-notification",
    NOTIFICATION_STORE_INSERT_ACCOUNT_NOTIFICATION => "notification-store-insert-account-notification",
    NOTIFICATION_STORE_MARK_ACCOUNT_NOTIFICATION_READ => "notification-store-mark-account-notification-read",
    NOTIFICATION_STORE_LOAD_BACKGROUND_NOTIFICATION_RECORD => "notification-store-load-background-notification-record",
    NOTIFICATION_STORE_LOAD_REMINDER_SCHEDULE_REGISTRATION_BY_NOTIFICATION => "notification-store-load-reminder-schedule-registration-by-notification",
    NOTIFICATION_STORE_LIST_ALL_BACKGROUND_NOTIFICATION_RECORDS => "notification-store-list-all-background-notification-records",
    NOTIFICATION_STORE_UPSERT_BACKGROUND_CLEANUP_MARKER => "notification-store-upsert-background-cleanup-marker",
    NOTIFICATION_STORE_LIST_BACKGROUND_CLEANUP_MARKERS => "notification-store-list-background-cleanup-markers",
    NOTIFICATION_STORE_DELETE_BACKGROUND_CLEANUP_MARKER => "notification-store-delete-background-cleanup-marker",
    NOTIFICATION_STORE_AVAILABLE_SPACE_GRANT_FOR_SPACE => "notification-store-available-space-grant-for-space",
    NOTIFICATION_STORE_VALIDATED_SPACE_GRANT_FOR_SPACE => "notification-store-validated-space-grant-for-space",
    NOTIFICATION_STORE_INTENT_GRANT_EPOCH_MISMATCH => "notification-store-intent-grant-epoch-mismatch",
    NOTIFICATION_STORE_INTENT_HEAD_READ_FAILED => "notification-store-intent-head-read-failed",
    NOTIFICATION_STORE_INTENT_HEAD_UNCONFIRMED => "notification-store-intent-head-unconfirmed",
    NOTIFICATION_STORE_INTENT_WRITE_FAILED => "notification-store-intent-write-failed",
    NOTIFICATION_STORE_GRANT_ACCOUNT_BINDING_MISSING => "notification-store-grant-account-binding-missing",
    NOTIFICATION_STORE_GRANT_AUTHORITY_READ_FAILED => "notification-store-grant-authority-read-failed",
    NOTIFICATION_STORE_GRANT_AUTHORITY_MISSING => "notification-store-grant-authority-missing",
    NOTIFICATION_STORE_GRANT_RECORD_MISSING => "notification-store-grant-record-missing",
    NOTIFICATION_STORE_GRANT_AUTHORITY_SPACE_MISMATCH => "notification-store-grant-authority-space-mismatch",
    NOTIFICATION_STORE_GRANT_TUPLE_MISMATCH => "notification-store-grant-tuple-mismatch",
    NOTIFICATION_STORE_GRANT_RECORD_READ_FAILED => "notification-store-grant-record-read-failed",
    NOTIFICATION_STORE_GRANT_PROVIDER_REFUSED => "notification-store-grant-provider-refused",
    NOTIFICATION_STORE_GRANT_VALIDATION_REFUSED => "notification-store-grant-validation-refused",
    NOTIFICATION_PROVIDER_LOSS_AUTHORITY_STATE_POISONED => "notification-provider-loss-authority-state-poisoned",
    NOTIFICATION_RUNTIME_AUTHORITY_ACCOUNT_BINDING_FAILED => "notification-runtime-authority-account-binding-failed",
    NOTIFICATION_RUNTIME_AUTHORITY_PROVIDER_FAILED => "notification-runtime-authority-provider-failed",
    NOTIFICATION_KERNEL_STATUS_SELECTION_POISONED => "notification-kernel-status-selection-poisoned",
    NOTIFICATION_CLICK_REQUEST_STORE_GATE_CLOSED => "notification-click-request-store-gate-closed",
    NOTIFICATION_CLICK_REQUEST_RUNTIME_LOCKED => "notification-click-request-runtime-locked",
    NOTIFICATION_HOST_AUTHORITY_ACCOUNT_BINDING_FAILED => "notification-host-authority-account-binding-failed",
    NOTIFICATION_HOST_AUTHORITY_PROVIDER_FAILED => "notification-host-authority-provider-failed",
    NOTIFICATION_HOST_AUTHORITY_PRESENTATION_LOCKED => "notification-host-authority-presentation-locked",
    NOTIFICATION_HOST_AUTHORITY_RUNTIME_LOCKED => "notification-host-authority-runtime-locked",
    NOTIFICATION_HOST_AUTHORITY_RUNTIME_ERROR => "notification-host-authority-runtime-error",
    NOTIFICATION_HOST_AUTHORITY_PROVIDER_ACCOUNT_MISMATCH => "notification-host-authority-provider-account-mismatch",
    NOTIFICATION_PRODUCT_READINESS_STORE_GATE_CLOSED => "notification-product-readiness-store-gate-closed",
    NOTIFICATION_PRODUCT_HANDOFF_BEFORE_AUTHORIZATION_FAILED => "notification-product-handoff-before-authorization-failed",
    NOTIFICATION_PRODUCT_HANDOFF_AFTER_AUTHORIZATION_FAILED => "notification-product-handoff-after-authorization-failed",
    NOTIFICATION_PRODUCT_HANDOFF_LEASE_UNAVAILABLE => "notification-product-handoff-lease-unavailable",
    NOTIFICATION_PRODUCT_HANDOFF_AUTHORIZATION_DENIED => "notification-product-handoff-authorization-denied",
    NOTIFICATION_PRODUCT_HANDOFF_AUTHORIZATION_UNAVAILABLE => "notification-product-handoff-authorization-unavailable",
    NOTIFICATION_PRODUCT_HANDOFF_LEASE_CLOSED => "notification-product-handoff-lease-closed",
    NOTIFICATION_REMINDER_HANDOFF_BEFORE_AUTHORIZATION_FAILED => "notification-reminder-handoff-before-authorization-failed",
    NOTIFICATION_REMINDER_HANDOFF_AFTER_AUTHORIZATION_FAILED => "notification-reminder-handoff-after-authorization-failed",
    NOTIFICATION_REMINDER_HANDOFF_LEASE_UNAVAILABLE => "notification-reminder-handoff-lease-unavailable",
    NOTIFICATION_REMINDER_HANDOFF_AUTHORIZATION_DENIED => "notification-reminder-handoff-authorization-denied",
    NOTIFICATION_REMINDER_HANDOFF_AUTHORIZATION_UNAVAILABLE => "notification-reminder-handoff-authorization-unavailable",
    NOTIFICATION_REMINDER_HANDOFF_LEASE_CLOSED => "notification-reminder-handoff-lease-closed",
    NOTIFICATION_REMINDER_READINESS_STORE_GATE_CLOSED => "notification-reminder-readiness-store-gate-closed",
    NOTIFICATION_REMINDER_READINESS_RUNTIME_LOCKED => "notification-reminder-readiness-runtime-locked",
    NOTIFICATION_DELIVERY_RECEIPT_ZERO_DELIVERY_TIME => "notification-delivery-receipt-zero-delivery-time",
    NOTIFICATION_DELIVERY_CLOCK_BEFORE_UNIX_EPOCH => "notification-delivery-clock-before-unix-epoch",
    NOTIFICATION_DELIVERY_CLOCK_NUMERIC_RANGE => "notification-delivery-clock-numeric-range",
    NOTIFICATION_DELIVERY_CLOCK_NOT_POSITIVE => "notification-delivery-clock-not-positive",
    NOTIFICATION_ENQUEUE_ACCOUNT_RECOVERY_LOCKED => "notification-enqueue-account-recovery-locked",
    NOTIFICATION_ENQUEUE_CONFLICTING_CARRIER_LOCKED => "notification-enqueue-conflicting-carrier-locked",
    NOTIFICATION_ENQUEUE_CONFLICTING_CARRIER_AUTHOR_DEVICE_MISSING => "notification-enqueue-conflicting-carrier-author-device-missing",
    NOTIFICATION_ENQUEUE_LINKED_FILE_DELETED_LOCKED => "notification-enqueue-linked-file-deleted-locked",
    NOTIFICATION_ENQUEUE_REMOVAL_STUCK_LOCKED => "notification-enqueue-removal-stuck-locked",
    NOTIFICATION_ENQUEUE_MEMBERSHIP_RETRY_LOCKED => "notification-enqueue-membership-retry-locked",
    NOTIFICATION_ENQUEUE_PRODUCT_LOCKED => "notification-enqueue-product-locked",
    NOTIFICATION_WORKSPACE_AUTHORITY_ACCOUNT_BINDING_FAILED => "notification-workspace-authority-account-binding-failed",
    NOTIFICATION_WORKSPACE_AUTHORITY_PROVIDER_FAILED => "notification-workspace-authority-provider-failed",
    NOTIFICATION_LOCAL_REMINDERS_STORE_OPEN_FAILED => "notification-local-reminders-store-open-failed",
    NOTIFICATION_LOCAL_REMINDERS_COLLECT_FAILED => "notification-local-reminders-collect-failed",
    NOTIFICATION_LOCAL_REMINDERS_LOCKED => "notification-local-reminders-locked",
    NOTIFICATION_LOCAL_REMINDERS_STORE_GATE_CLOSED => "notification-local-reminders-store-gate-closed",
    NOTIFICATION_EXISTING_CANCELLATION_BEFORE_UNIX_EPOCH => "notification-existing-cancellation-before-unix-epoch",
    NOTIFICATION_EXISTING_CANCELLATION_NUMERIC_RANGE => "notification-existing-cancellation-numeric-range",
    NOTIFICATION_EXISTING_CANCELLATION_NOT_POSITIVE => "notification-existing-cancellation-not-positive",
    NOTIFICATION_CONTEXT_LOAD_RECORD_MISSING => "notification-context-load-record-missing",
    NOTIFICATION_PROVIDER_DENIAL_COMMIT_BEFORE_UNIX_EPOCH => "notification-provider-denial-commit-before-unix-epoch",
    NOTIFICATION_PROVIDER_DENIAL_COMMIT_NUMERIC_RANGE => "notification-provider-denial-commit-numeric-range",
    NOTIFICATION_PROVIDER_DENIAL_COMMIT_NOT_POSITIVE => "notification-provider-denial-commit-not-positive",
    NOTIFICATION_PROVIDER_DENIAL_COMMIT_RECORD_MISSING => "notification-provider-denial-commit-record-missing",
    NOTIFICATION_PROVIDER_DENIAL_COMMIT_CONTEXT_RETRY_EXHAUSTED => "notification-provider-denial-commit-context-retry-exhausted",
    NOTIFICATION_REMINDER_DELIVERY_RECORD_MISSING => "notification-reminder-delivery-record-missing",
    NOTIFICATION_DELIVERY_COMMIT_RECORD_MISSING => "notification-delivery-commit-record-missing",
    NOTIFICATION_DELIVERY_COMMIT_CONTEXT_RETRY_EXHAUSTED => "notification-delivery-commit-context-retry-exhausted",
    NOTIFICATION_CLICK_COMMIT_BEFORE_UNIX_EPOCH => "notification-click-commit-before-unix-epoch",
    NOTIFICATION_CLICK_COMMIT_NUMERIC_RANGE => "notification-click-commit-numeric-range",
    NOTIFICATION_CLICK_COMMIT_NOT_POSITIVE => "notification-click-commit-not-positive",
    NOTIFICATION_CLICK_COMMIT_ALREADY_DISMISSED => "notification-click-commit-already-dismissed",
    NOTIFICATION_CLICK_COMMIT_ALREADY_CANCELLED => "notification-click-commit-already-cancelled",
    NOTIFICATION_CLICK_COMMIT_RECORD_MISSING => "notification-click-commit-record-missing",
    NOTIFICATION_CLICK_COMMIT_ROUTE_PATH_MISSING => "notification-click-commit-route-path-missing",
    NOTIFICATION_CLICK_COMMIT_CONTEXT_RETRY_EXHAUSTED => "notification-click-commit-context-retry-exhausted",
    NOTIFICATION_DISMISS_COMMIT_BEFORE_UNIX_EPOCH => "notification-dismiss-commit-before-unix-epoch",
    NOTIFICATION_DISMISS_COMMIT_NUMERIC_RANGE => "notification-dismiss-commit-numeric-range",
    NOTIFICATION_DISMISS_COMMIT_NOT_POSITIVE => "notification-dismiss-commit-not-positive",
    NOTIFICATION_DISMISS_COMMIT_CONTEXT_RETRY_EXHAUSTED => "notification-dismiss-commit-context-retry-exhausted",
    NOTIFICATION_ENQUEUE_COMMIT_MEMBERSHIP_RETRY_ROW_MISSING => "notification-enqueue-commit-membership-retry-row-missing",
    NOTIFICATION_ENQUEUE_COMMIT_ACCOUNT_RECOVERY_ROW_MISSING => "notification-enqueue-commit-account-recovery-row-missing",
    NOTIFICATION_ENQUEUE_COMMIT_LOCAL_SPACE_ROW_MISSING => "notification-enqueue-commit-local-space-row-missing",
    NOTIFICATION_RESTART_RECOVERY_BEFORE_UNIX_EPOCH => "notification-restart-recovery-before-unix-epoch",
    NOTIFICATION_RESTART_RECOVERY_NUMERIC_RANGE => "notification-restart-recovery-numeric-range",
    NOTIFICATION_RESTART_RECOVERY_NOT_POSITIVE => "notification-restart-recovery-not-positive",
    NOTIFICATION_ROUTER_DELIVERY_COMMIT_LOCK => "notification-router-delivery-commit-lock",
    NOTIFICATION_ROUTER_DELIVERY_COMMIT_RECORD_READ => "notification-router-delivery-commit-record-read",
    NOTIFICATION_ROUTER_DELIVERY_COMMIT_REGISTRATION_READ => "notification-router-delivery-commit-registration-read",
    NOTIFICATION_ROUTER_DELIVERY_COMMIT_RECORD_WRITE => "notification-router-delivery-commit-record-write",
    NOTIFICATION_ROUTER_REMINDER_REQUEST_LOCK => "notification-router-reminder-request-lock",
    NOTIFICATION_ROUTER_REMINDER_REQUEST_RECORD_READ => "notification-router-reminder-request-record-read",
    NOTIFICATION_ROUTER_REMINDER_REQUEST_REGISTRATION_READ => "notification-router-reminder-request-registration-read",
    NOTIFICATION_ROUTER_REMINDER_REQUEST_INTENT_READ => "notification-router-reminder-request-intent-read",
    NOTIFICATION_ROUTER_REMINDER_REQUEST_SPACE_NAME_READ => "notification-router-reminder-request-space-name-read",
    NOTIFICATION_ROUTER_PRODUCT_READINESS_LOCK => "notification-router-product-readiness-lock",
    NOTIFICATION_ROUTER_PRODUCT_READINESS_RECORD_READ => "notification-router-product-readiness-record-read",
    NOTIFICATION_ROUTER_PROVIDER_DENIAL_LOCK => "notification-router-provider-denial-lock",
    NOTIFICATION_ROUTER_PROVIDER_DENIAL_RECORD_READ => "notification-router-provider-denial-record-read",
    NOTIFICATION_ROUTER_PROVIDER_DENIAL_REGISTRATION_READ => "notification-router-provider-denial-registration-read",
    NOTIFICATION_ROUTER_PROVIDER_DENIAL_RECORD_WRITE => "notification-router-provider-denial-record-write",
    NOTIFICATION_ROUTER_REMINDER_REQUEST_LOCKED_AUTHORITY => "notification-router-reminder-request-locked-authority",
    SPACES_INITIAL_EPOCH_STEP => "spaces-initial-epoch-step",
    SYNC_SOURCE_SPACES_INITIAL_EPOCH_CLOSED_DETAIL => "sync-source-spaces-initial-epoch-closed-detail",
    SPACES_INITIAL_HEAD_DIGEST_STEP => "spaces-initial-head-digest-step",
    SYNC_SOURCE_SPACES_INITIAL_HEAD_DIGEST_CLOSED_DETAIL => "sync-source-spaces-initial-head-digest-closed-detail",
    SPACES_INITIAL_SIGNATURE_STEP => "spaces-initial-signature-step",
    SYNC_SOURCE_SPACES_INITIAL_SIGNATURE_CLOSED_DETAIL => "sync-source-spaces-initial-signature-closed-detail",
    SPACES_INITIAL_MESSAGE_STEP => "spaces-initial-message-step",
    SYNC_SOURCE_SPACES_INITIAL_MESSAGE_CLOSED_DETAIL => "sync-source-spaces-initial-message-closed-detail",
    SPACES_RETIRE_DEVICE_MLS_STEP => "spaces-retire-device-mls-step",
    SPACES_SELF_UPDATE_MLS_STEP => "spaces-self-update-mls-step",
    SPACES_REMOVE_MEMBER_MLS_STEP => "spaces-remove-member-mls-step",
    SPACES_CLOSURE_MLS_STEP => "spaces-closure-mls-step",
    DOCUMENT_JOIN_PART_DECODE_STEP => "document-join-part-decode-step",
    DOCUMENT_JOIN_PART_OPEN_STEP => "document-join-part-open-step",
    DOCUMENT_HELD_CONTENT_IDENTITY_STEP => "document-held-content-identity-step",
    SPACES_INITIAL_SIGNATURE_MALFORMED_ENCODING => "spaces-initial-signature-malformed-encoding",
    SPACES_INITIAL_SIGNATURE_UNSUPPORTED_VERSION => "spaces-initial-signature-unsupported-version",
    SPACES_INITIAL_SIGNATURE_UNSUPPORTED_CANONICALIZATION => "spaces-initial-signature-unsupported-canonicalization",
    SPACES_INITIAL_SIGNATURE_EMPTY_FIELD => "spaces-initial-signature-empty-field",
    SPACES_INITIAL_SIGNATURE_PAYLOAD_HASH_MISMATCH => "spaces-initial-signature-payload-hash-mismatch",
    SPACES_INITIAL_SIGNATURE_SIGNATURE_INVALID => "spaces-initial-signature-signature-invalid",
    SPACES_SNAPSHOT_BINDING_VALIDATE_MALFORMED => "spaces-snapshot-binding-validate-malformed",
    SPACES_SNAPSHOT_BINDING_VALIDATE_WRONG_SCHEMA => "spaces-snapshot-binding-validate-wrong-schema",
    SPACES_SNAPSHOT_BINDING_VALIDATE_SCOPE_MISMATCH => "spaces-snapshot-binding-validate-scope-mismatch",
    SPACES_SNAPSHOT_BINDING_VALIDATE_ZERO_EPOCH => "spaces-snapshot-binding-validate-zero-epoch",
    SPACES_SNAPSHOT_BINDING_VALIDATE_EPOCH_MISMATCH => "spaces-snapshot-binding-validate-epoch-mismatch",
    SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_GENERATION => "spaces-snapshot-binding-validate-invalid-generation",
    SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_PROJECT => "spaces-snapshot-binding-validate-invalid-project",
    SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_BINDING => "spaces-snapshot-binding-validate-invalid-binding",
    SPACES_SNAPSHOT_BINDING_VALIDATE_DUPLICATE_BINDING => "spaces-snapshot-binding-validate-duplicate-binding",
    SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_DOCUMENT_SET => "spaces-snapshot-binding-validate-invalid-document-set",
    BACKGROUND_OPTIONAL_GRANT => "background-optional-grant",
    BACKGROUND_DELIVERY_MILLIS_EMPTY => "background-delivery-millis-empty",
    BACKGROUND_DELIVERY_MILLIS_INVALID_DIGIT => "background-delivery-millis-invalid-digit",
    BACKGROUND_DELIVERY_MILLIS_POS_OVERFLOW => "background-delivery-millis-pos-overflow",
    BACKGROUND_DELIVERY_MILLIS_NEG_OVERFLOW => "background-delivery-millis-neg-overflow",
    BACKGROUND_DELIVERY_MILLIS_ZERO => "background-delivery-millis-zero",
    BACKGROUND_DELIVERY_MILLIS_OTHER => "background-delivery-millis-other",
    FILES_DELETE_DRAIN_OUTCOME => "files-delete-drain-outcome",
    FILES_SPACE_MANIFEST => "files-space-manifest",
    FILES_MEMBER_NAME => "files-member-name",
    FILES_DELETION_TITLE_USAGE => "files-deletion-title-usage",
    FILES_DELETION_TITLE_STATE => "files-deletion-title-state",
    FILES_MANIFEST_TIME_FORMAT_INSUFFICIENT_INFORMATION => "files-manifest-time-format-insufficient-information",
    FILES_MANIFEST_TIME_FORMAT_INVALID_COMPONENT => "files-manifest-time-format-invalid-component",
    FILES_MANIFEST_TIME_FORMAT_IO => "files-manifest-time-format-io",
    FILES_MANIFEST_TIME_FORMAT_OTHER => "files-manifest-time-format-other",
    FILES_MANIFEST_TIME_FORMAT => "files-manifest-time-format",
    FILES_OUTBOX_LINK_JSON => "files-outbox-link-json",
    FILES_ENTRY_AUTHOR => "files-entry-author",
    FILES_TARGET_METADATA => "files-target-metadata",
    FILES_KEY_COMMITMENT_METADATA => "files-key-commitment-metadata",
    FILES_FOLDER_LINK_JSON => "files-folder-link-json",
    DOCUMENT_JOIN_PART_OPEN_INVALID_COORDINATES => "document-join-part-open-invalid-coordinates",
    DOCUMENT_JOIN_PART_OPEN_INVALID_BODY => "document-join-part-open-invalid-body",
    DOCUMENT_JOIN_PART_OPEN_INVALID_PART_SET => "document-join-part-open-invalid-part-set",
    DOCUMENT_JOIN_PART_OPEN_INVALID_PART_ENCODING => "document-join-part-open-invalid-part-encoding",
    DOCUMENT_JOIN_PART_OPEN_PART_DIGEST_MISMATCH => "document-join-part-open-part-digest-mismatch",
    DOCUMENT_JOIN_PART_OPEN_BUNDLE_ID_MISMATCH => "document-join-part-open-bundle-id-mismatch",
    DOCUMENT_JOIN_PART_OPEN_KEY_DERIVATION_FAILED => "document-join-part-open-key-derivation-failed",
    DOCUMENT_JOIN_PART_OPEN_ENCRYPTION_FAILED => "document-join-part-open-encryption-failed",
    DOCUMENT_JOIN_PART_OPEN_AUTHENTICATION_FAILED => "document-join-part-open-authentication-failed",
    DOCUMENT_JOIN_PART_OPEN_NONCE_MISMATCH => "document-join-part-open-nonce-mismatch",
    DOCUMENT_JOIN_PART_OPEN_MALFORMED_PADDING => "document-join-part-open-malformed-padding",
    DOCUMENT_JOIN_PART_OPEN_DEVICE_SIGNING_FAILED => "document-join-part-open-device-signing-failed",
    DOCUMENT_JOIN_PART_OPEN_DEVICE_SIGNATURE_MISMATCH => "document-join-part-open-device-signature-mismatch",
    DOCUMENT_JOIN_PART_DECODE_INVALID_COORDINATES => "document-join-part-decode-invalid-coordinates",
    DOCUMENT_JOIN_PART_DECODE_INVALID_BODY => "document-join-part-decode-invalid-body",
    DOCUMENT_JOIN_PART_DECODE_INVALID_PART_SET => "document-join-part-decode-invalid-part-set",
    DOCUMENT_JOIN_PART_DECODE_INVALID_PART_ENCODING => "document-join-part-decode-invalid-part-encoding",
    DOCUMENT_JOIN_PART_DECODE_PART_DIGEST_MISMATCH => "document-join-part-decode-part-digest-mismatch",
    DOCUMENT_JOIN_PART_DECODE_BUNDLE_ID_MISMATCH => "document-join-part-decode-bundle-id-mismatch",
    DOCUMENT_JOIN_PART_DECODE_KEY_DERIVATION_FAILED => "document-join-part-decode-key-derivation-failed",
    DOCUMENT_JOIN_PART_DECODE_ENCRYPTION_FAILED => "document-join-part-decode-encryption-failed",
    DOCUMENT_JOIN_PART_DECODE_AUTHENTICATION_FAILED => "document-join-part-decode-authentication-failed",
    DOCUMENT_JOIN_PART_DECODE_NONCE_MISMATCH => "document-join-part-decode-nonce-mismatch",
    DOCUMENT_JOIN_PART_DECODE_MALFORMED_PADDING => "document-join-part-decode-malformed-padding",
    DOCUMENT_JOIN_PART_DECODE_DEVICE_SIGNING_FAILED => "document-join-part-decode-device-signing-failed",
    DOCUMENT_JOIN_PART_DECODE_DEVICE_SIGNATURE_MISMATCH => "document-join-part-decode-device-signature-mismatch",
    DOCUMENT_REFUSAL_HEADER_INVALID_PUBLIC_DATA => "document-refusal-header-invalid-public-data",
    DOCUMENT_REFUSAL_HEADER_INVALID_AUTHORITY_STATE => "document-refusal-header-invalid-authority-state",
    DOCUMENT_REFUSAL_HEADER_MISSING_AUTHOR_PARTICIPANT_ID => "document-refusal-header-missing-author-participant-id",
    DOCUMENT_REFUSAL_HEADER_MISSING_AUTHOR_DEVICE_ID => "document-refusal-header-missing-author-device-id",
    DOCUMENT_REFUSAL_HEADER_MISSING_AUTHORITY_FRONTIER_ID => "document-refusal-header-missing-authority-frontier-id",
    DOCUMENT_REFUSAL_HEADER_MISSING_AUTHOR_DEVICE_SIGNATURE => "document-refusal-header-missing-author-device-signature",
    DOCUMENT_REFUSAL_HEADER_MALFORMED_AUTHORITY_FRONTIER_ID => "document-refusal-header-malformed-authority-frontier-id",
    DOCUMENT_REFUSAL_HEADER_MISSING_FRONTIER_STATE => "document-refusal-header-missing-frontier-state",
    DOCUMENT_REFUSAL_HEADER_SCOPE_MISMATCH => "document-refusal-header-scope-mismatch",
    DOCUMENT_REFUSAL_HEADER_STREAM_MISMATCH => "document-refusal-header-stream-mismatch",
    DOCUMENT_REFUSAL_HEADER_FRONTIER_EPOCH_MISMATCH => "document-refusal-header-frontier-epoch-mismatch",
    DOCUMENT_REFUSAL_HEADER_UNKNOWN_AUTHORITY_FRONTIER => "document-refusal-header-unknown-authority-frontier",
    DOCUMENT_REFUSAL_HEADER_AUTHORITY_FRONTIER_MISMATCH => "document-refusal-header-authority-frontier-mismatch",
    DOCUMENT_REFUSAL_HEADER_PARTICIPANT_NOT_GRANTED => "document-refusal-header-participant-not-granted",
    DOCUMENT_REFUSAL_HEADER_PARTICIPANT_PUBLISH_DENIED => "document-refusal-header-participant-publish-denied",
    DOCUMENT_REFUSAL_HEADER_PARTICIPANT_REMOVED => "document-refusal-header-participant-removed",
    DOCUMENT_REFUSAL_HEADER_DEVICE_NOT_GRANTED => "document-refusal-header-device-not-granted",
    DOCUMENT_REFUSAL_HEADER_DEVICE_REVOKED => "document-refusal-header-device-revoked",
    DOCUMENT_REFUSAL_HEADER_DEVICE_SIGNATURE_MISMATCH => "document-refusal-header-device-signature-mismatch",
    DOCUMENT_REPLAY_CURSOR_STORE => "document-replay-cursor-store",
    DOCUMENT_REPLAY_CURSOR => "document-replay-cursor",
    SPACES_ADMISSION_TERMINALIZE => "spaces-admission-terminalize",
    SPACES_ADMISSION_DISCARD => "spaces-admission-discard",
    SPACES_ADMISSION_RESET => "spaces-admission-reset",
    SPACES_ADMISSION_CANDIDATE_READ => "spaces-admission-candidate-read",
    SPACES_ADMISSION_JOBS_READ => "spaces-admission-jobs-read",
    SPACES_ADMISSION_AUTHORITY_READ => "spaces-admission-authority-read",
    SPACES_JOIN_RELAY_CONFIG => "spaces-join-relay-config",
    SPACES_JOIN_HOLD_STORE => "spaces-join-hold-store",
    SPACES_JOIN_STRUCTURE_ENCODE_MALFORMED => "spaces-join-structure-encode-malformed",
    SPACES_JOIN_STRUCTURE_ENCODE_WRONG_SCHEMA => "spaces-join-structure-encode-wrong-schema",
    SPACES_JOIN_STRUCTURE_ENCODE_SCOPE_MISMATCH => "spaces-join-structure-encode-scope-mismatch",
    SPACES_JOIN_STRUCTURE_ENCODE_ZERO_EPOCH => "spaces-join-structure-encode-zero-epoch",
    SPACES_JOIN_STRUCTURE_ENCODE_EPOCH_MISMATCH => "spaces-join-structure-encode-epoch-mismatch",
    SPACES_JOIN_STRUCTURE_ENCODE_INVALID_GENERATION => "spaces-join-structure-encode-invalid-generation",
    SPACES_JOIN_STRUCTURE_ENCODE_INVALID_PROJECT => "spaces-join-structure-encode-invalid-project",
    SPACES_JOIN_STRUCTURE_ENCODE_INVALID_BINDING => "spaces-join-structure-encode-invalid-binding",
    SPACES_JOIN_STRUCTURE_ENCODE_DUPLICATE_BINDING => "spaces-join-structure-encode-duplicate-binding",
    SPACES_JOIN_STRUCTURE_ENCODE_INVALID_DOCUMENT_SET => "spaces-join-structure-encode-invalid-document-set",
    SPACES_SNAPSHOT_BINDING_VALIDATE => "spaces-snapshot-binding-validate",
    SPACES_REMOVED_CATCHUP_OUTCOME => "spaces-removed-catchup-outcome",
    SPACES_DELETE_AUTHOR_STORE => "spaces-delete-author-store",
    SPACES_DELETE_REQUEST_STORE => "spaces-delete-request-store",
    SPACES_NOTICE_LOCAL_ROOT => "spaces-notice-local-root",
    SPACES_NOTICE_DELIVERY_BINDING_POISONED => "spaces-notice-delivery-binding-poisoned",
    SPACES_NOTICE_PENDING_BINDING_POISONED => "spaces-notice-pending-binding-poisoned",
    SPACES_CLOSURE_WORKER_BINDING_POISONED => "spaces-closure-worker-binding-poisoned",
    SPACES_CLOSURE_PROOF_BINDING_POISONED => "spaces-closure-proof-binding-poisoned",
    SPACES_CLOSURE_EXISTING_BINDING_POISONED => "spaces-closure-existing-binding-poisoned",
    SPACES_MEMBERSHIP_STALE_NOTICE => "spaces-membership-stale-notice",
    SPACES_MEMBERSHIP_ROSTER => "spaces-membership-roster",
    SPACES_MEMBERSHIP_CUTOFF => "spaces-membership-cutoff",
    SPACES_INVITE_UPLOAD_JOIN_CANCELLED => "spaces-invite-upload-join-cancelled",
    SPACES_INVITE_UPLOAD_JOIN_PANICKED => "spaces-invite-upload-join-panicked",
    SPACES_REMOVE_MEMBER_CONTROL_AUTHORIZE => "spaces-remove-member-control-authorize",
    SPACES_SELF_UPDATE_CONTROL_AUTHORIZE => "spaces-self-update-control-authorize",
    SPACES_CANONICAL_BINDING_POISONED => "spaces-canonical-binding-poisoned",
    SPACES_MEMBERSHIP_OUTCOME => "spaces-membership-outcome",
    SPACES_RECONCILIATION_BINDING_POISONED => "spaces-reconciliation-binding-poisoned",
    SPACES_RETAINED_SNAPSHOT_DECODE_MALFORMED => "spaces-retained-snapshot-decode-malformed",
    SPACES_RETAINED_SNAPSHOT_DECODE_WRONG_SCHEMA => "spaces-retained-snapshot-decode-wrong-schema",
    SPACES_RETAINED_SNAPSHOT_DECODE_SCOPE_MISMATCH => "spaces-retained-snapshot-decode-scope-mismatch",
    SPACES_RETAINED_SNAPSHOT_DECODE_ZERO_EPOCH => "spaces-retained-snapshot-decode-zero-epoch",
    SPACES_RETAINED_SNAPSHOT_DECODE_EPOCH_MISMATCH => "spaces-retained-snapshot-decode-epoch-mismatch",
    SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_GENERATION => "spaces-retained-snapshot-decode-invalid-generation",
    SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_PROJECT => "spaces-retained-snapshot-decode-invalid-project",
    SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_BINDING => "spaces-retained-snapshot-decode-invalid-binding",
    SPACES_RETAINED_SNAPSHOT_DECODE_DUPLICATE_BINDING => "spaces-retained-snapshot-decode-duplicate-binding",
    SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_DOCUMENT_SET => "spaces-retained-snapshot-decode-invalid-document-set",
    SPACES_STRUCTURE_BINDING_POISONED => "spaces-structure-binding-poisoned",
    SPACES_REORDER_STORE => "spaces-reorder-store",
    SPACES_PROJECT_COMMIT_STORE => "spaces-project-commit-store",
    SPACES_PROJECT_RECONCILE_STORE => "spaces-project-reconcile-store",
    SPACES_PROJECT_REPLAY_STORE => "spaces-project-replay-store",
    SPACES_CREATE_RESULT_STORE => "spaces-create-result-store",
    SPACES_CREATE_FAILURE_STORE => "spaces-create-failure-store",
    SPACES_CREATE_COMMIT_STORE => "spaces-create-commit-store",
    SPACES_INITIAL_CONTROL => "spaces-initial-control",
    SPACES_INITIAL_BINDING_KEY => "spaces-initial-binding-key",
    SPACES_CREATE_REPLAY_STORE => "spaces-create-replay-store",
    SPACES_INITIAL_FRONTIER_METADATA => "spaces-initial-frontier-metadata",
    SPACES_INITIAL_FRONTIER_DIGEST => "spaces-initial-frontier-digest",
    SPACES_REPLAY_SPACE_VALIDATE => "spaces-replay-space-validate",
    SPACES_REPLAY_PROJECT_VALIDATE => "spaces-replay-project-validate",
    CAPTURE_SCHEDULE_TIMEZONE_UNKNOWN => "capture-schedule-timezone-unknown",
    CAPTURE_SCHEDULE_UTC_YEAR_OUT_OF_RANGE => "capture-schedule-utc-year-out-of-range",
    CAPTURE_SCHEDULE_DATE_YEAR_OUT_OF_RANGE => "capture-schedule-date-year-out-of-range",
    CAPTURE_SCHEDULE_EVENT_END_BEFORE_START => "capture-schedule-event-end-before-start",
    CAPTURE_SCHEDULE_WALL_CLOCK_DST_GAP => "capture-schedule-wall-clock-dst-gap",
    FILES_MANIFEST_TIME_FORMAT_COMPONENT_RANGE => "files-manifest-time-format-component-range",
    NOTIFICATION_ROUTER_EXISTS_LOCK => "notification-router-exists-lock",
    NOTIFICATION_ROUTER_EXISTS_RECORD_READ => "notification-router-exists-record-read",
    NOTIFICATION_ROUTER_ENQUEUE_LOCK => "notification-router-enqueue-lock",
    NOTIFICATION_ROUTER_ENQUEUE_RECORD_READ => "notification-router-enqueue-record-read",
    NOTIFICATION_ROUTER_ENQUEUE_HOME_RECORD_WRITE => "notification-router-enqueue-home-record-write",
    NOTIFICATION_ROUTER_ENQUEUE_RECORD_WRITE => "notification-router-enqueue-record-write",
    NOTIFICATION_ROUTER_ENQUEUE_REGISTRATIONS_READ => "notification-router-enqueue-registrations-read",
    NOTIFICATION_ROUTER_ENQUEUE_RECORDS_READ => "notification-router-enqueue-records-read",
    NOTIFICATION_ROUTER_DISMISS_SNAPSHOT_LOCK => "notification-router-dismiss-snapshot-lock",
    NOTIFICATION_ROUTER_DISMISS_SNAPSHOT_RECORD_READ => "notification-router-dismiss-snapshot-record-read",
    NOTIFICATION_ROUTER_DISMISS_SNAPSHOT_REGISTRATION_READ => "notification-router-dismiss-snapshot-registration-read",
    NOTIFICATION_ROUTER_DISMISS_COMMIT_LOCK => "notification-router-dismiss-commit-lock",
    NOTIFICATION_ROUTER_DISMISS_COMMIT_RECORD_READ => "notification-router-dismiss-commit-record-read",
    NOTIFICATION_ROUTER_DISMISS_COMMIT_REGISTRATION_READ => "notification-router-dismiss-commit-registration-read",
    NOTIFICATION_ROUTER_DISMISS_COMMIT_RECORD_WRITE => "notification-router-dismiss-commit-record-write",
    NOTIFICATION_ROUTER_CLICK_LOCK => "notification-router-click-lock",
    NOTIFICATION_ROUTER_CLICK_RECORD_READ => "notification-router-click-record-read",
    NOTIFICATION_ROUTER_CLICK_REGISTRATION_READ => "notification-router-click-registration-read",
    NOTIFICATION_ROUTER_CLICK_RECORD_WRITE => "notification-router-click-record-write",
    NOTIFICATION_ROUTER_CONTEXT_LOCK => "notification-router-context-lock",
    NOTIFICATION_ROUTER_CONTEXT_RECORD_READ => "notification-router-context-record-read",
    NOTIFICATION_ROUTER_CONTEXT_REGISTRATION_READ => "notification-router-context-registration-read",
    NOTIFICATION_ROUTER_RESTART_LOCK => "notification-router-restart-lock",
    NOTIFICATION_ROUTER_RESTART_MARKERS_READ => "notification-router-restart-markers-read",
    NOTIFICATION_ROUTER_RESTART_REGISTRATIONS_READ => "notification-router-restart-registrations-read",
    NOTIFICATION_ROUTER_RESTART_SESSION_RECORD_READ => "notification-router-restart-session-record-read",
    NOTIFICATION_ROUTER_RESTART_SESSION_RECORD_WRITE => "notification-router-restart-session-record-write",
    NOTIFICATION_ROUTER_RESTART_REMINDER_RECORD_READ => "notification-router-restart-reminder-record-read",
    NOTIFICATION_ROUTER_RESTART_REMINDER_RECORD_WRITE => "notification-router-restart-reminder-record-write",
    NOTIFICATION_ROUTER_RESTART_MARKER_DELETE => "notification-router-restart-marker-delete",
    NOTIFICATION_ROUTER_RESTART_RECORDS_READ => "notification-router-restart-records-read",
    NOTIFICATION_TIMESTAMP_FORMAT_INFORMATION_MISSING => "notification-timestamp-format-information-missing",
    NOTIFICATION_TIMESTAMP_FORMAT_YEAR_INVALID => "notification-timestamp-format-year-invalid",
    NOTIFICATION_TIMESTAMP_FORMAT_OFFSET_SECOND_INVALID => "notification-timestamp-format-offset-second-invalid",
    NOTIFICATION_TIMESTAMP_FORMAT_COMPONENT_UNKNOWN => "notification-timestamp-format-component-unknown",
    NOTIFICATION_TIMESTAMP_FORMAT_RANGE => "notification-timestamp-format-range",
    NOTIFICATION_TIMESTAMP_FORMAT_UNKNOWN => "notification-timestamp-format-unknown",
    NOTIFICATION_TIMESTAMP_HOME_ACCOUNT_RECOVERY_FAILED => "notification-timestamp-home-account-recovery-failed",
    NOTIFICATION_TIMESTAMP_HOME_LOCAL_SPACE_NOTICE_FAILED => "notification-timestamp-home-local-space-notice-failed",
    NOTIFICATION_TIMESTAMP_HOME_MEMBERSHIP_RETRY_FAILED => "notification-timestamp-home-membership-retry-failed",
    NOTIFICATION_TIMESTAMP_HOME_INVITE_FAILED => "notification-timestamp-home-invite-failed",
    NOTIFICATION_AUTHORITY_NOT_LIVE => "notification-authority-not-live",
    NOTIFICATION_AUTHORITY_GRANT_EPOCH_MISMATCH => "notification-authority-grant-epoch-mismatch",
    NOTIFICATION_AUTHORITY_GRANT_VALIDATION_REFUSED => "notification-authority-grant-validation-refused",
    NOTIFICATION_AUTHORITY_POLICY_PROVIDER_FAILED => "notification-authority-policy-provider-failed",
    NOTIFICATION_AUTHORITY_RUNTIME_LOCKED => "notification-authority-runtime-locked",
    NOTIFICATION_AUTHORITY_RUNTIME_ERROR => "notification-authority-runtime-error",
    NOTIFICATION_AUTHORITY_PROVIDER_FAILED => "notification-authority-provider-failed",
    NOTIFICATION_AUTHORITY_BINDING_OR_DEVICE_MISSING => "notification-authority-binding-or-device-missing",
    NOTIFICATION_RESTART_STATE_READ_POISONED => "notification-restart-state-read-poisoned",
    NOTIFICATION_RESTART_STATE_WRITE_POISONED => "notification-restart-state-write-poisoned",
    NOTIFICATION_AUTHORIZE_DOMAIN_UNKNOWN => "notification-authorize-domain-unknown",
    NOTIFICATION_AUTHORIZE_CODE_UNKNOWN => "notification-authorize-code-unknown",
    NOTIFICATION_SUBMIT_NOT_ALLOWED => "notification-submit-not-allowed",
    NOTIFICATION_SUBMIT_ATTACHMENT_INVALID_URL => "notification-submit-attachment-invalid-url",
    NOTIFICATION_SUBMIT_ATTACHMENT_UNRECOGNIZED_TYPE => "notification-submit-attachment-unrecognized-type",
    NOTIFICATION_SUBMIT_ATTACHMENT_INVALID_FILE_SIZE => "notification-submit-attachment-invalid-file-size",
    NOTIFICATION_SUBMIT_ATTACHMENT_NOT_IN_DATA_STORE => "notification-submit-attachment-not-in-data-store",
    NOTIFICATION_SUBMIT_ATTACHMENT_MOVE_FAILED => "notification-submit-attachment-move-failed",
    NOTIFICATION_SUBMIT_ATTACHMENT_CORRUPT => "notification-submit-attachment-corrupt",
    NOTIFICATION_SUBMIT_NO_DATE => "notification-submit-no-date",
    NOTIFICATION_SUBMIT_NO_CONTENT => "notification-submit-no-content",
    NOTIFICATION_SUBMIT_CONTENT_PROVIDER_OBJECT_NOT_ALLOWED => "notification-submit-content-provider-object-not-allowed",
    NOTIFICATION_SUBMIT_CONTENT_PROVIDER_INVALID => "notification-submit-content-provider-invalid",
    NOTIFICATION_SUBMIT_BADGE_INVALID => "notification-submit-badge-invalid",
    NOTIFICATION_SUBMIT_DOMAIN_UNKNOWN => "notification-submit-domain-unknown",
    NOTIFICATION_SUBMIT_CODE_UNKNOWN => "notification-submit-code-unknown",
    NOTIFICATION_SUBMIT_CONFIRMATION_TIMEOUT => "notification-submit-confirmation-timeout",
    NOTIFICATION_SUBMIT_CONFIRMATION_DISCONNECTED => "notification-submit-confirmation-disconnected",
    NOTIFICATION_SUBMIT_RESULT_CHANNEL_CLOSED => "notification-submit-result-channel-closed",
    NOTIFICATION_AUTHORIZE_ANSWER_TIMEOUT => "notification-authorize-answer-timeout",
    NOTIFICATION_AUTHORIZE_ANSWER_DISCONNECTED => "notification-authorize-answer-disconnected",
    NOTIFICATION_AUTHORIZE_ANSWER_CHANNEL_CLOSED => "notification-authorize-answer-channel-closed",
    NOTIFICATION_AUTHORIZE_CALLBACK_POISONED => "notification-authorize-callback-poisoned",
    NOTIFICATION_INIT_MAIN_THREAD_MISSING => "notification-init-main-thread-missing",
    BRIDGE_DTO_COMMAND_NOT_ALLOWLISTED => "bridge-dto-command-not-allowlisted",
    BRIDGE_DTO_FIELD_KEY => "bridge-dto-field-key",
    BRIDGE_DTO_FIELD_ROOT => "bridge-dto-field-root",
    BRIDGE_DTO_FIELD_LOCAL_ROOT => "bridge-dto-field-local-root",
    BRIDGE_DTO_FIELD_SQLCIPHER => "bridge-dto-field-sqlcipher",
    BRIDGE_DTO_FIELD_CIPHER_KEY => "bridge-dto-field-cipher-key",
    BRIDGE_DTO_FIELD_PRIVATE_KEY => "bridge-dto-field-private-key",
    BRIDGE_DTO_FIELD_SEED => "bridge-dto-field-seed",
    BRIDGE_DTO_FIELD_MNEMONIC => "bridge-dto-field-mnemonic",
    BRIDGE_DTO_FIELD_RECOVERY_PHRASE => "bridge-dto-field-recovery-phrase",
    BRIDGE_DTO_FIELD_CREDENTIAL => "bridge-dto-field-credential",
    BRIDGE_DTO_FIELD_TOKEN => "bridge-dto-field-token",
    BRIDGE_DTO_FIELD_SECRET => "bridge-dto-field-secret",
    BRIDGE_DTO_FIELD_PASSPHRASE => "bridge-dto-field-passphrase",
    BRIDGE_DTO_FIELD_PRF => "bridge-dto-field-prf",
    INVALID_ACCOUNT_SUBJECT => "invalid-account-subject",
    INVALID_CLERK_KEY_HISTORY_STATE => "invalid-clerk-key-history-state",
    INVALID_ENCRYPTION_KEY => "invalid-encryption-key",
    INVALID_ENVELOPE => "invalid-envelope",
    INVALID_FILE_AUTHORITY_STATE => "invalid-file-authority-state",
    INVALID_FILE_MATERIALIZATION_STATE => "invalid-file-materialization-state",
    INVALID_INVITE_ADMISSION_STATE => "invalid-invite-admission-state",
    INVALID_LOCAL_ACCOUNT_STATE => "invalid-local-account-state",
    INVALID_ROLE => "invalid-role",
    INVALID_SPACE_AUTHORITY_STATE => "invalid-space-authority-state",
    INVALID_SPACE_BILLING_STATE => "invalid-space-billing-state",
    INVALID_SPACE_DEVICE_STATE => "invalid-space-device-state",
    INVALID_SPACE_MEMBERSHIP_STATE => "invalid-space-membership-state",
    INVALID_SPACE_ROLE => "invalid-space-role",
    INVALID_SYNC_AUTHORITY => "invalid-sync-authority",
    INVALID_SYNC_KEYING => "invalid-sync-keying",
    INVALID_SYNC_LOCATOR => "invalid-sync-locator",
    INVALID_TRUST_PIN_STATE => "invalid-trust-pin-state",
    PROVISIONED_WRAP_PROVIDER_MISMATCH => "provisioned-wrap-provider-mismatch",
    PROVISIONED_WRAP_PORTABILITY_MISMATCH => "provisioned-wrap-portability-mismatch",
    PROVISIONED_WRAP_VAULT_MISMATCH => "provisioned-wrap-vault-mismatch",
    PROVISIONED_WRAP_ACCOUNT_MISMATCH => "provisioned-wrap-account-mismatch",
    PROVISIONED_WRAP_METADATA_INVALID => "provisioned-wrap-metadata-invalid",
    PROVISIONED_WRAP_DEVICE_MISMATCH => "provisioned-wrap-device-mismatch",
    WRAP_BINDING_PROVIDER_MISMATCH => "wrap-binding-provider-mismatch",
    WRAP_BINDING_PORTABILITY_MISMATCH => "wrap-binding-portability-mismatch",
    WRAP_BINDING_METADATA_INVALID => "wrap-binding-metadata-invalid",
    WRAP_BINDING_VAULT_MISMATCH => "wrap-binding-vault-mismatch",
    BOOTSTRAP_WRAP_METADATA_VAULT_MISMATCH => "bootstrap-wrap-metadata-vault-mismatch",
    BOOTSTRAP_WRAP_MANIFEST_VAULT_MISMATCH => "bootstrap-wrap-manifest-vault-mismatch",
    BOOTSTRAP_WRAP_ACCOUNT_MISMATCH => "bootstrap-wrap-account-mismatch",
    BOOTSTRAP_WRAP_METADATA_ACCOUNT_MISMATCH => "bootstrap-wrap-metadata-account-mismatch",
    BOOTSTRAP_WRAP_DEVICE_MISMATCH => "bootstrap-wrap-device-mismatch",
    BOOTSTRAP_WRAP_LINEAGE_MISMATCH => "bootstrap-wrap-lineage-mismatch",
    BOOTSTRAP_WRAP_MANIFEST_ENTRY_MISSING => "bootstrap-wrap-manifest-entry-missing",
    BOOTSTRAP_WRAP_METADATA_INVALID => "bootstrap-wrap-metadata-invalid",
    RECOVERY_BOOTSTRAP_WRAP_PROVIDER_MISMATCH => "recovery-bootstrap-wrap-provider-mismatch",
    RECOVERY_BOOTSTRAP_WRAP_PORTABILITY_MISMATCH => "recovery-bootstrap-wrap-portability-mismatch",
    RECOVERY_BOOTSTRAP_WRAP_METADATA_VAULT_MISMATCH => "recovery-bootstrap-wrap-metadata-vault-mismatch",
    RECOVERY_BOOTSTRAP_WRAP_MANIFEST_VAULT_MISMATCH => "recovery-bootstrap-wrap-manifest-vault-mismatch",
    RECOVERY_BOOTSTRAP_WRAP_ACCOUNT_MISMATCH => "recovery-bootstrap-wrap-account-mismatch",
    RECOVERY_BOOTSTRAP_WRAP_METADATA_ACCOUNT_MISMATCH => "recovery-bootstrap-wrap-metadata-account-mismatch",
    RECOVERY_BOOTSTRAP_WRAP_LINEAGE_MISMATCH => "recovery-bootstrap-wrap-lineage-mismatch",
    RECOVERY_BOOTSTRAP_WRAP_MANIFEST_ENTRY_MISSING => "recovery-bootstrap-wrap-manifest-entry-missing",
    RECOVERY_BOOTSTRAP_WRAP_METADATA_INVALID => "recovery-bootstrap-wrap-metadata-invalid",
    DEVICE_BOOTSTRAP_VAULT_MISMATCH => "device-bootstrap-vault-mismatch",
    DEVICE_BOOTSTRAP_DEVICE_MISMATCH => "device-bootstrap-device-mismatch",
    DEVICE_BOOTSTRAP_WRAP_MISSING => "device-bootstrap-wrap-missing",
    MAIN_STORE_BOOTSTRAP_METADATA_VAULT_MISMATCH => "main-store-bootstrap-metadata-vault-mismatch",
    MAIN_STORE_BOOTSTRAP_ACCOUNT_VAULT_MISMATCH => "main-store-bootstrap-account-vault-mismatch",
    MAIN_STORE_BOOTSTRAP_DEVICE_VAULT_MISMATCH => "main-store-bootstrap-device-vault-mismatch",
    MAIN_STORE_BOOTSTRAP_STATE_VAULT_MISMATCH => "main-store-bootstrap-state-vault-mismatch",
    MAIN_STORE_BOOTSTRAP_ACCOUNT_MISMATCH => "main-store-bootstrap-account-mismatch",
    MAIN_STORE_BOOTSTRAP_DEVICE_MISMATCH => "main-store-bootstrap-device-mismatch",
    MAIN_STORE_BOOTSTRAP_GENERATION_MISMATCH => "main-store-bootstrap-generation-mismatch",
    MAIN_STORE_BOOTSTRAP_LINEAGE_MISMATCH => "main-store-bootstrap-lineage-mismatch",
    TRANSFERRED_MAIN_STORE_BOOTSTRAP_METADATA_VAULT_MISMATCH => "transferred-main-store-bootstrap-metadata-vault-mismatch",
    TRANSFERRED_MAIN_STORE_BOOTSTRAP_ACCOUNT_VAULT_MISMATCH => "transferred-main-store-bootstrap-account-vault-mismatch",
    TRANSFERRED_MAIN_STORE_BOOTSTRAP_DEVICE_VAULT_MISMATCH => "transferred-main-store-bootstrap-device-vault-mismatch",
    TRANSFERRED_MAIN_STORE_BOOTSTRAP_STATE_VAULT_MISMATCH => "transferred-main-store-bootstrap-state-vault-mismatch",
    TRANSFERRED_MAIN_STORE_BOOTSTRAP_ACCOUNT_MISMATCH => "transferred-main-store-bootstrap-account-mismatch",
    TRANSFERRED_MAIN_STORE_BOOTSTRAP_LINEAGE_MISMATCH => "transferred-main-store-bootstrap-lineage-mismatch",
    RECOVERY_GENERATION_MANIFEST_MISSING => "recovery-generation-manifest-missing",
    RECOVERY_BINDING_LINEAGE_MISSING => "recovery-binding-lineage-missing",
    UNLOCK_PENDING_MANIFEST_REQUIRES_CHECKPOINT => "unlock-pending-manifest-requires-checkpoint",
    UNLOCK_MANIFEST_REVOKED => "unlock-manifest-revoked",
    UNLOCK_MANIFEST_WRAPS_MISSING => "unlock-manifest-wraps-missing",
    UNLOCK_ROOT_LINEAGE_MISMATCH => "unlock-root-lineage-mismatch",
    UNLOCK_MAIN_STORE_METADATA_MISSING => "unlock-main-store-metadata-missing",
    UNLOCK_MAIN_STORE_ACCOUNT_BINDING_MISSING => "unlock-main-store-account-binding-missing",
    UNLOCK_MAIN_STORE_DEVICE_BINDING_MISSING => "unlock-main-store-device-binding-missing",
    UNLOCK_MAIN_STORE_MANIFEST_STATE_MISSING => "unlock-main-store-manifest-state-missing",
    RECOVERY_SNAPSHOT_ACCOUNT_MISMATCH => "recovery-snapshot-account-mismatch",
    RECOVERY_SNAPSHOT_VAULT_MISMATCH => "recovery-snapshot-vault-mismatch",
    RECOVERY_SNAPSHOT_DEVICE_MISMATCH => "recovery-snapshot-device-mismatch",
    RECOVERY_SNAPSHOT_MANIFEST_MISSING => "recovery-snapshot-manifest-missing",
    PHRASE_VERIFICATION_MANIFEST_MISSING => "phrase-verification-manifest-missing",
    PHRASE_VERIFICATION_MANIFEST_REVOKED => "phrase-verification-manifest-revoked",
    PHRASE_VERIFICATION_ROOT_LINEAGE_MISMATCH => "phrase-verification-root-lineage-mismatch",
    FRESH_RECOVERY_ACCOUNT_MISMATCH => "fresh-recovery-account-mismatch",
    FRESH_RECOVERY_DEVICE_MISMATCH => "fresh-recovery-device-mismatch",
    RECOVERED_GENERATION_UNVERIFIABLE => "recovered-generation-unverifiable",
    RECOVERED_GENERATION_ANOTHER_ACCOUNT => "recovered-generation-another-account",
    RECOVERED_GENERATION_ANOTHER_ACCOUNT_KEY => "recovered-generation-another-account-key",
    RECOVERED_GENERATION_EXHAUSTED => "recovered-generation-exhausted",
    RECOVERY_PERSISTENCE_MANIFEST_MISSING => "recovery-persistence-manifest-missing",
    RECOVERY_PERSISTENCE_VAULT_MISMATCH => "recovery-persistence-vault-mismatch",
    RECOVERY_TRANSFER_MANIFEST_STATE_MISSING => "recovery-transfer-manifest-state-missing",
    PROVISIONED_VAULT_MISMATCH => "provisioned-vault-mismatch",
    PROVISIONED_VAULT_METADATA_INVALID => "provisioned-vault-metadata-invalid",
    PROVISIONED_VAULT_ROOT_LINEAGE_MISMATCH => "provisioned-vault-root-lineage-mismatch",
    GRANT_PERSISTENCE_DEVICE_BINDING_MISSING => "grant-persistence-device-binding-missing",
    GRANT_REVOCATION_DEVICE_BINDING_MISSING => "grant-revocation-device-binding-missing",
    STORED_GRANT_SPACE_MISSING => "stored-grant-space-missing",
    GRANT_MUTATION_ACCOUNT_BINDING_MISSING => "grant-mutation-account-binding-missing",
    GRANT_MUTATION_ACCOUNT_MISMATCH => "grant-mutation-account-mismatch",
    RECOVERY_BINDING_SERIALIZATION_IO => "recovery-binding-serialization-io",
    RECOVERY_BINDING_SERIALIZATION_SYNTAX => "recovery-binding-serialization-syntax",
    RECOVERY_BINDING_SERIALIZATION_DATA => "recovery-binding-serialization-data",
    RECOVERY_BINDING_SERIALIZATION_EOF => "recovery-binding-serialization-eof",
    INVALID_VAULT_AUTHORITY => "invalid-vault-authority",
    INVALID_VAULT_AUTHORITY_STATE => "invalid-vault-authority-state",
    INVITE_ADMISSION_PENDING => "invite-admission-pending",
    INVITE_ADMISSION_ALREADY_ACTIVE => "invite-admission-already-active",
    INVITE_CAPSULE_OPEN_FAILED => "invite-capsule-open-failed",
    INVITE_ISSUANCE_ADMISSION_FAILED => "invite-issuance-admission-failed",
    INVITE_ISSUANCE_ADMISSION_PENDING => "invite-issuance-admission-pending",
    INVITE_KEY_PACKAGE_IDENTITY_INVALID => "invite-key-package-identity-invalid",
    INVITE_RECIPIENT_IDENTITY_TIMESTAMP_INVALID => "invite-recipient-identity-timestamp-invalid",
    INVITE_RELAY_PACKAGE_UPLOAD_FAILED_CLOSED => "invite-relay-package-upload-failed-closed",
    INVITE_RELAY_PACKAGE_UPLOAD_WITHOUT_ACTIVE_WORKSPACE_GRANT_FAILED_CLOSED => "invite-relay-package-upload-without-active-workspace-grant-failed-closed",
    JOINER_BASELINE_COVERAGE_INVALID => "joiner-baseline-coverage-invalid",
    LOCAL_STORE_NOT_OPEN => "local-store-not-open",
    LOCAL_UNLOCK_REQUIRED => "local-unlock-required",
    MEMBERSHIP_PROOF_UNAVAILABLE => "membership-proof-unavailable",
    MEMBER_LIMIT_EXCEEDED => "member-limit-exceeded",
    MEMBERSHIP_RECONCILIATION_FAILED_CLOSED => "membership-reconciliation-failed-closed",
    NATIVE_REPLAY_CONTENT_IDENTITY_INVALID => "native-replay-content-identity-invalid",
    NUMERIC_RANGE => "numeric-range",
    OPENMLS_REMOVE_MEMBER_FAILED => "openmls-remove-member-failed",
    OWNER_AUTHORITY_REQUIRED => "owner-authority-required",
    FRESH_PROOF_REQUIRED => "fresh-proof-required",
    PUBLIC_AUTHORITY_MISMATCH => "public-authority-mismatch",
    PRE_ADMITTED_ACCEPTANCE_FAILED => "pre-admitted-acceptance-failed",
    PRE_ADMITTED_ACCEPTANCE_SCOPE_MISMATCH => "pre-admitted-acceptance-scope-mismatch",
    PRE_ADMITTED_ACCEPTANCE_AUTHOR_MISMATCH => "pre-admitted-acceptance-author-mismatch",
    PRE_ADMITTED_ACCEPTANCE_EVENT_ID_UNAVAILABLE => "pre-admitted-acceptance-event-id-unavailable",
    PRE_ADMITTED_INVITE_EXPIRY_PENDING => "pre-admitted-invite-expiry-pending",
    RECEIVED_EPOCH_ADDED_DEVICE_GENERATION_STALE => "received-epoch-added-device-generation-stale",
    RECEIVED_EPOCH_COMMIT_HASH_MISMATCH => "received-epoch-commit-hash-mismatch",
    RECEIVED_EPOCH_CONTROL_INVALID => "received-epoch-control-invalid",
    RECEIVED_EPOCH_LEAF_IDENTITY_CHANGED => "received-epoch-leaf-identity-changed",
    RECEIVED_EPOCH_TREE_DIFFERS_FROM_AUTHORITY => "received-epoch-tree-differs-from-authority",
    RECIPIENT_KEY_PACKAGE_POOL_FAILED => "recipient-key-package-pool-failed",
    RECIPIENT_KEY_PACKAGE_POOL_PENDING => "recipient-key-package-pool-pending",
    RELAY_CONFIG_INVALID => "relay-config-invalid",
    RELAY_CONFIG_MISSING => "relay-config-missing",
    RELAY_HISTORY_REPLACED => "relay-history-replaced",
    RELAY_SCOPE_DENIED => "relay-scope-denied",
    RELAY_SETTLEMENT_INVALID => "relay-settlement-invalid",
    RELAY_UNAVAILABLE => "relay-unavailable",
    RELAY_UPDATE_REQUIRED => "relay-update-required",
    REMOVAL_CANDIDATE_AUTHORSHIP_FAILED => "removal-candidate-authorship-failed",
    REMOVAL_MANIFEST_BINDING_INVALID => "removal-manifest-binding-invalid",
    REMOVAL_MANIFEST_EPOCH_KEY_UNAVAILABLE => "removal-manifest-epoch-key-unavailable",
    REMOVAL_MANIFEST_MISSING => "removal-manifest-missing",
    REMOVAL_MANIFEST_SENDER_INVALID => "removal-manifest-sender-invalid",
    REMOVAL_MANIFEST_SIGNATURE_INVALID => "removal-manifest-signature-invalid",
    REMOVAL_MANIFEST_UNEXPECTED => "removal-manifest-unexpected",
    REPLAY_HISTORY_REPLACED => "replay-history-replaced",
    REPLAY_NUMERIC_RANGE => "replay-numeric-range",
    REPLAY_PERMANENTLY_REFUSED => "replay-permanently-refused",
    REPLAY_SPACE_CAPABILITY_AUTHORIZATION_FAILED => "replay-space-capability-authorization-failed",
    REPLAY_SINK_CLIENT_MUTATION_CONFLICT => "replay-sink-client-mutation-conflict",
    REPLAY_SINK_RETAINED_PUBLICATION_MISMATCH => "replay-sink-retained-publication-mismatch",
    REPLAY_SINK_SCHEMA_MIGRATION_HISTORY_INVALID => "replay-sink-schema-migration-history-invalid",
    REPLAY_SINK_SCHEMA_MIGRATION_MANIFEST_INVALID => "replay-sink-schema-migration-manifest-invalid",
    REPLAY_SINK_SCHEMA_MIGRATION_VERSION_TOO_NEW => "replay-sink-schema-migration-version-too-new",
    REPLAY_SINK_SCHEMA_REBASELINE_REQUIRED => "replay-sink-schema-rebaseline-required",
    REPLAY_SINK_DELETED_SURFACE_STREAM => "replay-sink-deleted-surface-stream",
    REPLAY_SINK_ENCRYPTION_STATE => "replay-sink-encryption-state",
    REPLAY_SINK_HEAD_ATTESTATION_COVERAGE_EXCEEDED => "replay-sink-head-attestation-coverage-exceeded",
    REPLAY_SINK_INVALID_AUTHORITY_STATE => "replay-sink-invalid-authority-state",
    DOCUMENT_LANE_AUTHORITY_SPACE_NOT_ACTIVE => "document-lane-authority-space-not-active",
    DOCUMENT_LANE_AUTHORITY_LOCAL_GRANT_NOT_ENTITLED => "document-lane-authority-local-grant-not-entitled",
    DOCUMENT_LANE_AUTHORITY_LOCAL_MEMBER_NOT_ACTIVE => "document-lane-authority-local-member-not-active",
    DOCUMENT_LANE_AUTHORITY_NATIVE_EPOCH_MISSING => "document-lane-authority-native-epoch-missing",
    DOCUMENT_LANE_AUTHORITY_LIFECYCLE_EPOCH_DISAGREES => "document-lane-authority-lifecycle-epoch-disagrees",
    DOCUMENT_LANE_AUTHORITY_GROUP_EPOCH_DISAGREES => "document-lane-authority-group-epoch-disagrees",
    DOCUMENT_LANE_AUTHORITY_FRONTIER_EPOCH_DISAGREES => "document-lane-authority-frontier-epoch-disagrees",
    DOCUMENT_LANE_AUTHORITY_PUBLISHER_MISSING => "document-lane-authority-publisher-missing",
    DOCUMENT_LANE_AUTHORITY_PUBLISHER_BINDING_EPOCH_DISAGREES => "document-lane-authority-publisher-binding-epoch-disagrees",
    DOCUMENT_LANE_AUTHORITY_PUBLISHER_NOT_ELIGIBLE => "document-lane-authority-publisher-not-eligible",
    DOCUMENT_LANE_AUTHORITY_ACCOUNT_BINDING_UNAVAILABLE => "document-lane-authority-account-binding-unavailable",
    DOCUMENT_LANE_AUTHORITY_SPACE_AUTHORITY_MISSING => "document-lane-authority-space-authority-missing",
    DOCUMENT_LANE_AUTHORITY_LANE_MISMATCH => "document-lane-authority-lane-mismatch",
    DOCUMENT_LANE_AUTHORITY_NATIVE_GRANT_MISSING => "document-lane-authority-native-grant-missing",
    DOCUMENT_LANE_AUTHORITY_RELAY_HEADERS_UNAVAILABLE => "document-lane-authority-relay-headers-unavailable",
    DOCUMENT_LANE_AUTHORITY_NATIVE_AUTHORITY_DISAGREES => "document-lane-authority-native-authority-disagrees",
    DOCUMENT_LANE_AUTHORITY_LOCAL_GRANT_DISAGREES => "document-lane-authority-local-grant-disagrees",
    DOCUMENT_LANE_AUTHORITY_LOCAL_PARTICIPANT_DISAGREES => "document-lane-authority-local-participant-disagrees",
    DOCUMENT_LANE_AUTHORITY_LOCAL_DEVICE_DISAGREES => "document-lane-authority-local-device-disagrees",
    DOCUMENT_LANE_AUTHORITY_PUBLISHER_MEMBER_UNMATCHED => "document-lane-authority-publisher-member-unmatched",
    DOCUMENT_LANE_AUTHORITY_PUBLISHER_DEVICE_UNMATCHED => "document-lane-authority-publisher-device-unmatched",
    DOCUMENT_LANE_AUTHORITY_NATIVE_HISTORY_GENERATION_MISSING => "document-lane-authority-native-history-generation-missing",
    DOCUMENT_LANE_AUTHORITY_DOCUMENT_HISTORY_GENERATION_MISSING => "document-lane-authority-document-history-generation-missing",
    DOCUMENT_LANE_AUTHORITY_RETAINED_PROJECTION_DISAGREES => "document-lane-authority-retained-projection-disagrees",
    DOCUMENT_LANE_AUTHORITY_JOIN_BUNDLE_EPOCH_DISAGREES => "document-lane-authority-join-bundle-epoch-disagrees",
    DOCUMENT_LANE_AUTHORITY_FILES_TREE_AUTHORITY_MISSING => "document-lane-authority-files-tree-authority-missing",
    DOCUMENT_LANE_AUTHORITY_NATIVE_JOIN_POSITION_MISSING => "document-lane-authority-native-join-position-missing",
    DOCUMENT_LANE_AUTHORITY_FILES_BASELINE_BEFORE_JOIN_POSITION => "document-lane-authority-files-baseline-before-join-position",
    REPLAY_SINK_INVALID_CLERK_KEY_HISTORY_STATE => "replay-sink-invalid-clerk-key-history-state",
    REPLAY_SINK_INVALID_ENVELOPE => "replay-sink-invalid-envelope",
    REPLAY_SINK_INVALID_FIELD => "replay-sink-invalid-field",
    REPLAY_SINK_INVALID_FILE_AUTHORITY_STATE => "replay-sink-invalid-file-authority-state",
    REPLAY_SINK_INVALID_FILE_MATERIALIZATION_STATE => "replay-sink-invalid-file-materialization-state",
    REPLAY_SINK_INVALID_INVITE_ADMISSION_STATE => "replay-sink-invalid-invite-admission-state",
    REPLAY_SINK_INVALID_KEYING_STATE => "replay-sink-invalid-keying-state",
    REPLAY_SINK_INVALID_LOCAL_ACCOUNT_STATE => "replay-sink-invalid-local-account-state",
    REPLAY_SINK_INVALID_SPACE_AUTHORITY_STATE => "replay-sink-invalid-space-authority-state",
    REPLAY_SINK_INVALID_SPACE_BILLING_STATE => "replay-sink-invalid-space-billing-state",
    REPLAY_SINK_INVALID_SPACE_DEVICE_STATE => "replay-sink-invalid-space-device-state",
    REPLAY_SINK_INVALID_SPACE_MEMBERSHIP_STATE => "replay-sink-invalid-space-membership-state",
    REPLAY_SINK_INVALID_SPACE_ROLE => "replay-sink-invalid-space-role",
    REPLAY_SINK_INVALID_TRUST_PIN_STATE => "replay-sink-invalid-trust-pin-state",
    REPLAY_SINK_INVALID_VAULT_AUTHORITY_STATE => "replay-sink-invalid-vault-authority-state",
    REPLAY_SINK_JOINER_BASELINE_COVERAGE_INVALID => "replay-sink-joiner-baseline-coverage-invalid",
    REPLAY_SINK_LANE_WINDOW_EXHAUSTED => "replay-sink-lane-window-exhausted",
    REPLAY_SINK_FILES_TREE_BASELINE_NODE_WITHOUT_CREATING_OPERATION => "replay-sink-files-tree-baseline-node-without-creating-operation",
    REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_BINDING_MISMATCH => "replay-sink-files-tree-operation-author-binding-mismatch",
    REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_DEVICE_UNKNOWN => "replay-sink-files-tree-operation-author-device-unknown",
    REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_NOT_ACTIVE_AT_GENERATION => "replay-sink-files-tree-operation-author-not-active-at-generation",
    REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_SIGNATURE_INVALID => "replay-sink-files-tree-operation-author-signature-invalid",
    REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_SIGNATURE_MISSING => "replay-sink-files-tree-operation-author-signature-missing",
    REPLAY_SINK_FILES_TREE_OPERATION_CREATE_NOT_UPLOADER_AUTHORED => "replay-sink-files-tree-operation-create-not-uploader-authored",
    REPLAY_SINK_FILES_TREE_OPERATION_ENVELOPE_KIND_INVALID => "replay-sink-files-tree-operation-envelope-kind-invalid",
    REPLAY_SINK_FILES_TREE_OPERATION_EPOCH_BINDING_MISMATCH => "replay-sink-files-tree-operation-epoch-binding-mismatch",
    REPLAY_SINK_FILES_TREE_OPERATION_ID_OUTSIDE_AUTHOR_NAMESPACE => "replay-sink-files-tree-operation-id-outside-author-namespace",
    REPLAY_SINK_FILES_TREE_OPERATION_INTEGRITY_INVALID => "replay-sink-files-tree-operation-integrity-invalid",
    REPLAY_SINK_FILES_TREE_OPERATION_METADATA_INVALID => "replay-sink-files-tree-operation-metadata-invalid",
    REPLAY_SINK_FILES_TREE_OPERATION_PAYLOAD_MALFORMED => "replay-sink-files-tree-operation-payload-malformed",
    REPLAY_SINK_FILES_TREE_OPERATION_PERMANENT_DELETE_UNAUTHORIZED => "replay-sink-files-tree-operation-permanent-delete-unauthorized",
    REPLAY_SINK_FILES_TREE_OPERATION_PUBLISH_UNAUTHORIZED => "replay-sink-files-tree-operation-publish-unauthorized",
    REPLAY_SINK_FILES_TREE_OPERATION_SCHEMA_VERSION_UNSUPPORTED => "replay-sink-files-tree-operation-schema-version-unsupported",
    REPLAY_SINK_REJECTED => "replay-sink-rejected",
    REPLAY_SINK_RELAY_HISTORY_REPLACED => "replay-sink-relay-history-replaced",
    REPLAY_SINK_SEQUENCE_CONFLICT => "replay-sink-sequence-conflict",
    REPLAY_SINK_SPARSE_RECEIPT_LIMIT_EXCEEDED => "replay-sink-sparse-receipt-limit-exceeded",
    REPLAY_SINK_STORAGE => "replay-sink-storage",
    REPLAY_SINK_STORE_ALREADY_EXISTS => "replay-sink-store-already-exists",
    REPLAY_SINK_STORE_MISSING => "replay-sink-store-missing",
    REPLAY_SINK_STORE_UNAVAILABLE => "replay-sink-store-unavailable",
    RETAINED_PUBLICATION_MISMATCH => "retained-publication-mismatch",
    RUNTIME_ACCOUNT_BINDING_UNAVAILABLE => "runtime-account-binding-unavailable",
    RUNTIME_BUSY => "runtime-busy",
    RUNTIME_HOST_MATERIAL_UNAVAILABLE => "runtime-host-material-unavailable",
    RUNTIME_MATERIAL_MISMATCH => "runtime-material-mismatch",
    RUNTIME_MATERIAL_REQUIRED => "runtime-material-required",
    RUNTIME_PAUSED => "runtime-paused",
    RUNTIME_ERROR => "runtime-error",
    RUNTIME_STATE_UNAVAILABLE => "runtime-state-unavailable",
    SCHEMA_MIGRATION_HISTORY_INVALID => "schema-migration-history-invalid",
    SCHEMA_MIGRATION_MANIFEST_INVALID => "schema-migration-manifest-invalid",
    SCHEMA_MIGRATION_VERSION_TOO_NEW => "schema-migration-version-too-new",
    SCHEMA_REBASELINE_REQUIRED => "schema-rebaseline-required",
    SCOPE_ID_TOO_LONG => "scope-id-too-long",
    SEQUENCE_CONFLICT => "sequence-conflict",
    SPACE_AUTHORITY_REQUIRED => "space-authority-required",
    SPACE_CAPABILITY_MISMATCH => "space-capability-mismatch",
    SPACE_CAPABILITY_REQUIRED => "space-capability-required",
    ACCOUNT_DELETION_PENDING => "account-deletion-pending",
    ACTIVE_MEMBERSHIP_FORGET_DENIED => "active-membership-forget-denied",
    SPACE_CLEANUP_IN_PROGRESS => "space-cleanup-in-progress",
    SPACE_CLOSED => "space-closed",
    SPACE_CLOSING => "space-closing",
    SPACE_CLOSURE_ARTIFACT_CONFLICT => "space-closure-artifact-conflict",
    SPACE_CLOSURE_AUTHORITY_CATCHUP_PENDING => "space-closure-authority-catchup-pending",
    SPACE_RELAY_HISTORY_STOPPED => "space-relay-history-stopped",
    SPACE_CLOSURE_AUTHORIZATION_DENIED => "space-closure-authorization-denied",
    SPACE_CLOSURE_EVIDENCE_MISSING => "space-closure-evidence-missing",
    STORE_ALREADY_EXISTS => "store-already-exists",
    STORE_ERROR => "store-error",
    STORE_MISSING => "store-missing",
    VAULT_BOOTSTRAP_PROVISION_STAGE_POISONED => "vault-bootstrap-provision-stage-poisoned",
    VAULT_BOOTSTRAP_PROVISION_COMMIT_POISONED => "vault-bootstrap-provision-commit-poisoned",
    VAULT_BOOTSTRAP_RECOVERY_GENERATION_READ_POISONED => "vault-bootstrap-recovery-generation-read-poisoned",
    VAULT_BOOTSTRAP_UNLOCK_MANIFEST_READ_POISONED => "vault-bootstrap-unlock-manifest-read-poisoned",
    VAULT_BOOTSTRAP_UNLOCK_GENERATION_COMMIT_POISONED => "vault-bootstrap-unlock-generation-commit-poisoned",
    VAULT_BOOTSTRAP_UNLOCK_PENDING_DISCARD_POISONED => "vault-bootstrap-unlock-pending-discard-poisoned",
    VAULT_BOOTSTRAP_BACKGROUND_WRAP_POISONED => "vault-bootstrap-background-wrap-poisoned",
    BACKGROUND_OPEN_KEYRING_UNAVAILABLE => "background-open-keyring-unavailable",
    BACKGROUND_OPEN_KEY_LOAD => "background-open-key-load",
    BACKGROUND_OPEN_KEY_ADD => "background-open-key-add",
    BACKGROUND_OPEN_KEY_DELETE => "background-open-key-delete",
    PUSH_REGISTRATION_LOAD => "push-registration-load",
    PUSH_REGISTRATION_ADD => "push-registration-add",
    PUSH_REGISTRATION_DELETE => "push-registration-delete",
    PUSH_REGISTRATION_DECODE => "push-registration-decode",
    VAULT_BOOTSTRAP_RECOVERY_SNAPSHOT_READ_POISONED => "vault-bootstrap-recovery-snapshot-read-poisoned",
    VAULT_BOOTSTRAP_PHRASE_VERIFICATION_READ_POISONED => "vault-bootstrap-phrase-verification-read-poisoned",
    VAULT_BOOTSTRAP_FRESH_RECOVERY_GENERATION_READ_POISONED => "vault-bootstrap-fresh-recovery-generation-read-poisoned",
    VAULT_BOOTSTRAP_FRESH_RECOVERY_COMMIT_POISONED => "vault-bootstrap-fresh-recovery-commit-poisoned",
    STORE_UNAVAILABLE => "store-unavailable",
    MAIN_STORE_PUBLISH_POISONED => "main-store-publish-poisoned",
    MAIN_STORE_PUBLISH_NOT_INSTALLED => "main-store-publish-not-installed",
    MAIN_STORE_TRANSITION_ALREADY_UNLOCKED => "main-store-transition-already-unlocked",
    MAIN_STORE_TRANSITION_ALREADY_ACTIVE => "main-store-transition-already-active",
    MAIN_STORE_TRANSITION_POISONED => "main-store-transition-poisoned",
    MAIN_STORE_TRANSITION_OPENER_MISSING => "main-store-transition-opener-missing",
    MAIN_STORE_TRANSITION_GATE_BUSY => "main-store-transition-gate-busy",
    MAIN_STORE_TRANSITION_NOT_ACTIVE => "main-store-transition-not-active",
    MAIN_STORE_POISONED => "main-store-poisoned",
    MAIN_STORE_NOT_INSTALLED => "main-store-not-installed",
    STORAGE_INSPECTION_FAILED => "storage-inspection-failed",
    STORAGE_WRITE_FAILED => "storage-write-failed",
    STREAM_ID_TOO_LONG => "stream-id-too-long",
    SYNC_ACCEPTED_EPOCH_MISMATCH => "sync-accepted-epoch-mismatch",
    SYNC_AUTHORITY_FRONTIER_MISMATCH => "sync-authority-frontier-mismatch",
    SYNC_AUTHORITY_REQUIRED => "sync-authority-required",
    SYNC_AUTHORITY_SCOPE_MISMATCH => "sync-authority-scope-mismatch",
    SYNC_CATCHING_UP => "sync-catching-up",
    SYNC_CONTROL_ENVELOPE_INVALID => "sync-control-envelope-invalid",
    SYNC_DEVICE_NOT_GRANTED => "sync-device-not-granted",
    SYNC_DEVICE_SIGNATURE_MISMATCH => "sync-device-signature-mismatch",
    SYNC_DEVICE_SIGNING_KEY_MISMATCH => "sync-device-signing-key-mismatch",
    SYNC_ENVELOPE_AUTHORING_FAILED => "sync-envelope-authoring-failed",
    SYNC_ENVELOPE_NOT_AUTHORIZED => "sync-envelope-not-authorized",
    SYNC_EPOCH_MISMATCH => "sync-epoch-mismatch",
    SYNC_EPOCH_SUPERSEDED => "sync-epoch-superseded",
    RELAY_BEHIND => "relay-behind",
    SYNC_FRONTIER_EPOCH_MISMATCH => "sync-frontier-epoch-mismatch",
    SYNC_INVALID_AUTHORITY_METADATA => "sync-invalid-authority-metadata",
    SYNC_INVALID_AUTHORITY_STATE => "sync-invalid-authority-state",
    SYNC_KEYING_REQUIRED => "sync-keying-required",
    SYNC_KEYING_STATE_MISMATCH => "sync-keying-state-mismatch",
    SYNC_LANE_WINDOW_EXHAUSTED => "sync-lane-window-exhausted",
    SYNC_LINK_COORDINATOR_UNAVAILABLE => "sync-link-coordinator-unavailable",
    SYNC_MALFORMED_AUTHORITY_FRONTIER => "sync-malformed-authority-frontier",
    SYNC_MISSING_FRONTIER_STATE => "sync-missing-frontier-state",
    SYNC_OPENMLS_MESSAGE_INVALID => "sync-openmls-message-invalid",
    SYNC_OUTBOX_NUMERIC_RANGE => "sync-outbox-numeric-range",
    SYNC_OUTBOX_RESERVED_AUTHOR_MISMATCH => "sync-outbox-reserved-author-mismatch",
    SYNC_OUTBOX_STORE_FAILED => "sync-outbox-store-failed",
    SYNC_OUTBOX_WORKSPACE_GRANT_AUTHORIZATION_FAILED => "sync-outbox-workspace-grant-authorization-failed",
    SYNC_PARTICIPANT_NOT_GRANTED => "sync-participant-not-granted",
    SYNC_PARTICIPANT_PUBLISH_DENIED => "sync-participant-publish-denied",
    SYNC_PAYLOAD_TOO_LARGE => "sync-payload-too-large",
    SYNC_PROGRESS_INVARIANT_FAILED => "sync-progress-invariant-failed",
    SYNC_PROGRESS_TIMEOUT => "sync-progress-timeout",
    RELAY_TRANSPORT_TIMEOUT => "relay-transport-timeout",
    SYNC_PROGRESS_WORKER_JOIN_FAILED => "sync-progress-worker-join-failed",
    SYNC_RECOVERY_AUTHORITY_INVALID => "sync-recovery-authority-invalid",
    SYNC_REMOVED_PARTICIPANT => "sync-removed-participant",
    SYNC_REVOKED_DEVICE => "sync-revoked-device",
    SYNC_SCOPE_BUSY => "sync-scope-busy",
    SYSTEM_TIME_UNAVAILABLE => "system-time-unavailable",
    SYNC_SERVICE_UNAVAILABLE => "sync-service-unavailable",
    SYNC_SPARSE_RECEIPT_LIMIT_EXCEEDED => "sync-sparse-receipt-limit-exceeded",
    SYNC_UNKNOWN_AUTHORITY_FRONTIER => "sync-unknown-authority-frontier",
    TERMINAL_COMMIT_APPLIED_PATH_DENIED => "terminal-commit-applied-path-denied",
    WELCOME_NOT_ADDRESSED => "welcome-not-addressed",
    WORKSPACE_GRANT_ACCOUNT_MISMATCH => "workspace-grant-account-mismatch",
    WORKSPACE_GRANT_AMBIGUOUS => "workspace-grant-ambiguous",
    WORKSPACE_GRANT_AUTHORIZED_DEVICE_INACTIVE => "workspace-grant-authorized-device-inactive",
    WORKSPACE_GRANT_AUTHORIZED_DEVICE_MISSING => "workspace-grant-authorized-device-missing",
    WORKSPACE_GRANT_DEVICE_MISMATCH => "workspace-grant-device-mismatch",
    WORKSPACE_GRANT_EPOCH_MISMATCH => "workspace-grant-epoch-mismatch",
    WORKSPACE_GRANT_GRANT_EPOCH_MISMATCH => "workspace-grant-grant-epoch-mismatch",
    WORKSPACE_GRANT_MISMATCH => "workspace-grant-mismatch",
    WORKSPACE_GRANT_PARTICIPANT_INACTIVE => "workspace-grant-participant-inactive",
    WORKSPACE_GRANT_PARTICIPANT_MISMATCH => "workspace-grant-participant-mismatch",
    WORKSPACE_GRANT_PARTICIPANT_MISSING => "workspace-grant-participant-missing",
    FILES_STREAM_GRANT_REQUIRED => "files-stream-grant-required",
    WORKSPACE_GRANT_REQUIRED => "workspace-grant-required",
    WORKSPACE_GRANT_ROUTE_MISMATCH => "workspace-grant-route-mismatch",
    WORKSPACE_GRANT_SPACE_MISMATCH => "workspace-grant-space-mismatch",
    WORKSPACE_GRANT_UNAVAILABLE => "workspace-grant-unavailable",
    EPOCH_RESERVATION_HEAD_MOVED => "epoch-reservation-head-moved",
    ACCOUNT_BINDING_UNAVAILABLE => "account-binding-unavailable",
    ADMISSION_COMPENSATION_FAILED => "admission-compensation-failed",
    ADMISSION_COMPENSATION_PENDING => "admission-compensation-pending",
    ADMISSION_COMPENSATION_SUPERSEDED => "admission-compensation-superseded",
    CONTROL_NOT_APPLIED => "control-not-applied",
    CONTROL_PAYLOAD_BINDING_INVALID => "control-payload-binding-invalid",
    CONTROL_TRANSITION_DENIED => "control-transition-denied",
    IDENTITY_OR_LIFECYCLE_MISMATCH => "identity-or-lifecycle-mismatch",
    INVITE_ENVELOPE_SOURCE_INVALID => "invite-envelope-source-invalid",
    INVITE_ENVELOPE_SOURCE_MISSING => "invite-envelope-source-missing",
    INVITE_RECIPIENT_ASSERTION_RENEWED => "invite-recipient-assertion-renewed",
    INVITE_RECIPIENT_KEY_PENDING => "invite-recipient-key-pending",
    NOT_FOUND => "not-found",
    RELAY_FAILED => "relay-failed",
    RELAY_SCOPE_BOOTSTRAP_PENDING => "relay-scope-bootstrap-pending",
    REMOVAL_CATCHUP_PENDING => "removal-catchup-pending",
    OWN_STAGED_COMMIT_SETTLING => "own-staged-commit-settling",
    ACCOUNT_SEALED_RECORD_CONTENTS_UNREADABLE => "account-sealed-record-contents-unreadable",
    ACCOUNT_SEALED_RECORD_SEALED_TEXT_UNREADABLE => "account-sealed-record-sealed-text-unreadable",
    SPACE_DIRECTORY_TEXT_UNREADABLE => "space-directory-text-unreadable",
    ACCOUNT_SEALED_RECORD_MALFORMED => "account-sealed-record-malformed",
    ACCOUNT_SEALED_RECORD_OPEN_REFUSED => "account-sealed-record-open-refused",
    MEMBER_PROFILE_IDENTITY_MISSING => "member-profile-identity-missing",
    MEMBER_PROFILE_OTHER_ACCOUNT => "member-profile-other-account",
    MEMBER_PROFILE_KEY_INVALID => "member-profile-key-invalid",
    PROFILE_KEY_SEAL_FAILED => "profile-key-seal-failed",
    PROFILE_NAME_INVALID => "profile-name-invalid",
    CLAIMANT_PROFILE_KEY_INVALID => "claimant-profile-key-invalid",
    MEMBER_PROFILE_TRUST_PIN_CONFLICT => "member-profile-trust-pin-conflict",
    SPACE_DIRECTORY_RETURN_RECIPIENT_UNAVAILABLE => "space-directory-return-recipient-unavailable",
    MEMBER_RETURN_SEALED_DIRECTORY_TEXT_UNREADABLE => "member-return-sealed-directory-text-unreadable",
    MEMBER_RETURN_RECIPIENT_KEY_TEXT_UNREADABLE => "member-return-recipient-key-text-unreadable",
    INVITE_ADMISSION_MAILBOX_MALFORMED => "invite-admission-mailbox-malformed",
    INVITE_ADMISSION_MAILBOX_OPEN_REFUSED => "invite-admission-mailbox-open-refused",
    STORE_VALIDATION => "store-validation",
    TARGET_MISMATCH => "target-mismatch",
    ACTIVE_INVITER_PIN => "active-inviter-pin",
    AUTHORITY_EVENT_CONFLICT => "authority-event-conflict",
    AUTHORITY_GENERATION_MISMATCH => "authority-generation-mismatch",
    CLAIM_SECRET_MISMATCH => "claim-secret-mismatch",
    DEVICE_REVOKED => "device-revoked",
    DUPLICATE_PARTICIPANT => "duplicate-participant",
    FACETS_RELAY_URL_NOT_CONFIGURED => "facets-relay-url-not-configured",
    INVITE_ALREADY_PRE_ADMITTED => "invite-already-pre-admitted",
    INVITE_INVALID => "invite-invalid",
    INVITE_REQUIRED => "invite-required",
    INVITE_SUPERSEDED => "invite-superseded",
    JOINER_BASELINE_ATTESTATION_MISSING => "joiner-baseline-attestation-missing",
    MATERIAL_MISSING => "material-missing",
    MATERIALIZATION_EVICTION_PENDING => "materialization-eviction-pending",
    MEMBER_REVOKED => "member-revoked",
    NOT_MATERIALIZED => "not-materialized",
    PACKAGE_DECODE_FAILED => "package-decode-failed",
    PROVIDER_UNAVAILABLE => "provider-unavailable",
    SEAT_OVERAGE => "seat-overage",
    SPACE_MEMBER_NOT_FOUND => "space-member-not-found",
    TRUST_PIN_QUARANTINED => "trust-pin-quarantined",
    CLAIMED_INVITE_MATCH => "claimed-invite-match",
    MEMBER_RETURN_MATCH => "member-return-match",
    RECIPIENT_ACCOUNT_MISMATCH => "recipient-account-mismatch",
    RESTORE_PENDING_REVALIDATION => "restore-pending-revalidation",
    SUBSCRIPTION_LAPSED => "subscription-lapsed",
    AUTHOR_INVITE_PIN => "author-invite-pin",
    CLAIMED_IDENTITY_AUTHORITY => "claimed-identity-authority",
    PARTICIPANT_ACCOUNT_KEY_MISSING => "participant-account-key-missing",
    AUTHORITY_ACCOUNT_BINDING_CONFLICT => "authority-account-binding-conflict",
    ENTITLEMENT_EXPIRED => "entitlement-expired",
    ENTITLEMENT_UNAVAILABLE => "entitlement-unavailable",
    TRUST_DEPENDENT_OPERATION_BLOCKED => "trust-dependent-operation-blocked",
    ONBOARDING_SESSION_UNAVAILABLE => "onboarding-session-unavailable",
    INVALID_FILE_AUTHORITY => "invalid-file-authority",
    INVALID_READ_MODEL_JSON => "invalid-read-model-json",
    FILE_MATERIALIZATION_IN_PROGRESS => "file-materialization-in-progress",
    MISSING_FILE_METADATA => "missing-file-metadata",
    READ_MODEL_UNAVAILABLE => "read-model-unavailable",
    CLAIM_LIFECYCLE_VALIDATION_FAILED => "claim-lifecycle-validation-failed",
    CLAIM_PACKAGE_DECODE_FAILED => "claim-package-decode-failed",
    CLAIM_PACKAGE_ISSUANCE_FAILED => "claim-package-issuance-failed",
    CLAIM_UPLOAD_LIST_FAILED => "claim-upload-list-failed",
    CLAIM_UPLOAD_MISSING => "claim-upload-missing",
    CLAIMANT_ACCOUNT_MISMATCH => "claimant-account-mismatch",
    CLAIMANT_BINDING_MISMATCH => "claimant-binding-mismatch",
    DELIVERED_MATERIAL_CONFLICT => "delivered-material-conflict",
    DELIVERED_MATERIAL_LOAD_FAILED => "delivered-material-load-failed",
    DELIVERED_MATERIAL_MISSING => "delivered-material-missing",
    DURABLE_INTENT_MISMATCH => "durable-intent-mismatch",
    ENVELOPE_ID_MISMATCH => "envelope-id-mismatch",
    INVITE_ID_MISSING => "invite-id-missing",
    INVITE_MATERIAL_REQUIRED => "invite-material-required",
    INVITE_RECORD_LOAD_FAILED => "invite-record-load-failed",
    INVITE_RECORD_MISSING => "invite-record-missing",
    INVITE_STATE_UNAVAILABLE => "invite-state-unavailable",
    INVITE_UNAVAILABLE => "invite-unavailable",
    INVITE_UNVERIFIED => "invite-unverified",
    INVITER_PIN_MISMATCH => "inviter-pin-mismatch",
    INVITER_PIN_MISSING => "inviter-pin-missing",
    INVITER_PIN_READ_FAILED => "inviter-pin-read-failed",
    KEY_PACKAGE_IDENTITY_INVALID => "key-package-identity-invalid",
    KEY_PACKAGE_STATE_LOAD_FAILED => "key-package-state-load-failed",
    KEY_PACKAGE_STATE_MISSING => "key-package-state-missing",
    MATERIAL_LOAD_FAILED => "material-load-failed",
    OPENMLS_KEY_PACKAGE_GENERATION_FAILED => "openmls-key-package-generation-failed",
    POOL_KEY_PACKAGE_IDENTITY_INVALID => "pool-key-package-identity-invalid",
    PROFILE_READ_FAILED => "profile-read-failed",
    RECIPIENT_CLAIM_HANDLE_MISMATCH => "recipient-claim-handle-mismatch",
    REQUIRED_REQUEST_FIELD_MISSING => "required-request-field-missing",
    STORE_LOCK_UNAVAILABLE => "store-lock-unavailable",
    VERIFIED_EMAIL_CLAIM_HANDLE_MISMATCH => "verified-email-claim-handle-mismatch",
    INVITE_DENIED => "invite-denied",
    INVITE_EXPIRED => "invite-expired",
    INVITE_REVOKED => "invite-revoked",
    ACCOUNT_BINDING_MISSING => "account-binding-missing",
    ACCOUNT_LINK_REQUIRED => "account-link-required",
    UNLOCK_KEY_BINDING_BOOTSTRAP_LOCK_POISONED => "unlock-key-binding-bootstrap-lock-poisoned",
    UNLOCK_KEY_BINDING_MANIFEST_MISSING => "unlock-key-binding-manifest-missing",
    UNLOCK_KEY_BINDING_VAULT_MISMATCH => "unlock-key-binding-vault-mismatch",
    UNLOCK_KEY_BINDING_ACCOUNT_MISMATCH => "unlock-key-binding-account-mismatch",
    UNLOCK_KEY_BINDING_DEVICE_MISMATCH => "unlock-key-binding-device-mismatch",
    UNLOCK_KEY_BINDING_LINEAGE_MISMATCH => "unlock-key-binding-lineage-mismatch",
    ONBOARDING_PROFILE_BOOTSTRAP_LOCK_POISONED => "onboarding-profile-bootstrap-lock-poisoned",
    ONBOARDING_PROFILE_MANIFEST_MISSING => "onboarding-profile-manifest-missing",
    ONBOARDING_PROFILE_VAULT_MISMATCH => "onboarding-profile-vault-mismatch",
    ONBOARDING_PROFILE_ACCOUNT_MISMATCH => "onboarding-profile-account-mismatch",
    ONBOARDING_PROFILE_DEVICE_MISMATCH => "onboarding-profile-device-mismatch",
    ONBOARDING_PROFILE_LINEAGE_MISMATCH => "onboarding-profile-lineage-mismatch",
    ACCOUNT_LINK_RECORD_REASON_MISSING => "account-link-record-reason-missing",
    ACCOUNT_LINK_BINDING_PUBLIC_KEY_MISSING => "account-link-binding-public-key-missing",
    ACCOUNT_REFRESH_SIGNING_TIME_UNAVAILABLE => "account-refresh-signing-time-unavailable",
    ACCOUNT_REFRESH_PAYLOAD_TYPE_INVALID => "account-refresh-payload-type-invalid",
    ACCOUNT_REFRESH_PROOF_VERSION_INVALID => "account-refresh-proof-version-invalid",
    ONBOARDING_RECOVERY_WRAP_BOOTSTRAP_LOCK_POISONED => "onboarding-recovery-wrap-bootstrap-lock-poisoned",
    ONBOARDING_RECOVERY_WRAP_FINALIZE_LOCK_POISONED => "onboarding-recovery-wrap-finalize-lock-poisoned",
    ONBOARDING_RECOVERY_WRAP_MANIFEST_MISSING => "onboarding-recovery-wrap-manifest-missing",
    ONBOARDING_RECOVERY_WRAP_LIFECYCLE_INVALID => "onboarding-recovery-wrap-lifecycle-invalid",
    ONBOARDING_RECOVERY_WRAP_VAULT_MISMATCH => "onboarding-recovery-wrap-vault-mismatch",
    ONBOARDING_RECOVERY_WRAP_ACCOUNT_MISMATCH => "onboarding-recovery-wrap-account-mismatch",
    ONBOARDING_RECOVERY_WRAP_DEVICE_MISMATCH => "onboarding-recovery-wrap-device-mismatch",
    CLOUD_FILE_DURABILITY_UNAVAILABLE => "cloud-file-durability-unavailable",
    CLOUD_SESSION_DENIED => "cloud-session-denied",
    CLOUD_SESSION_EXPIRED => "cloud-session-expired",
    CLOUD_SESSION_INVALID => "cloud-session-invalid",
    CLOUD_SESSION_REQUIRED => "cloud-session-required",
    CLOUD_SESSION_UNAVAILABLE => "cloud-session-unavailable",
    COPY_EXPORT_ARTIFACT => "copy-export-artifact",
    CREATE_EXPORT_DIR => "create-export-dir",
    EXPORT_COPY_FAILED => "export-copy-failed",
    EXPORT_DIR_CREATE_FAILED => "export-dir-create-failed",
    EXPORT_ROOT_UNAVAILABLE => "export-root-unavailable",
    EXTERNAL_OPEN_FAILED => "external-open-failed",
    FACETS_RELAY_CONFIG_INVALID => "facets-relay-config-invalid",
    FILE_PATH_ESCAPE => "file-path-escape",
    FILE_SHARE_LINK_VIEW_NOT_OFFERED => "file-share-link-view-not-offered",
    FILE_SHARE_LINK_FILE_IN_TRASH => "file-share-link-file-in-trash",
    FILE_SHARE_LINK_PREVIEW_STILL_UPLOADING => "file-share-link-preview-still-uploading",
    FILE_SHARE_LINK_EXPIRY_OUT_OF_RANGE => "file-share-link-expiry-out-of-range",
    FILE_SHARE_LINK_PASSWORD_UNUSABLE => "file-share-link-password-unusable",
    FILE_SHARE_LINK_NOT_MADE_ON_THIS_DEVICE => "file-share-link-not-made-on-this-device",
    FILE_SHARE_LINK_KEYS_UNAVAILABLE => "file-share-link-keys-unavailable",
    FILE_SHARE_LINK_FILE_MISSING => "file-share-link-file-missing",
    FILE_SHARE_LINK_RELAY_CONFIG_UNAVAILABLE => "file-share-link-relay-config-unavailable",
    FILE_TOO_LARGE => "file-too-large",
    FILES_OPEN_FLOW_IO_FAILED => "files-open-flow-io-failed",
    FILES_RUNTIME_IO_FAILED => "files-runtime-io-failed",
    INVALID_VERIFIED_ENCRYPTION_FRAME_CONTRACT => "invalid-verified-encryption-frame-contract",
    MISSING_RELAY_CONFIG => "missing-relay-config",
    PREVIEW_ARTIFACT_READ_FAILED => "preview-artifact-read-failed",
    PREVIEW_POLICY_IO_FAILED => "preview-policy-io-failed",
    QUARANTINE_MARKING_FAILED => "quarantine-marking-failed",
    QUARANTINE_UNSUPPORTED => "quarantine-unsupported",
    QUOTA_DENIED => "quota-denied",
    READ_PREVIEW_ARTIFACT => "read-preview-artifact",
    STALE_QUOTA_RESERVATION => "stale-quota-reservation",
    ACCOUNT_RECONCILIATION_REQUIRED => "account-reconciliation-required",
    ADMISSION_FROZEN => "admission-frozen",
    DELIVERED_INVITE_STORE_INVALID => "delivered-invite-store-invalid",
    DELIVERED_INVITE_STORE_UNAVAILABLE => "delivered-invite-store-unavailable",
    DEVICE_ADMISSION_ACCOUNT_MISMATCH => "device-admission-account-mismatch",
    DEVICE_ADMISSION_DENIED => "device-admission-denied",
    DEVICE_ADMISSION_DEVICE_MISMATCH => "device-admission-device-mismatch",
    DEVICE_ADMISSION_EXPIRED => "device-admission-expired",
    DEVICE_ADMISSION_PACKAGE_DIGEST_MISMATCH => "device-admission-package-digest-mismatch",
    DEVICE_ADMISSION_PACKAGE_REQUEST_ID_MISMATCH => "device-admission-package-request-id-mismatch",
    DEVICE_ADMISSION_REQUIRED => "device-admission-required",
    DEVICE_ADMISSION_REVOKED => "device-admission-revoked",
    DEVICE_ADMISSION_SPACE_MISMATCH => "device-admission-space-mismatch",
    ADMIN_AUTHORITY_REQUIRED => "admin-authority-required",
    DEVICE_AUTHORITY_REQUIRED => "device-authority-required",
    DEVICE_MISMATCH => "device-mismatch",
    FILE_UPLOAD_CANCELLED => "file-upload-cancelled",
    FILE_UPLOAD_UNFINISHED => "file-upload-unfinished",
    GRANT_MISSING => "grant-missing",
    INVALID_ACCOUNT_BINDING => "invalid-account-binding",
    INVITE_CONSUMED => "invite-consumed",
    INVITE_EMAIL_MISMATCH => "invite-email-mismatch",
    INVITE_ORIGIN_CONFLICT => "invite-origin-conflict",
    INVITE_RECIPIENT_MISMATCH => "invite-recipient-mismatch",
    INVITER_IDENTITY_ASSERTION_STORE_UNAVAILABLE => "inviter-identity-assertion-store-unavailable",
    LOCKED => "locked",
    MAIN_STORE_MISSING => "main-store-missing",
    MEMBERSHIP_PROOF_REQUIRED => "membership-proof-required",
    MEMBERSHIP_TRANSITION_STALE => "membership-transition-stale",
    ONBOARDING_COMPLETE_REQUIRED => "onboarding-complete-required",
    OPENMLS_ADD_MEMBER_FAILED => "openmls-add-member-failed",
    OPENMLS_MEMBERSHIP_OBSERVATION_FAILED => "openmls-membership-observation-failed",
    OPENMLS_ROLE_UPDATE_FAILED => "openmls-role-update-failed",
    OWNER_TRANSFER_UNAVAILABLE => "owner-transfer-unavailable",
    NATIVE_UNLOCK_LOCK_IN_PROGRESS => "native-unlock-lock-in-progress",
    NATIVE_UNLOCK_UNSUPPORTED_OS => "native-unlock-unsupported-os",
    NATIVE_UNLOCK_REQUEST_INTERIOR_NUL => "native-unlock-request-interior-nul",
    NATIVE_UNLOCK_NULL_RESPONSE => "native-unlock-null-response",
    NATIVE_UNLOCK_PORT_NOT_CONFIGURED => "native-unlock-port-not-configured",
    NATIVE_UNLOCK_CREATE_ERROR_PAYLOAD_MISSING => "native-unlock-create-error-payload-missing",
    NATIVE_UNLOCK_UNWRAP_ERROR_PAYLOAD_MISSING => "native-unlock-unwrap-error-payload-missing",
    NATIVE_UNLOCK_SIGNCHALLENGE_ERROR_PAYLOAD_MISSING => "native-unlock-signchallenge-error-payload-missing",
    NATIVE_UNLOCK_DISCARDALL_ERROR_PAYLOAD_MISSING => "native-unlock-discardall-error-payload-missing",
    NATIVE_UNLOCK_AUTHORIZATION_TIMEOUT => "native-unlock-authorization-timeout",
    NATIVE_UNLOCK_AUTHORIZATION_LOCK_CANCELLED => "native-unlock-authorization-lock-cancelled",
    NATIVE_UNLOCK_AUTHORIZATION_FACETS_CODE_UNKNOWN => "native-unlock-authorization-facets-code-unknown",
    NATIVE_UNLOCK_RESPONSE_ENCODING_FAILED => "native-unlock-response-encoding-failed",
    NATIVE_UNLOCK_REQUEST_MISSING => "native-unlock-request-missing",
    NATIVE_UNLOCK_THREADING_MAIN_THREAD => "native-unlock-threading-main-thread",
    NATIVE_UNLOCK_CONFIGURATION_CODE_UNKNOWN => "native-unlock-configuration-code-unknown",
    NATIVE_UNLOCK_KEY_ID_EMPTY_REFUSED => "native-unlock-key-id-empty-refused",
    NATIVE_UNLOCK_KEY_ID_TOO_LONG_REFUSED => "native-unlock-key-id-too-long-refused",
    NATIVE_UNLOCK_PUBLIC_KEY_COPY_FAILED_REFUSED => "native-unlock-public-key-copy-failed-refused",
    NATIVE_UNLOCK_PEER_KEY_ENCODING_INVALID_REFUSED => "native-unlock-peer-key-encoding-invalid-refused",
    NATIVE_UNLOCK_PEER_KEY_LENGTH_INVALID_REFUSED => "native-unlock-peer-key-length-invalid-refused",
    NATIVE_UNLOCK_SECURE_ENCLAVE_UNAVAILABLE_REFUSED => "native-unlock-secure-enclave-unavailable-refused",
    NATIVE_UNLOCK_CREATE_STAGE_UNKNOWN => "native-unlock-create-stage-unknown",
    NATIVE_UNLOCK_UNWRAP_STAGE_UNKNOWN => "native-unlock-unwrap-stage-unknown",
    NATIVE_UNLOCK_SIGNCHALLENGE_STAGE_UNKNOWN => "native-unlock-signchallenge-stage-unknown",
    NATIVE_UNLOCK_DISCARDALL_STAGE_UNKNOWN => "native-unlock-discardall-stage-unknown",
    PLATFORM_UNLOCK_REQUIRED => "platform-unlock-required",
    PORTABLE_RECOVERY_REQUIRED => "portable-recovery-required",
    RECOVERY_PHRASE_CONFIRMATION_REQUIRED => "recovery-phrase-confirmation-required",
    RECOVERY_PHRASE_DISPLAY_SESSION_UNAVAILABLE => "recovery-phrase-display-session-unavailable",
    RECOVERY_PHRASE_MISMATCH => "recovery-phrase-mismatch",
    RECOVERY_PHRASE_UNAVAILABLE => "recovery-phrase-unavailable",
    RECOVERY_WRAP_BINDING_INVALID => "recovery-wrap-binding-invalid",
    RECOVERY_WRAP_BINDING_MISMATCH => "recovery-wrap-binding-mismatch",
    RELAY_CONFLICT => "relay-conflict",
    RELAY_ENTITLEMENT_DENIED => "relay-entitlement-denied",
    RELAY_NOT_FOUND => "relay-not-found",
    RELAY_OBJECT_NOT_DELETED => "relay-object-not-deleted",
    RELAY_OBJECT_UNAVAILABLE => "relay-object-unavailable",
    RELAY_RATE_LIMITED => "relay-rate-limited",
    RELAY_REQUEST_INVALID => "relay-request-invalid",
    REMOVAL_FREEZE_BOUNDARY_INVALID => "removal-freeze-boundary-invalid",
    REMOVAL_MANIFEST_SIGNING_FAILED => "removal-manifest-signing-failed",
    REPLACEMENT_UNLOCK_KEY_UNAVAILABLE => "replacement-unlock-key-unavailable",
    RUNTIME_RECOVERY_PROOF_UNAVAILABLE => "runtime-recovery-proof-unavailable",
    SPACE_DISPLAY_NAME_REQUIRED => "space-display-name-required",
    SPACE_PUBLISH_DENIED => "space-publish-denied",
    SPACES_READ_MODEL_UNAVAILABLE => "spaces-read-model-unavailable",
    STALE_FILE_UPLOAD_JOB => "stale-file-upload-job",
    STORAGE_OVERAGE => "storage-overage",
    STRUCTURE_UPDATE_ENCODE_FAILED => "structure-update-encode-failed",
    SURFACE_ACCEPTED_EPOCH_STALE => "surface-accepted-epoch-stale",
    SYNC_AUTHORITY_INVALID => "sync-authority-invalid",
    SYNC_AUTHORITY_MISMATCH => "sync-authority-mismatch",
    SYNC_HISTORY_REPLACED => "sync-history-replaced",
    SYNC_LINK_EXPIRED => "sync-link-expired",
    SYNC_OPENMLS_OWN_LEAF_SIGNING_KEY_MISMATCH => "sync-openmls-own-leaf-signing-key-mismatch",
    TRUST_PIN_STORE_INVALID => "trust-pin-store-invalid",
    TRUST_PIN_STORE_UNAVAILABLE => "trust-pin-store-unavailable",
    UNAVAILABLE => "unavailable",
    UNKNOWN_SYNC_GATE => "unknown-sync-gate",
    VAULT_BACKUP_REQUIRED => "vault-backup-required",
    CLOUD_BACKUP_LISTING_INVALID => "cloud-backup-listing-invalid",
    INHERITED_PARTICIPANT_ASSERTION_MISSING => "inherited-participant-assertion-missing",
    INHERITED_PARTICIPANT_ASSERTION_INVALID => "inherited-participant-assertion-invalid",
    INHERITED_PARTICIPANT_ASSERTION_UNAVAILABLE => "inherited-participant-assertion-unavailable",
    INHERITED_PARTICIPANT_ACCOUNT_KEY_MISMATCH => "inherited-participant-account-key-mismatch",
    COUNTERSIGNATURE_REQUIRED => "countersignature-required",
    ENTITLEMENT_PENDING => "entitlement-pending",
    RELAY_DISCONNECTED => "relay-disconnected",
    RELAY_ENVELOPE_INVALID => "relay-envelope-invalid",
    RELAY_ERROR_RESPONSE_INVALID => "relay-error-response-invalid",
    RELAY_LIMIT_REJECTED => "relay-limit-rejected",
    RELAY_PATH_INVALID => "relay-path-invalid",
    RELAY_PAYLOAD_TOO_LARGE => "relay-payload-too-large",
    RELAY_PROTOCOL => "relay-protocol",
    RELAY_REQUEST_INVALIDATED => "relay-request-invalidated",
    RELAY_RESPONSE_DECODE => "relay-response-decode",
    RELAY_TRANSPORT => "relay-transport",
    RELAY_TRANSPORT_BODY => "relay-transport-body",
    RELAY_TRANSPORT_CONNECT => "relay-transport-connect",
    RELAY_TRANSPORT_DECODE => "relay-transport-decode",
    RELAY_TRANSPORT_REDIRECT => "relay-transport-redirect",
    RELAY_TRANSPORT_REQUEST => "relay-transport-request",
    SYNC_LINK_AUTHORITY_UNAVAILABLE => "sync-link-authority-unavailable",
    UNKNOWN => "unknown",
    ACCOUNT_AUTHENTICATION_REQUIRED => "account-authentication-required",
    ACCOUNT_AUTHORITY_REQUIRED => "account-authority-required",
    ACCOUNT_BINDING => "account-binding",
    ACCOUNT_RECOVERY_AUTHORITY_INVALID => "account-recovery-authority-invalid",
    ACCOUNT_RECOVERY_CLOUD_SESSION_STALE => "account-recovery-cloud-session-stale",
    ACCOUNT_RECOVERY_DENIED => "account-recovery-denied",
    DEVICE_LINK_LIMIT_REACHED => "device-link-limit-reached",
    DEVICE_LINK_CODE_INVALID => "device-link-code-invalid",
    DEVICE_LINK_CODE_EXPIRED => "device-link-code-expired",
    DEVICE_LINK_CODE_USED => "device-link-code-used",
    DEVICE_LINK_CANCELLED => "device-link-cancelled",
    DEVICE_LINK_OTHER_ACCOUNT => "device-link-other-account",
    DEVICE_LINK_MESSAGE_REFUSED => "device-link-message-refused",
    DEVICE_LINK_ENTROPY_UNAVAILABLE => "device-link-entropy-unavailable",
    DEVICE_LINK_CLOUD_SESSION_STALE => "device-link-cloud-session-stale",
    DEVICE_LINK_OFFLINE => "device-link-offline",
    DEVICE_LINK_WINDOW_UNAVAILABLE => "device-link-window-unavailable",
    INVITE_CLAIM_ANSWERED_ON_ANOTHER_DEVICE => "invite-claim-answered-on-another-device",
    DEVICE_NOT_ONE_OF_YOURS => "device-not-one-of-yours",
    DEVICE_REMOVAL_THIS_DEVICE => "device-removal-this-device",
    DEVICE_REMOVAL_PENDING => "device-removal-pending",
    ACCOUNT_RECOVERY_LINK_CONSUMED => "account-recovery-link-consumed",
    ACCOUNT_RECOVERY_LINK_EXPIRED => "account-recovery-link-expired",
    ACCOUNT_RECOVERY_LINK_URL_UNTRUSTED => "account-recovery-link-url-untrusted",
    ACCOUNT_RECOVERY_NOTICE_DENIED => "account-recovery-notice-denied",
    ACCOUNT_RECOVERY_NOTICE_UNAVAILABLE => "account-recovery-notice-unavailable",
    ACCOUNT_RECOVERY_PROVIDER_UNAVAILABLE => "account-recovery-provider-unavailable",
    ACCOUNT_RECOVERY_UNAVAILABLE => "account-recovery-unavailable",
    ACCOUNT_RECOVERY_WRAP_INVALID => "account-recovery-wrap-invalid",
    ACCOUNT_RECOVERY_WRAP_ACCOUNT_REQUIRED => "account-recovery-wrap-account-required",
    ACCOUNT_RECOVERY_WRAP_METADATA_TOO_LARGE => "account-recovery-wrap-metadata-too-large",
    ACCOUNT_RECOVERY_WRAP_PUBLIC_METADATA_INVALID => "account-recovery-wrap-public-metadata-invalid",
    ACCOUNT_RECOVERY_WRAP_ROOT_EMPTY => "account-recovery-wrap-root-empty",
    ACCOUNT_RECOVERY_WRAP_ROOT_TOO_LARGE => "account-recovery-wrap-root-too-large",
    ACCOUNT_RECOVERY_WRAP_BINDING_LENGTH_INVALID => "account-recovery-wrap-binding-length-invalid",
    ACCOUNT_RECOVERY_WRAP_ROOT_ENCODING_NONCANONICAL => "account-recovery-wrap-root-encoding-noncanonical",
    ACCOUNT_RECOVERY_WRAP_BINDING_ENCODING_NONCANONICAL => "account-recovery-wrap-binding-encoding-noncanonical",
    ACCOUNT_RECOVERY_RELAY_PENDING_EXPIRY_UNEXPECTED => "account-recovery-relay-pending-expiry-unexpected",
    ACCOUNT_RECOVERY_RELAY_ACKNOWLEDGEMENT_EXPIRY_MISSING => "account-recovery-relay-acknowledgement-expiry-missing",
    ACCOUNT_RECOVERY_RELAY_ACKNOWLEDGEMENT_EXPIRY_MISMATCH => "account-recovery-relay-acknowledgement-expiry-mismatch",
    ACCOUNT_RECOVERY_RELAY_STATUS_UNSUPPORTED => "account-recovery-relay-status-unsupported",
    ACCOUNT_RECOVERY_DISCARD_PROFILE_MISSING => "account-recovery-discard-profile-missing",
    ACCOUNT_RECOVERY_PREPARE_PROFILE_MISSING => "account-recovery-prepare-profile-missing",
    ACCOUNT_RECOVERY_PREPARE_LIFECYCLE_INVALID => "account-recovery-prepare-lifecycle-invalid",
    ACCOUNT_RECOVERY_PREPARE_COMMITTED_GENERATION_INVALID => "account-recovery-prepare-committed-generation-invalid",
    ACCOUNT_RECOVERY_PREPARE_PENDING_GENERATION_PRESENT => "account-recovery-prepare-pending-generation-present",
    ACCOUNT_RECOVERY_NOTICE_BOOTSTRAP_MISSING => "account-recovery-notice-bootstrap-missing",
    ACCOUNT_RECOVERY_NOTICE_BINDING_PUBLIC_KEY_MISSING => "account-recovery-notice-binding-public-key-missing",
    ACCOUNT_RECOVERY_NOTICE_BINDING_PAYLOAD_MISSING => "account-recovery-notice-binding-payload-missing",
    ACCOUNT_RECOVERY_NOTICE_BINDING_SIGNATURE_MISSING => "account-recovery-notice-binding-signature-missing",
    ACCOUNT_RECOVERY_DISCARD_STORE_POISONED => "account-recovery-discard-store-poisoned",
    ACCOUNT_RECOVERY_PREPARE_STORE_POISONED => "account-recovery-prepare-store-poisoned",
    ACCOUNT_RECOVERY_PREPARE_STAGE_STORE_POISONED => "account-recovery-prepare-stage-store-poisoned",
    ACCOUNT_RECOVERY_WRAP_MISSING => "account-recovery-wrap-missing",
    ACCOUNT_RECOVERY_WRAP_UNAVAILABLE => "account-recovery-wrap-unavailable",
    ACCOUNT_RECOVERY_COOLING_DOWN => "account-recovery-cooling-down",
    ADMISSION_CATCH_UP_PENDING => "admission-catch-up-pending",
    ADMISSION_LEASE_COOL_DOWN => "admission-lease-cool-down",
    ADMISSION_LEASE_HELD => "admission-lease-held",
    ADMISSION_EPOCH_HELD_ON_DEVICE => "admission-epoch-held-on-device",
    ADMISSION_SOURCE => "admission-source",
    BACKGROUND_UNAVAILABLE => "background-unavailable",
    REMINDER_SCHEDULE_INVALID => "reminder-schedule-invalid",
    DEVICE_ADMISSION_AUTHORITY_REQUIRED => "device-admission-authority-required",
    DOCUMENT_LANE_UPDATE_PART_REFUSED => "document-lane-update-part-refused",
    INVALID_AUTHORITY_STATE => "invalid-authority-state",
    INVALID_RUNTIME_MATERIAL => "invalid-runtime-material",
    INVALID_SYNC_ENROLLMENT => "invalid-sync-enrollment",
    INVALID_WORKSPACE_GRANT => "invalid-workspace-grant",
    INVITE_ISSUANCE_ADMISSION_SUPERSEDED => "invite-issuance-admission-superseded",
    INVITE_KEY_PACKAGE_CREDENTIAL_CHAIN_INVALID => "invite-key-package-credential-chain-invalid",
    INVITE_KEY_PACKAGE_SIGNING_KEY_INVALID => "invite-key-package-signing-key-invalid",
    INVITE_RECIPIENT_IDENTITY_INVALID => "invite-recipient-identity-invalid",
    INVITE_RECIPIENT_IDENTITY_PIN_MISMATCH => "invite-recipient-identity-pin-mismatch",
    INVITE_RECIPIENT_PINNED_ACCOUNT_AMBIGUOUS => "invite-recipient-pinned-account-ambiguous",
    INVITE_RECIPIENT_PINNED_ACCOUNT_EVIDENCE_UNVERIFIABLE => "invite-recipient-pinned-account-evidence-unverifiable",
    INVITE_RECIPIENT_PINNED_ACCOUNT_MISMATCH => "invite-recipient-pinned-account-mismatch",
    LOCAL_ACCOUNT_BOOTSTRAP_EXISTS => "local-account-bootstrap-exists",
    LOCAL_ACCOUNT_BOOTSTRAP_REQUIRED => "local-account-bootstrap-required",
    LOCAL_ONBOARDING_REQUIRED => "local-onboarding-required",
    MANUAL_VERIFICATION_INVALID => "manual-verification-invalid",
    MANUAL_VERIFICATION_SESSION_EXPIRED => "manual-verification-session-expired",
    MANUAL_VERIFICATION_SESSION_MISSING => "manual-verification-session-missing",
    MANUAL_VERIFICATION_SESSION_UNAVAILABLE => "manual-verification-session-unavailable",
    MANUAL_VERIFICATION_STALE => "manual-verification-stale",
    MANUAL_VERIFICATION_UNAVAILABLE => "manual-verification-unavailable",
    OPENMLS_ARTIFACT_INVALID => "openmls-artifact-invalid",
    UNLOCK_KEY_BINDING_MISMATCH => "unlock-key-binding-mismatch",
    PLATFORM_UNLOCK_KEY_REQUIRED => "platform-unlock-key-required",
    RECIPIENT_KEY_PACKAGE_POOL_EMPTY => "recipient-key-package-pool-empty",
    RECOVERY_PHRASE_CHALLENGE_UNAVAILABLE => "recovery-phrase-challenge-unavailable",
    RECOVERY_PHRASE_INCOMPLETE => "recovery-phrase-incomplete",
    RELAY => "relay",
    RELAY_SETTLEMENT_DENIED => "relay-settlement-denied",
    REPLAY_AUTHORIZATION => "replay-authorization",
    RUNTIME_COMMAND_UNAVAILABLE => "runtime-command-unavailable",
    RUNTIME_SELECTION_PROJECTIONS_AMBIGUOUS => "runtime-selection-projections-ambiguous",
    RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE => "runtime-selection-projections-unavailable",
    RUNTIME_UNLOCK_PATH_INVALID => "runtime-unlock-path-invalid",
    SYNC_LINK_ACKNOWLEDGEMENT_INVALID => "sync-link-acknowledgement-invalid",
    SYNC_LINK_SIGNATURE_UNAVAILABLE => "sync-link-signature-unavailable",
    SYNC_LINK_URL_UNTRUSTED => "sync-link-url-untrusted",
    TRUST_DEPENDENT_OPERATIONS_BLOCKED => "trust-dependent-operations-blocked",
    TRUST_PIN_REQUIRED => "trust-pin-required",
    WORKSPACE_GRANT_ROLLBACK => "workspace-grant-rollback",
    ACTIVE_PIN_REQUIRED => "active-pin-required",
    DEVICE_BINDING_MISMATCH => "device-binding-mismatch",
    EMPTY_LOCAL_ROOT => "empty-local-root",
    FRESH_RECOVERY_PROOF_REQUIRED => "fresh-recovery-proof-required",
    JOINER_BASELINE_ATTESTED_DEVICE_NOT_ACTIVE => "joiner-baseline-attested-device-not-active",
    JOINER_BASELINE_AUTHOR_SELF_ENTRY => "joiner-baseline-author-self-entry",
    LOCAL_ROOT_SHAPE_INVALID => "local-root-shape-invalid",
    MANUAL_VERIFICATION_STALE_PIN => "manual-verification-stale-pin",
    OPENMLS_REMOVAL_APPLICATION_AUTHORIZATION_DENIED => "openmls-removal-application-authorization-denied",
    PLATFORM_UNLOCK_KEY_MISSING => "platform-unlock-key-missing",
    PLATFORM_UNLOCK_PROOF_MISMATCH => "platform-unlock-proof-mismatch",
    UNAVAILABLE_PROVIDER_CONTEXT => "unavailable-provider-context",
    UNAVAILABLE_PROVIDER_PROVISION => "unavailable-provider-provision",
    UNAVAILABLE_PROVIDER_UNWRAP => "unavailable-provider-unwrap",
    WRAP_ENCRYPT_KEY_UNAVAILABLE => "wrap-encrypt-key-unavailable",
    WRAP_DECRYPT_KEY_UNAVAILABLE => "wrap-decrypt-key-unavailable",
    WRAPPED_ROOT_HEADER_TRUNCATED => "wrapped-root-header-truncated",
    WRAPPED_ROOT_LENGTH_INVALID => "wrapped-root-length-invalid",
    WRAP_METADATA_JSON_IO => "wrap-metadata-json-io",
    WRAP_METADATA_JSON_SYNTAX => "wrap-metadata-json-syntax",
    WRAP_METADATA_JSON_DATA => "wrap-metadata-json-data",
    WRAP_METADATA_JSON_EOF => "wrap-metadata-json-eof",
    WRAP_PLATFORM_KEY_ID_MISSING => "wrap-platform-key-id-missing",
    WRAP_PLATFORM_EPHEMERAL_KEY_MISSING => "wrap-platform-ephemeral-key-missing",
    PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_BASE64_INVALID_BYTE => "platform-unlock-wrap-public-key-base64-invalid-byte",
    PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_BASE64_INVALID_LENGTH => "platform-unlock-wrap-public-key-base64-invalid-length",
    PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_BASE64_INVALID_LAST_SYMBOL => "platform-unlock-wrap-public-key-base64-invalid-last-symbol",
    PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_BASE64_INVALID_PADDING => "platform-unlock-wrap-public-key-base64-invalid-padding",
    PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_LENGTH_INVALID => "platform-unlock-wrap-public-key-length-invalid",
    PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_PREFIX_INVALID => "platform-unlock-wrap-public-key-prefix-invalid",
    PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_CURVE_INVALID => "platform-unlock-wrap-public-key-curve-invalid",
    RECOVERY_BINDING_MAC_CREATE_KEY_UNAVAILABLE => "recovery-binding-mac-create-key-unavailable",
    RECOVERY_BINDING_MAC_VERIFY_KEY_UNAVAILABLE => "recovery-binding-mac-verify-key-unavailable",
    RECOVERY_BINDING_PROVIDER_KIND_MISMATCH => "recovery-binding-provider-kind-mismatch",
    RECOVERY_BINDING_PORTABILITY_MISMATCH => "recovery-binding-portability-mismatch",
    RECOVERY_METADATA_VAULT_ID_BLANK => "recovery-metadata-vault-id-blank",
    RECOVERY_METADATA_WRAP_ID_MISMATCH => "recovery-metadata-wrap-id-mismatch",
    RECOVERY_METADATA_GENERATION_ZERO => "recovery-metadata-generation-zero",
    RECOVERY_METADATA_JSON_IO => "recovery-metadata-json-io",
    RECOVERY_METADATA_JSON_SYNTAX => "recovery-metadata-json-syntax",
    RECOVERY_METADATA_JSON_DATA => "recovery-metadata-json-data",
    RECOVERY_METADATA_JSON_EOF => "recovery-metadata-json-eof",
    RECOVERY_METADATA_LINEAGE_MISSING => "recovery-metadata-lineage-missing",
    PLATFORM_UNLOCK_KEY_ID_BLANK => "platform-unlock-key-id-blank",
    PLATFORM_UNLOCK_KEY_ID_TOO_LONG => "platform-unlock-key-id-too-long",
    PLATFORM_UNLOCK_KEY_ID_CONTROL_CHARACTER => "platform-unlock-key-id-control-character",
    PLATFORM_UNLOCK_WRAP_PROVIDER_KIND_MISMATCH => "platform-unlock-wrap-provider-kind-mismatch",
    PLATFORM_UNLOCK_WRAP_PORTABILITY_MISMATCH => "platform-unlock-wrap-portability-mismatch",
    PLATFORM_UNLOCK_WRAP_METADATA_JSON_IO => "platform-unlock-wrap-metadata-json-io",
    PLATFORM_UNLOCK_WRAP_METADATA_JSON_SYNTAX => "platform-unlock-wrap-metadata-json-syntax",
    PLATFORM_UNLOCK_WRAP_METADATA_JSON_DATA => "platform-unlock-wrap-metadata-json-data",
    PLATFORM_UNLOCK_WRAP_METADATA_JSON_EOF => "platform-unlock-wrap-metadata-json-eof",
    PLATFORM_UNLOCK_PROOF_PEER_MISMATCH => "platform-unlock-proof-peer-mismatch",
    PLATFORM_UNLOCK_PROOF_SECRET_MISMATCH => "platform-unlock-proof-secret-mismatch",
    PLATFORM_UNLOCK_CONTEXT_READ_POISONED => "platform-unlock-context-read-poisoned",
    PLATFORM_UNLOCK_CONTEXT_WRITE_POISONED => "platform-unlock-context-write-poisoned",
    PLATFORM_UNLOCK_CONTEXT_ACCOUNT_REQUIRED => "platform-unlock-context-account-required",
    PLATFORM_UNLOCK_CONTEXT_DEVICE_REQUIRED => "platform-unlock-context-device-required",
    PLATFORM_UNLOCK_PROVISION_ACCOUNT_MISMATCH => "platform-unlock-provision-account-mismatch",
    PLATFORM_UNLOCK_UNWRAP_ACCOUNT_MISMATCH => "platform-unlock-unwrap-account-mismatch",
    PLATFORM_UNLOCK_PUBLIC_KEY_INVALID => "platform-unlock-public-key-invalid",
    PLATFORM_UNLOCK_PUBLIC_KEY_BASE64_INVALID_BYTE => "platform-unlock-public-key-base64-invalid-byte",
    PLATFORM_UNLOCK_PUBLIC_KEY_BASE64_INVALID_LENGTH => "platform-unlock-public-key-base64-invalid-length",
    PLATFORM_UNLOCK_PUBLIC_KEY_BASE64_INVALID_LAST_SYMBOL => "platform-unlock-public-key-base64-invalid-last-symbol",
    PLATFORM_UNLOCK_PUBLIC_KEY_BASE64_INVALID_PADDING => "platform-unlock-public-key-base64-invalid-padding",
    PLATFORM_UNLOCK_PUBLIC_KEY_LENGTH_INVALID => "platform-unlock-public-key-length-invalid",
    PLATFORM_UNLOCK_PUBLIC_KEY_PREFIX_INVALID => "platform-unlock-public-key-prefix-invalid",
    PLATFORM_UNLOCK_PUBLIC_KEY_CURVE_INVALID => "platform-unlock-public-key-curve-invalid",
    PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_BASE64_INVALID_BYTE => "platform-unlock-answer-peer-public-key-base64-invalid-byte",
    PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_BASE64_INVALID_LENGTH => "platform-unlock-answer-peer-public-key-base64-invalid-length",
    PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_BASE64_INVALID_LAST_SYMBOL => "platform-unlock-answer-peer-public-key-base64-invalid-last-symbol",
    PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_BASE64_INVALID_PADDING => "platform-unlock-answer-peer-public-key-base64-invalid-padding",
    PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_LENGTH_INVALID => "platform-unlock-answer-peer-public-key-length-invalid",
    PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_PREFIX_INVALID => "platform-unlock-answer-peer-public-key-prefix-invalid",
    PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_CURVE_INVALID => "platform-unlock-answer-peer-public-key-curve-invalid",
    PLATFORM_UNLOCK_RETAINED_PUBLIC_KEY_CURVE_INVALID => "platform-unlock-retained-public-key-curve-invalid",
    PLATFORM_UNLOCK_SECRET_INVALID => "platform-unlock-secret-invalid",
    BACKGROUND_OPEN_KEY_SHAPE_INVALID => "background-open-key-shape-invalid",
    BACKGROUND_OPEN_WRAP_KIND_INVALID => "background-open-wrap-kind-invalid",
    PLATFORM_UNLOCK_STAGING_UNAVAILABLE => "platform-unlock-staging-unavailable",
    PLATFORM_UNLOCK_STAGE_UNWRAP_POISONED => "platform-unlock-stage-unwrap-poisoned",
    PLATFORM_UNLOCK_STAGE_CREATED_KEY_POISONED => "platform-unlock-stage-created-key-poisoned",
    PLATFORM_UNLOCK_TAKE_CREATED_KEY_POISONED => "platform-unlock-take-created-key-poisoned",
    PLATFORM_UNLOCK_TAKE_UNWRAP_POISONED => "platform-unlock-take-unwrap-poisoned",
    PLATFORM_UNLOCK_STAGED_DERIVATION_MISSING => "platform-unlock-staged-derivation-missing",
    PLATFORM_UNLOCK_STAGED_PEER_MISMATCH => "platform-unlock-staged-peer-mismatch",
    PROVIDER_ACCOUNT_MISMATCH => "provider-account-mismatch",
    PROVIDER_CONTEXT_FIXED => "provider-context-fixed",
    PROVIDER_CONTEXT_REQUIRED => "provider-context-required",
    PROVIDER_KIND_MISMATCH => "provider-kind-mismatch",
    PROVIDER_PORTABILITY_MISMATCH => "provider-portability-mismatch",
    PROVIDER_STATE_UNAVAILABLE => "provider-state-unavailable",
    REAPPROVAL_WITHOUT_QUARANTINE => "reapproval-without-quarantine",
    RECEIVED_EPOCH_ADMITTED_PARTICIPANT_ACCOUNT_KEY_MISMATCH => "received-epoch-admitted-participant-account-key-mismatch",
    RECEIVED_EPOCH_ADMITTED_PARTICIPANT_ASSERTION_INVALID => "received-epoch-admitted-participant-assertion-invalid",
    RECEIVED_EPOCH_ADMITTED_PARTICIPANT_ASSERTION_MISSING => "received-epoch-admitted-participant-assertion-missing",
    RECOVERY_PHRASE_DISPLAY_SESSION_MISMATCH => "recovery-phrase-display-session-mismatch",
    RECOVERY_PHRASE_DISPLAY_SESSION_REQUIRED => "recovery-phrase-display-session-required",
    RECOVERY_PHRASE_INVALID => "recovery-phrase-invalid",
    RECOVERY_PROOF_INVALID => "recovery-proof-invalid",
    RECOVERY_PROOF_UNAVAILABLE => "recovery-proof-unavailable",
    RECOVERY_PROVIDER_PROVISION_UNSUPPORTED => "recovery-provider-provision-unsupported",
    RECOVERY_PROVIDER_SEED_UNAVAILABLE => "recovery-provider-seed-unavailable",
    RECOVERY_PHRASE_PUBLIC_KEY_UNAVAILABLE => "recovery-phrase-public-key-unavailable",
    RECOVERY_PHRASE_XWING_KEY_UNAVAILABLE => "recovery-phrase-xwing-key-unavailable",
    RECOVERY_WRAP_BINDING_CONTEXT_INVALID => "recovery-wrap-binding-context-invalid",
    RECOVERY_WRAP_BINDING_KEY_UNAVAILABLE => "recovery-wrap-binding-key-unavailable",
    RECOVERY_WRAP_SUITE_INVALID => "recovery-wrap-suite-invalid",
    REJECTION_AUTHORITY_BINDING_MISSING => "rejection-authority-binding-missing",
    REJECTION_CLAIMANT_PARTICIPANT_MISSING => "rejection-claimant-participant-missing",
    REJECTION_CLAIM_NOT_APPLICABLE => "rejection-claim-not-applicable",
    REJECTION_EVIDENCE_CONFLICT => "rejection-evidence-conflict",
    REJECTION_INVITATION_TIME_UNAVAILABLE => "rejection-invitation-time-unavailable",
    REJECTION_INVITER_TRUST_PIN_MISSING => "rejection-inviter-trust-pin-missing",
    REJECTION_INVITER_TRUST_QUARANTINED => "rejection-inviter-trust-quarantined",
    REJECTION_INVITER_UPLOAD_MISSING => "rejection-inviter-upload-missing",
    REJECTION_INVITE_RECORD_MISSING => "rejection-invite-record-missing",
    REJECTION_LOCAL_ACCOUNT_NOT_PARTY => "rejection-local-account-not-party",
    REJECTION_RECIPIENT_UPLOAD_NOT_PERMITTED => "rejection-recipient-upload-not-permitted",
    REJECTION_SIGNATURE_UNVERIFIED => "rejection-signature-unverified",
    REJECTION_SIGNED_ENVELOPE_BINDING_MISMATCH => "rejection-signed-envelope-binding-mismatch",
    REJECTION_SIGNED_ENVELOPE_UNVERIFIED => "rejection-signed-envelope-unverified",
    REJECTION_UPLOAD_BINDING_MISMATCH => "rejection-upload-binding-mismatch",
    STALE_GENERATION => "stale-generation",
    UNKNOWN_PORTABILITY_CLASS => "unknown-portability-class",
    UNKNOWN_PROVIDER_KIND => "unknown-provider-kind",
    VAULT_BINDING_MISMATCH => "vault-binding-mismatch",
    WRAPPED_ROOT_FORMAT_UNSUPPORTED => "wrapped-root-format-unsupported",
    WRAPPED_ROOT_SHAPE_INVALID => "wrapped-root-shape-invalid",
    WRAPPED_ROOT_SUITE_MISMATCH => "wrapped-root-suite-mismatch",
    WRAPPED_ROOT_SUITE_UNKNOWN => "wrapped-root-suite-unknown",
    WRAP_DECRYPTION_FAILED => "wrap-decryption-failed",
    WRAP_ENCRYPTION_FAILED => "wrap-encryption-failed",
    WRAP_KEY_UNAVAILABLE => "wrap-key-unavailable",
    WRAP_METADATA_INVALID => "wrap-metadata-invalid",
    NOACCOUNTFORUNLOCKKEY => "NoAccountForUnlockKey",
    INVALIDBOOTSTRAPSTATEFORUNLOCKKEY => "InvalidBootstrapStateForUnlockKey",
    RECOVERYPHRASEREQUIRESCOMPLETEDUNLOCKKEY => "RecoveryPhraseRequiresCompletedUnlockKey",
    AVATAR_CROP_INVALID => "avatar-crop-invalid",
    AVATAR_FILE_INVALID => "avatar-file-invalid",
    AVATAR_FILE_TOO_LARGE => "avatar-file-too-large",
    AVATAR_FILE_UNAVAILABLE => "avatar-file-unavailable",
    AVATAR_IMAGE_REQUIRED => "avatar-image-required",
    AVATAR_IMAGE_UNSUPPORTED => "avatar-image-unsupported",
    AVATAR_NORMALIZATION_FAILED => "avatar-normalization-failed",
    MANUAL_VERIFICATION_USER_PRESENCE_UNAVAILABLE => "manual-verification-user-presence-unavailable",
    PLATFORM_UNLOCK_RESPONSE_INVALID => "platform-unlock-response-invalid",
    PLATFORM_UNLOCK_CREATED_RESPONSE_IO => "platform-unlock-created-response-io",
    PLATFORM_UNLOCK_CREATED_RESPONSE_SYNTAX => "platform-unlock-created-response-syntax",
    PLATFORM_UNLOCK_CREATED_RESPONSE_DATA => "platform-unlock-created-response-data",
    PLATFORM_UNLOCK_CREATED_RESPONSE_EOF => "platform-unlock-created-response-eof",
    PLATFORM_UNLOCK_UNWRAP_RESPONSE_IO => "platform-unlock-unwrap-response-io",
    PLATFORM_UNLOCK_UNWRAP_RESPONSE_SYNTAX => "platform-unlock-unwrap-response-syntax",
    PLATFORM_UNLOCK_UNWRAP_RESPONSE_DATA => "platform-unlock-unwrap-response-data",
    PLATFORM_UNLOCK_UNWRAP_RESPONSE_EOF => "platform-unlock-unwrap-response-eof",
    PLATFORM_UNLOCK_CHALLENGE_RESPONSE_IO => "platform-unlock-challenge-response-io",
    PLATFORM_UNLOCK_CHALLENGE_RESPONSE_SYNTAX => "platform-unlock-challenge-response-syntax",
    PLATFORM_UNLOCK_CHALLENGE_RESPONSE_DATA => "platform-unlock-challenge-response-data",
    PLATFORM_UNLOCK_CHALLENGE_RESPONSE_EOF => "platform-unlock-challenge-response-eof",
    PLATFORM_UNLOCK_CREATED_KEY_ID_MISMATCH => "platform-unlock-created-key-id-mismatch",
    PLATFORM_UNLOCK_ANSWER_KEY_ID_MISMATCH => "platform-unlock-answer-key-id-mismatch",
    PLATFORM_UNLOCK_ANSWER_PEER_MISMATCH => "platform-unlock-answer-peer-mismatch",
    PLATFORM_UNLOCK_ANSWER_SECRET_INVALID_BYTE => "platform-unlock-answer-secret-invalid-byte",
    PLATFORM_UNLOCK_ANSWER_SECRET_INVALID_LENGTH => "platform-unlock-answer-secret-invalid-length",
    PLATFORM_UNLOCK_ANSWER_SECRET_INVALID_LAST_SYMBOL => "platform-unlock-answer-secret-invalid-last-symbol",
    PLATFORM_UNLOCK_ANSWER_SECRET_INVALID_PADDING => "platform-unlock-answer-secret-invalid-padding",
    SNAPSHOT_BOUNDS => "snapshot-bounds",
    EXTERNAL_OPEN_NOT_ALLOWED => "external-open-not-allowed",
    EXPORT_NOT_ALLOWED => "export-not-allowed",
    MATERIALIZED_ARTIFACT_MISSING => "materialized-artifact-missing",
    ORIGINAL_UPLOADING => "original-uploading",
    AVATAR_EDIT_EXPIRED => "avatar-edit-expired",
    INVITE_CLAIM_PACKAGE_FETCH_CONFLICT => "invite-claim-package-fetch-conflict",
    INVITE_CLAIM_PACKAGE_FETCH_DENIED => "invite-claim-package-fetch-denied",
    INVITE_CLAIM_PACKAGE_FETCH_FAILED => "invite-claim-package-fetch-failed",
    INVITE_CLAIM_PACKAGE_FETCH_INVALID => "invite-claim-package-fetch-invalid",
    INVITE_CLAIM_PACKAGE_FETCH_INVALID_RESPONSE => "invite-claim-package-fetch-invalid-response",
    INVITE_CLAIM_PACKAGE_FETCH_NOT_FOUND => "invite-claim-package-fetch-not-found",
    INVITE_CLAIM_PACKAGE_FETCH_RETRYABLE => "invite-claim-package-fetch-retryable",
    MATERIALIZATION_REVOKED => "materialization-revoked",
    SPACE_AUTHORITY_UNAVAILABLE => "space-authority-unavailable",
    SPACE_GRANT_MISMATCH => "space-grant-mismatch",
    STALE_AUTHORITY => "stale-authority",
    SYNC_SERVICE_STATE_UNAVAILABLE => "sync-service-state-unavailable",
    INVALID_READ_MODEL_NOTIFICATION_SCOPE => "invalid-read-model-notification-scope",
    WORKSPACE_UNAVAILABLE => "workspace-unavailable",
    LOCAL_STORE_LOCKED => "local-store-locked",
    SEARCH_UNAVAILABLE => "search-unavailable",
    NATIVE_RECOVERY_PHRASE_UNAVAILABLE => "native-recovery-phrase-unavailable",
    SYNC_LINK_STALE => "sync-link-stale",
    FIXTURE_INVITE_SEED_UNAVAILABLE => "fixture-invite-seed-unavailable",
    SYNC_AUTHORITY_BOOTSTRAP_FAILED => "sync-authority-bootstrap-failed",
    BRIDGE_SPACE_AUTHORITY_UNAVAILABLE => "bridge-space-authority-unavailable",
    LOCAL_STORE_FAILED => "local-store-failed",
    SESSION_NOT_CONNECTED => "session-not-connected",
    SYNC_LINK_CALLBACK_INVALID => "sync-link-callback-invalid",
    SYNC_LINK_CALLBACK_REPLAYED => "sync-link-callback-replayed",
    SYNC_LINK_CALLBACK_REQUIRED => "sync-link-callback-required",
    SYNC_LINK_CALLBACK_UNAVAILABLE => "sync-link-callback-unavailable",
    SYNC_LINK_CALLBACK_UNKNOWN => "sync-link-callback-unknown",
    SYNC_LINK_SUBJECT_MISMATCH => "sync-link-subject-mismatch",
    ADMISSION_LEASE_DEADLINE => "admission-lease-deadline",
    JOIN_CONTENT_SEND_PENDING => "join-content-send-pending",
    JOIN_BUNDLE_SEND_HELD_BEHIND_MEMBERSHIP => "join-bundle-send-held-behind-membership",
    JOIN_BUNDLE_SEND_AWAITING_COMPLETE_SPACE => "join-bundle-send-awaiting-complete-space",
    DOCUMENT_ARRIVING => "document-arriving",
    DOCUMENT_FULL => "document-full",
    SPACE_JOINING => "space-joining",
    STORE_VALIDATION_ACCOUNT_SETTING_UNKNOWN => "store-validation-account-setting-unknown",
    STORE_VALIDATION_ACCOUNT_SETTING_VALUE_VALIDATE => "store-validation-account-setting-value-validate",
    STORE_VALIDATION_BACKGROUND_REMINDER_INTENT_SPACE_MISMATCH => "store-validation-background-reminder-intent-space-mismatch",
    STORE_VALIDATION_CANCELLED_AT_IS_REQUIRED_FOR_THIS_NOTIFICATION_STATE => "store-validation-cancelled-at-is-required-for-this-notification-state",
    STORE_VALIDATION_CAPTURE_DEFAULT_SPACE_UNKNOWN => "store-validation-capture-default-space-unknown",
    STORE_VALIDATION_CAPTURE_KIND_REQUIRES_SPACE_TARGET => "store-validation-capture-kind-requires-space-target",
    STORE_VALIDATION_CAPTURE_NOW_INVALID => "store-validation-capture-now-invalid",
    STORE_VALIDATION_CAPTURE_PRIORITY_INVALID => "store-validation-capture-priority-invalid",
    STORE_VALIDATION_CAPTURE_SCHEDULE_TEXT_NOT_UNDERSTOOD => "store-validation-capture-schedule-text-not-understood",
    STORE_VALIDATION_CAPTURE_TEXT_REQUIRED => "store-validation-capture-text-required",
    STORE_VALIDATION_CAPTURE_TIMESTAMP_INVALID => "store-validation-capture-timestamp-invalid",
    STORE_VALIDATION_CAPTURE_TIMESTAMP_REQUIRED => "store-validation-capture-timestamp-required",
    STORE_VALIDATION_CHILD_REORDER_MUST_INCLUDE_EVERY_RECORD => "store-validation-child-reorder-must-include-every-record",
    STORE_VALIDATION_CREATE_PROJECT_REPLAY_PAYLOAD_MISSING => "store-validation-create-project-replay-payload-missing",
    STORE_VALIDATION_CREATE_SPACE_REPLAY_PAYLOAD_MISSING => "store-validation-create-space-replay-payload-missing",
    STORE_VALIDATION_DELIVERED_AT_MUST_BE_EMPTY_FOR_THIS_NOTIFICATION_STATE => "store-validation-delivered-at-must-be-empty-for-this-notification-state",
    STORE_VALIDATION_DENIED_SPACE_INVITE_INTENT_CONFLICT => "store-validation-denied-space-invite-intent-conflict",
    STORE_VALIDATION_DOCUMENT_SEARCH_BINDING_INVALID => "store-validation-document-search-binding-invalid",
    STORE_VALIDATION_DUPLICATE_CHILD_ID_IN_REORDER => "store-validation-duplicate-child-id-in-reorder",
    STORE_VALIDATION_FILE_SEARCH_ROW_FILE_MISMATCH => "store-validation-file-search-row-file-mismatch",
    STORE_VALIDATION_FILE_SEARCH_ROW_SPACE_MISMATCH => "store-validation-file-search-row-space-mismatch",
    STORE_VALIDATION_FOREIGN_CHILD_IN_REORDER_SET => "store-validation-foreign-child-in-reorder-set",
    STORE_VALIDATION_HOST_CLIENT_MUTATION_ID_REQUIRED => "store-validation-host-client-mutation-id-required",
    STORE_VALIDATION_INVALID_BACKGROUND_CLEANUP_MARKER_KIND => "store-validation-invalid-background-cleanup-marker-kind",
    STORE_VALIDATION_INVALID_BACKGROUND_NOTIFICATION_STATE => "store-validation-invalid-background-notification-state",
    STORE_VALIDATION_INVALID_REMINDER_SCHEDULE_REGISTRATION_STATE => "store-validation-invalid-reminder-schedule-registration-state",
    STORE_VALIDATION_INVALID_SYNC_OUTBOX_CLAIM_OWNER_ID => "store-validation-invalid-sync-outbox-claim-owner-id",
    STORE_VALIDATION_LOCAL_STORE_PATH_MUST_INCLUDE_A_FILE_NAME => "store-validation-local-store-path-must-include-a-file-name",
    STORE_VALIDATION_MEMBERSHIP_RECONCILIATION_JOB_ID_IS_REQUIRED => "store-validation-membership-reconciliation-job-id-is-required",
    STORE_VALIDATION_MUTATION_SCOPE_MISMATCH => "store-validation-mutation-scope-mismatch",
    STORE_VALIDATION_OPAQUE_UPDATE_BASELINE_PREFIX_INVALID => "store-validation-opaque-update-baseline-prefix-invalid",
    STORE_VALIDATION_OPAQUE_UPDATE_BASELINE_SEQUENCE_INVALID => "store-validation-opaque-update-baseline-sequence-invalid",
    STORE_VALIDATION_OPAQUE_UPDATE_BASELINE_SEQUENCE_MISSING => "store-validation-opaque-update-baseline-sequence-missing",
    STORE_VALIDATION_OPAQUE_UPDATE_BASELINE_SHAPE_INVALID => "store-validation-opaque-update-baseline-shape-invalid",
    STORE_VALIDATION_OPERATIONAL_SCHEDULE_DATE_PARSE => "store-validation-operational-schedule-date-parse",
    STORE_VALIDATION_OPERATIONAL_SEARCH_ROWS_ARE_OWNED_BY_THE_SPACE_OPERATIONAL_REINDEX => "store-validation-operational-search-rows-are-owned-by-the-space-operational-reindex",
    STORE_VALIDATION_PENDING_SPACE_INVITE_INTENT_CONFLICT => "store-validation-pending-space-invite-intent-conflict",
    STORE_VALIDATION_PRE_ADMITTED_SPACE_INVITE_INTENT_CONFLICT => "store-validation-pre-admitted-space-invite-intent-conflict",
    STORE_VALIDATION_REMINDER_DELIVERY_TIMESTAMP_INVALID => "store-validation-reminder-delivery-timestamp-invalid",
    STORE_VALIDATION_REMINDER_EXCEPTION_DATE_PARSE => "store-validation-reminder-exception-date-parse",
    STORE_VALIDATION_REMINDER_EXCEPTION_TIMEZONE_INVALID => "store-validation-reminder-exception-timezone-invalid",
    STORE_VALIDATION_REMINDER_EXPANSION_LIMIT => "store-validation-reminder-expansion-limit",
    STORE_VALIDATION_REMINDER_RULE_PARSE => "store-validation-reminder-rule-parse",
    STORE_VALIDATION_REMINDER_RULE_VALIDATE => "store-validation-reminder-rule-validate",
    STORE_VALIDATION_REMINDER_TIMESTAMP_PARSE => "store-validation-reminder-timestamp-parse",
    STORE_VALIDATION_REMINDER_TIMEZONE_PARSE => "store-validation-reminder-timezone-parse",
    STORE_VALIDATION_REMINDER_UNTIL_DATE_PARSE => "store-validation-reminder-until-date-parse",
    STORE_VALIDATION_REMINDER_UNTIL_TIME_INVALID => "store-validation-reminder-until-time-invalid",
    STORE_VALIDATION_REMINDER_UNTIL_TIMEZONE_INVALID => "store-validation-reminder-until-timezone-invalid",
    STORE_VALIDATION_ROUTE_PATH_IS_REQUIRED => "store-validation-route-path-is-required",
    STORE_VALIDATION_SEARCH_METADATA_ROW_SPACE_MISMATCH => "store-validation-search-metadata-row-space-mismatch",
    STORE_VALIDATION_SEARCH_METADATA_ROW_TITLE_OR_BODY_IS_REQUIRED => "store-validation-search-metadata-row-title-or-body-is-required",
    STORE_VALIDATION_SEARCH_QUERY_CONTEXT_ROUTE_KIND_IS_INVALID => "store-validation-search-query-context-route-kind-is-invalid",
    STORE_VALIDATION_SEARCH_QUERY_LIMIT_IS_REQUIRED => "store-validation-search-query-limit-is-required",
    STORE_VALIDATION_SHELL_NOTIFICATION_ACCOUNT_REQUIRED => "store-validation-shell-notification-account-required",
    STORE_VALIDATION_SHELL_NOTIFICATION_NOT_FOUND => "store-validation-shell-notification-not-found",
    STORE_VALIDATION_SHELL_QUICK_THOUGHT_NOT_FOUND => "store-validation-shell-quick-thought-not-found",
    STORE_VALIDATION_SPACE_INVITE_CLIENT_MUTATION_ID_IS_EXPIRED => "store-validation-space-invite-client-mutation-id-is-expired",
    STORE_VALIDATION_SPACE_INVITE_CLIENT_MUTATION_ID_IS_INVALID => "store-validation-space-invite-client-mutation-id-is-invalid",
    STORE_VALIDATION_SPACE_INVITE_CLIENT_MUTATION_ID_IS_NO_LONGER_PENDING => "store-validation-space-invite-client-mutation-id-is-no-longer-pending",
    STORE_VALIDATION_SPACE_INVITE_EMAIL_IS_INVALID => "store-validation-space-invite-email-is-invalid",
    STORE_VALIDATION_SPACE_MEMBERSHIP_CLIENT_MUTATION_ID_IS_INVALID => "store-validation-space-membership-client-mutation-id-is-invalid",
    STORE_VALIDATION_SPACE_OPERATIONAL_SEARCH_ROWS_MUST_BE_A_TASK_EVENT_OR_REMINDER => "store-validation-space-operational-search-rows-must-be-a-task-event-or-reminder",
    STORE_VALIDATION_THOUGHT_ID_ALREADY_EXISTS => "store-validation-thought-id-already-exists",
    STORE_VALIDATION_UNKNOWN_CHILD_ID_IN_REORDER => "store-validation-unknown-child-id-in-reorder",
    STORE_VALIDATION_UNKNOWN_SYNC_OUTBOX_STATUS => "store-validation-unknown-sync-outbox-status",
    STORE_VALIDATION_UNKNOWN_SYNC_OUTBOX_WAIT_CAUSE => "store-validation-unknown-sync-outbox-wait-cause",
    STORE_TIME_FORMAT_FAILED => "store-time-format-failed",
    RUNTIME_SELECTION_UNAVAILABLE => "runtime-selection-unavailable",

    SECURITY_LINK_PUBLICATION_INTENT => "security-link-publication-intent",
    SECURITY_LINK_PENDING_REQUEST_WRITE => "security-link-pending-request-write",
    SECURITY_LINK_PUBLICATION_STATE_LOAD => "security-link-publication-state-load",
    SECURITY_LINK_COUNTERSIGNATURE_WRITE => "security-link-countersignature-write",
    SECURITY_LINK_AUTHORITY_GENERATION_LOAD => "security-link-authority-generation-load",
    SECURITY_RECOVERY_BOOTSTRAP_RECORD_WRITE => "security-recovery-bootstrap-record-write",
    SECURITY_PROFILE_MANIFEST_APPLY => "security-profile-manifest-apply",
    SECURITY_PROFILE_MANIFEST_COMMIT => "security-profile-manifest-commit",
    SECURITY_PROFILE_MANIFEST_STAGE => "security-profile-manifest-stage",
    SECURITY_UNLOCK_BINDING_MANIFEST_APPLY => "security-unlock-binding-manifest-apply",
    SECURITY_UNLOCK_BINDING_MANIFEST_COMMIT => "security-unlock-binding-manifest-commit",
    SECURITY_LOCKED_BOOTSTRAP_PROFILE_LOAD => "security-locked-bootstrap-profile-load",
    SECURITY_LOCKED_BOOTSTRAP_MANIFEST_LOAD => "security-locked-bootstrap-manifest-load",
    SECURITY_UNLOCK_BINDING_MANIFEST_STAGE => "security-unlock-binding-manifest-stage",
    SECURITY_INVITE_MATERIALIZATION_INVITE_LOAD => "security-invite-materialization-invite-load",
    SECURITY_INVITE_MATERIALIZATION_RELAY_LOAD => "security-invite-materialization-relay-load",
    SECURITY_INVITE_MATERIALIZATION_CAPABILITY_LOAD => "security-invite-materialization-capability-load",
    SECURITY_DELIVERED_INVITE_RECHECK_LOAD => "security-delivered-invite-recheck-load",
    SECURITY_DELIVERED_RELAY_RECHECK_LOAD => "security-delivered-relay-recheck-load",
    SECURITY_CLAIM_LIVE_AUTHORITY_LOAD => "security-claim-live-authority-load",
    SECURITY_CLAIM_LIVE_SYNC_AUTHORITY_LOAD => "security-claim-live-sync-authority-load",
    SECURITY_CLAIM_PREPARATION_INVITE_LOAD => "security-claim-preparation-invite-load",
    SECURITY_CLAIM_PREPARATION_RESULT_LOAD => "security-claim-preparation-result-load",
    SECURITY_CLAIM_PREPARATION_CAPABILITY_LOAD => "security-claim-preparation-capability-load",
    SECURITY_CLAIM_PREPARATION_SYNC_AUTHORITY_LOAD => "security-claim-preparation-sync-authority-load",
    SECURITY_CLAIM_PREPARATION_KEYING_LOAD => "security-claim-preparation-keying-load",
    SECURITY_CLAIM_PREPARATION_SIBLINGS_LOAD => "security-claim-preparation-siblings-load",
    SECURITY_CLAIM_PREPARATION_PROFILE_KEY_LOAD => "security-claim-preparation-profile-key-load",
    SECURITY_INVITE_ISSUANCE_BOOTSTRAP_LOAD => "security-invite-issuance-bootstrap-load",
    SECURITY_INVITE_ISSUANCE_PRUNE => "security-invite-issuance-prune",
    SECURITY_INVITE_ENVELOPE_RECORD_LOAD => "security-invite-envelope-record-load",
    SECURITY_INVITE_CLAIM_RECORD_LOAD => "security-invite-claim-record-load",
    SECURITY_INVITE_RESULT_RECORD_LOAD => "security-invite-result-record-load",
    SECURITY_MANUAL_VERIFICATION_STORE_OPEN => "security-manual-verification-store-open",
    SECURITY_VAULT_UNLOCK_ONBOARDING_LOAD => "security-vault-unlock-onboarding-load",
    SECURITY_FIXTURE_INVITE_WRITE => "security-fixture-invite-write",
    SECURITY_FIXTURE_DELIVERED_INVITE_WRITE => "security-fixture-delivered-invite-write",
    SECURITY_FIXTURE_ACCOUNT_KEY_LOAD => "security-fixture-account-key-load",
    SECURITY_PROVIDER_RESTORE_PENDING_MANIFEST_LOAD => "security-provider-restore-pending-manifest-load",
    SECURITY_PROVIDER_RESTORE_MANIFEST_LOAD => "security-provider-restore-manifest-load",
    SECURITY_EXIT_NOTIFICATIONS_LOAD => "security-exit-notifications-load",
    SECURITY_EXIT_CLEANUP_MARKER_WRITE => "security-exit-cleanup-marker-write",
    SECURITY_LOCKED_BOOTSTRAP_PENDING_MANIFEST_LOAD => "security-locked-bootstrap-pending-manifest-load",
    CRYPTO_B2_CLEANUP_CANONICAL_JSON_DATA => "crypto-b2-cleanup-canonical-json-data",
    CRYPTO_B2_CLEANUP_CANONICAL_JSON_EOF => "crypto-b2-cleanup-canonical-json-eof",
    CRYPTO_B2_CLEANUP_CANONICAL_JSON_IO => "crypto-b2-cleanup-canonical-json-io",
    CRYPTO_B2_CLEANUP_CANONICAL_JSON_SYNTAX => "crypto-b2-cleanup-canonical-json-syntax",
    CRYPTO_B2_CLEANUP_ENVELOPE_FIELDS_INVALID => "crypto-b2-cleanup-envelope-fields-invalid",
    CRYPTO_B2_CLEANUP_FILE_COORDINATES_INVALID => "crypto-b2-cleanup-file-coordinates-invalid",
    CRYPTO_B2_CLEANUP_INVALID_ENVELOPE => "crypto-b2-cleanup-invalid-envelope",
    CRYPTO_B2_CLEANUP_SIGNATURE_BASE64_INVALID_BYTE => "crypto-b2-cleanup-signature-base64-invalid-byte",
    CRYPTO_B2_CLEANUP_SIGNATURE_BASE64_INVALID_LAST_SYMBOL => "crypto-b2-cleanup-signature-base64-invalid-last-symbol",
    CRYPTO_B2_CLEANUP_SIGNATURE_BASE64_INVALID_LENGTH => "crypto-b2-cleanup-signature-base64-invalid-length",
    CRYPTO_B2_CLEANUP_SIGNATURE_BASE64_INVALID_PADDING => "crypto-b2-cleanup-signature-base64-invalid-padding",
    CRYPTO_B2_CLEANUP_SIGNER_MISMATCH => "crypto-b2-cleanup-signer-mismatch",
    CRYPTO_B2_CLEANUP_VALIDATION_SIGNER_KEY_BASE64_INVALID_BYTE => "crypto-b2-cleanup-validation-signer-key-base64-invalid-byte",
    CRYPTO_B2_CLEANUP_VALIDATION_SIGNER_KEY_BASE64_INVALID_LAST_SYMBOL => "crypto-b2-cleanup-validation-signer-key-base64-invalid-last-symbol",
    CRYPTO_B2_CLEANUP_VALIDATION_SIGNER_KEY_BASE64_INVALID_LENGTH => "crypto-b2-cleanup-validation-signer-key-base64-invalid-length",
    CRYPTO_B2_CLEANUP_VALIDATION_SIGNER_KEY_BASE64_INVALID_PADDING => "crypto-b2-cleanup-validation-signer-key-base64-invalid-padding",
    CRYPTO_B2_CLEANUP_VERIFICATION_SIGNER_KEY_BASE64_INVALID_BYTE => "crypto-b2-cleanup-verification-signer-key-base64-invalid-byte",
    CRYPTO_B2_CLEANUP_VERIFICATION_SIGNER_KEY_BASE64_INVALID_LAST_SYMBOL => "crypto-b2-cleanup-verification-signer-key-base64-invalid-last-symbol",
    CRYPTO_B2_CLEANUP_VERIFICATION_SIGNER_KEY_BASE64_INVALID_LENGTH => "crypto-b2-cleanup-verification-signer-key-base64-invalid-length",
    CRYPTO_B2_CLEANUP_VERIFICATION_SIGNER_KEY_BASE64_INVALID_PADDING => "crypto-b2-cleanup-verification-signer-key-base64-invalid-padding",
    CRYPTO_B2_NAMESPACE_COMMITMENT_BASE64_INVALID_BYTE => "crypto-b2-namespace-commitment-base64-invalid-byte",
    CRYPTO_B2_NAMESPACE_COMMITMENT_BASE64_INVALID_LAST_SYMBOL => "crypto-b2-namespace-commitment-base64-invalid-last-symbol",
    CRYPTO_B2_NAMESPACE_COMMITMENT_BASE64_INVALID_LENGTH => "crypto-b2-namespace-commitment-base64-invalid-length",
    CRYPTO_B2_NAMESPACE_COMMITMENT_BASE64_INVALID_PADDING => "crypto-b2-namespace-commitment-base64-invalid-padding",
    CRYPTO_B2_NAMESPACE_COMMITMENT_PREFIX_MISSING => "crypto-b2-namespace-commitment-prefix-missing",
    CRYPTO_B2_NAMESPACE_COMMITMENT_SHAPE_INVALID => "crypto-b2-namespace-commitment-shape-invalid",
    CRYPTO_B2_NAMESPACE_INVALID_NAMESPACE => "crypto-b2-namespace-invalid-namespace",
    CRYPTO_B2_NAMESPACE_OBJECT_ID_INVALID => "crypto-b2-namespace-object-id-invalid",
    CRYPTO_B2_NAMESPACE_OBJECT_ID_PREFIX_MISSING => "crypto-b2-namespace-object-id-prefix-missing",
    CRYPTO_B2_NAMESPACE_SPACE_PATH_INVALID => "crypto-b2-namespace-space-path-invalid",
    CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_EMPTY_FIELD => "crypto-cross-account-claim-package-empty-field",
    CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_ENVELOPE_ID_UTF8_INCOMPLETE => "crypto-cross-account-claim-package-envelope-id-utf8-incomplete",
    CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_ENVELOPE_ID_UTF8_INVALID => "crypto-cross-account-claim-package-envelope-id-utf8-invalid",
    CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_MALFORMED_ENCODING => "crypto-cross-account-claim-package-malformed-encoding",
    CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_SIGNATURE_INVALID => "crypto-cross-account-claim-package-signature-invalid",
    CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_UNSUPPORTED_VERSION => "crypto-cross-account-claim-package-unsupported-version",
    CRYPTO_DELIVERED_INVITE_MATERIAL_EMPTY_FIELD => "crypto-delivered-invite-material-empty-field",
    CRYPTO_DELIVERED_INVITE_MATERIAL_ENVELOPE_ID_UTF8_INCOMPLETE => "crypto-delivered-invite-material-envelope-id-utf8-incomplete",
    CRYPTO_DELIVERED_INVITE_MATERIAL_ENVELOPE_ID_UTF8_INVALID => "crypto-delivered-invite-material-envelope-id-utf8-invalid",
    CRYPTO_DELIVERED_INVITE_MATERIAL_INVALID_LIFECYCLE_STATE => "crypto-delivered-invite-material-invalid-lifecycle-state",
    CRYPTO_DELIVERED_INVITE_MATERIAL_INVALID_LIFECYCLE_TIMESTAMPS => "crypto-delivered-invite-material-invalid-lifecycle-timestamps",
    CRYPTO_DELIVERED_INVITE_MATERIAL_MALFORMED_ENCODING => "crypto-delivered-invite-material-malformed-encoding",
    CRYPTO_DELIVERED_INVITE_MATERIAL_RECIPIENT_CLAIM_HANDLE_UTF8_INCOMPLETE => "crypto-delivered-invite-material-recipient-claim-handle-utf8-incomplete",
    CRYPTO_DELIVERED_INVITE_MATERIAL_RECIPIENT_CLAIM_HANDLE_UTF8_INVALID => "crypto-delivered-invite-material-recipient-claim-handle-utf8-invalid",
    CRYPTO_DELIVERED_INVITE_MATERIAL_UNSUPPORTED_VERSION => "crypto-delivered-invite-material-unsupported-version",
    CRYPTO_DOCUMENT_EPOCH_AUTHENTICATION_FAILED => "crypto-document-epoch-authentication-failed",
    CRYPTO_DOCUMENT_EPOCH_ENCRYPTION_FAILED => "crypto-document-epoch-encryption-failed",
    CRYPTO_DOCUMENT_EPOCH_INVALID_BODY => "crypto-document-epoch-invalid-body",
    CRYPTO_DOCUMENT_EPOCH_INVALID_COORDINATES => "crypto-document-epoch-invalid-coordinates",
    CRYPTO_DOCUMENT_EPOCH_KEY_DERIVATION_FAILED => "crypto-document-epoch-key-derivation-failed",
    CRYPTO_DOCUMENT_EPOCH_MALFORMED_PADDING => "crypto-document-epoch-malformed-padding",
    CRYPTO_DOCUMENT_EPOCH_NONCE_MISMATCH => "crypto-document-epoch-nonce-mismatch",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_AUTHENTICATION_FAILED => "crypto-document-join-bundle-authentication-failed",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_BODY_UTF8_INCOMPLETE_SEQUENCE => "crypto-document-join-bundle-body-utf8-incomplete-sequence",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_BODY_UTF8_INVALID_SEQUENCE => "crypto-document-join-bundle-body-utf8-invalid-sequence",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_BUNDLE_ID_MISMATCH => "crypto-document-join-bundle-bundle-id-mismatch",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_DEVICE_SIGNATURE_MISMATCH => "crypto-document-join-bundle-device-signature-mismatch",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_DEVICE_SIGNING_FAILED => "crypto-document-join-bundle-device-signing-failed",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_ENCRYPTION_FAILED => "crypto-document-join-bundle-encryption-failed",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_INVALID_BODY => "crypto-document-join-bundle-invalid-body",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_INVALID_COORDINATES => "crypto-document-join-bundle-invalid-coordinates",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_INVALID_PART_ENCODING => "crypto-document-join-bundle-invalid-part-encoding",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_INVALID_PART_SET => "crypto-document-join-bundle-invalid-part-set",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_KEY_DERIVATION_FAILED => "crypto-document-join-bundle-key-derivation-failed",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_MALFORMED_PADDING => "crypto-document-join-bundle-malformed-padding",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_NONCE_MISMATCH => "crypto-document-join-bundle-nonce-mismatch",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_AUTHOR_UTF8_INCOMPLETE_SEQUENCE => "crypto-document-join-bundle-part-author-utf8-incomplete-sequence",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_AUTHOR_UTF8_INVALID_SEQUENCE => "crypto-document-join-bundle-part-author-utf8-invalid-sequence",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_DIGEST_MISMATCH => "crypto-document-join-bundle-part-digest-mismatch",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_SCOPE_UTF8_INCOMPLETE_SEQUENCE => "crypto-document-join-bundle-part-scope-utf8-incomplete-sequence",
    CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_SCOPE_UTF8_INVALID_SEQUENCE => "crypto-document-join-bundle-part-scope-utf8-invalid-sequence",
    CRYPTO_ENVELOPE_HEAD_ATTESTATION_JSON_DATA => "crypto-envelope-head-attestation-json-data",
    CRYPTO_ENVELOPE_HEAD_ATTESTATION_JSON_EOF => "crypto-envelope-head-attestation-json-eof",
    CRYPTO_ENVELOPE_HEAD_ATTESTATION_JSON_IO => "crypto-envelope-head-attestation-json-io",
    CRYPTO_ENVELOPE_HEAD_ATTESTATION_JSON_SYNTAX => "crypto-envelope-head-attestation-json-syntax",
    CRYPTO_IDENTITY_ASSERTION_AUTHORITY_ACCOUNT_ID_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-authority-account-id-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_AUTHORITY_ACCOUNT_ID_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-authority-account-id-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_AUTHORITY_GENERATION_INVALID => "crypto-identity-assertion-authority-generation-invalid",
    CRYPTO_IDENTITY_ASSERTION_CANONICALIZATION_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-canonicalization-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_CANONICALIZATION_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-canonicalization-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_CLAIM_ACCOUNT_ID_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-claim-account-id-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_CLAIM_ACCOUNT_ID_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-claim-account-id-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_CLAIM_SUBJECT_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-claim-subject-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_CLAIM_SUBJECT_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-claim-subject-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COMPACT_CLAIMS_BASE64_INVALID_BYTE => "crypto-identity-assertion-compact-claims-base64-invalid-byte",
    CRYPTO_IDENTITY_ASSERTION_COMPACT_CLAIMS_BASE64_INVALID_LAST_SYMBOL => "crypto-identity-assertion-compact-claims-base64-invalid-last-symbol",
    CRYPTO_IDENTITY_ASSERTION_COMPACT_CLAIMS_BASE64_INVALID_LENGTH => "crypto-identity-assertion-compact-claims-base64-invalid-length",
    CRYPTO_IDENTITY_ASSERTION_COMPACT_CLAIMS_BASE64_INVALID_PADDING => "crypto-identity-assertion-compact-claims-base64-invalid-padding",
    CRYPTO_IDENTITY_ASSERTION_COMPACT_CLAIMS_JSON_DATA => "crypto-identity-assertion-compact-claims-json-data",
    CRYPTO_IDENTITY_ASSERTION_COMPACT_CLAIMS_JSON_EOF => "crypto-identity-assertion-compact-claims-json-eof",
    CRYPTO_IDENTITY_ASSERTION_COMPACT_CLAIMS_JSON_IO => "crypto-identity-assertion-compact-claims-json-io",
    CRYPTO_IDENTITY_ASSERTION_COMPACT_CLAIMS_JSON_SYNTAX => "crypto-identity-assertion-compact-claims-json-syntax",
    CRYPTO_IDENTITY_ASSERTION_COMPACT_CLAIMS_SEGMENTS_INVALID => "crypto-identity-assertion-compact-claims-segments-invalid",
    CRYPTO_IDENTITY_ASSERTION_COUNTERSIGNATURE_MISSING => "crypto-identity-assertion-countersignature-missing",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_ALGORITHM_UNSUPPORTED => "crypto-identity-assertion-counter-algorithm-unsupported",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_ALGORITHM_UNSUPPORTED => "crypto-identity-assertion-counter-field-algorithm-unsupported",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_ALGORITHM_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-algorithm-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_ALGORITHM_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-algorithm-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_COMPACT_TOKEN_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-compact-token-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_COMPACT_TOKEN_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-compact-token-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_FORMAT_TAG_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-format-tag-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_FORMAT_TAG_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-format-tag-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_BASE64_INVALID_BYTE => "crypto-identity-assertion-counter-field-header-base64-invalid-byte",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_BASE64_INVALID_LAST_SYMBOL => "crypto-identity-assertion-counter-field-header-base64-invalid-last-symbol",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_BASE64_INVALID_LENGTH => "crypto-identity-assertion-counter-field-header-base64-invalid-length",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_BASE64_INVALID_PADDING => "crypto-identity-assertion-counter-field-header-base64-invalid-padding",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_EXPIRED_SIGNATURE => "crypto-identity-assertion-counter-field-header-expired-signature",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_IMMATURE_SIGNATURE => "crypto-identity-assertion-counter-field-header-immature-signature",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_ALGORITHM => "crypto-identity-assertion-counter-field-header-invalid-algorithm",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_ALGORITHM_NAME => "crypto-identity-assertion-counter-field-header-invalid-algorithm-name",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_AUDIENCE => "crypto-identity-assertion-counter-field-header-invalid-audience",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_CLAIM_FORMAT => "crypto-identity-assertion-counter-field-header-invalid-claim-format",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_ECDSA_KEY => "crypto-identity-assertion-counter-field-header-invalid-ecdsa-key",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_EDDSA_KEY => "crypto-identity-assertion-counter-field-header-invalid-eddsa-key",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_ISSUER => "crypto-identity-assertion-counter-field-header-invalid-issuer",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_KEY_FORMAT => "crypto-identity-assertion-counter-field-header-invalid-key-format",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_RSA_KEY => "crypto-identity-assertion-counter-field-header-invalid-rsa-key",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_SIGNATURE => "crypto-identity-assertion-counter-field-header-invalid-signature",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_SUBJECT => "crypto-identity-assertion-counter-field-header-invalid-subject",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_INVALID_TOKEN => "crypto-identity-assertion-counter-field-header-invalid-token",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_JSON_DATA => "crypto-identity-assertion-counter-field-header-json-data",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_JSON_EOF => "crypto-identity-assertion-counter-field-header-json-eof",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_JSON_IO => "crypto-identity-assertion-counter-field-header-json-io",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_JSON_SYNTAX => "crypto-identity-assertion-counter-field-header-json-syntax",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_MISSING_ALGORITHM => "crypto-identity-assertion-counter-field-header-missing-algorithm",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_MISSING_REQUIRED_CLAIM => "crypto-identity-assertion-counter-field-header-missing-required-claim",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_PROVIDER => "crypto-identity-assertion-counter-field-header-provider",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_RSA_FAILED_SIGNING => "crypto-identity-assertion-counter-field-header-rsa-failed-signing",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_SIGNING => "crypto-identity-assertion-counter-field-header-signing",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_UNKNOWN_KIND => "crypto-identity-assertion-counter-field-header-unknown-kind",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-header-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HEADER_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-header-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HISTORY_ENTRY_ID_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-history-entry-id-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_HISTORY_ENTRY_ID_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-history-entry-id-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_ISSUED_AT_INVALID => "crypto-identity-assertion-counter-field-issued-at-invalid",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_ISSUER_URL_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-issuer-url-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_ISSUER_URL_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-issuer-url-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_JWKS_URL_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-jwks-url-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_JWKS_URL_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-jwks-url-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_KEY_HISTORY_MODE_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-key-history-mode-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_KEY_HISTORY_MODE_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-key-history-mode-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_KID_MISSING => "crypto-identity-assertion-counter-field-kid-missing",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_KID_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-kid-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_KID_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-kid-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_SNAPSHOT_DIGEST_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-counter-field-snapshot-digest-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_FIELD_SNAPSHOT_DIGEST_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-counter-field-snapshot-digest-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_ISSUER_INVALID => "crypto-identity-assertion-counter-issuer-invalid",
    CRYPTO_IDENTITY_ASSERTION_COUNTER_SIGNING_KEY_UNAVAILABLE => "crypto-identity-assertion-counter-signing-key-unavailable",
    CRYPTO_IDENTITY_ASSERTION_ISSUE_REQUEST_INVALID => "crypto-identity-assertion-issue-request-invalid",
    CRYPTO_IDENTITY_ASSERTION_JWKS_SNAPSHOT_SHA256_MISMATCH => "crypto-identity-assertion-jwks-snapshot-sha256-mismatch",
    CRYPTO_IDENTITY_ASSERTION_JWS_VERIFICATION_FAILED => "crypto-identity-assertion-jws-verification-failed",
    CRYPTO_IDENTITY_ASSERTION_JWT_AUDIENCE_OR_SCHEMA_INVALID => "crypto-identity-assertion-jwt-audience-or-schema-invalid",
    CRYPTO_IDENTITY_ASSERTION_JWT_BODY_CLAIM_MISMATCH => "crypto-identity-assertion-jwt-body-claim-mismatch",
    CRYPTO_IDENTITY_ASSERTION_JWT_DIGEST_MISMATCH => "crypto-identity-assertion-jwt-digest-mismatch",
    CRYPTO_IDENTITY_ASSERTION_JWT_EMAIL_MISSING => "crypto-identity-assertion-jwt-email-missing",
    CRYPTO_IDENTITY_ASSERTION_JWT_SUBJECT_MISMATCH => "crypto-identity-assertion-jwt-subject-mismatch",
    CRYPTO_IDENTITY_ASSERTION_MALFORMED_ENCODING => "crypto-identity-assertion-malformed-encoding",
    CRYPTO_IDENTITY_ASSERTION_PAYLOAD_FIELDS_INVALID => "crypto-identity-assertion-payload-fields-invalid",
    CRYPTO_IDENTITY_ASSERTION_REGISTERED_CLAIMS_BASE64_INVALID_BYTE => "crypto-identity-assertion-registered-claims-base64-invalid-byte",
    CRYPTO_IDENTITY_ASSERTION_REGISTERED_CLAIMS_BASE64_INVALID_LAST_SYMBOL => "crypto-identity-assertion-registered-claims-base64-invalid-last-symbol",
    CRYPTO_IDENTITY_ASSERTION_REGISTERED_CLAIMS_BASE64_INVALID_LENGTH => "crypto-identity-assertion-registered-claims-base64-invalid-length",
    CRYPTO_IDENTITY_ASSERTION_REGISTERED_CLAIMS_BASE64_INVALID_PADDING => "crypto-identity-assertion-registered-claims-base64-invalid-padding",
    CRYPTO_IDENTITY_ASSERTION_REGISTERED_CLAIMS_JSON_DATA => "crypto-identity-assertion-registered-claims-json-data",
    CRYPTO_IDENTITY_ASSERTION_REGISTERED_CLAIMS_JSON_EOF => "crypto-identity-assertion-registered-claims-json-eof",
    CRYPTO_IDENTITY_ASSERTION_REGISTERED_CLAIMS_JSON_IO => "crypto-identity-assertion-registered-claims-json-io",
    CRYPTO_IDENTITY_ASSERTION_REGISTERED_CLAIMS_JSON_SYNTAX => "crypto-identity-assertion-registered-claims-json-syntax",
    CRYPTO_IDENTITY_ASSERTION_REGISTERED_CLAIMS_SEGMENTS_INVALID => "crypto-identity-assertion-registered-claims-segments-invalid",
    CRYPTO_IDENTITY_ASSERTION_SELF_SIGNATURE_INVALID => "crypto-identity-assertion-self-signature-invalid",
    CRYPTO_IDENTITY_ASSERTION_STALE_GENERATION => "crypto-identity-assertion-stale-generation",
    CRYPTO_IDENTITY_ASSERTION_UNSUPPORTED_CANONICALIZATION => "crypto-identity-assertion-unsupported-canonicalization",
    CRYPTO_IDENTITY_ASSERTION_UNSUPPORTED_SCHEMA_VERSION => "crypto-identity-assertion-unsupported-schema-version",
    CRYPTO_IDENTITY_ASSERTION_VERIFIED_ACCOUNT_ID_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-verified-account-id-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERIFIED_ACCOUNT_ID_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-verified-account-id-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERIFIED_SUBJECT_ID_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-verified-subject-id-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERIFIED_SUBJECT_ID_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-verified-subject-id-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_BASE64_INVALID_BYTE => "crypto-identity-assertion-verify-counter-decoding-key-base64-invalid-byte",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_BASE64_INVALID_LAST_SYMBOL => "crypto-identity-assertion-verify-counter-decoding-key-base64-invalid-last-symbol",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_BASE64_INVALID_LENGTH => "crypto-identity-assertion-verify-counter-decoding-key-base64-invalid-length",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_BASE64_INVALID_PADDING => "crypto-identity-assertion-verify-counter-decoding-key-base64-invalid-padding",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_EXPIRED_SIGNATURE => "crypto-identity-assertion-verify-counter-decoding-key-expired-signature",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_IMMATURE_SIGNATURE => "crypto-identity-assertion-verify-counter-decoding-key-immature-signature",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_ALGORITHM => "crypto-identity-assertion-verify-counter-decoding-key-invalid-algorithm",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_ALGORITHM_NAME => "crypto-identity-assertion-verify-counter-decoding-key-invalid-algorithm-name",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_AUDIENCE => "crypto-identity-assertion-verify-counter-decoding-key-invalid-audience",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_CLAIM_FORMAT => "crypto-identity-assertion-verify-counter-decoding-key-invalid-claim-format",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_ECDSA_KEY => "crypto-identity-assertion-verify-counter-decoding-key-invalid-ecdsa-key",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_EDDSA_KEY => "crypto-identity-assertion-verify-counter-decoding-key-invalid-eddsa-key",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_ISSUER => "crypto-identity-assertion-verify-counter-decoding-key-invalid-issuer",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_KEY_FORMAT => "crypto-identity-assertion-verify-counter-decoding-key-invalid-key-format",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_RSA_KEY => "crypto-identity-assertion-verify-counter-decoding-key-invalid-rsa-key",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_SIGNATURE => "crypto-identity-assertion-verify-counter-decoding-key-invalid-signature",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_SUBJECT => "crypto-identity-assertion-verify-counter-decoding-key-invalid-subject",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_INVALID_TOKEN => "crypto-identity-assertion-verify-counter-decoding-key-invalid-token",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_JSON_DATA => "crypto-identity-assertion-verify-counter-decoding-key-json-data",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_JSON_EOF => "crypto-identity-assertion-verify-counter-decoding-key-json-eof",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_JSON_IO => "crypto-identity-assertion-verify-counter-decoding-key-json-io",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_JSON_SYNTAX => "crypto-identity-assertion-verify-counter-decoding-key-json-syntax",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_MISSING_ALGORITHM => "crypto-identity-assertion-verify-counter-decoding-key-missing-algorithm",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_MISSING_REQUIRED_CLAIM => "crypto-identity-assertion-verify-counter-decoding-key-missing-required-claim",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_PROVIDER => "crypto-identity-assertion-verify-counter-decoding-key-provider",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_RSA_FAILED_SIGNING => "crypto-identity-assertion-verify-counter-decoding-key-rsa-failed-signing",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_SIGNING => "crypto-identity-assertion-verify-counter-decoding-key-signing",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_UNKNOWN_KIND => "crypto-identity-assertion-verify-counter-decoding-key-unknown-kind",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-verify-counter-decoding-key-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_DECODING_KEY_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-verify-counter-decoding-key-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_ALGORITHM_MISMATCH => "crypto-identity-assertion-verify-counter-header-algorithm-mismatch",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_BASE64_INVALID_BYTE => "crypto-identity-assertion-verify-counter-header-base64-invalid-byte",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_BASE64_INVALID_LAST_SYMBOL => "crypto-identity-assertion-verify-counter-header-base64-invalid-last-symbol",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_BASE64_INVALID_LENGTH => "crypto-identity-assertion-verify-counter-header-base64-invalid-length",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_BASE64_INVALID_PADDING => "crypto-identity-assertion-verify-counter-header-base64-invalid-padding",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_EXPIRED_SIGNATURE => "crypto-identity-assertion-verify-counter-header-expired-signature",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_IMMATURE_SIGNATURE => "crypto-identity-assertion-verify-counter-header-immature-signature",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_ALGORITHM => "crypto-identity-assertion-verify-counter-header-invalid-algorithm",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_ALGORITHM_NAME => "crypto-identity-assertion-verify-counter-header-invalid-algorithm-name",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_AUDIENCE => "crypto-identity-assertion-verify-counter-header-invalid-audience",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_CLAIM_FORMAT => "crypto-identity-assertion-verify-counter-header-invalid-claim-format",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_ECDSA_KEY => "crypto-identity-assertion-verify-counter-header-invalid-ecdsa-key",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_EDDSA_KEY => "crypto-identity-assertion-verify-counter-header-invalid-eddsa-key",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_ISSUER => "crypto-identity-assertion-verify-counter-header-invalid-issuer",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_KEY_FORMAT => "crypto-identity-assertion-verify-counter-header-invalid-key-format",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_RSA_KEY => "crypto-identity-assertion-verify-counter-header-invalid-rsa-key",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_SIGNATURE => "crypto-identity-assertion-verify-counter-header-invalid-signature",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_SUBJECT => "crypto-identity-assertion-verify-counter-header-invalid-subject",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_INVALID_TOKEN => "crypto-identity-assertion-verify-counter-header-invalid-token",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_JSON_DATA => "crypto-identity-assertion-verify-counter-header-json-data",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_JSON_EOF => "crypto-identity-assertion-verify-counter-header-json-eof",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_JSON_IO => "crypto-identity-assertion-verify-counter-header-json-io",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_JSON_SYNTAX => "crypto-identity-assertion-verify-counter-header-json-syntax",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_KID_MISMATCH => "crypto-identity-assertion-verify-counter-header-kid-mismatch",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_MISSING_ALGORITHM => "crypto-identity-assertion-verify-counter-header-missing-algorithm",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_MISSING_REQUIRED_CLAIM => "crypto-identity-assertion-verify-counter-header-missing-required-claim",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_PROVIDER => "crypto-identity-assertion-verify-counter-header-provider",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_RSA_FAILED_SIGNING => "crypto-identity-assertion-verify-counter-header-rsa-failed-signing",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_SIGNING => "crypto-identity-assertion-verify-counter-header-signing",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_UNKNOWN_KIND => "crypto-identity-assertion-verify-counter-header-unknown-kind",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-verify-counter-header-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_HEADER_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-verify-counter-header-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_JWK_JSON_DATA => "crypto-identity-assertion-verify-counter-jwk-json-data",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_JWK_JSON_EOF => "crypto-identity-assertion-verify-counter-jwk-json-eof",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_JWK_JSON_IO => "crypto-identity-assertion-verify-counter-jwk-json-io",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_JWK_JSON_SYNTAX => "crypto-identity-assertion-verify-counter-jwk-json-syntax",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_BASE64_INVALID_BYTE => "crypto-identity-assertion-verify-counter-token-base64-invalid-byte",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_BASE64_INVALID_LAST_SYMBOL => "crypto-identity-assertion-verify-counter-token-base64-invalid-last-symbol",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_BASE64_INVALID_LENGTH => "crypto-identity-assertion-verify-counter-token-base64-invalid-length",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_BASE64_INVALID_PADDING => "crypto-identity-assertion-verify-counter-token-base64-invalid-padding",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_EXPIRED_SIGNATURE => "crypto-identity-assertion-verify-counter-token-expired-signature",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_IMMATURE_SIGNATURE => "crypto-identity-assertion-verify-counter-token-immature-signature",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_ALGORITHM => "crypto-identity-assertion-verify-counter-token-invalid-algorithm",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_ALGORITHM_NAME => "crypto-identity-assertion-verify-counter-token-invalid-algorithm-name",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_AUDIENCE => "crypto-identity-assertion-verify-counter-token-invalid-audience",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_CLAIM_FORMAT => "crypto-identity-assertion-verify-counter-token-invalid-claim-format",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_ECDSA_KEY => "crypto-identity-assertion-verify-counter-token-invalid-ecdsa-key",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_EDDSA_KEY => "crypto-identity-assertion-verify-counter-token-invalid-eddsa-key",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_ISSUER => "crypto-identity-assertion-verify-counter-token-invalid-issuer",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_KEY_FORMAT => "crypto-identity-assertion-verify-counter-token-invalid-key-format",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_RSA_KEY => "crypto-identity-assertion-verify-counter-token-invalid-rsa-key",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_SIGNATURE => "crypto-identity-assertion-verify-counter-token-invalid-signature",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_SUBJECT => "crypto-identity-assertion-verify-counter-token-invalid-subject",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_INVALID_TOKEN => "crypto-identity-assertion-verify-counter-token-invalid-token",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_JSON_DATA => "crypto-identity-assertion-verify-counter-token-json-data",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_JSON_EOF => "crypto-identity-assertion-verify-counter-token-json-eof",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_JSON_IO => "crypto-identity-assertion-verify-counter-token-json-io",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_JSON_SYNTAX => "crypto-identity-assertion-verify-counter-token-json-syntax",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_MISSING_ALGORITHM => "crypto-identity-assertion-verify-counter-token-missing-algorithm",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_MISSING_REQUIRED_CLAIM => "crypto-identity-assertion-verify-counter-token-missing-required-claim",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_PROVIDER => "crypto-identity-assertion-verify-counter-token-provider",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_RSA_FAILED_SIGNING => "crypto-identity-assertion-verify-counter-token-rsa-failed-signing",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_SIGNING => "crypto-identity-assertion-verify-counter-token-signing",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_UNKNOWN_KIND => "crypto-identity-assertion-verify-counter-token-unknown-kind",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_UTF8_INCOMPLETE_SEQUENCE => "crypto-identity-assertion-verify-counter-token-utf8-incomplete-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERIFY_COUNTER_TOKEN_UTF8_INVALID_SEQUENCE => "crypto-identity-assertion-verify-counter-token-utf8-invalid-sequence",
    CRYPTO_IDENTITY_ASSERTION_VERSION_PREFIX_TRUNCATED => "crypto-identity-assertion-version-prefix-truncated",
    CRYPTO_MLS_APPLICATION_EMPTY_FIELD => "crypto-mls-application-empty-field",
    CRYPTO_MLS_APPLICATION_MALFORMED_ENCODING => "crypto-mls-application-malformed-encoding",
    CRYPTO_MLS_APPLICATION_PAYLOAD_HASH_MISMATCH => "crypto-mls-application-payload-hash-mismatch",
    CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_DECODING_DATA => "crypto-mls-application-sync-head-attestation-decoding-data",
    CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_DECODING_EOF => "crypto-mls-application-sync-head-attestation-decoding-eof",
    CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_DECODING_IO => "crypto-mls-application-sync-head-attestation-decoding-io",
    CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_DECODING_SYNTAX => "crypto-mls-application-sync-head-attestation-decoding-syntax",
    CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_ENCODING_DATA => "crypto-mls-application-sync-head-attestation-encoding-data",
    CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_ENCODING_EOF => "crypto-mls-application-sync-head-attestation-encoding-eof",
    CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_ENCODING_IO => "crypto-mls-application-sync-head-attestation-encoding-io",
    CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_ENCODING_SYNTAX => "crypto-mls-application-sync-head-attestation-encoding-syntax",
    CRYPTO_MLS_APPLICATION_UNSUPPORTED_CANONICALIZATION => "crypto-mls-application-unsupported-canonicalization",
    CRYPTO_MLS_APPLICATION_UNSUPPORTED_VERSION => "crypto-mls-application-unsupported-version",
    CRYPTO_MLS_APPLICATION_UTF8_INCOMPLETE => "crypto-mls-application-utf8-incomplete",
    CRYPTO_MLS_APPLICATION_UTF8_INVALID => "crypto-mls-application-utf8-invalid",
    CRYPTO_MLS_CERTIFICATE_UNSUPPORTED_ALGORITHM_SUITE => "crypto-mls-certificate-unsupported-algorithm-suite",
    CRYPTO_MLS_CERTIFICATE_UNSUPPORTED_VERSION => "crypto-mls-certificate-unsupported-version",
    CRYPTO_MLS_CERTIFICATE_VERSION_MISMATCH => "crypto-mls-certificate-version-mismatch",
    CRYPTO_SCOPE_CLOSED_NOTICE_CANONICAL_JSON_DATA => "crypto-scope-closed-notice-canonical-json-data",
    CRYPTO_SCOPE_CLOSED_NOTICE_CANONICAL_JSON_EOF => "crypto-scope-closed-notice-canonical-json-eof",
    CRYPTO_SCOPE_CLOSED_NOTICE_CANONICAL_JSON_IO => "crypto-scope-closed-notice-canonical-json-io",
    CRYPTO_SCOPE_CLOSED_NOTICE_CANONICAL_JSON_SYNTAX => "crypto-scope-closed-notice-canonical-json-syntax",
    CRYPTO_SCOPE_CLOSED_NOTICE_ENVELOPE_FIELDS_INVALID => "crypto-scope-closed-notice-envelope-fields-invalid",
    CRYPTO_SCOPE_CLOSED_NOTICE_INVALID_NOTICE => "crypto-scope-closed-notice-invalid-notice",
    CRYPTO_SCOPE_CLOSED_NOTICE_MEMBER_PUBLIC_KEY_BASE64_INVALID_BYTE => "crypto-scope-closed-notice-member-public-key-base64-invalid-byte",
    CRYPTO_SCOPE_CLOSED_NOTICE_MEMBER_PUBLIC_KEY_BASE64_INVALID_LAST_SYMBOL => "crypto-scope-closed-notice-member-public-key-base64-invalid-last-symbol",
    CRYPTO_SCOPE_CLOSED_NOTICE_MEMBER_PUBLIC_KEY_BASE64_INVALID_LENGTH => "crypto-scope-closed-notice-member-public-key-base64-invalid-length",
    CRYPTO_SCOPE_CLOSED_NOTICE_MEMBER_PUBLIC_KEY_BASE64_INVALID_PADDING => "crypto-scope-closed-notice-member-public-key-base64-invalid-padding",
    CRYPTO_SCOPE_CLOSED_NOTICE_NON_CANONICAL_ENCODING => "crypto-scope-closed-notice-non-canonical-encoding",
    CRYPTO_SCOPE_CLOSED_NOTICE_SIGNATURE_BASE64_INVALID_BYTE => "crypto-scope-closed-notice-signature-base64-invalid-byte",
    CRYPTO_SCOPE_CLOSED_NOTICE_SIGNATURE_BASE64_INVALID_LAST_SYMBOL => "crypto-scope-closed-notice-signature-base64-invalid-last-symbol",
    CRYPTO_SCOPE_CLOSED_NOTICE_SIGNATURE_BASE64_INVALID_LENGTH => "crypto-scope-closed-notice-signature-base64-invalid-length",
    CRYPTO_SCOPE_CLOSED_NOTICE_SIGNATURE_BASE64_INVALID_PADDING => "crypto-scope-closed-notice-signature-base64-invalid-padding",
    CRYPTO_SIGNED_INVITE_ENVELOPE_CONSUMED => "crypto-signed-invite-envelope-consumed",
    CRYPTO_SIGNED_INVITE_ENVELOPE_DEVICE_CERTIFICATE_PAYLOAD_MISMATCH => "crypto-signed-invite-envelope-device-certificate-payload-mismatch",
    CRYPTO_SIGNED_INVITE_ENVELOPE_DEVICE_CERTIFICATE_REJECTED => "crypto-signed-invite-envelope-device-certificate-rejected",
    CRYPTO_SIGNED_INVITE_ENVELOPE_EMPTY_FIELD => "crypto-signed-invite-envelope-empty-field",
    CRYPTO_SIGNED_INVITE_ENVELOPE_EXPIRED => "crypto-signed-invite-envelope-expired",
    CRYPTO_SIGNED_INVITE_ENVELOPE_FIELD_UTF8_INCOMPLETE => "crypto-signed-invite-envelope-field-utf8-incomplete",
    CRYPTO_SIGNED_INVITE_ENVELOPE_FIELD_UTF8_INVALID => "crypto-signed-invite-envelope-field-utf8-invalid",
    CRYPTO_SIGNED_INVITE_ENVELOPE_INVALID_COMMITMENT => "crypto-signed-invite-envelope-invalid-commitment",
    CRYPTO_SIGNED_INVITE_ENVELOPE_INVALID_LIFETIME => "crypto-signed-invite-envelope-invalid-lifetime",
    CRYPTO_SIGNED_INVITE_ENVELOPE_MALFORMED_ENCODING => "crypto-signed-invite-envelope-malformed-encoding",
    CRYPTO_SIGNED_INVITE_ENVELOPE_REVOKED => "crypto-signed-invite-envelope-revoked",
    CRYPTO_SIGNED_INVITE_ENVELOPE_SIGNATURE_INVALID => "crypto-signed-invite-envelope-signature-invalid",
    CRYPTO_SIGNED_INVITE_ENVELOPE_UNSUPPORTED_VERSION => "crypto-signed-invite-envelope-unsupported-version",
    CRYPTO_SIGNED_INVITE_ENVELOPE_WRONG_CLAIM_SECRET_PREIMAGE => "crypto-signed-invite-envelope-wrong-claim-secret-preimage",
    CRYPTO_SPACE_REQUEST_SIGNATURE_INVALID_PUBLIC_KEY => "crypto-space-request-signature-invalid-public-key",
    CRYPTO_SPACE_REQUEST_SIGNATURE_INVALID_SIGNATURE => "crypto-space-request-signature-invalid-signature",
    CRYPTO_SPACE_REQUEST_SIGNATURE_SIGNATURE_REFUSED => "crypto-space-request-signature-signature-refused",
    RECOVERY_PHRASE_AMBIGUOUS_LANGUAGES => "recovery-phrase-ambiguous-languages",
    RECOVERY_PHRASE_BAD_ENTROPY_BIT_COUNT => "recovery-phrase-bad-entropy-bit-count",
    RECOVERY_PHRASE_BAD_WORD_COUNT => "recovery-phrase-bad-word-count",
    RECOVERY_PHRASE_INVALID_CHECKSUM => "recovery-phrase-invalid-checksum",
    RECOVERY_PHRASE_NORMALIZATION_FAILED => "recovery-phrase-normalization-failed",
    RECOVERY_PHRASE_RENDERING_FAILED => "recovery-phrase-rendering-failed",
    RECOVERY_PHRASE_RESTORE_SHAPE_INVALID => "recovery-phrase-restore-shape-invalid",
    RECOVERY_PHRASE_UNKNOWN_WORD => "recovery-phrase-unknown-word",
    TEST_WRAP_METADATA_JSON_DATA => "test-wrap-metadata-json-data",
    TEST_WRAP_METADATA_JSON_EOF => "test-wrap-metadata-json-eof",
    TEST_WRAP_METADATA_JSON_IO => "test-wrap-metadata-json-io",
    TEST_WRAP_METADATA_JSON_SYNTAX => "test-wrap-metadata-json-syntax",
    SECURITY_FINGERPRINT_INVALID_PARTY => "security-fingerprint-invalid-party",
    SECURITY_FINGERPRINT_DUPLICATE_PARTY => "security-fingerprint-duplicate-party",
    SECURITY_BOOTSTRAP_PASSPHRASE_UTF8_INVALID_SEQUENCE => "security-bootstrap-passphrase-utf8-invalid-sequence",
    SECURITY_BOOTSTRAP_PASSPHRASE_UTF8_INCOMPLETE_SEQUENCE => "security-bootstrap-passphrase-utf8-incomplete-sequence",
    SECURITY_LINK_CHALLENGE_SIGNATURE => "security-link-challenge-signature",
    SECURITY_UNLOCK_BINDING_STATEMENT => "security-unlock-binding-statement",
    SECURITY_RECOVERY_NOTICE_RELAY_CONFIG => "security-recovery-notice-relay-config",
    SECURITY_RECOVERY_NOTICE_REQUEST_FENCE => "security-recovery-notice-request-fence",
    SECURITY_RECOVERY_NOTICE_ENQUEUE => "security-recovery-notice-enqueue",
    SECURITY_REMOTE_ACCOUNT_VERIFICATION => "security-remote-account-verification",
    SECURITY_MATERIALIZATION_ROUTING_DECODE => "security-materialization-routing-decode",
    SECURITY_ISSUANCE_DEVICE_SIGNER => "security-issuance-device-signer",
    SECURITY_ISSUANCE_MEMBERSHIP_OBSERVATION => "security-issuance-membership-observation",
    SECURITY_DELIVERED_CLAIM_INVITE_LOAD => "security-delivered-claim-invite-load",
    SECURITY_DELIVERED_CLAIM_ACCOUNT_KEY_LOAD => "security-delivered-claim-account-key-load",
    SECURITY_DELIVERED_CLAIM_ACCOUNT_GENERATION_LOAD => "security-delivered-claim-account-generation-load",
    SECURITY_DELIVERED_CLAIM_PIN_LOAD => "security-delivered-claim-pin-load",
    SECURITY_DELIVERED_CLAIM_PIN_WRITE => "security-delivered-claim-pin-write",
    SECURITY_DELIVERED_CLAIM_KEY_IDENTITY => "security-delivered-claim-key-identity",
    SECURITY_DELIVERED_CLAIM_KEY_CHAIN => "security-delivered-claim-key-chain",
    SECURITY_DELIVERED_CLAIM_BOOTSTRAP_MARKER_LOAD => "security-delivered-claim-bootstrap-marker-load",
    SECURITY_DELIVERED_CLAIM_SEAT_LOAD => "security-delivered-claim-seat-load",
    SECURITY_MANUAL_BEGIN_PIN_LOAD => "security-manual-begin-pin-load",
    SECURITY_MANUAL_BEGIN_FINGERPRINT => "security-manual-begin-fingerprint",
    SECURITY_MANUAL_SESSION_DISMISS => "security-manual-session-dismiss",
    SECURITY_MANUAL_CONSUMED_PIN_WRITE => "security-manual-consumed-pin-write",
    SECURITY_MANUAL_CONFIRM_PIN_LOAD => "security-manual-confirm-pin-load",
    SECURITY_MANUAL_CONFIRM_FINGERPRINT => "security-manual-confirm-fingerprint",
    SECURITY_PRODUCT_JOIN_ATTENTION_LOAD => "security-product-join-attention-load",
    INVITE_UPLOAD_SECURITY_PREADMISSION_ASSERTION_RELAY_CLIENT => "invite-upload-security-preadmission-assertion-relay-client",
    INVITE_UPLOAD_SECURITY_PREADMISSION_INVITE_RELAY_CLIENT => "invite-upload-security-preadmission-invite-relay-client",
    SECURITY_NATIVE_HANDOFF_LIVE_AUTHORITY => "security-native-handoff-live-authority",
    SECURITY_HOME_AUTHORIZED_GRANTS_LOAD => "security-home-authorized-grants-load",
    SECURITY_FIXTURE_INVITE_RELAY_PREPARATION => "security-fixture-invite-relay-preparation",
    SECURITY_FIXTURE_KEYING_GROUP_RELOAD => "security-fixture-keying-group-reload",
    SECURITY_FIXTURE_KEYING_INITIAL_EPOCH => "security-fixture-keying-initial-epoch",
    SECURITY_FIXTURE_FRONTIER_METADATA => "security-fixture-frontier-metadata",
    SECURITY_FIXTURE_FRONTIER_METADATA_ENCODE => "security-fixture-frontier-metadata-encode",
    SECURITY_GRANT_AUTHORITY_RECORD_LOAD => "security-grant-authority-record-load",
    SECURITY_RECOVERY_ROOT_BINDING_VERIFY => "security-recovery-root-binding-verify",
    SECURITY_PROVISIONED_PLATFORM_KEY_FIELD => "security-provisioned-platform-key-field",

    SECURITY_MEMBERSHIP_OPENMLS_MEMBER_ADD => "security-membership-openmls-member-add",
    SECURITY_MEMBERSHIP_ADMISSION_TRANSITION => "security-membership-admission-transition",
    SECURITY_MEMBERSHIP_ACTIVATION_TRANSITION => "security-membership-activation-transition",
    SECURITY_CLAIMED_INVITE_NEXT_AUTHORITY => "security-claimed-invite-next-authority",
    SECURITY_RECIPIENT_KEY_PACKAGE_GENERATE => "security-recipient-key-package-generate",
    SECURITY_RECIPIENT_KEY_PACKAGE_CONTENT_IDENTITY => "security-recipient-key-package-content-identity",
    SECURITY_CURRENT_DEVICE_KEY_PACKAGE_SAVE => "security-current-device-key-package-save",
    SECURITY_MEMBER_RETURN_NEXT_AUTHORITY => "security-member-return-next-authority",
    SECURITY_MEMBER_RETURN_KEY_PACKAGE_IDENTITY => "security-member-return-key-package-identity",
    SECURITY_MANUAL_VERIFICATION_PRESENCE_CONFIRM => "security-manual-verification-presence-confirm",

    SECURITY_CLOUD_ASYNC_REQUEST_FENCE => "security-cloud-async-request-fence",
    SECURITY_CLOUD_ASYNC_RESPONSE_FENCE => "security-cloud-async-response-fence",
    SECURITY_CLOUD_SYNC_REQUEST_FENCE => "security-cloud-sync-request-fence",
    SECURITY_CLOUD_ADMISSION_PREFLIGHT_RESPONSE_FENCE => "security-cloud-admission-preflight-response-fence",
    SECURITY_CLOUD_MEMBERSHIP_RESPONSE_FENCE => "security-cloud-membership-response-fence",
    SECURITY_CLOUD_EPOCH_RESERVATION_RESPONSE_FENCE => "security-cloud-epoch-reservation-response-fence",
    SECURITY_CLOUD_ADMISSION_PARTS_RESPONSE_FENCE => "security-cloud-admission-parts-response-fence",

    SECURITY_LINK_ACKNOWLEDGEMENT_BASE64 => "security-link-acknowledgement-base64",
    SECURITY_LINK_ACKNOWLEDGEMENT_JSON => "security-link-acknowledgement-json",
    SECURITY_LINK_CALLBACK_MAC_BASE64 => "security-link-callback-mac-base64",
    SECURITY_CONTROL_PAYLOAD_ENCODE => "security-control-payload-encode",
    SECURITY_CONTROL_PAYLOAD_DECODE => "security-control-payload-decode",
    SECURITY_CONTROL_AUTHORITY_HEADER_ENCODE => "security-control-authority-header-encode",
    SYNC_SOURCE_SECURITY_CONTROL_AUTHORITY_HEADER_ENCODE => "sync-source-security-control-authority-header-encode",
    SECURITY_REPLAY_FALLBACK_KEYING_VALIDATE => "security-replay-fallback-keying-validate",

    SECURITY_BOOTSTRAP_INTERRUPTED_DATABASE_REMOVE => "security-bootstrap-interrupted-database-remove",
    SECURITY_BOOTSTRAP_KEPT_VAULT_HEADER_OPEN => "security-bootstrap-kept-vault-header-open",
    SECURITY_BOOTSTRAP_KEPT_VAULT_HEADER_READ => "security-bootstrap-kept-vault-header-read",
    SECURITY_BOOTSTRAP_TRANSFER_DIRECTORY_CREATE => "security-bootstrap-transfer-directory-create",
    SECURITY_BOOTSTRAP_TRANSFER_BOOTSTRAP_SIDECAR_MOVE => "security-bootstrap-transfer-bootstrap-sidecar-move",
    SECURITY_BOOTSTRAP_TRANSFER_STAGING_INSTALL => "security-bootstrap-transfer-staging-install",
    SECURITY_BOOTSTRAP_SET_ASIDE_DIRECTORY_CREATE => "security-bootstrap-set-aside-directory-create",
    SECURITY_BOOTSTRAP_SET_ASIDE_FILES_MOVE => "security-bootstrap-set-aside-files-move",
    SECURITY_BOOTSTRAP_SET_ASIDE_VAULT_MOVE => "security-bootstrap-set-aside-vault-move",
    SECURITY_BOOTSTRAP_START_OVER_REQUEST_WRITE => "security-bootstrap-start-over-request-write",
    SECURITY_BOOTSTRAP_START_OVER_REQUEST_READ => "security-bootstrap-start-over-request-read",
    SECURITY_BOOTSTRAP_START_OVER_REQUEST_REMOVE => "security-bootstrap-start-over-request-remove",
    SECURITY_BOOTSTRAP_EARLIER_VAULT_FILES_REMOVE => "security-bootstrap-earlier-vault-files-remove",

    SECURITY_SYNC_HOST_WORKER_CANCELLED => "security-sync-host-worker-cancelled",
    SECURITY_SYNC_HOST_WORKER_PANICKED => "security-sync-host-worker-panicked",
    SECURITY_SYNC_HOST_RECOVERY_ROUND => "security-sync-host-recovery-round",
    SECURITY_SYNC_HOST_PRESENTATION_ROUND => "security-sync-host-presentation-round",
    SECURITY_SYNC_HOST_READ_CHANGE_PRESENTATION => "security-sync-host-read-change-presentation",
    SECURITY_SYNC_HOST_PRODUCT_ROUND => "security-sync-host-product-round",
    SECURITY_SYNC_HOST_FILE_UPLOAD_WORKER => "security-sync-host-file-upload-worker",
    SECURITY_SYNC_HOST_JOIN_BUNDLE_WORKER => "security-sync-host-join-bundle-worker",
    SECURITY_SYNC_HOST_FILE_CLEANUP_WORKER => "security-sync-host-file-cleanup-worker",
    SECURITY_SYNC_HOST_MEMBERSHIP_INVARIANT => "security-sync-host-membership-invariant",
    SECURITY_SYNC_HOST_MEMBERSHIP_NUMERIC_RANGE => "security-sync-host-membership-numeric-range",
    SECURITY_SYNC_HOST_CONFIGURED_MISSING_RELAY_CONFIG => "security-sync-host-configured-missing-relay-config",
    SECURITY_SYNC_HOST_CONFIGURED_RELAY_CONFIG => "security-sync-host-configured-relay-config",
    SECURITY_SYNC_HOST_CONFIGURED_RELAY_UNAVAILABLE => "security-sync-host-configured-relay-unavailable",
    SECURITY_SYNC_HOST_CONFIGURED_ACCOUNT_VERIFICATION => "security-sync-host-configured-account-verification",
    SECURITY_SYNC_HOST_CONFIGURED_CLOUD_SESSION => "security-sync-host-configured-cloud-session",
    SECURITY_SYNC_HOST_CONFIGURED_MEMBERSHIP_RECONCILIATION => "security-sync-host-configured-membership-reconciliation",
    SECURITY_SYNC_HOST_CONFIGURED_MLS_ARTIFACT_RECEIVE => "security-sync-host-configured-mls-artifact-receive",
    SECURITY_SYNC_HOST_CONFIGURED_CYCLE => "security-sync-host-configured-cycle",
    SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_KIND => "security-membership-reconciliation-prerequisite-kind",
    SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_CLAIM => "security-membership-reconciliation-prerequisite-claim",
    SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_RECEIPT => "security-membership-reconciliation-prerequisite-receipt",
    SECURITY_MEMBERSHIP_RECONCILIATION_RESPONSE_EVENT => "security-membership-reconciliation-response-event",
    SECURITY_MEMBERSHIP_RECONCILIATION_FROZEN_NATIVE_CUTOFF => "security-membership-reconciliation-frozen-native-cutoff",
    SECURITY_MEMBERSHIP_RECONCILIATION_CATCH_UP => "security-membership-reconciliation-catch-up",
    SECURITY_MEMBERSHIP_RECONCILIATION_CLOSURE_ATTEMPT_LOAD => "security-membership-reconciliation-closure-attempt-load",
    SECURITY_MEMBERSHIP_RECONCILIATION_PROMOTION_AUTHORITY => "security-membership-reconciliation-promotion-authority",
    SECURITY_MEMBERSHIP_RECONCILIATION_CONTROL_RECEIPT => "security-membership-reconciliation-control-receipt",

    SECURITY_FIXTURE_PLATFORM_UNLOCK_RESPONSE => "security-fixture-platform-unlock-response",
}, sites {
    Io(IoFailureSite, facets_store::StoreIoFailure),
    Json(JsonFailureSite, serde_json::error::Category),
    Task(TaskFailureSite, super::TaskFailure),
    Url(UrlFailureSite, super::UrlParseFailure),
    Base64(Base64FailureSite, super::Base64Failure),
    DateParse(DateParseFailureSite, facets_capture_parser::DateParseFailure),
    Http(HttpFailureSite, super::HttpFailure),
    Image(ImageFailureSite, super::ImageFailure),
    EnvelopeShape(EnvelopeShapeFailureSite, facets_crypto::EnvelopeShapeError),
    NativeUnlock(NativeUnlockFailureSite, super::NativeUnlockFailure),
    StoreField(StoreFieldFailureSite, facets_store::StoreValidationField),
    SyncAuthority(SyncAuthorityFailureSite, facets_sync::SyncAuthorityError),
    TlsCodec(TlsCodecFailureSite, facets_crypto::TlsCodecFailure),
    RelayClient(RelayClientFailureSite, super::RelayClientFailure),
    Envelope(EnvelopeFailureSite, super::EnvelopeFailure),
    Sqlite(SqliteFailureSite, facets_store::SqliteFailure),
    YdocRead(YdocReadFailureSite, super::YdocReadFailure),
    VaultValidation(VaultValidationFailureSite, super::VaultValidationFailure),
    SignatureVerification(SignatureVerificationFailureSite, facets_crypto::RecoveryProofArtifactVerificationError),
    RuntimeState(RuntimeStateFailureSite, crate::runtime_foundation::command_status::LocalRuntimeState),
    ProviderCleanup(ProviderCleanupFailureSite, facets_store::ProviderCleanupOutcome),
    Keychain(KeychainFailureSite, super::KeychainStatus),
}, owned {
    OpenMls(facets_crypto::OpenMlsApplicationRejectionCode),
    StoreRange(facets_store::StoreNumericField),
    StoreSerialization(facets_store::StoreSerializationFailure),
    StoreInvariant(facets_store::StoreInvariantFailure),
});

failure_sites!(JsonFailureSite, serde_json::error::Category, {
    serde_json::error::Category::Io => "io",
    serde_json::error::Category::Syntax => "syntax",
    serde_json::error::Category::Data => "data",
    serde_json::error::Category::Eof => "eof",
}, {
    AccountRefreshSerialization => "account-refresh-serialization",
    BridgeEnvelopeRequestDecodeJson => "bridge-envelope-request-decode-json",
    BridgeFrameEnvelopeDecodeJson => "bridge-frame-envelope-decode-json",
    BridgeFrameEnvelopeEncodeJson => "bridge-frame-envelope-encode-json",
    BridgeHostResponseEncodeJson => "bridge-host-response-encode-json",
    BridgeInteractionCancelRequestDecodeJson => "bridge-interaction-cancel-request-decode-json",
    BridgeInteractionStatusRequestDecodeJson => "bridge-interaction-status-request-decode-json",
    BridgeMembershipApproveReturnDecodeJson => "bridge-membership-approve-return-decode-json",
    BridgeMembershipInviteDecodeJson => "bridge-membership-invite-decode-json",
    BridgeMembershipRemoveDecodeJson => "bridge-membership-remove-decode-json",
    BridgeMembershipUpdateRoleDecodeJson => "bridge-membership-update-role-decode-json",
    BridgeSessionCreateRequestDecodeJson => "bridge-session-create-request-decode-json",
    BridgeSpaceDeleteRequestDecodeJson => "bridge-space-delete-request-decode-json",
    ClerkJwksLookupJson => "clerk-jwks-lookup-json",
    ClerkJwksShapeJson => "clerk-jwks-shape-json",
    ClerkJwksSigningJson => "clerk-jwks-signing-json",
    CloudSessionCompletionResponseDecodeJson => "cloud-session-completion-response-decode-json",
    DesktopTauriInvalidArgs => "desktop-tauri-invalid-args",
    DesktopTauriJson => "desktop-tauri-json",
    DiagnosticExportEventEncodeJson => "diagnostic-export-event-encode-json",
    DiagnosticWebMeasurementBatchDecodeJson => "diagnostic-web-measurement-batch-decode-json",
    DispatchBodyRangeEncodeJson => "dispatch-body-range-encode-json",
    DispatchBodyRequestDecodeJson => "dispatch-body-request-decode-json",
    DispatchRequestDecodeJson => "dispatch-request-decode-json",
    DispatchResponseEncodeJson => "dispatch-response-encode-json",
    FeedbackJson => "feedback-json",
    FilesBrokerReadResponseResponse => "files-broker-read-response-response",
    FilesBrokerSpaceSignedPostRequest => "files-broker-space-signed-post-request",
    FilesCleanupEdgeResponseJson => "files-cleanup-edge-response-json",
    FilesCleanupSigningEnvelopeJson => "files-cleanup-signing-envelope-json",
    FilesFolderLinkJson => "files-folder-link-json",
    MemberProfileContentsDecodeJson => "member-profile-contents-decode-json",
    MlsWelcomePayloadJson => "mls-welcome-payload-json",
    NativeDocumentEditorEventEncodeJson => "native-document-editor-event-encode-json",
    NativeDocumentEditorRequestDecodeJson => "native-document-editor-request-decode-json",
    NativeDocumentEditorResponseEncodeJson => "native-document-editor-response-encode-json",
    AndroidRecoveryPhraseScreenJson => "android-recovery-phrase-screen-json",
    NativeRecoveryPhraseScreenJson => "native-recovery-phrase-screen-json",
    NativeUnlockResponse => "native-unlock-response",
    NotificationStoreIntentSerialization => "notification-store-intent-serialization",
    SecurityJson => "security-json",
    SpacesBindingRemoveJson => "spaces-binding-remove-json",
    SpacesBindingStructureJson => "spaces-binding-structure-json",
    SpacesInitialHeaderJson => "spaces-initial-header-json",
    SpacesNoticeEncodeJson => "spaces-notice-encode-json",
    SpacesProjectReplayJson => "spaces-project-replay-json",
    SpacesProjectStructureJson => "spaces-project-structure-json",
    SpacesRemovalManifestJson => "spaces-removal-manifest-json",
    SpacesRetainedSchemaJson => "spaces-retained-schema-json",
    StoreClerkKeyHistoryEntryJsonDecode => "store-clerk-key-history-entry-json-decode",
    StoreClerkKeyHistorySnapshotJsonDecode => "store-clerk-key-history-snapshot-json-decode",
    StoreClerkKeyHistorySnapshotKeyEncode => "store-clerk-key-history-snapshot-key-encode",
    StoreEnvelopeAdvanceWriterClocksReadInvalidJson => "store-envelope-advance-writer-clocks-read-invalid-json",
    StoreEnvelopeBoundedYdocReadDeleteSetClientIdReadInvalidJson => "store-envelope-bounded-ydoc-read-delete-set-client-id-read-invalid-json",
    StoreEnvelopeBoundedYdocReadInvalidJson => "store-envelope-bounded-ydoc-read-invalid-json",
    StoreEnvelopeComposedYdocReadInvalidJson => "store-envelope-composed-ydoc-read-invalid-json",
    StoreEnvelopeDocumentFileUseReadInvalidJson => "store-envelope-document-file-use-read-invalid-json",
    StoreEnvelopeDocumentSearchReadInvalidJson => "store-envelope-document-search-read-invalid-json",
    StoreEnvelopeFilesJoinStateJsonDecode => "store-envelope-files-join-state-json-decode",
    StoreEnvelopeInstalledStructureCarrierMalformedClaimedCarrierDecode => "store-envelope-installed-structure-carrier-malformed-claimed-carrier-decode",
    StoreEnvelopeInstalledStructureCarrierMalformedDecode => "store-envelope-installed-structure-carrier-malformed-decode",
    StoreEnvelopeInstalledStructureCarrierMalformedEncode => "store-envelope-installed-structure-carrier-malformed-encode",
    StoreEnvelopeOutboxEnvelopeEncode => "store-envelope-outbox-envelope-encode",
    StoreEnvelopeRetainedProjectionCarrierMalformedClaimedCarrierDecode => "store-envelope-retained-projection-carrier-malformed-claimed-carrier-decode",
    StoreEnvelopeRetainedProjectionCarrierMalformedDecode => "store-envelope-retained-projection-carrier-malformed-decode",
    StoreEnvelopeRetainedProjectionCarrierMalformedEncode => "store-envelope-retained-projection-carrier-malformed-encode",
    StoreEnvelopeSpaceStructureReplayJsonDecode => "store-envelope-space-structure-replay-json-decode",
    StoreEnvelopeStructurePublicationFoldMalformedClaimedCarrierDecode => "store-envelope-structure-publication-fold-malformed-claimed-carrier-decode",
    StoreEnvelopeStructurePublicationFoldMalformedDecode => "store-envelope-structure-publication-fold-malformed-decode",
    StoreEnvelopeStructurePublicationFoldMalformedEncode => "store-envelope-structure-publication-fold-malformed-encode",
    StoreFileMaterializationCleanupEnvelopeDecode => "store-file-materialization-cleanup-envelope-decode",
    StoreFileMaterializationSignedCleanupRequestDecode => "store-file-materialization-signed-cleanup-request-decode",
    StoreInviteCanonicalPayloadEncode => "store-invite-canonical-payload-encode",
    StoreRestoredYdocMergeInvalidJson => "store-restored-ydoc-merge-invalid-json",
    StoreSpaceAuthorityClosureNoticeDecode => "store-space-authority-closure-notice-decode",
    StoreSyncAuthorityFrontierMetadataEncode => "store-sync-authority-frontier-metadata-encode",
    StoreSyncAuthorityOutboxYdocRangeMergeInvalidJson => "store-sync-authority-outbox-ydoc-range-merge-invalid-json",
    StoreSyncAuthorityParticipantRoleHistoryDecode => "store-sync-authority-participant-role-history-decode",
    StoreSyncAuthorityParticipantRoleHistoryEncode => "store-sync-authority-participant-role-history-encode",
    StoreVaultRootWrapMetadataDecode => "store-vault-root-wrap-metadata-decode",
    StoreVaultRootWrapMetadataEncode => "store-vault-root-wrap-metadata-encode",
    StructureSnapshotCodecMalformedClaimedCarrierDecode => "structure-snapshot-codec-malformed-claimed-carrier-decode",
    StructureSnapshotCodecMalformedDecode => "structure-snapshot-codec-malformed-decode",
    StructureSnapshotCodecMalformedEncode => "structure-snapshot-codec-malformed-encode",
    SyncCauseJson => "sync-cause-json",
    TestHostAccountDeleteRequestJson => "test-host-account-delete-request-json",
    TestHostAccountDeleteResponseJson => "test-host-account-delete-response-json",
    TestHostCancelInviteRequestJson => "test-host-cancel-invite-request-json",
    TestHostCancelInviteResponseJson => "test-host-cancel-invite-response-json",
    TestHostFileExportRequestJson => "test-host-file-export-request-json",
    TestHostFileExportResultJson => "test-host-file-export-result-json",
    TestHostFileObservationResultJson => "test-host-file-observation-result-json",
    TestHostMembershipResponseJson => "test-host-membership-response-json",
    TestHostReminderIntentsRequestJson => "test-host-reminder-intents-request-json",
    TestHostReminderResultJson => "test-host-reminder-result-json",
    TestHostSpaceDeleteRequestJson => "test-host-space-delete-request-json",
});

impl JsonFailureSite {
    pub fn class(self, category: serde_json::error::Category) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::Json(self, category)
    }
}

failure_sites!(IoFailureSite, facets_store::StoreIoFailure, {
    facets_store::StoreIoFailure::NotFound => "not-found",
    facets_store::StoreIoFailure::PermissionDenied => "permission-denied",
    facets_store::StoreIoFailure::ConnectionRefused => "connection-refused",
    facets_store::StoreIoFailure::ConnectionReset => "connection-reset",
    facets_store::StoreIoFailure::HostUnreachable => "host-unreachable",
    facets_store::StoreIoFailure::NetworkUnreachable => "network-unreachable",
    facets_store::StoreIoFailure::ConnectionAborted => "connection-aborted",
    facets_store::StoreIoFailure::NotConnected => "not-connected",
    facets_store::StoreIoFailure::AddrInUse => "addr-in-use",
    facets_store::StoreIoFailure::AddrNotAvailable => "addr-not-available",
    facets_store::StoreIoFailure::NetworkDown => "network-down",
    facets_store::StoreIoFailure::BrokenPipe => "broken-pipe",
    facets_store::StoreIoFailure::AlreadyExists => "already-exists",
    facets_store::StoreIoFailure::WouldBlock => "would-block",
    facets_store::StoreIoFailure::NotADirectory => "not-a-directory",
    facets_store::StoreIoFailure::IsADirectory => "is-a-directory",
    facets_store::StoreIoFailure::DirectoryNotEmpty => "directory-not-empty",
    facets_store::StoreIoFailure::ReadOnlyFilesystem => "read-only-filesystem",
    facets_store::StoreIoFailure::StaleNetworkFileHandle => "stale-network-file-handle",
    facets_store::StoreIoFailure::InvalidInput => "invalid-input",
    facets_store::StoreIoFailure::InvalidData => "invalid-data",
    facets_store::StoreIoFailure::TimedOut => "timed-out",
    facets_store::StoreIoFailure::WriteZero => "write-zero",
    facets_store::StoreIoFailure::StorageFull => "storage-full",
    facets_store::StoreIoFailure::NotSeekable => "not-seekable",
    facets_store::StoreIoFailure::QuotaExceeded => "quota-exceeded",
    facets_store::StoreIoFailure::FileTooLarge => "file-too-large",
    facets_store::StoreIoFailure::ResourceBusy => "resource-busy",
    facets_store::StoreIoFailure::ExecutableFileBusy => "executable-file-busy",
    facets_store::StoreIoFailure::Deadlock => "deadlock",
    facets_store::StoreIoFailure::CrossesDevices => "crosses-devices",
    facets_store::StoreIoFailure::TooManyLinks => "too-many-links",
    facets_store::StoreIoFailure::InvalidFilename => "invalid-filename",
    facets_store::StoreIoFailure::ArgumentListTooLong => "argument-list-too-long",
    facets_store::StoreIoFailure::Interrupted => "interrupted",
    facets_store::StoreIoFailure::Unsupported => "unsupported",
    facets_store::StoreIoFailure::UnexpectedEof => "unexpected-eof",
    facets_store::StoreIoFailure::OutOfMemory => "out-of-memory",
    facets_store::StoreIoFailure::Other => "other",
    facets_store::StoreIoFailure::Unknown => "unknown",
}, {
    StoreUnavailableProcessLock => "store-unavailable-process-lock",
    DesktopMarkdownOpen => "desktop-markdown-open",
    DesktopMarkdownRead => "desktop-markdown-read",
    DesktopMarkdownWrite => "desktop-markdown-write",
    DesktopWordWrite => "desktop-word-write",
    DesktopLinkSignedAtRenderIo => "desktop-link-signed-at-render-io",
    DiagnosticExportDestinationWriteIo => "diagnostic-export-destination-write-io",
    DiagnosticExportSourceCloneIo => "diagnostic-export-source-clone-io",
    DiagnosticExportSourceOpenIo => "diagnostic-export-source-open-io",
    DiagnosticExportSourceReadIo => "diagnostic-export-source-read-io",
    DiagnosticExportSourceRewindIo => "diagnostic-export-source-rewind-io",
    BridgePeerCredentialsIo => "bridge-peer-credentials-io",
    BridgePeerExecutableReadLinkIo => "bridge-peer-executable-read-link-io",
    BridgeFramePrefixReadIo => "bridge-frame-prefix-read-io",
    BridgeFrameEnvelopeReadIo => "bridge-frame-envelope-read-io",
    BridgeFrameBodyReadIo => "bridge-frame-body-read-io",
    BridgeFrameEnvelopeLengthWriteIo => "bridge-frame-envelope-length-write-io",
    BridgeFrameBodyLengthWriteIo => "bridge-frame-body-length-write-io",
    BridgeFrameEnvelopeWriteIo => "bridge-frame-envelope-write-io",
    BridgeFrameBodyWriteIo => "bridge-frame-body-write-io",
    BridgeFrameFlushIo => "bridge-frame-flush-io",
    InvitePackageRelayBodyReadIo => "invite-package-relay-body-read-io",
    AvatarImageDecoderCreateIo => "avatar-image-decoder-create-io",
    AvatarImageFormatGuessIo => "avatar-image-format-guess-io",
    AvatarImageOrientationReadIo => "avatar-image-orientation-read-io",
    AvatarImagePixelsDecodeIo => "avatar-image-pixels-decode-io",
    AvatarPickFileMetadataIo => "avatar-pick-file-metadata-io",
    AvatarPickFileReadIo => "avatar-pick-file-read-io",
    AvatarPreviewJpegEncodeIo => "avatar-preview-jpeg-encode-io",
    CloudSessionMembershipResponseBodyRead => "cloud-session-membership-response-body-read",
    ClerkJwksBodyReadIo => "clerk-jwks-body-read-io",
    FilesIoRootStagingDirectoryCreate => "files-io-root-staging-directory-create",
    FilesIoRootMaterializedDirectoryCreate => "files-io-root-materialized-directory-create",
    FilesIoFilesMaterializationStoreLifecycleRecoverFileMaterializationsJournalStaged1 => "files-io-files-materialization-store-lifecycle-recover-file-materializations-journal-staged-1",
    FilesIoFilesMaterializationStoreLifecycleRecoverFileMaterializationsJournalMaterialized1 => "files-io-files-materialization-store-lifecycle-recover-file-materializations-journal-materialized-1",
    FilesIoFilesMaterializationStoreLifecycleBeginMaterializationAttemptJournalStaged1 => "files-io-files-materialization-store-lifecycle-begin-materialization-attempt-journal-staged-1",
    FilesIoFilesMaterializationStoreLifecycleBeginMaterializationAttemptJournalMaterialized1 => "files-io-files-materialization-store-lifecycle-begin-materialization-attempt-journal-materialized-1",
    FilesIoFilesMaterializationStoreLifecycleRecoverFileMaterializationsRemovePlaintext1 => "files-io-files-materialization-store-lifecycle-recover-file-materializations-remove-plaintext-1",
    FilesIoFilesMaterializationStoreLifecycleRecoverFileMaterializationsRemovePlaintext2 => "files-io-files-materialization-store-lifecycle-recover-file-materializations-remove-plaintext-2",
    FilesIoFilesMaterializationStoreLifecycleDrainRecoveredAccessSessionRemoveAccessArtifact1 => "files-io-files-materialization-store-lifecycle-drain-recovered-access-session-remove-access-artifact-1",
    FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingRemoveMaterializationArtifact1 => "files-io-files-materialization-store-lifecycle-materialize-file-download-streaming-remove-materialization-artifact-1",
    FilesIoFilesMaterializationStoreLifecycleCleanupFailedDownloadMaterializationRemoveMaterializationArtifact1 => "files-io-files-materialization-store-lifecycle-cleanup-failed-download-materialization-remove-materialization-artifact-1",
    FilesIoFilesPlaintextCleanupRecoveryCleanupFilePlaintextForScopeAndGrantJournalStaged1 => "files-io-files-plaintext-cleanup-recovery-cleanup-file-plaintext-for-scope-and-grant-journal-staged-1",
    FilesIoFilesPlaintextCleanupRecoveryCleanupFilePlaintextForScopeAndGrantJournalMaterialized1 => "files-io-files-plaintext-cleanup-recovery-cleanup-file-plaintext-for-scope-and-grant-journal-materialized-1",
    FilesIoFilesPlaintextCleanupRecoveryCleanupFilePlaintextForScopeAndGrantRemovePlaintext1 => "files-io-files-plaintext-cleanup-recovery-cleanup-file-plaintext-for-scope-and-grant-remove-plaintext-1",
    FilesIoFilesPlaintextCleanupRecoveryCleanupFilePlaintextForScopeAndGrantRemoveAccessArtifact1 => "files-io-files-plaintext-cleanup-recovery-cleanup-file-plaintext-for-scope-and-grant-remove-access-artifact-1",
    FilesIoFilesPreviewAccessGrantsDeleteFileAccessSessionsForFileRemoveAccessArtifact1 => "files-io-files-preview-access-grants-delete-file-access-sessions-for-file-remove-access-artifact-1",
    FilesIoRevisionDeleteCompleteFileLocalCleanupJournalStaged1 => "files-io-revision-delete-complete-file-local-cleanup-journal-staged-1",
    FilesIoRevisionDeleteCompleteFileLocalCleanupJournalMaterialized1 => "files-io-revision-delete-complete-file-local-cleanup-journal-materialized-1",
    FilesIoDocumentFileEmbedsDecryptLocalRenditionToWriterFailure1 => "files-io-document-file-embeds-decrypt-local-rendition-to-writer-failure-1",
    FilesIoFilesMaterializationStoreLifecycleFilesRuntimeMaterializeFileDownloadFailure1 => "files-io-files-materialization-store-lifecycle-files-runtime-materialize-file-download-failure-1",
    FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure1 => "files-io-files-materialization-store-lifecycle-materialize-file-download-streaming-failure-1",
    FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure2 => "files-io-files-materialization-store-lifecycle-materialize-file-download-streaming-failure-2",
    FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure3 => "files-io-files-materialization-store-lifecycle-materialize-file-download-streaming-failure-3",
    FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure4 => "files-io-files-materialization-store-lifecycle-materialize-file-download-streaming-failure-4",
    FilesIoFilesMaterializationStoreLifecycleMaterializeFileDownloadStreamingFailure5 => "files-io-files-materialization-store-lifecycle-materialize-file-download-streaming-failure-5",
    FilesIoFilesMaterializationStoreLifecycleRemoveStagedResidueFailure1 => "files-io-files-materialization-store-lifecycle-remove-staged-residue-failure-1",
    FilesIoFilesPlaintextIngestPipelineDecryptLocalFileFramesToWriterFailure1 => "files-io-files-plaintext-ingest-pipeline-decrypt-local-file-frames-to-writer-failure-1",
    FilesIoFilesPlaintextIngestPipelineFromPathFailure1 => "files-io-files-plaintext-ingest-pipeline-from-path-failure-1",
    FilesIoFilesPlaintextIngestPipelineFromPathFailure2 => "files-io-files-plaintext-ingest-pipeline-from-path-failure-2",
    FilesIoFilesPlaintextIngestPipelinePlanRenditionsFailure1 => "files-io-files-plaintext-ingest-pipeline-plan-renditions-failure-1",
    FilesIoFilesPlaintextIngestPipelineRewindPickedFileFailure1 => "files-io-files-plaintext-ingest-pipeline-rewind-picked-file-failure-1",
    FilesIoFilesPlaintextIngestPipelineReadNextPlaintextFrameFailure1 => "files-io-files-plaintext-ingest-pipeline-read-next-plaintext-frame-failure-1",
    FilesIoFilesPreviewAccessGrantsExportMaterializedFileToDirectoryDirectFailure1 => "files-io-files-preview-access-grants-export-materialized-file-to-directory-direct-failure-1",
    FilesIoFilesPreviewAccessGrantsExportMaterializedFileToDirectoryDirectFailure2 => "files-io-files-preview-access-grants-export-materialized-file-to-directory-direct-failure-2",
    FilesIoFilesPreviewAccessGrantsEnsureExportPathWithinRootDirectFailure1 => "files-io-files-preview-access-grants-ensure-export-path-within-root-direct-failure-1",
    FilesIoFilesPreviewAccessGrantsEnsureExportPathWithinRootDirectFailure2 => "files-io-files-preview-access-grants-ensure-export-path-within-root-direct-failure-2",
    FilesIoFilesPreviewMaterializationPolicyClassifyPreviewClassFailure1 => "files-io-files-preview-materialization-policy-classify-preview-class-failure-1",
    FilesIoFilesRuntimeStateEnsureRootDirectoriesFailure1 => "files-io-files-runtime-state-ensure-root-directories-failure-1",
    FilesIoFilesRuntimeStateRemoveDirectoryIfPresentFailure1 => "files-io-files-runtime-state-remove-directory-if-present-failure-1",
    FilesIoObjectBrokerTransportReadResponseDirectFailure1 => "files-io-object-broker-transport-read-response-direct-failure-1",
    FilesIoObjectBrokerTransportReadRelayErrorReplyDirectFailure1 => "files-io-object-broker-transport-read-relay-error-reply-direct-failure-1",
    FilesIoRemoteMaterializationStreamRemoteOriginalToWriterFailure1 => "files-io-remote-materialization-stream-remote-original-to-writer-failure-1",
    FilesIoRevisionDeleteCompleteFileLocalCleanupFailure1 => "files-io-revision-delete-complete-file-local-cleanup-failure-1",
    TestHostControlPeerAddressIo => "test-host-control-peer-address-io",
    FilesEdgeObjectEdgeSourceSeek => "files-edge-object-edge-source-seek",
    FilesEdgeObjectEdgeSourceRead => "files-edge-object-edge-source-read",
    FilesEdgeObjectEdgeResponseRead => "files-edge-object-edge-response-read",
    FilesEdgeObjectEdgeDestinationWrite => "files-edge-object-edge-destination-write",
    FilesEdgeObjectEdgeResponseTrailingRead => "files-edge-object-edge-response-trailing-read",
    FilesCleanupEdgeResponseRead => "files-cleanup-edge-response-read",
    FilesExternalOpenMacosSpawn => "files-external-open-macos-spawn",
    FilesExternalOpenUnixDesktopSpawn => "files-external-open-unix-desktop-spawn",
    FilesQuarantineApplyMarker => "files-quarantine-apply-marker",
    FilesQuarantineApplyZoneIdentifier => "files-quarantine-apply-zone-identifier",
    FilesQuarantineReadMarker => "files-quarantine-read-marker",
    FilesQuarantineReadZoneIdentifier => "files-quarantine-read-zone-identifier",
    FilesRenditionImageReaderCreateIo => "files-rendition-image-reader-create-io",
    FilesRenditionImageOrientationReadIo => "files-rendition-image-orientation-read-io",
    FilesRenditionImagePixelsDecodeIo => "files-rendition-image-pixels-decode-io",
    FilesRenditionJpegHeaderReadIo => "files-rendition-jpeg-header-read-io",
    FilesRenditionJpegScaleSelectIo => "files-rendition-jpeg-scale-select-io",
    FilesRenditionJpegPixelsDecodeIo => "files-rendition-jpeg-pixels-decode-io",
    FilesRenditionPdfSourceReadIo => "files-rendition-pdf-source-read-io",
    FilesRenditionPdfThreadSpawnIo => "files-rendition-pdf-thread-spawn-io",
    FilesRenditionJpegOutputEncodeIo => "files-rendition-jpeg-output-encode-io",
    IpcDeviceRemovalRuntimeBuild => "ipc-device-removal-runtime-build",
    DesktopTauriIo => "desktop-tauri-io",
    DesktopTauriIconIo => "desktop-tauri-icon-io",
    DesktopTauriCurrentDirIo => "desktop-tauri-current-dir-io",
    BridgeServerParentCreate => "bridge-server-parent-create",
    BridgeServerStaleSocketRemove => "bridge-server-stale-socket-remove",
    BridgeServerSocketBind => "bridge-server-socket-bind",
    BridgeServerSocketPermissions => "bridge-server-socket-permissions",
    BridgeServerAccept => "bridge-server-accept",
    BootstrapDpapiFileRead => "bootstrap-dpapi-file-read",
    BootstrapDpapiFileDirectoryCreate => "bootstrap-dpapi-file-directory-create",
    BootstrapDpapiFileStage => "bootstrap-dpapi-file-stage",
    BootstrapDpapiFilePublish => "bootstrap-dpapi-file-publish",
    BootstrapDpapiFileStageRemove => "bootstrap-dpapi-file-stage-remove",
    BootstrapDpapiFileDelete => "bootstrap-dpapi-file-delete",
    ScenarioDeviceKeychainSync => "scenario-device-keychain-sync",
    BindingsGeneratedRead => "bindings-generated-read",
    BindingsGeneratedWrite => "bindings-generated-write",
    BindingsRustSourceRead => "bindings-rust-source-read",
    BindingsSourceCandidateCanonicalize => "bindings-source-candidate-canonicalize",
    BindingsModuleSourceCanonicalize => "bindings-module-source-canonicalize",
    BindingsModuleRootCanonicalize => "bindings-module-root-canonicalize",
    BindingsSourceDirRead => "bindings-source-dir-read",
    BindingsSourceEntryRead => "bindings-source-entry-read",
    BindingsExportThreadSpawn => "bindings-export-thread-spawn",
    BootstrapMainStoreParentCreate => "bootstrap-main-store-parent-create",
    BootstrapVaultParentCreate => "bootstrap-vault-parent-create",
    DesktopSearchThreadSpawn => "desktop-search-thread-spawn",
    ScenarioDeviceKeychainRead => "scenario-device-keychain-read",
    ScenarioDeviceKeychainDir => "scenario-device-keychain-dir",
    ScenarioDeviceKeychainWrite => "scenario-device-keychain-write",
    ScenarioDeviceKeychainAdd => "scenario-device-keychain-add",
    ScenarioDeviceKeychainDelete => "scenario-device-keychain-delete",
    NotificationExecutableLookup => "notification-executable-lookup",
    NotificationTimestampFormatIo => "notification-timestamp-format-io",
    StoreFilesystemAcquireStoreLock => "store-filesystem-acquire-store-lock",
    StoreFilesystemCanonicalizeStore => "store-filesystem-canonicalize-store",
    StoreFilesystemCanonicalizeStoreParent => "store-filesystem-canonicalize-store-parent",
    StoreFilesystemCreateMainStore => "store-filesystem-create-main-store",
    StoreFilesystemCreateStoreParent => "store-filesystem-create-store-parent",
    StoreFilesystemCreateVaultBootstrapStore => "store-filesystem-create-vault-bootstrap-store",
    StoreFilesystemOpenStoreLock => "store-filesystem-open-store-lock",
    StoreFilesystemRemoveDatabaseFile => "store-filesystem-remove-database-file",
    SecurityVaultRecoveryIo => "security-vault-recovery-io",
    BackupCloudStagingDirectoryCreate => "backup-cloud-staging-directory-create",
    BackupCloudStagingFileCreate => "backup-cloud-staging-file-create",
    BackupCloudStagingSync => "backup-cloud-staging-sync",
    BackupCloudStagingRewind => "backup-cloud-staging-rewind",
    BackupCloudDigestRewind => "backup-cloud-digest-rewind",
    BackupCloudStagingMetadata => "backup-cloud-staging-metadata",
    BackupCloudStagingClone => "backup-cloud-staging-clone",
    BackupCloudStagingRead => "backup-cloud-staging-read",
    BackupCloudDownloadSync => "backup-cloud-download-sync",
    BackupCloudDownloadMetadata => "backup-cloud-download-metadata",
    BackupCloudValidateOpen => "backup-cloud-validate-open",
    BackupRestoreStagingRootCreate => "backup-restore-staging-root-create",
    BackupRestoreStagingDirectoryCreate => "backup-restore-staging-directory-create",
    BackupRestoreStagingFileCreate => "backup-restore-staging-file-create",
    BackupRestoreStagingSync => "backup-restore-staging-sync",
    BackupRestoreArtifactOpen => "backup-restore-artifact-open",
    BackupRestoreArtifactRewind => "backup-restore-artifact-rewind",
    BackupLocalFileCreate => "backup-local-file-create",
    BackupLocalFileSync => "backup-local-file-sync",
    BackupLocalFileRewind => "backup-local-file-rewind",
    BackupLocalFilePublish => "backup-local-file-publish",
    BackupLocalDirectorySync => "backup-local-directory-sync",
    BackupLocalStagingCleanup => "backup-local-staging-cleanup",
    BackupArtifactRead => "backup-artifact-read-failed",
    BackupArtifactWrite => "backup-artifact-write-failed",
    BackupStagingCleanupFile => "backup-staging-cleanup-file",
    BackupStagingCleanupDirectory => "backup-staging-cleanup-directory",
});

impl IoFailureSite {
    pub fn class(
        self,
        failure: impl Into<facets_store::StoreIoFailure>,
    ) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::Io(self, failure.into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskFailure {
    Panicked,
    Cancelled,
    Failed,
    JoinUnavailable,
}

failure_sites!(TaskFailureSite, TaskFailure, {
    TaskFailure::Panicked => "panicked",
    TaskFailure::Cancelled => "cancelled",
    TaskFailure::Failed => "failed",
    TaskFailure::JoinUnavailable => "join-unavailable",
}, {
    AvatarEditTask => "avatar-edit-task",
    BackupLocalRestoreTask => "backup-local-restore-task",
    BackupLocalSaveTask => "backup-local-save-task",
    DesktopFileExportTask => "desktop-file-export-task",
    DesktopFileMaterializeTask => "desktop-file-materialize-task",
    DesktopFileOpenExternalTask => "desktop-file-open-external-task",
    DesktopFileProjectUploadTask => "desktop-file-project-upload-task",
    DesktopFileSpaceUploadTask => "desktop-file-space-upload-task",
    FileShareLinkCreateTask => "file-share-link-create-task",
    FileShareLinkListTask => "file-share-link-list-task",
    DesktopHostRefreshTask => "desktop-host-refresh-task",
    DesktopTauriTask => "desktop-tauri-task",
    NativeCommandTask => "native-command-task",
    NativeDeviceLinkTask => "native-device-link-task",
    AndroidPlatformTask => "android-platform-task",
    AndroidRuntimeRefreshTask => "android-runtime-refresh-task",
    AndroidSyncServiceTask => "android-sync-service-task",
    NativePlatformTask => "native-platform-task",
    NativeRuntimeRefreshTask => "native-runtime-refresh-task",
    NativeSyncServiceTask => "native-sync-service-task",
    VaultCryptoTask => "vault-crypto-task",
    NativeUnlockChallengeTask => "native-unlock-challenge-task",
    NativeUnlockCreationTask => "native-unlock-creation-task",
    NativeUnlockUnwrapTask => "native-unlock-unwrap-task",
    SyncActivityTask => "sync-activity-task",
});

impl TaskFailureSite {
    pub fn class(self, failure: TaskFailure) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::Task(self, failure)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UrlParseFailure {
    EmptyHost,
    IdnaError,
    InvalidPort,
    InvalidIpv4Address,
    InvalidIpv6Address,
    InvalidDomainCharacter,
    RelativeUrlWithoutBase,
    RelativeUrlWithCannotBeABaseBase,
    SetHostOnCannotBeABaseUrl,
    Overflow,
    Unrecognized,
}

impl From<url::ParseError> for UrlParseFailure {
    fn from(error: url::ParseError) -> Self {
        match error {
            url::ParseError::EmptyHost => Self::EmptyHost,
            url::ParseError::IdnaError => Self::IdnaError,
            url::ParseError::InvalidPort => Self::InvalidPort,
            url::ParseError::InvalidIpv4Address => Self::InvalidIpv4Address,
            url::ParseError::InvalidIpv6Address => Self::InvalidIpv6Address,
            url::ParseError::InvalidDomainCharacter => Self::InvalidDomainCharacter,
            url::ParseError::RelativeUrlWithoutBase => Self::RelativeUrlWithoutBase,
            url::ParseError::RelativeUrlWithCannotBeABaseBase => {
                Self::RelativeUrlWithCannotBeABaseBase
            }
            url::ParseError::SetHostOnCannotBeABaseUrl => Self::SetHostOnCannotBeABaseUrl,
            url::ParseError::Overflow => Self::Overflow,
            _ => Self::Unrecognized,
        }
    }
}

failure_sites!(UrlFailureSite, UrlParseFailure, {
    UrlParseFailure::EmptyHost => "empty-host",
    UrlParseFailure::IdnaError => "idna-error",
    UrlParseFailure::InvalidPort => "invalid-port",
    UrlParseFailure::InvalidIpv4Address => "invalid-ipv4-address",
    UrlParseFailure::InvalidIpv6Address => "invalid-ipv6-address",
    UrlParseFailure::InvalidDomainCharacter => "invalid-domain-character",
    UrlParseFailure::RelativeUrlWithoutBase => "relative-url-without-base",
    UrlParseFailure::RelativeUrlWithCannotBeABaseBase => "relative-url-with-cannot-be-abase-base",
    UrlParseFailure::SetHostOnCannotBeABaseUrl => "set-host-on-cannot-be-abase-url",
    UrlParseFailure::Overflow => "overflow",
    UrlParseFailure::Unrecognized => "unrecognized",
}, {
    ClerkJwksUrlParse => "clerk-jwks-url-parse",
    CloudSessionMembershipBaseUrlParse => "cloud-session-membership-base-url-parse",
    DesktopBillingBaseUrl => "desktop-billing-base-url",
    DesktopLinkApiUrl => "desktop-link-api-url",
    FeedbackUrl => "feedback-url",
    InvitePackageRelayUrlParse => "invite-package-relay-url-parse",
    RelayHttpBaseUrl => "relay-http-base-url",
    RelayHttpMlsAsyncUrl => "relay-http-mls-async-url",
    RelayHttpMlsUrl => "relay-http-mls-url",
    RelayWsUrl => "relay-ws-url",
});

impl UrlFailureSite {
    pub fn class(self, error: url::ParseError) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::Url(self, error.into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base64Failure {
    InvalidByte,
    InvalidLength,
    InvalidLastSymbol,
    InvalidPadding,
}

impl From<&base64::DecodeError> for Base64Failure {
    fn from(error: &base64::DecodeError) -> Self {
        match error {
            base64::DecodeError::InvalidByte(..) => Self::InvalidByte,
            base64::DecodeError::InvalidLength(..) => Self::InvalidLength,
            base64::DecodeError::InvalidLastSymbol(..) => Self::InvalidLastSymbol,
            base64::DecodeError::InvalidPadding => Self::InvalidPadding,
        }
    }
}

failure_sites!(Base64FailureSite, Base64Failure, {
    Base64Failure::InvalidByte => "invalid-byte",
    Base64Failure::InvalidLength => "invalid-length",
    Base64Failure::InvalidLastSymbol => "invalid-last-symbol",
    Base64Failure::InvalidPadding => "invalid-padding",
}, {
    AccountRecoveryWrapBindingBase64 => "account-recovery-wrap-binding-base64",
    AccountRecoveryWrapRootBase64 => "account-recovery-wrap-root-base64",
    AccountRecoveryWrapPublishedAssertionBase64 => "account-recovery-wrap-published-assertion-base64",
    IpcDocumentUpdateBase64 => "ipc-document-update-base64",
    IpcPastedFileBase64 => "ipc-pasted-file-base64",
    MemberProfileAssertionBase64 => "member-profile-assertion-base64",
    MemberProfilePictureBase64 => "member-profile-picture-base64",
    MemberProfileSealedTextBase64 => "member-profile-sealed-text-base64",
    RecoveryBindingPublicKeyBase64 => "recovery-binding-public-key-base64",
    SecurityBase64Decode => "security-base64-decode",
});

impl Base64FailureSite {
    pub fn class(self, failure: impl Into<Base64Failure>) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::Base64(self, failure.into())
    }
}

failure_sites!(DateParseFailureSite, facets_capture_parser::DateParseFailure, {
    facets_capture_parser::DateParseFailure::OutOfRange => "out-of-range",
    facets_capture_parser::DateParseFailure::Impossible => "impossible",
    facets_capture_parser::DateParseFailure::NotEnough => "not-enough",
    facets_capture_parser::DateParseFailure::Invalid => "invalid",
    facets_capture_parser::DateParseFailure::TooShort => "too-short",
    facets_capture_parser::DateParseFailure::TooLong => "too-long",
    facets_capture_parser::DateParseFailure::BadFormat => "bad-format",
    facets_capture_parser::DateParseFailure::Other => "other",
}, {
    CaptureScheduleDateParse => "capture-schedule-date-parse",
    CaptureSchedulePreviewReminderLocal => "capture-schedule-preview-reminder-local",
    CaptureSchedulePreviewTaskDate => "capture-schedule-preview-task-date",
    CaptureScheduleRfc3339Probe => "capture-schedule-rfc3339-probe",
});

impl DateParseFailureSite {
    pub fn class(
        self,
        failure: facets_capture_parser::DateParseFailure,
    ) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::DateParse(self, failure)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpFailure {
    Timeout,
    Connect,
    Request,
    Body,
    Decode,
    Status,
    Other,
}

impl From<&reqwest::Error> for HttpFailure {
    fn from(error: &reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else if error.is_connect() {
            Self::Connect
        } else if error.is_request() {
            Self::Request
        } else if error.is_body() {
            Self::Body
        } else if error.is_decode() {
            Self::Decode
        } else if error.is_status() {
            Self::Status
        } else {
            Self::Other
        }
    }
}

failure_sites!(HttpFailureSite, HttpFailure, {
    HttpFailure::Timeout => "timeout",
    HttpFailure::Connect => "connect",
    HttpFailure::Request => "request",
    HttpFailure::Body => "body",
    HttpFailure::Decode => "decode",
    HttpFailure::Status => "status",
    HttpFailure::Other => "other",
}, {
    FilesBrokerGetJsonRequestSend => "files-broker-get-json-request-send",
    FilesBrokerNewObjectBrokerClientClientBuild => "files-broker-new-object-broker-client-client-build",
    FilesBrokerPostJsonRequestSend => "files-broker-post-json-request-send",
    FilesBrokerPostWithoutResponseRequestSend => "files-broker-post-without-response-request-send",
    FilesBrokerSpaceSignedPostRequestSend => "files-broker-space-signed-post-request-send",
    FilesCleanupEdgeRequestSend => "files-cleanup-edge-request-send",
    FilesEdgeDownloadSend => "files-edge-download-send",
    FilesEdgeUploadSend => "files-edge-upload-send",
});

impl HttpFailureSite {
    pub fn class(self, failure: HttpFailure) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::Http(self, failure)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ImageFailure {
    Decoding,
    Encoding,
    ParameterDimensionMismatch,
    ParameterFailedAlready,
    ParameterRgbCicpRequired,
    ParameterGeneric,
    ParameterNoMoreData,
    ParameterCicpMismatch,
    ParameterNonExhaustiveUnknown,
    LimitDimensionError,
    LimitInsufficientMemory,
    LimitUnsupported,
    LimitNonExhaustiveUnknown,
    UnsupportedColor,
    UnsupportedColorLayout,
    UnsupportedColorspaceCicp,
    UnsupportedFormat,
    UnsupportedGenericFeature,
    UnsupportedNonExhaustiveUnknown,
}

failure_sites!(ImageFailureSite, ImageFailure, {
    ImageFailure::Decoding => "decoding",
    ImageFailure::Encoding => "encoding",
    ImageFailure::ParameterDimensionMismatch => "parameter-dimension-mismatch",
    ImageFailure::ParameterFailedAlready => "parameter-failed-already",
    ImageFailure::ParameterRgbCicpRequired => "parameter-rgb-cicp-required",
    ImageFailure::ParameterGeneric => "parameter-generic",
    ImageFailure::ParameterNoMoreData => "parameter-no-more-data",
    ImageFailure::ParameterCicpMismatch => "parameter-cicp-mismatch",
    ImageFailure::ParameterNonExhaustiveUnknown => "parameter-non-exhaustive-unknown",
    ImageFailure::LimitDimensionError => "limit-dimension-error",
    ImageFailure::LimitInsufficientMemory => "limit-insufficient-memory",
    ImageFailure::LimitUnsupported => "limit-unsupported",
    ImageFailure::LimitNonExhaustiveUnknown => "limit-non-exhaustive-unknown",
    ImageFailure::UnsupportedColor => "unsupported-color",
    ImageFailure::UnsupportedColorLayout => "unsupported-color-layout",
    ImageFailure::UnsupportedColorspaceCicp => "unsupported-colorspace-cicp",
    ImageFailure::UnsupportedFormat => "unsupported-format",
    ImageFailure::UnsupportedGenericFeature => "unsupported-generic-feature",
    ImageFailure::UnsupportedNonExhaustiveUnknown => "unsupported-non-exhaustive-unknown",
}, {
    AvatarImageDecoderCreate => "avatar-image-decoder-create",
    AvatarImageOrientationRead => "avatar-image-orientation-read",
    AvatarImagePixelsDecode => "avatar-image-pixels-decode",
    AvatarPreviewJpegEncode => "avatar-preview-jpeg-encode",
    FilesRenditionImageOrientationRead => "files-rendition-image-orientation-read",
    FilesRenditionImagePixelsDecode => "files-rendition-image-pixels-decode",
    FilesRenditionImageReaderCreate => "files-rendition-image-reader-create",
    FilesRenditionJpegOutputEncode => "files-rendition-jpeg-output-encode",
});

impl ImageFailureSite {
    pub fn class(
        self,
        io: IoFailureSite,
        error: &image::ImageError,
    ) -> RuntimeDiagnosticErrorClass {
        use image::error::{LimitErrorKind, ParameterErrorKind, UnsupportedErrorKind};
        let failure = match error {
            image::ImageError::IoError(error) => return io.class(error.kind()),
            image::ImageError::Decoding(_) => ImageFailure::Decoding,
            image::ImageError::Encoding(_) => ImageFailure::Encoding,
            image::ImageError::Parameter(error) => match error.kind() {
                ParameterErrorKind::DimensionMismatch => ImageFailure::ParameterDimensionMismatch,
                ParameterErrorKind::FailedAlready => ImageFailure::ParameterFailedAlready,
                ParameterErrorKind::RgbCicpRequired(_) => ImageFailure::ParameterRgbCicpRequired,
                ParameterErrorKind::Generic(_) => ImageFailure::ParameterGeneric,
                ParameterErrorKind::NoMoreData => ImageFailure::ParameterNoMoreData,
                ParameterErrorKind::CicpMismatch { .. } => ImageFailure::ParameterCicpMismatch,
                _ => ImageFailure::ParameterNonExhaustiveUnknown,
            },
            image::ImageError::Limits(error) => match error.kind() {
                LimitErrorKind::DimensionError => ImageFailure::LimitDimensionError,
                LimitErrorKind::InsufficientMemory => ImageFailure::LimitInsufficientMemory,
                LimitErrorKind::Unsupported { .. } => ImageFailure::LimitUnsupported,
                _ => ImageFailure::LimitNonExhaustiveUnknown,
            },
            image::ImageError::Unsupported(error) => match error.kind() {
                UnsupportedErrorKind::Color(_) => ImageFailure::UnsupportedColor,
                UnsupportedErrorKind::ColorLayout(_) => ImageFailure::UnsupportedColorLayout,
                UnsupportedErrorKind::ColorspaceCicp(_) => ImageFailure::UnsupportedColorspaceCicp,
                UnsupportedErrorKind::Format(_) => ImageFailure::UnsupportedFormat,
                UnsupportedErrorKind::GenericFeature(_) => ImageFailure::UnsupportedGenericFeature,
                _ => ImageFailure::UnsupportedNonExhaustiveUnknown,
            },
        };
        RuntimeDiagnosticErrorClass::Image(self, failure)
    }
}

failure_sites!(EnvelopeShapeFailureSite, facets_crypto::EnvelopeShapeError, {
    facets_crypto::EnvelopeShapeError::EmptyScopeId => "empty-scope-id",
    facets_crypto::EnvelopeShapeError::EmptyStreamId => "empty-stream-id",
    facets_crypto::EnvelopeShapeError::EmptyFileId => "empty-file-id",
    facets_crypto::EnvelopeShapeError::EmptyRevisionId => "empty-revision-id",
    facets_crypto::EnvelopeShapeError::ScopeIdTooLong => "scope-id-too-long",
    facets_crypto::EnvelopeShapeError::StreamIdTooLong => "stream-id-too-long",
    facets_crypto::EnvelopeShapeError::InvalidScopeId => "invalid-scope-id",
    facets_crypto::EnvelopeShapeError::InvalidStreamId => "invalid-stream-id",
    facets_crypto::EnvelopeShapeError::InvalidEpoch => "invalid-epoch",
    facets_crypto::EnvelopeShapeError::InvalidSequence => "invalid-sequence",
    facets_crypto::EnvelopeShapeError::EmptyProtectedBody => "empty-protected-body",
    facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong => "protected-body-too-long",
    facets_crypto::EnvelopeShapeError::EmptyPublicData => "empty-public-data",
    facets_crypto::EnvelopeShapeError::PublicDataTooLong => "public-data-too-long",
}, {
    StoreOutboxReceiptShape => "store-outbox-receipt-shape",
    StoreEnvelopeNewSyncOutboxShape => "store-envelope-new-sync-outbox-shape",
    StoreEnvelopeNewDocumentOutboxShape => "store-envelope-new-document-outbox-shape",
    StoreEnvelopeReplayedPublicationShape => "store-envelope-replayed-publication-shape",
    StoreEnvelopeClaimedNativeShape => "store-envelope-claimed-native-shape",
    StoreEnvelopeClaimedDocumentShape => "store-envelope-claimed-document-shape",
    RelayEnvelopeShape => "relay-envelope-shape",
    RelayEnvelopeLocator => "relay-envelope-locator",
    RelayPushLocator => "relay-push-locator",
    RelayHttpLocator => "relay-http-locator",
    RelayWsSubscribeLocator => "relay-ws-subscribe-locator",
    RelayWsSubscribeAsyncLocator => "relay-ws-subscribe-async-locator",
    RelayWsUnsubscribeLocator => "relay-ws-unsubscribe-locator",
    RelayWsUnsubscribeAsyncLocator => "relay-ws-unsubscribe-async-locator",
    RelayWsPublishLocator => "relay-ws-publish-locator",
    InvitesEnvelopeCryptoInvalidEnvelopeShape => "invites-envelope-crypto-invalid-envelope-shape",
    DocumentHeldContentIdentityShape => "document-held-content-identity-shape",
    SpacesClosureMlsShape => "spaces-closure-mls-shape",
    SpacesClosureScopeShape => "spaces-closure-scope-shape",
    SpacesRemoveMemberMlsShape => "spaces-remove-member-mls-shape",
    SpacesSelfUpdateMlsShape => "spaces-self-update-mls-shape",
    SpacesRetireDeviceMlsShape => "spaces-retire-device-mls-shape",
    SpacesInitialMessageShape => "spaces-initial-message-shape",
    SpacesInitialHeadDigestShape => "spaces-initial-head-digest-shape",
    SpacesInitialEpochShape => "spaces-initial-epoch-shape",
    MlsWelcomeJoinInvalidEnvelopeShape => "mls-welcome-join-invalid-envelope-shape",
    MlsWelcomeGroupReloadInvalidEnvelopeShape => "mls-welcome-group-reload-invalid-envelope-shape",
    MlsWelcomeStreamExportInvalidEnvelopeShape => "mls-welcome-stream-export-invalid-envelope-shape",
    MlsWelcomeExporterMaterialInvalidEnvelopeShape => "mls-welcome-exporter-material-invalid-envelope-shape",
    MlsReceivedCommitMergeInvalidEnvelopeShape => "mls-received-commit-merge-invalid-envelope-shape",
    MlsReceivedCommitPreviewInvalidEnvelopeShape => "mls-received-commit-preview-invalid-envelope-shape",
    MlsReceivedCommitValidateInvalidEnvelopeShape => "mls-received-commit-validate-invalid-envelope-shape",
    MlsInstalledCommitPreviewInvalidEnvelopeShape => "mls-installed-commit-preview-invalid-envelope-shape",
    MlsInstalledGroupLeavesInvalidEnvelopeShape => "mls-installed-group-leaves-invalid-envelope-shape",
    MlsMergedEpochGroupReloadInvalidEnvelopeShape => "mls-merged-epoch-group-reload-invalid-envelope-shape",
    MlsMergedEpochStreamExportInvalidEnvelopeShape => "mls-merged-epoch-stream-export-invalid-envelope-shape",
    MlsMergedEpochExporterMaterialInvalidEnvelopeShape => "mls-merged-epoch-exporter-material-invalid-envelope-shape",
    MlsRemovalCommitValidateInvalidEnvelopeShape => "mls-removal-commit-validate-invalid-envelope-shape",
    CryptoEnvelopeShape => "crypto-envelope-shape",
});

impl EnvelopeShapeFailureSite {
    pub fn class(self, cause: facets_crypto::EnvelopeShapeError) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::EnvelopeShape(self, cause)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NativeUnlockFailure {
    Missing,
    DomainUnknown,
    LaUnknown,
    OsUnknown,
    LaAuthFailed,
    LaUserCancel,
    LaUserFallback,
    LaSystemCancel,
    LaPasscodeNotSet,
    LaBiometryUnavailable,
    LaBiometryNotEnrolled,
    LaBiometryLockout,
    LaAppCancel,
    LaInvalidContext,
    LaNotInteractive,
    OsSuccess,
    OsAuthFailed,
    OsUserCancel,
    OsInteractionNotAllowed,
    OsMissingEntitlement,
    OsNotAvailable,
    OsItemNotFound,
    OsDuplicateItem,
    OsParameterInvalid,
    OsDecodeFailed,
    OsAllocationFailed,
    OsUnimplemented,
    OsReadOnly,
    OsKeychainMissing,
    OsKeychainInvalid,
    DecodeDataCorrupted,
    DecodeKeyMissing,
    DecodeTypeMismatch,
    DecodeValueMissing,
    CauseTokenUnknown,
}

failure_sites!(NativeUnlockFailureSite, NativeUnlockFailure, {
    NativeUnlockFailure::Missing => "missing",
    NativeUnlockFailure::DomainUnknown => "domain-unknown",
    NativeUnlockFailure::LaUnknown => "la-unknown",
    NativeUnlockFailure::OsUnknown => "os-unknown",
    NativeUnlockFailure::LaAuthFailed => "la-auth-failed",
    NativeUnlockFailure::LaUserCancel => "la-user-cancel",
    NativeUnlockFailure::LaUserFallback => "la-user-fallback",
    NativeUnlockFailure::LaSystemCancel => "la-system-cancel",
    NativeUnlockFailure::LaPasscodeNotSet => "la-passcode-not-set",
    NativeUnlockFailure::LaBiometryUnavailable => "la-biometry-unavailable",
    NativeUnlockFailure::LaBiometryNotEnrolled => "la-biometry-not-enrolled",
    NativeUnlockFailure::LaBiometryLockout => "la-biometry-lockout",
    NativeUnlockFailure::LaAppCancel => "la-app-cancel",
    NativeUnlockFailure::LaInvalidContext => "la-invalid-context",
    NativeUnlockFailure::LaNotInteractive => "la-not-interactive",
    NativeUnlockFailure::OsSuccess => "os-success",
    NativeUnlockFailure::OsAuthFailed => "os-auth-failed",
    NativeUnlockFailure::OsUserCancel => "os-user-cancel",
    NativeUnlockFailure::OsInteractionNotAllowed => "os-interaction-not-allowed",
    NativeUnlockFailure::OsMissingEntitlement => "os-missing-entitlement",
    NativeUnlockFailure::OsNotAvailable => "os-not-available",
    NativeUnlockFailure::OsItemNotFound => "os-item-not-found",
    NativeUnlockFailure::OsDuplicateItem => "os-duplicate-item",
    NativeUnlockFailure::OsParameterInvalid => "os-parameter-invalid",
    NativeUnlockFailure::OsDecodeFailed => "os-decode-failed",
    NativeUnlockFailure::OsAllocationFailed => "os-allocation-failed",
    NativeUnlockFailure::OsUnimplemented => "os-unimplemented",
    NativeUnlockFailure::OsReadOnly => "os-read-only",
    NativeUnlockFailure::OsKeychainMissing => "os-keychain-missing",
    NativeUnlockFailure::OsKeychainInvalid => "os-keychain-invalid",
    NativeUnlockFailure::DecodeDataCorrupted => "decode-data-corrupted",
    NativeUnlockFailure::DecodeKeyMissing => "decode-key-missing",
    NativeUnlockFailure::DecodeTypeMismatch => "decode-type-mismatch",
    NativeUnlockFailure::DecodeValueMissing => "decode-value-missing",
    NativeUnlockFailure::CauseTokenUnknown => "cause-token-unknown",
}, {
    AccessControlFailed => "native-unlock-access-control-failed",
    KeyCreateFailed => "native-unlock-key-create-failed",
    PublicKeyExportFailed => "native-unlock-public-key-export-failed",
    PeerKeyImportFailed => "native-unlock-peer-key-import-failed",
    KeyLookupFailed => "native-unlock-key-lookup-failed",
    KeyLookupItemMissing => "native-unlock-key-lookup-item-missing",
    KeyLookupTypeInvalid => "native-unlock-key-lookup-type-invalid",
    KeyNotFound => "native-unlock-key-not-found",
    KeyAgreementFailed => "native-unlock-key-agreement-failed",
    AuthorizationError => "native-unlock-authorization-error",
    AuthorizationCancelled => "native-unlock-authorization-cancelled",
    KeyDiscardFailed => "native-unlock-key-discard-failed",
    BridgeError => "native-unlock-bridge-error",
    RequestDecodeFailed => "native-unlock-request-decode-failed",
});

impl NativeUnlockFailureSite {
    pub fn class(self, cause: NativeUnlockFailure) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::NativeUnlock(self, cause)
    }
}

failure_sites!(StoreFieldFailureSite, facets_store::StoreValidationField, {
    facets_store::StoreValidationField::AccountSubject => "account-subject",
    facets_store::StoreValidationField::ActorDeviceId => "actor-device-id",
    facets_store::StoreValidationField::ActorId => "actor-id",
    facets_store::StoreValidationField::ActorMemberId => "actor-member-id",
    facets_store::StoreValidationField::AuthorityEventId => "authority-event-id",
    facets_store::StoreValidationField::Body => "body",
    facets_store::StoreValidationField::CancelledAt => "cancelled-at",
    facets_store::StoreValidationField::ChildNodeId => "child-node-id",
    facets_store::StoreValidationField::CleanupReason => "cleanup-reason",
    facets_store::StoreValidationField::ClickedAt => "clicked-at",
    facets_store::StoreValidationField::ClientMutationId => "client-mutation-id",
    facets_store::StoreValidationField::ColorTone => "color-tone",
    facets_store::StoreValidationField::ContentRole => "content-role",
    facets_store::StoreValidationField::ContextSourceProjectId => "context-source-project-id",
    facets_store::StoreValidationField::ContextSpaceId => "context-space-id",
    facets_store::StoreValidationField::CreatedAt => "created-at",
    facets_store::StoreValidationField::DeliveredAt => "delivered-at",
    facets_store::StoreValidationField::DeviceBindingId => "device-binding-id",
    facets_store::StoreValidationField::DeviceId => "device-id",
    facets_store::StoreValidationField::DismissedAt => "dismissed-at",
    facets_store::StoreValidationField::DisplayId => "display-id",
    facets_store::StoreValidationField::DisplayName => "display-name",
    facets_store::StoreValidationField::DocumentId => "document-id",
    facets_store::StoreValidationField::EntityId => "entity-id",
    facets_store::StoreValidationField::EntityKind => "entity-kind",
    facets_store::StoreValidationField::ErrorClass => "error-class",
    facets_store::StoreValidationField::ExtractionPolicy => "extraction-policy",
    facets_store::StoreValidationField::MemberKeyId => "member-key-id",
    facets_store::StoreValidationField::FileId => "file-id",
    facets_store::StoreValidationField::Generation => "generation",
    facets_store::StoreValidationField::IntentGeneration => "intent-generation",
    facets_store::StoreValidationField::IntentId => "intent-id",
    facets_store::StoreValidationField::ItemId => "item-id",
    facets_store::StoreValidationField::ItemKind => "item-kind",
    facets_store::StoreValidationField::JobId => "job-id",
    facets_store::StoreValidationField::MarkerId => "marker-id",
    facets_store::StoreValidationField::MemberId => "member-id",
    facets_store::StoreValidationField::MetadataDisplayName => "metadata-display-name",
    facets_store::StoreValidationField::MetadataSiblingOrderKey => "metadata-sibling-order-key",
    facets_store::StoreValidationField::MutationKind => "mutation-kind",
    facets_store::StoreValidationField::NodeId => "node-id",
    facets_store::StoreValidationField::NotificationId => "notification-id",
    facets_store::StoreValidationField::NotificationScope => "notification-scope",
    facets_store::StoreValidationField::OperationId => "operation-id",
    facets_store::StoreValidationField::OwnerAccountSubject => "owner-account-subject",
    facets_store::StoreValidationField::ParentNodeId => "parent-node-id",
    facets_store::StoreValidationField::ParticipantId => "participant-id",
    facets_store::StoreValidationField::ProjectId => "project-id",
    facets_store::StoreValidationField::ReadModelGeneration => "read-model-generation",
    facets_store::StoreValidationField::ReadableSpaceIds => "readable-space-ids",
    facets_store::StoreValidationField::Reason => "reason",
    facets_store::StoreValidationField::RegistrationId => "registration-id",
    facets_store::StoreValidationField::RemindAt => "remind-at",
    facets_store::StoreValidationField::ReminderId => "reminder-id",
    facets_store::StoreValidationField::ResourceId => "resource-id",
    facets_store::StoreValidationField::ResponseEnvelopeJson => "response-envelope-json",
    facets_store::StoreValidationField::RoutePath => "route-path",
    facets_store::StoreValidationField::ScheduleGeneration => "schedule-generation",
    facets_store::StoreValidationField::SearchId => "search-id",
    facets_store::StoreValidationField::ScopeId => "scope-id",
    facets_store::StoreValidationField::SearchRowId => "search-row-id",
    facets_store::StoreValidationField::Setting => "setting",
    facets_store::StoreValidationField::SiblingOrderKey => "sibling-order-key",
    facets_store::StoreValidationField::SourceProjectId => "source-project-id",
    facets_store::StoreValidationField::SpaceId => "space-id",
    facets_store::StoreValidationField::StreamId => "stream-id",
    facets_store::StoreValidationField::SummaryJson => "summary-json",
    facets_store::StoreValidationField::TargetMemberId => "target-member-id",
    facets_store::StoreValidationField::Text => "text",
    facets_store::StoreValidationField::Title => "title",
    facets_store::StoreValidationField::TombstoneId => "tombstone-id",
    facets_store::StoreValidationField::UpdatedAt => "updated-at",
    facets_store::StoreValidationField::VaultId => "vault-id",
    facets_store::StoreValidationField::WrapId => "wrap-id",
}, {
    Required => "store-validation-required",
    ContainsNull => "store-validation-contains-null",
    Malformed => "store-validation-malformed",
    TooLong => "store-validation-too-long",
    NotificationTimestampRequired => "store-validation-notification-timestamp-required",
    NotificationTimestampForbidden => "store-validation-notification-timestamp-forbidden",
});

impl StoreFieldFailureSite {
    pub fn class(self, cause: facets_store::StoreValidationField) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::StoreField(self, cause)
    }
}

failure_sites!(SyncAuthorityFailureSite, facets_sync::SyncAuthorityError, {
    facets_sync::SyncAuthorityError::InvalidPublicData => "invalid-public-data",
    facets_sync::SyncAuthorityError::PublicDataJsonIo => "public-data-json-io",
    facets_sync::SyncAuthorityError::PublicDataJsonSyntax => "public-data-json-syntax",
    facets_sync::SyncAuthorityError::PublicDataJsonData => "public-data-json-data",
    facets_sync::SyncAuthorityError::PublicDataJsonEof => "public-data-json-eof",
    facets_sync::SyncAuthorityError::InvalidAuthorityState => "invalid-authority-state",
    facets_sync::SyncAuthorityError::MissingAuthorParticipantId => "missing-author-participant-id",
    facets_sync::SyncAuthorityError::MissingAuthorDeviceId => "missing-author-device-id",
    facets_sync::SyncAuthorityError::MissingAuthorityFrontierId => "missing-authority-frontier-id",
    facets_sync::SyncAuthorityError::MissingAuthorDeviceSignature => "missing-author-device-signature",
    facets_sync::SyncAuthorityError::MalformedAuthorityFrontierId => "malformed-authority-frontier-id",
    facets_sync::SyncAuthorityError::MissingFrontierState => "missing-frontier-state",
    facets_sync::SyncAuthorityError::ScopeMismatch => "scope-mismatch",
    facets_sync::SyncAuthorityError::StreamMismatch => "stream-mismatch",
    facets_sync::SyncAuthorityError::FrontierEpochMismatch => "frontier-epoch-mismatch",
    facets_sync::SyncAuthorityError::UnknownAuthorityFrontier => "unknown-authority-frontier",
    facets_sync::SyncAuthorityError::AuthorityFrontierMismatch => "authority-frontier-mismatch",
    facets_sync::SyncAuthorityError::ParticipantNotGranted => "participant-not-granted",
    facets_sync::SyncAuthorityError::ParticipantPublishDenied => "participant-publish-denied",
    facets_sync::SyncAuthorityError::ParticipantRemoved => "participant-removed",
    facets_sync::SyncAuthorityError::DeviceNotGranted => "device-not-granted",
    facets_sync::SyncAuthorityError::DeviceRevoked => "device-revoked",
    facets_sync::SyncAuthorityError::DeviceSignatureMismatch => "device-signature-mismatch",
}, {
    StoreEnvelopeFilesOperationPayloadEncodeAuthority => "store-envelope-files-operation-payload-encode-authority",
    StoreEnvelopeFilesOperationRebindPayloadDecodeAuthority => "store-envelope-files-operation-rebind-payload-decode-authority",
    StoreEnvelopeHostInitialControlHeader => "store-envelope-host-initial-control-header",
    StoreEnvelopeMembershipTransitionHeader => "store-envelope-membership-transition-header",
    StoreEnvelopeCandidateStageHeader => "store-envelope-candidate-stage-header",
    StoreEnvelopeCandidateDiscardHeader => "store-envelope-candidate-discard-header",
    StoreEnvelopeNewDocumentOutboxHeader => "store-envelope-new-document-outbox-header",
    StoreEnvelopeEpochTransitionHeader => "store-envelope-epoch-transition-header",
    StoreEnvelopeRouteReceiptHeader => "store-envelope-route-receipt-header",
    StoreEnvelopeConfirmLaneHeader => "store-envelope-confirm-lane-header",
    StoreEnvelopeClaimedNativeHeader => "store-envelope-claimed-native-header",
    StoreEnvelopeClaimedDocumentHeader => "store-envelope-claimed-document-header",
    StoreEnvelopeReservedOutboxHeader => "store-envelope-reserved-outbox-header",
    StoreEnvelopeInsertOutboxHeader => "store-envelope-insert-outbox-header",
    SyncCauseAuthority => "sync-cause-authority",
});

impl SyncAuthorityFailureSite {
    pub fn class(self, cause: facets_sync::SyncAuthorityError) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::SyncAuthority(self, cause)
    }
}

failure_sites!(TlsCodecFailureSite, facets_crypto::TlsCodecFailure, {
    facets_crypto::TlsCodecFailure::EncodingError => "encoding-error",
    facets_crypto::TlsCodecFailure::InvalidVectorLength => "invalid-vector-length",
    facets_crypto::TlsCodecFailure::InvalidWriteLength => "invalid-write-length",
    facets_crypto::TlsCodecFailure::InvalidInput => "invalid-input",
    facets_crypto::TlsCodecFailure::DecodingError => "decoding-error",
    facets_crypto::TlsCodecFailure::EndOfStream => "end-of-stream",
    facets_crypto::TlsCodecFailure::TrailingData => "trailing-data",
    facets_crypto::TlsCodecFailure::UnknownValue => "unknown-value",
    facets_crypto::TlsCodecFailure::LibraryError => "library-error",
}, {
    CryptoCrossAccountClaimPackageEncodeWire => "crypto-cross-account-claim-package-encode-wire",
    CryptoCrossAccountClaimPackageIssueWire => "crypto-cross-account-claim-package-issue-wire",
    CryptoCrossAccountClaimPackageParseWire => "crypto-cross-account-claim-package-parse-wire",
    CryptoCrossAccountClaimPackagePayloadWire => "crypto-cross-account-claim-package-payload-wire",
    CryptoDeliveredInviteMaterialEncodeWire => "crypto-delivered-invite-material-encode-wire",
    CryptoDeliveredInviteMaterialParseWire => "crypto-delivered-invite-material-parse-wire",
    CryptoIdentityAssertionAttachAssertionDeserialize => "crypto-identity-assertion-attach-assertion-deserialize",
    CryptoIdentityAssertionAttachAssertionSerialize => "crypto-identity-assertion-attach-assertion-serialize",
    CryptoIdentityAssertionAuthorityAssertionDeserialize => "crypto-identity-assertion-authority-assertion-deserialize",
    CryptoIdentityAssertionDigestAssertionDeserialize => "crypto-identity-assertion-digest-assertion-deserialize",
    CryptoIdentityAssertionDigestAssertionSerialize => "crypto-identity-assertion-digest-assertion-serialize",
    CryptoIdentityAssertionIntegrityInputSerialize => "crypto-identity-assertion-integrity-input-serialize",
    CryptoIdentityAssertionIssueAssertionSerialize => "crypto-identity-assertion-issue-assertion-serialize",
    CryptoIdentityAssertionPayloadSerialize => "crypto-identity-assertion-payload-serialize",
    CryptoIdentityAssertionVerifyAssertionDeserialize => "crypto-identity-assertion-verify-assertion-deserialize",
    CryptoMlsApplicationApplicationEncoding => "crypto-mls-application-application-encoding",
    CryptoMlsApplicationApplicationPayloadEncoding => "crypto-mls-application-application-payload-encoding",
    CryptoMlsApplicationRoutingMessageDecoding => "crypto-mls-application-routing-message-decoding",
    CryptoMlsApplicationSyncPayloadEncoding => "crypto-mls-application-sync-payload-encoding",
    CryptoMlsApplicationUnverifiedMessageDecoding => "crypto-mls-application-unverified-message-decoding",
    CryptoMlsApplicationUnverifiedSyncPayloadDecoding => "crypto-mls-application-unverified-sync-payload-decoding",
    CryptoMlsApplicationVerifiedMessageDecoding => "crypto-mls-application-verified-message-decoding",
    CryptoMlsApplicationVerifiedSyncPayloadDecoding => "crypto-mls-application-verified-sync-payload-decoding",
    CryptoSignedInviteEnvelopeIssueWire => "crypto-signed-invite-envelope-issue-wire",
    CryptoSignedInviteEnvelopePayloadWire => "crypto-signed-invite-envelope-payload-wire",
    CryptoSignedInviteEnvelopeRoutingWire => "crypto-signed-invite-envelope-routing-wire",
    CryptoSignedInviteEnvelopeVerifyWire => "crypto-signed-invite-envelope-verify-wire",
    CryptoSignedInviteEnvelopeWithdrawalIssueWire => "crypto-signed-invite-envelope-withdrawal-issue-wire",
    CryptoSignedInviteEnvelopeWithdrawalVerifyWire => "crypto-signed-invite-envelope-withdrawal-verify-wire",
});

impl TlsCodecFailureSite {
    pub fn class(self, cause: facets_crypto::TlsCodecFailure) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::TlsCodec(self, cause)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RelayClientFailure {
    ResponseRequestInvalid,
    ResponseCloudSessionExpired,
    ResponseDeviceRelinkRequired,
    ResponseAccountVerificationRequired,
    ResponseScopeDenied,
    ResponseScopeClosed,
    ResponseMemberRemoved,
    ResponseEntitlementDenied,
    ResponseSeatOverage,
    ResponseStorageOverage,
    ResponseRateLimited,
    ResponseConflict,
    ResponseEpochReservationHeadMoved,
    ResponseAdmissionFrozen,
    ResponseSyncEpochSuperseded,
    ResponseRelayBehind,
    ResponseMembershipProofRequired,
    ResponseAccountReconciliationRequired,
    ResponseStaleQuotaReservation,
    ResponseSyncLinkExpired,
    ResponseNotFound,
    ResponseObjectNotDeleted,
    ResponseObjectUnavailable,
    ResponseUnavailable,
    ResponseSubscriptionLapsed,
    ResponseEntitlementExpired,
    ResponseEntitlementUnavailable,
    ResponseEntitlementPending,
    ResponseMemberLimitExceeded,
    ResponseLimitRejected,
    ResponseUpdateRequired,
    RelayTransportBody,
    RelayTransportConnect,
    RelayTransportDecode,
    RelayTransport,
    RelayTransportRedirect,
    RelayTransportRequest,
    RelayTransportTimeout,
    RelayConfigInvalid,
    RelayPathInvalid,
    RelayEnvelopeInvalid,
    RelayPayloadTooLarge,
    RelayErrorResponseInvalid,
    RelayResponseDecode,
    RelayProtocol,
    RelayDisconnected,
    RelayRequestInvalidated,
}

impl From<facets_sync::RelayClientDiagnosticClass> for RelayClientFailure {
    fn from(class: facets_sync::RelayClientDiagnosticClass) -> Self {
        use facets_sync::{RelayClientDiagnosticClass as Class, RelayErrorClass as Response};
        match class {
            Class::Response(response) => match response {
                Response::RequestInvalid => Self::ResponseRequestInvalid,
                Response::CloudSessionExpired => Self::ResponseCloudSessionExpired,
                Response::DeviceRelinkRequired => Self::ResponseDeviceRelinkRequired,
                Response::AccountVerificationRequired => Self::ResponseAccountVerificationRequired,
                Response::ScopeDenied => Self::ResponseScopeDenied,
                Response::ScopeClosed => Self::ResponseScopeClosed,
                Response::MemberRemoved => Self::ResponseMemberRemoved,
                Response::EntitlementDenied => Self::ResponseEntitlementDenied,
                Response::SeatOverage => Self::ResponseSeatOverage,
                Response::StorageOverage => Self::ResponseStorageOverage,
                Response::RateLimited => Self::ResponseRateLimited,
                Response::Conflict => Self::ResponseConflict,
                Response::EpochReservationHeadMoved => Self::ResponseEpochReservationHeadMoved,
                Response::AdmissionFrozen => Self::ResponseAdmissionFrozen,
                Response::SyncEpochSuperseded => Self::ResponseSyncEpochSuperseded,
                Response::RelayBehind => Self::ResponseRelayBehind,
                Response::MembershipProofRequired => Self::ResponseMembershipProofRequired,
                Response::AccountReconciliationRequired => {
                    Self::ResponseAccountReconciliationRequired
                }
                Response::StaleQuotaReservation => Self::ResponseStaleQuotaReservation,
                Response::SyncLinkExpired => Self::ResponseSyncLinkExpired,
                Response::NotFound => Self::ResponseNotFound,
                Response::ObjectNotDeleted => Self::ResponseObjectNotDeleted,
                Response::ObjectUnavailable => Self::ResponseObjectUnavailable,
                Response::Unavailable => Self::ResponseUnavailable,
                Response::SubscriptionLapsed => Self::ResponseSubscriptionLapsed,
                Response::EntitlementExpired => Self::ResponseEntitlementExpired,
                Response::EntitlementUnavailable => Self::ResponseEntitlementUnavailable,
                Response::EntitlementPending => Self::ResponseEntitlementPending,
                Response::MemberLimitExceeded => Self::ResponseMemberLimitExceeded,
                Response::LimitRejected => Self::ResponseLimitRejected,
                Response::UpdateRequired => Self::ResponseUpdateRequired,
            },
            Class::RelayTransportBody | Class::SourceHttpBoundedBodyRead(..) => {
                Self::RelayTransportBody
            }
            Class::RelayTransportConnect => Self::RelayTransportConnect,
            Class::RelayTransportDecode => Self::RelayTransportDecode,
            Class::RelayTransport
            | Class::SourceWsConnectReadyReceiveTimeout
            | Class::SourceWsConnectReadyReceiveDisconnected => Self::RelayTransport,
            Class::RelayTransportRedirect => Self::RelayTransportRedirect,
            Class::RelayTransportRequest => Self::RelayTransportRequest,
            Class::RelayTransportTimeout => Self::RelayTransportTimeout,
            Class::RelayConfigInvalid
            | Class::SourceHttpNormalizeBaseUrl(..)
            | Class::SourceHttpReadMlsArtifactsUrl(..)
            | Class::SourceHttpReadMlsArtifactsAsyncUrl(..)
            | Class::SourceWsNormalizeUrl(..) => Self::RelayConfigInvalid,
            Class::RelayPathInvalid
            | Class::SourceHttpValidateLocator(..)
            | Class::SourceWsSubscribeLocator(..)
            | Class::SourceWsSubscribeAsyncLocator(..)
            | Class::SourceWsUnsubscribeLocator(..)
            | Class::SourceWsUnsubscribeAsyncLocator(..)
            | Class::SourceWsPublishLocator(..) => Self::RelayPathInvalid,
            Class::RelayEnvelopeInvalid
            | Class::SourcePayloadEnvelopeShape(..)
            | Class::SourcePayloadEnvelopeLocator(..)
            | Class::SourceResponsePushLocator(..) => Self::RelayEnvelopeInvalid,
            Class::RelayPayloadTooLarge => Self::RelayPayloadTooLarge,
            Class::RelayErrorResponseInvalid => Self::RelayErrorResponseInvalid,
            Class::RelayResponseDecode => Self::RelayResponseDecode,
            Class::RelayProtocol => Self::RelayProtocol,
            Class::RelayDisconnected => Self::RelayDisconnected,
            Class::RelayRequestInvalidated => Self::RelayRequestInvalidated,
        }
    }
}

failure_sites!(RelayClientFailureSite, RelayClientFailure, {
    RelayClientFailure::ResponseRequestInvalid => "response-request-invalid",
    RelayClientFailure::ResponseCloudSessionExpired => "response-cloud-session-expired",
    RelayClientFailure::ResponseDeviceRelinkRequired => "response-device-relink-required",
    RelayClientFailure::ResponseAccountVerificationRequired => "response-account-verification-required",
    RelayClientFailure::ResponseScopeDenied => "response-scope-denied",
    RelayClientFailure::ResponseScopeClosed => "response-scope-closed",
    RelayClientFailure::ResponseMemberRemoved => "response-member-removed",
    RelayClientFailure::ResponseEntitlementDenied => "response-entitlement-denied",
    RelayClientFailure::ResponseSeatOverage => "response-seat-overage",
    RelayClientFailure::ResponseStorageOverage => "response-storage-overage",
    RelayClientFailure::ResponseRateLimited => "response-rate-limited",
    RelayClientFailure::ResponseConflict => "response-conflict",
    RelayClientFailure::ResponseEpochReservationHeadMoved => "response-epoch-reservation-head-moved",
    RelayClientFailure::ResponseAdmissionFrozen => "response-admission-frozen",
    RelayClientFailure::ResponseSyncEpochSuperseded => "response-sync-epoch-superseded",
    RelayClientFailure::ResponseRelayBehind => "response-relay-behind",
    RelayClientFailure::ResponseMembershipProofRequired => "response-membership-proof-required",
    RelayClientFailure::ResponseAccountReconciliationRequired => "response-account-reconciliation-required",
    RelayClientFailure::ResponseStaleQuotaReservation => "response-stale-quota-reservation",
    RelayClientFailure::ResponseSyncLinkExpired => "response-sync-link-expired",
    RelayClientFailure::ResponseNotFound => "response-not-found",
    RelayClientFailure::ResponseObjectNotDeleted => "response-object-not-deleted",
    RelayClientFailure::ResponseObjectUnavailable => "response-object-unavailable",
    RelayClientFailure::ResponseUnavailable => "response-unavailable",
    RelayClientFailure::ResponseSubscriptionLapsed => "response-subscription-lapsed",
    RelayClientFailure::ResponseEntitlementExpired => "response-entitlement-expired",
    RelayClientFailure::ResponseEntitlementUnavailable => "response-entitlement-unavailable",
    RelayClientFailure::ResponseEntitlementPending => "response-entitlement-pending",
    RelayClientFailure::ResponseMemberLimitExceeded => "response-member-limit-exceeded",
    RelayClientFailure::ResponseLimitRejected => "response-limit-rejected",
    RelayClientFailure::ResponseUpdateRequired => "response-update-required",
    RelayClientFailure::RelayTransportBody => "relay-transport-body",
    RelayClientFailure::RelayTransportConnect => "relay-transport-connect",
    RelayClientFailure::RelayTransportDecode => "relay-transport-decode",
    RelayClientFailure::RelayTransport => "relay-transport",
    RelayClientFailure::RelayTransportRedirect => "relay-transport-redirect",
    RelayClientFailure::RelayTransportRequest => "relay-transport-request",
    RelayClientFailure::RelayTransportTimeout => "relay-transport-timeout",
    RelayClientFailure::RelayConfigInvalid => "relay-config-invalid",
    RelayClientFailure::RelayPathInvalid => "relay-path-invalid",
    RelayClientFailure::RelayEnvelopeInvalid => "relay-envelope-invalid",
    RelayClientFailure::RelayPayloadTooLarge => "relay-payload-too-large",
    RelayClientFailure::RelayErrorResponseInvalid => "relay-error-response-invalid",
    RelayClientFailure::RelayResponseDecode => "relay-response-decode",
    RelayClientFailure::RelayProtocol => "relay-protocol",
    RelayClientFailure::RelayDisconnected => "relay-disconnected",
    RelayClientFailure::RelayRequestInvalidated => "relay-request-invalidated",
}, {
    FilesBrokerSpaceRequestSignature => "files-broker-space-signed-post-space-request-signature",
    FilesBrokerResponseLimit => "files-broker-read-response-response-limit",
    FilesBrokerErrorResponseLimit => "files-broker-read-relay-error-reply-error-response-limit",
    FilesBrokerErrorResponseDecode => "files-broker-files-error-from-relay-reply-error-response-decode",
    FilesBrokerSessionlessConfig => "files-broker-drain-pending-file-deletes-against-configured-relay-if-available-sessionless-config",
});

impl RelayClientFailureSite {
    pub fn class(
        self,
        class: facets_sync::RelayClientDiagnosticClass,
    ) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::RelayClient(self, class.into())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeFailure {
    EmptyScopeId,
    EmptyStreamId,
    ScopeIdTooLong,
    StreamIdTooLong,
    InvalidScopeId,
    InvalidStreamId,
    EmptyPayload,
    EmptyPublicData,
    PublicDataTooLong,
    EmptyKeyMaterial,
    InvalidEpoch,
    InvalidSequence,
    KeyDerivationFailed,
    SignatureMismatch,
    InvalidPublicData,
    InvalidHeadAttestation,
    ParticipantNotGranted,
    EmptyParticipantId,
    EmptySerializedGroupState,
    InvalidSerializedGroupState,
    InvalidKeyPackageBinding,
    WelcomeNotAddressed,
    WelcomeScopeMismatch,
    OpenMlsOwnLeafSigningKeyMismatch,
    OpenMlsLifecycleFailed,
}

failure_sites!(EnvelopeFailureSite, EnvelopeFailure, {
    EnvelopeFailure::EmptyScopeId => "empty-scope-id",
    EnvelopeFailure::EmptyStreamId => "empty-stream-id",
    EnvelopeFailure::ScopeIdTooLong => "scope-id-too-long",
    EnvelopeFailure::StreamIdTooLong => "stream-id-too-long",
    EnvelopeFailure::InvalidScopeId => "invalid-scope-id",
    EnvelopeFailure::InvalidStreamId => "invalid-stream-id",
    EnvelopeFailure::EmptyPayload => "empty-payload",
    EnvelopeFailure::EmptyPublicData => "empty-public-data",
    EnvelopeFailure::PublicDataTooLong => "public-data-too-long",
    EnvelopeFailure::EmptyKeyMaterial => "empty-key-material",
    EnvelopeFailure::InvalidEpoch => "invalid-epoch",
    EnvelopeFailure::InvalidSequence => "invalid-sequence",
    EnvelopeFailure::KeyDerivationFailed => "key-derivation-failed",
    EnvelopeFailure::SignatureMismatch => "signature-mismatch",
    EnvelopeFailure::InvalidPublicData => "invalid-public-data",
    EnvelopeFailure::InvalidHeadAttestation => "invalid-head-attestation",
    EnvelopeFailure::ParticipantNotGranted => "participant-not-granted",
    EnvelopeFailure::EmptyParticipantId => "empty-participant-id",
    EnvelopeFailure::EmptySerializedGroupState => "empty-serialized-group-state",
    EnvelopeFailure::InvalidSerializedGroupState => "invalid-serialized-group-state",
    EnvelopeFailure::InvalidKeyPackageBinding => "invalid-key-package-binding",
    EnvelopeFailure::WelcomeNotAddressed => "welcome-not-addressed",
    EnvelopeFailure::WelcomeScopeMismatch => "welcome-scope-mismatch",
    EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch => "open-mls-own-leaf-signing-key-mismatch",
    EnvelopeFailure::OpenMlsLifecycleFailed => "open-mls-lifecycle-failed",
}, {
    CryptoEnvelope => "crypto-envelope",
    InvitesEnvelopeCrypto => "invites-envelope-crypto",
    MlsWelcomeJoin => "mls-welcome-join",
    MlsWelcomeGroupReload => "mls-welcome-group-reload",
    MlsWelcomeStreamExport => "mls-welcome-stream-export",
    MlsWelcomeExporterMaterial => "mls-welcome-exporter-material",
    MlsReceivedCommitMerge => "mls-received-commit-merge",
    MlsReceivedCommitPreview => "mls-received-commit-preview",
    MlsReceivedCommitValidate => "mls-received-commit-validate",
    MlsInstalledCommitPreview => "mls-installed-commit-preview",
    MlsInstalledGroupLeaves => "mls-installed-group-leaves",
    MlsMergedEpochGroupReload => "mls-merged-epoch-group-reload",
    MlsMergedEpochStreamExport => "mls-merged-epoch-stream-export",
    MlsMergedEpochExporterMaterial => "mls-merged-epoch-exporter-material",
    MlsRemovalCommitValidate => "mls-removal-commit-validate",
    SpacesInitialEpoch => "spaces-initial-epoch",
    SpacesInitialHeadDigest => "spaces-initial-head-digest",
    SpacesInitialMessage => "spaces-initial-message",
    SpacesRetireDeviceMls => "spaces-retire-device-mls",
    SpacesSelfUpdateMls => "spaces-self-update-mls",
    SpacesRemoveMemberMls => "spaces-remove-member-mls",
    SpacesClosureMls => "spaces-closure-mls",
    DocumentHeldContentIdentity => "document-held-content-identity",
});

impl EnvelopeFailureSite {
    pub fn class(
        self,
        shape: EnvelopeShapeFailureSite,
        step: Option<RuntimeDiagnosticErrorClass>,
        error: &facets_crypto::EnvelopeCryptoError,
    ) -> RuntimeDiagnosticErrorClass {
        use facets_crypto::EnvelopeCryptoError as Error;
        let nested = |class| step.unwrap_or(class);
        let cause = match error {
            Error::EmptyScopeId => EnvelopeFailure::EmptyScopeId,
            Error::EmptyStreamId => EnvelopeFailure::EmptyStreamId,
            Error::ScopeIdTooLong => EnvelopeFailure::ScopeIdTooLong,
            Error::StreamIdTooLong => EnvelopeFailure::StreamIdTooLong,
            Error::InvalidScopeId => EnvelopeFailure::InvalidScopeId,
            Error::InvalidStreamId => EnvelopeFailure::InvalidStreamId,
            Error::EmptyPayload => EnvelopeFailure::EmptyPayload,
            Error::EmptyPublicData => EnvelopeFailure::EmptyPublicData,
            Error::PublicDataTooLong => EnvelopeFailure::PublicDataTooLong,
            Error::EmptyKeyMaterial => EnvelopeFailure::EmptyKeyMaterial,
            Error::InvalidEpoch => EnvelopeFailure::InvalidEpoch,
            Error::InvalidSequence => EnvelopeFailure::InvalidSequence,
            Error::KeyDerivationFailed => EnvelopeFailure::KeyDerivationFailed,
            Error::SignatureMismatch => EnvelopeFailure::SignatureMismatch,
            Error::InvalidPublicData => EnvelopeFailure::InvalidPublicData,
            Error::InvalidHeadAttestation => EnvelopeFailure::InvalidHeadAttestation,
            Error::ParticipantNotGranted => EnvelopeFailure::ParticipantNotGranted,
            Error::EmptyParticipantId => EnvelopeFailure::EmptyParticipantId,
            Error::EmptySerializedGroupState => EnvelopeFailure::EmptySerializedGroupState,
            Error::InvalidSerializedGroupState => EnvelopeFailure::InvalidSerializedGroupState,
            Error::InvalidKeyPackageBinding => EnvelopeFailure::InvalidKeyPackageBinding,
            Error::WelcomeNotAddressed => EnvelopeFailure::WelcomeNotAddressed,
            Error::WelcomeScopeMismatch => EnvelopeFailure::WelcomeScopeMismatch,
            Error::OpenMlsOwnLeafSigningKeyMismatch => {
                EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch
            }
            Error::OpenMlsLifecycleFailed => EnvelopeFailure::OpenMlsLifecycleFailed,
            Error::InvalidEnvelopeShape(cause) => return shape.class(*cause),
            Error::MlsLifecycleFailure(cause)
            | Error::MlsInvalidSerializedGroupState(cause)
            | Error::MlsEmptyScopeId(cause)
            | Error::MlsInvalidKeyPackageBinding(cause)
            | Error::MlsSignatureMismatch(cause) => {
                return nested(RuntimeDiagnosticErrorClass::OpenMls(*cause));
            }
            Error::MlsInitialCredentialChainEncoding(cause)
            | Error::MlsFixtureDeviceCertificateIssue(cause)
            | Error::MlsFixtureLeafCertificateIssue(cause)
            | Error::MlsTestIdentityDeviceCertificateIssue(cause)
            | Error::MlsTestIdentityLeafCertificateIssue(cause)
            | Error::MlsCertifiedKeyPackageCredentialChainEncoding(cause)
            | Error::MlsKeyPackageCredentialIdentityDecode(cause) => {
                return nested(runtime_mls_certificate_error_class(cause));
            }
            Error::MlsFixtureLocalRoot(cause) => {
                return nested(runtime_vault_provider_diagnostic_class(
                    cause.diagnostic_class(),
                ));
            }
            Error::HeadAttestationJsonIo => {
                return nested(
                    RuntimeDiagnosticErrorClass::CRYPTO_ENVELOPE_HEAD_ATTESTATION_JSON_IO,
                );
            }
            Error::HeadAttestationJsonSyntax => {
                return nested(
                    RuntimeDiagnosticErrorClass::CRYPTO_ENVELOPE_HEAD_ATTESTATION_JSON_SYNTAX,
                );
            }
            Error::HeadAttestationJsonData => {
                return nested(
                    RuntimeDiagnosticErrorClass::CRYPTO_ENVELOPE_HEAD_ATTESTATION_JSON_DATA,
                );
            }
            Error::HeadAttestationJsonEof => {
                return nested(
                    RuntimeDiagnosticErrorClass::CRYPTO_ENVELOPE_HEAD_ATTESTATION_JSON_EOF,
                );
            }
        };
        RuntimeDiagnosticErrorClass::Envelope(self, cause)
    }
}

failure_sites!(SqliteFailureSite, facets_store::SqliteFailure, {
    facets_store::SqliteFailure::Constraint => "constraint",
    facets_store::SqliteFailure::Corrupt => "corrupt",
    facets_store::SqliteFailure::NotADatabase => "not-a-database",
    facets_store::SqliteFailure::DiskFull => "disk-full",
    facets_store::SqliteFailure::Io => "io",
    facets_store::SqliteFailure::ReadOnly => "read-only",
    facets_store::SqliteFailure::SchemaChanged => "schema-changed",
    facets_store::SqliteFailure::TooBig => "too-big",
    facets_store::SqliteFailure::Misuse => "misuse",
    facets_store::SqliteFailure::NoRows => "no-rows",
    facets_store::SqliteFailure::ColumnType => "column-type",
    facets_store::SqliteFailure::Other => "other",
}, {
    StoreSchemaHistoryVersionRead => "store-schema-history-version-read",
    StoreSchemaHistoryNameRead => "store-schema-history-name-read",
    StoreSchemaHistoryDigestRead => "store-schema-history-digest-read",
    StoreSqlcipherApplyKey => "store-sqlcipher-apply-key",
    StoreSqlcipherReadCipherVersion => "store-sqlcipher-read-cipher-version",
    ReplaySinkSqlite => "replay-sink-sqlite",
    StoreSqlite => "store-sqlite",
});

impl SqliteFailureSite {
    pub fn class(self, cause: facets_store::SqliteFailure) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::Sqlite(self, cause)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum YdocReadFailure {
    InvalidVarInt,
    EndOfBuffer,
    UnexpectedValue,
    NotEnoughMemory,
    TypeMismatch,
    Custom,
}

failure_sites!(YdocReadFailureSite, YdocReadFailure, {
    YdocReadFailure::InvalidVarInt => "invalid-var-int",
    YdocReadFailure::EndOfBuffer => "end-of-buffer",
    YdocReadFailure::UnexpectedValue => "unexpected-value",
    YdocReadFailure::NotEnoughMemory => "not-enough-memory",
    YdocReadFailure::TypeMismatch => "type-mismatch",
    YdocReadFailure::Custom => "custom",
}, {
    StoreSyncAuthorityOutboxYdocRangeMerge => "store-sync-authority-outbox-ydoc-range-merge",
    StoreRestoredYdocMerge => "store-restored-ydoc-merge",
    StoreEnvelopeComposedYdocRead => "store-envelope-composed-ydoc-read",
    StoreEnvelopeAdvanceWriterClocksRead => "store-envelope-advance-writer-clocks-read",
    StoreEnvelopeDocumentFileUseRead => "store-envelope-document-file-use-read",
    StoreEnvelopeBoundedYdocRead => "store-envelope-bounded-ydoc-read",
    StoreEnvelopeBoundedYdocReadDeleteSetClientIdRead => "store-envelope-bounded-ydoc-read-delete-set-client-id-read",
    StoreEnvelopeDocumentSearchRead => "store-envelope-document-search-read",
});

impl YdocReadFailureSite {
    pub fn class(
        self,
        json: JsonFailureSite,
        failure: facets_store::StoreYdocReadFailure,
    ) -> RuntimeDiagnosticErrorClass {
        use facets_store::StoreYdocReadFailure as Failure;
        let cause = match failure {
            Failure::InvalidVarInt => YdocReadFailure::InvalidVarInt,
            Failure::EndOfBuffer => YdocReadFailure::EndOfBuffer,
            Failure::UnexpectedValue => YdocReadFailure::UnexpectedValue,
            Failure::NotEnoughMemory => YdocReadFailure::NotEnoughMemory,
            Failure::TypeMismatch => YdocReadFailure::TypeMismatch,
            Failure::Custom => YdocReadFailure::Custom,
            Failure::InvalidJson(category) => return json.class(category),
        };
        RuntimeDiagnosticErrorClass::YdocRead(self, cause)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VaultValidationFailure {
    VaultIdContainsNull,
    VaultIdEmpty,
    AccountSubjectEmpty,
    AccountSubjectTooLong,
    AccountSubjectInvalidCharacter,
    DeviceBindingIdContainsNull,
    DeviceBindingIdEmpty,
    MetadataSchemaVersionZero,
    CheckpointLockReasonInvalid,
}

impl From<facets_store::StoreVaultValidationCause> for VaultValidationFailure {
    fn from(cause: facets_store::StoreVaultValidationCause) -> Self {
        use facets_crypto::AccountSubjectValidationError as Subject;
        use facets_store::StoreVaultValidationCause as Cause;
        match cause {
            Cause::VaultIdContainsNull => Self::VaultIdContainsNull,
            Cause::VaultIdEmpty => Self::VaultIdEmpty,
            Cause::AccountSubject(Subject::Empty) => Self::AccountSubjectEmpty,
            Cause::AccountSubject(Subject::TooLong) => Self::AccountSubjectTooLong,
            Cause::AccountSubject(Subject::InvalidCharacter) => {
                Self::AccountSubjectInvalidCharacter
            }
            Cause::DeviceBindingIdContainsNull => Self::DeviceBindingIdContainsNull,
            Cause::DeviceBindingIdEmpty => Self::DeviceBindingIdEmpty,
            Cause::MetadataSchemaVersionZero => Self::MetadataSchemaVersionZero,
            Cause::CheckpointLockReasonInvalid => Self::CheckpointLockReasonInvalid,
        }
    }
}

failure_sites!(VaultValidationFailureSite, VaultValidationFailure, {
    VaultValidationFailure::VaultIdContainsNull => "vault-id-contains-null",
    VaultValidationFailure::VaultIdEmpty => "vault-id-empty",
    VaultValidationFailure::AccountSubjectEmpty => "account-subject-empty",
    VaultValidationFailure::AccountSubjectTooLong => "account-subject-too-long",
    VaultValidationFailure::AccountSubjectInvalidCharacter => "account-subject-invalid-character",
    VaultValidationFailure::DeviceBindingIdContainsNull => "device-binding-id-contains-null",
    VaultValidationFailure::DeviceBindingIdEmpty => "device-binding-id-empty",
    VaultValidationFailure::MetadataSchemaVersionZero => "metadata-schema-version-zero",
    VaultValidationFailure::CheckpointLockReasonInvalid => "checkpoint-lock-reason-invalid",
}, {
    StoreVaultLoadedMetadataValidation => "store-vault-loaded-metadata-validation",
    StoreVaultLoadedAccountBindingValidation => "store-vault-loaded-account-binding-validation",
    StoreVaultLoadedDeviceBindingValidation => "store-vault-loaded-device-binding-validation",
    StoreVaultLoadedSessionCheckpointValidation => "store-vault-loaded-session-checkpoint-validation",
});

impl VaultValidationFailureSite {
    pub fn class(
        self,
        cause: facets_store::StoreVaultValidationCause,
    ) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::VaultValidation(self, cause.into())
    }
}

failure_sites!(SignatureVerificationFailureSite, facets_crypto::RecoveryProofArtifactVerificationError, {
    facets_crypto::RecoveryProofArtifactVerificationError::InvalidEncoding => "invalid-encoding",
    facets_crypto::RecoveryProofArtifactVerificationError::InvalidSignature => "invalid-signature",
    facets_crypto::RecoveryProofArtifactVerificationError::PublicKeyLengthInvalid => "public-key-length-invalid",
    facets_crypto::RecoveryProofArtifactVerificationError::PublicKeyPointInvalid => "public-key-point-invalid",
    facets_crypto::RecoveryProofArtifactVerificationError::SignatureLengthInvalid => "signature-length-invalid",
    facets_crypto::RecoveryProofArtifactVerificationError::SignatureVerificationFailed => "signature-verification-failed",
}, {
    AccountSealedRecordProfileSignatureVerification => "account-sealed-record-profile-signature-verification",
    CryptoIdentityAssertionIntegritySignatureVerification => "crypto-identity-assertion-integrity-signature-verification",
    CryptoIdentityAssertionSelfSignatureVerification => "crypto-identity-assertion-self-signature-verification",
});

impl SignatureVerificationFailureSite {
    pub fn class(
        self,
        cause: facets_crypto::RecoveryProofArtifactVerificationError,
    ) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::SignatureVerification(self, cause)
    }
}

failure_sites!(RuntimeStateFailureSite, crate::runtime_foundation::command_status::LocalRuntimeState, {
    crate::runtime_foundation::command_status::LocalRuntimeState::Locked => "locked",
    crate::runtime_foundation::command_status::LocalRuntimeState::Unlocked => "unlocked",
    crate::runtime_foundation::command_status::LocalRuntimeState::AccountBound => "account-bound",
    crate::runtime_foundation::command_status::LocalRuntimeState::SpaceGranted => "space-granted",
    crate::runtime_foundation::command_status::LocalRuntimeState::LocalStoreOpen => "local-store-open",
    crate::runtime_foundation::command_status::LocalRuntimeState::SyncEnrolled => "sync-enrolled",
    crate::runtime_foundation::command_status::LocalRuntimeState::RuntimeMaterialReady => "runtime-material-ready",
    crate::runtime_foundation::command_status::LocalRuntimeState::Paused => "paused",
    crate::runtime_foundation::command_status::LocalRuntimeState::Offline => "offline",
    crate::runtime_foundation::command_status::LocalRuntimeState::Error => "error",
}, {
    FilesRuntimeStore => "files-runtime-store",
    FilesOpenFlowStore => "files-open-flow-store",
    FilesPreviewPolicyStore => "files-preview-policy-store",
    FilesAuthorityStore => "files-authority-store",
});

impl RuntimeStateFailureSite {
    pub fn class(
        self,
        cause: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::RuntimeState(self, cause)
    }
}

failure_sites!(ProviderCleanupFailureSite, facets_store::ProviderCleanupOutcome, {
    facets_store::ProviderCleanupOutcome::Complete => "complete",
    facets_store::ProviderCleanupOutcome::InProgress => "in-progress",
    facets_store::ProviderCleanupOutcome::RateLimited => "rate-limited",
    facets_store::ProviderCleanupOutcome::ProviderUnavailable => "provider-unavailable",
    facets_store::ProviderCleanupOutcome::AuthorityDenied => "authority-denied",
    facets_store::ProviderCleanupOutcome::InvalidRequest => "invalid-request",
    facets_store::ProviderCleanupOutcome::ProviderConfiguration => "provider-configuration",
    facets_store::ProviderCleanupOutcome::RetentionBlocked => "retention-blocked",
}, {
    FilesRevisionDeleteOutcome => "files-provider-cleanup-revision-delete-send-signed-provider-cleanup-3",
    FilesCleanupEdgeStatusMismatch => "files-cleanup-edge-status-mismatch",
    FilesCleanupEdgeOutcome => "files-cleanup-edge-outcome",
});

impl ProviderCleanupFailureSite {
    pub fn class(self, cause: facets_store::ProviderCleanupOutcome) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::ProviderCleanup(self, cause)
    }
}

pub fn runtime_document_lane_authority_gap_class(
    gap: facets_store::DocumentLaneAuthorityGap,
) -> RuntimeDiagnosticErrorClass {
    match gap {
        facets_store::DocumentLaneAuthorityGap::SpaceNotActive => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_SPACE_NOT_ACTIVE
        }
        facets_store::DocumentLaneAuthorityGap::LocalGrantNotEntitled => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_LOCAL_GRANT_NOT_ENTITLED
        }
        facets_store::DocumentLaneAuthorityGap::LocalMemberNotActive => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_LOCAL_MEMBER_NOT_ACTIVE
        }
        facets_store::DocumentLaneAuthorityGap::NativeEpochMissing => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_NATIVE_EPOCH_MISSING
        }
        facets_store::DocumentLaneAuthorityGap::LifecycleEpochDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_LIFECYCLE_EPOCH_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::GroupEpochDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_GROUP_EPOCH_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::FrontierEpochDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_FRONTIER_EPOCH_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::PublisherMissing => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_PUBLISHER_MISSING
        }
        facets_store::DocumentLaneAuthorityGap::PublisherBindingEpochDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_PUBLISHER_BINDING_EPOCH_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::PublisherNotEligible => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_PUBLISHER_NOT_ELIGIBLE
        }
        facets_store::DocumentLaneAuthorityGap::AccountBindingUnavailable => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_ACCOUNT_BINDING_UNAVAILABLE
        }
        facets_store::DocumentLaneAuthorityGap::SpaceAuthorityMissing => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_SPACE_AUTHORITY_MISSING
        }
        facets_store::DocumentLaneAuthorityGap::LaneMismatch => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_LANE_MISMATCH
        }
        facets_store::DocumentLaneAuthorityGap::NativeGrantMissing => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_NATIVE_GRANT_MISSING
        }
        facets_store::DocumentLaneAuthorityGap::RelayHeadersUnavailable => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_RELAY_HEADERS_UNAVAILABLE
        }
        facets_store::DocumentLaneAuthorityGap::NativeAuthorityDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_NATIVE_AUTHORITY_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::LocalGrantDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_LOCAL_GRANT_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::LocalParticipantDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_LOCAL_PARTICIPANT_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::LocalDeviceDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_LOCAL_DEVICE_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::PublisherMemberUnmatched => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_PUBLISHER_MEMBER_UNMATCHED
        }
        facets_store::DocumentLaneAuthorityGap::PublisherDeviceUnmatched => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_PUBLISHER_DEVICE_UNMATCHED
        }
        facets_store::DocumentLaneAuthorityGap::NativeHistoryGenerationMissing => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_NATIVE_HISTORY_GENERATION_MISSING
        }
        facets_store::DocumentLaneAuthorityGap::DocumentHistoryGenerationMissing => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_DOCUMENT_HISTORY_GENERATION_MISSING
        }
        facets_store::DocumentLaneAuthorityGap::RetainedProjectionDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_RETAINED_PROJECTION_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::JoinBundleEpochDisagrees => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_JOIN_BUNDLE_EPOCH_DISAGREES
        }
        facets_store::DocumentLaneAuthorityGap::FilesTreeAuthorityMissing => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_FILES_TREE_AUTHORITY_MISSING
        }
        facets_store::DocumentLaneAuthorityGap::NativeJoinPositionMissing => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_NATIVE_JOIN_POSITION_MISSING
        }
        facets_store::DocumentLaneAuthorityGap::FilesBaselineBeforeJoinPosition => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_AUTHORITY_FILES_BASELINE_BEFORE_JOIN_POSITION
        }
    }
}

pub fn runtime_store_gate_diagnostic_class(
    class: facets_store::SyncGateReason,
) -> RuntimeDiagnosticErrorClass {
    match class {
        facets_store::SyncGateReason::DocumentLaneReceiptEnvelopeShapeInvalid => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_RECEIPT_ENVELOPE_SHAPE_INVALID
        }
        facets_store::SyncGateReason::DocumentLaneReceiptRetainedPublicationInvalid => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_RECEIPT_RETAINED_PUBLICATION_INVALID
        }
        facets_store::SyncGateReason::DocumentArriving => {
            RuntimeDiagnosticErrorClass::DOCUMENT_ARRIVING
        }
        facets_store::SyncGateReason::DocumentFull => RuntimeDiagnosticErrorClass::DOCUMENT_FULL,
        facets_store::SyncGateReason::DocumentsNotYetAvailable => {
            RuntimeDiagnosticErrorClass::DOCUMENTS_NOT_YET_AVAILABLE
        }
        facets_store::SyncGateReason::DuplicateLocator => {
            RuntimeDiagnosticErrorClass::DUPLICATE_LOCATOR
        }
        facets_store::SyncGateReason::PublicAuthorityMismatch => {
            RuntimeDiagnosticErrorClass::PUBLIC_AUTHORITY_MISMATCH
        }
        facets_store::SyncGateReason::SpaceClosed => RuntimeDiagnosticErrorClass::SPACE_CLOSED,
        facets_store::SyncGateReason::SpaceClosing => RuntimeDiagnosticErrorClass::SPACE_CLOSING,
        facets_store::SyncGateReason::SpaceClosureArtifactConflict => {
            RuntimeDiagnosticErrorClass::SPACE_CLOSURE_ARTIFACT_CONFLICT
        }
        facets_store::SyncGateReason::SpaceJoining => RuntimeDiagnosticErrorClass::SPACE_JOINING,
        facets_store::SyncGateReason::StorageInspectionFailed => {
            RuntimeDiagnosticErrorClass::STORAGE_INSPECTION_FAILED
        }
        facets_store::SyncGateReason::StorageWriteFailed => {
            RuntimeDiagnosticErrorClass::STORAGE_WRITE_FAILED
        }
        facets_store::SyncGateReason::TerminalCommitAppliedPathDenied => {
            RuntimeDiagnosticErrorClass::TERMINAL_COMMIT_APPLIED_PATH_DENIED
        }
    }
}
pub fn runtime_relay_diagnostic_class(
    class: facets_sync::RelayClientDiagnosticClass,
) -> RuntimeDiagnosticErrorClass {
    match class {
        facets_sync::RelayClientDiagnosticClass::SourcePayloadEnvelopeShape(cause) => {
            EnvelopeShapeFailureSite::RelayEnvelopeShape.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourcePayloadEnvelopeLocator(cause) => {
            EnvelopeShapeFailureSite::RelayEnvelopeLocator.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceResponsePushLocator(cause) => {
            EnvelopeShapeFailureSite::RelayPushLocator.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceHttpValidateLocator(cause) => {
            EnvelopeShapeFailureSite::RelayHttpLocator.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceWsSubscribeLocator(cause) => {
            EnvelopeShapeFailureSite::RelayWsSubscribeLocator.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceWsSubscribeAsyncLocator(cause) => {
            EnvelopeShapeFailureSite::RelayWsSubscribeAsyncLocator.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceWsUnsubscribeLocator(cause) => {
            EnvelopeShapeFailureSite::RelayWsUnsubscribeLocator.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceWsUnsubscribeAsyncLocator(cause) => {
            EnvelopeShapeFailureSite::RelayWsUnsubscribeAsyncLocator.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceWsPublishLocator(cause) => {
            EnvelopeShapeFailureSite::RelayWsPublishLocator.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceHttpNormalizeBaseUrl(cause) => {
            UrlFailureSite::RelayHttpBaseUrl.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceHttpReadMlsArtifactsUrl(cause) => {
            UrlFailureSite::RelayHttpMlsUrl.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceHttpReadMlsArtifactsAsyncUrl(cause) => {
            UrlFailureSite::RelayHttpMlsAsyncUrl.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceWsNormalizeUrl(cause) => {
            UrlFailureSite::RelayWsUrl.class(cause)
        }
        facets_sync::RelayClientDiagnosticClass::SourceHttpBoundedBodyRead(cause) => {
            match facets_store::StoreIoFailure::from(cause) {
                facets_store::StoreIoFailure::NotFound => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_NOT_FOUND
                }
                facets_store::StoreIoFailure::PermissionDenied => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_PERMISSION_DENIED
                }
                facets_store::StoreIoFailure::ConnectionRefused => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_CONNECTION_REFUSED
                }
                facets_store::StoreIoFailure::ConnectionReset => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_CONNECTION_RESET
                }
                facets_store::StoreIoFailure::HostUnreachable => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_HOST_UNREACHABLE
                }
                facets_store::StoreIoFailure::NetworkUnreachable => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_NETWORK_UNREACHABLE
                }
                facets_store::StoreIoFailure::ConnectionAborted => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_CONNECTION_ABORTED
                }
                facets_store::StoreIoFailure::NotConnected => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_NOT_CONNECTED
                }
                facets_store::StoreIoFailure::AddrInUse => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_ADDR_IN_USE
                }
                facets_store::StoreIoFailure::AddrNotAvailable => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_ADDR_NOT_AVAILABLE
                }
                facets_store::StoreIoFailure::NetworkDown => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_NETWORK_DOWN
                }
                facets_store::StoreIoFailure::BrokenPipe => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_BROKEN_PIPE
                }
                facets_store::StoreIoFailure::AlreadyExists => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_ALREADY_EXISTS
                }
                facets_store::StoreIoFailure::WouldBlock => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_WOULD_BLOCK
                }
                facets_store::StoreIoFailure::NotADirectory => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_NOT_ADIRECTORY
                }
                facets_store::StoreIoFailure::IsADirectory => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_IS_ADIRECTORY
                }
                facets_store::StoreIoFailure::DirectoryNotEmpty => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_DIRECTORY_NOT_EMPTY
                }
                facets_store::StoreIoFailure::ReadOnlyFilesystem => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_READ_ONLY_FILESYSTEM
                }
                facets_store::StoreIoFailure::StaleNetworkFileHandle => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_STALE_NETWORK_FILE_HANDLE
                }
                facets_store::StoreIoFailure::InvalidInput => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_INVALID_INPUT
                }
                facets_store::StoreIoFailure::InvalidData => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_INVALID_DATA
                }
                facets_store::StoreIoFailure::TimedOut => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_TIMED_OUT
                }
                facets_store::StoreIoFailure::WriteZero => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_WRITE_ZERO
                }
                facets_store::StoreIoFailure::StorageFull => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_STORAGE_FULL
                }
                facets_store::StoreIoFailure::NotSeekable => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_NOT_SEEKABLE
                }
                facets_store::StoreIoFailure::QuotaExceeded => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_QUOTA_EXCEEDED
                }
                facets_store::StoreIoFailure::FileTooLarge => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_FILE_TOO_LARGE
                }
                facets_store::StoreIoFailure::ResourceBusy => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_RESOURCE_BUSY
                }
                facets_store::StoreIoFailure::ExecutableFileBusy => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_EXECUTABLE_FILE_BUSY
                }
                facets_store::StoreIoFailure::Deadlock => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_DEADLOCK
                }
                facets_store::StoreIoFailure::CrossesDevices => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_CROSSES_DEVICES
                }
                facets_store::StoreIoFailure::TooManyLinks => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_TOO_MANY_LINKS
                }
                facets_store::StoreIoFailure::InvalidFilename => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_INVALID_FILENAME
                }
                facets_store::StoreIoFailure::ArgumentListTooLong => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_ARGUMENT_LIST_TOO_LONG
                }
                facets_store::StoreIoFailure::Interrupted => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_INTERRUPTED
                }
                facets_store::StoreIoFailure::Unsupported => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_UNSUPPORTED
                }
                facets_store::StoreIoFailure::UnexpectedEof => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_UNEXPECTED_EOF
                }
                facets_store::StoreIoFailure::OutOfMemory => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_OUT_OF_MEMORY
                }
                facets_store::StoreIoFailure::Other => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_OTHER
                }
                facets_store::StoreIoFailure::Unknown => {
                    RuntimeDiagnosticErrorClass::RELAY_HTTP_BODY_READ_UNKNOWN
                }
            }
        }
        facets_sync::RelayClientDiagnosticClass::SourceWsConnectReadyReceiveTimeout => {
            RuntimeDiagnosticErrorClass::RELAY_WS_CONNECT_WAIT_TIMEOUT
        }
        facets_sync::RelayClientDiagnosticClass::SourceWsConnectReadyReceiveDisconnected => {
            RuntimeDiagnosticErrorClass::RELAY_WS_CONNECT_WAIT_DISCONNECTED
        }

        facets_sync::RelayClientDiagnosticClass::Response(class) => {
            runtime_relay_response_diagnostic_class(class)
        }
        facets_sync::RelayClientDiagnosticClass::RelayTransportBody => {
            RuntimeDiagnosticErrorClass::RELAY_TRANSPORT_BODY
        }
        facets_sync::RelayClientDiagnosticClass::RelayTransportConnect => {
            RuntimeDiagnosticErrorClass::RELAY_TRANSPORT_CONNECT
        }
        facets_sync::RelayClientDiagnosticClass::RelayTransportDecode => {
            RuntimeDiagnosticErrorClass::RELAY_TRANSPORT_DECODE
        }
        facets_sync::RelayClientDiagnosticClass::RelayTransport => {
            RuntimeDiagnosticErrorClass::RELAY_TRANSPORT
        }
        facets_sync::RelayClientDiagnosticClass::RelayTransportRedirect => {
            RuntimeDiagnosticErrorClass::RELAY_TRANSPORT_REDIRECT
        }
        facets_sync::RelayClientDiagnosticClass::RelayTransportRequest => {
            RuntimeDiagnosticErrorClass::RELAY_TRANSPORT_REQUEST
        }
        facets_sync::RelayClientDiagnosticClass::RelayTransportTimeout => {
            RuntimeDiagnosticErrorClass::RELAY_TRANSPORT_TIMEOUT
        }
        facets_sync::RelayClientDiagnosticClass::RelayConfigInvalid => {
            RuntimeDiagnosticErrorClass::RELAY_CONFIG_INVALID
        }
        facets_sync::RelayClientDiagnosticClass::RelayPathInvalid => {
            RuntimeDiagnosticErrorClass::RELAY_PATH_INVALID
        }
        facets_sync::RelayClientDiagnosticClass::RelayEnvelopeInvalid => {
            RuntimeDiagnosticErrorClass::RELAY_ENVELOPE_INVALID
        }
        facets_sync::RelayClientDiagnosticClass::RelayPayloadTooLarge => {
            RuntimeDiagnosticErrorClass::RELAY_PAYLOAD_TOO_LARGE
        }
        facets_sync::RelayClientDiagnosticClass::RelayErrorResponseInvalid => {
            RuntimeDiagnosticErrorClass::RELAY_ERROR_RESPONSE_INVALID
        }
        facets_sync::RelayClientDiagnosticClass::RelayResponseDecode => {
            RuntimeDiagnosticErrorClass::RELAY_RESPONSE_DECODE
        }
        facets_sync::RelayClientDiagnosticClass::RelayProtocol => {
            RuntimeDiagnosticErrorClass::RELAY_PROTOCOL
        }
        facets_sync::RelayClientDiagnosticClass::RelayDisconnected => {
            RuntimeDiagnosticErrorClass::RELAY_DISCONNECTED
        }
        facets_sync::RelayClientDiagnosticClass::RelayRequestInvalidated => {
            RuntimeDiagnosticErrorClass::RELAY_REQUEST_INVALIDATED
        }
    }
}

pub fn runtime_relay_response_diagnostic_class(
    class: facets_sync::RelayErrorClass,
) -> RuntimeDiagnosticErrorClass {
    match class {
        facets_sync::RelayErrorClass::RequestInvalid => {
            RuntimeDiagnosticErrorClass::RELAY_REQUEST_INVALID
        }
        facets_sync::RelayErrorClass::CloudSessionExpired => {
            RuntimeDiagnosticErrorClass::CLOUD_SESSION_EXPIRED
        }
        facets_sync::RelayErrorClass::DeviceRelinkRequired => {
            RuntimeDiagnosticErrorClass::DEVICE_RELINK_REQUIRED
        }
        facets_sync::RelayErrorClass::AccountVerificationRequired => {
            RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_REQUIRED
        }
        facets_sync::RelayErrorClass::ScopeDenied => {
            RuntimeDiagnosticErrorClass::RELAY_SCOPE_DENIED
        }
        facets_sync::RelayErrorClass::ScopeClosed => RuntimeDiagnosticErrorClass::SCOPE_CLOSED,
        facets_sync::RelayErrorClass::MemberRemoved => RuntimeDiagnosticErrorClass::MEMBER_REMOVED,
        facets_sync::RelayErrorClass::EntitlementDenied => {
            RuntimeDiagnosticErrorClass::RELAY_ENTITLEMENT_DENIED
        }
        facets_sync::RelayErrorClass::SeatOverage => RuntimeDiagnosticErrorClass::SEAT_OVERAGE,
        facets_sync::RelayErrorClass::StorageOverage => {
            RuntimeDiagnosticErrorClass::STORAGE_OVERAGE
        }
        facets_sync::RelayErrorClass::RateLimited => {
            RuntimeDiagnosticErrorClass::RELAY_RATE_LIMITED
        }
        facets_sync::RelayErrorClass::Conflict => RuntimeDiagnosticErrorClass::RELAY_CONFLICT,
        facets_sync::RelayErrorClass::EpochReservationHeadMoved => {
            RuntimeDiagnosticErrorClass::EPOCH_RESERVATION_HEAD_MOVED
        }
        facets_sync::RelayErrorClass::AdmissionFrozen => {
            RuntimeDiagnosticErrorClass::ADMISSION_FROZEN
        }
        facets_sync::RelayErrorClass::SyncEpochSuperseded => {
            RuntimeDiagnosticErrorClass::SYNC_EPOCH_SUPERSEDED
        }
        facets_sync::RelayErrorClass::RelayBehind => RuntimeDiagnosticErrorClass::RELAY_BEHIND,
        facets_sync::RelayErrorClass::MembershipProofRequired => {
            RuntimeDiagnosticErrorClass::MEMBERSHIP_PROOF_REQUIRED
        }
        facets_sync::RelayErrorClass::AccountReconciliationRequired => {
            RuntimeDiagnosticErrorClass::ACCOUNT_RECONCILIATION_REQUIRED
        }
        facets_sync::RelayErrorClass::StaleQuotaReservation => {
            RuntimeDiagnosticErrorClass::STALE_QUOTA_RESERVATION
        }
        facets_sync::RelayErrorClass::SyncLinkExpired => {
            RuntimeDiagnosticErrorClass::SYNC_LINK_EXPIRED
        }
        facets_sync::RelayErrorClass::NotFound => RuntimeDiagnosticErrorClass::RELAY_NOT_FOUND,
        facets_sync::RelayErrorClass::ObjectNotDeleted => {
            RuntimeDiagnosticErrorClass::RELAY_OBJECT_NOT_DELETED
        }
        facets_sync::RelayErrorClass::ObjectUnavailable => {
            RuntimeDiagnosticErrorClass::RELAY_OBJECT_UNAVAILABLE
        }
        facets_sync::RelayErrorClass::Unavailable => RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
        facets_sync::RelayErrorClass::SubscriptionLapsed => {
            RuntimeDiagnosticErrorClass::SUBSCRIPTION_LAPSED
        }
        facets_sync::RelayErrorClass::EntitlementExpired => {
            RuntimeDiagnosticErrorClass::ENTITLEMENT_EXPIRED
        }
        facets_sync::RelayErrorClass::EntitlementUnavailable => {
            RuntimeDiagnosticErrorClass::ENTITLEMENT_UNAVAILABLE
        }
        facets_sync::RelayErrorClass::EntitlementPending => {
            RuntimeDiagnosticErrorClass::ENTITLEMENT_PENDING
        }
        facets_sync::RelayErrorClass::MemberLimitExceeded => {
            RuntimeDiagnosticErrorClass::MEMBER_LIMIT_EXCEEDED
        }
        facets_sync::RelayErrorClass::LimitRejected => {
            RuntimeDiagnosticErrorClass::RELAY_LIMIT_REJECTED
        }
        facets_sync::RelayErrorClass::UpdateRequired => {
            RuntimeDiagnosticErrorClass::RELAY_UPDATE_REQUIRED
        }
    }
}

pub fn runtime_sync_authority_diagnostic_class(
    class: &facets_sync::SyncAuthorityError,
) -> RuntimeDiagnosticErrorClass {
    match class {
        facets_sync::SyncAuthorityError::InvalidPublicData
        | facets_sync::SyncAuthorityError::PublicDataJsonIo
        | facets_sync::SyncAuthorityError::PublicDataJsonSyntax
        | facets_sync::SyncAuthorityError::PublicDataJsonData
        | facets_sync::SyncAuthorityError::PublicDataJsonEof
        | facets_sync::SyncAuthorityError::MissingAuthorParticipantId
        | facets_sync::SyncAuthorityError::MissingAuthorDeviceId
        | facets_sync::SyncAuthorityError::MissingAuthorityFrontierId
        | facets_sync::SyncAuthorityError::MissingAuthorDeviceSignature => {
            RuntimeDiagnosticErrorClass::SYNC_INVALID_AUTHORITY_METADATA
        }
        facets_sync::SyncAuthorityError::MalformedAuthorityFrontierId => {
            RuntimeDiagnosticErrorClass::SYNC_MALFORMED_AUTHORITY_FRONTIER
        }
        facets_sync::SyncAuthorityError::InvalidAuthorityState => {
            RuntimeDiagnosticErrorClass::SYNC_INVALID_AUTHORITY_STATE
        }
        facets_sync::SyncAuthorityError::MissingFrontierState => {
            RuntimeDiagnosticErrorClass::SYNC_MISSING_FRONTIER_STATE
        }
        facets_sync::SyncAuthorityError::ScopeMismatch
        | facets_sync::SyncAuthorityError::StreamMismatch => {
            RuntimeDiagnosticErrorClass::SYNC_AUTHORITY_SCOPE_MISMATCH
        }
        facets_sync::SyncAuthorityError::FrontierEpochMismatch => {
            RuntimeDiagnosticErrorClass::SYNC_FRONTIER_EPOCH_MISMATCH
        }
        facets_sync::SyncAuthorityError::UnknownAuthorityFrontier => {
            RuntimeDiagnosticErrorClass::SYNC_UNKNOWN_AUTHORITY_FRONTIER
        }
        facets_sync::SyncAuthorityError::AuthorityFrontierMismatch => {
            RuntimeDiagnosticErrorClass::SYNC_AUTHORITY_FRONTIER_MISMATCH
        }
        facets_sync::SyncAuthorityError::ParticipantNotGranted => {
            RuntimeDiagnosticErrorClass::SYNC_PARTICIPANT_NOT_GRANTED
        }
        facets_sync::SyncAuthorityError::ParticipantPublishDenied => {
            RuntimeDiagnosticErrorClass::SYNC_PARTICIPANT_PUBLISH_DENIED
        }
        facets_sync::SyncAuthorityError::ParticipantRemoved => {
            RuntimeDiagnosticErrorClass::SYNC_REMOVED_PARTICIPANT
        }
        facets_sync::SyncAuthorityError::DeviceNotGranted => {
            RuntimeDiagnosticErrorClass::SYNC_DEVICE_NOT_GRANTED
        }
        facets_sync::SyncAuthorityError::DeviceRevoked => {
            RuntimeDiagnosticErrorClass::SYNC_REVOKED_DEVICE
        }
        facets_sync::SyncAuthorityError::DeviceSignatureMismatch => {
            RuntimeDiagnosticErrorClass::SYNC_DEVICE_SIGNATURE_MISMATCH
        }
    }
}

pub fn runtime_document_part_group_refusal_class(
    reason: facets_store::DocumentPartGroupRefusalReason,
) -> RuntimeDiagnosticErrorClass {
    match reason {
        facets_store::DocumentPartGroupRefusalReason::DocumentTombstoned => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_MULTIPART_DOCUMENT_TOMBSTONED
        }
        facets_store::DocumentPartGroupRefusalReason::AuthorityRefused => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_MULTIPART_AUTHORITY_REFUSED
        }
        facets_store::DocumentPartGroupRefusalReason::IdentityConflict => {
            RuntimeDiagnosticErrorClass::DOCUMENT_LANE_MULTIPART_IDENTITY_CONFLICT
        }
    }
}

pub fn runtime_openmls_rejection_stage(
    code: facets_crypto::OpenMlsApplicationRejectionCode,
) -> RuntimeDiagnosticStage {
    use facets_crypto::OpenMlsApplicationRejectionCode as Code;
    match code.public_projection() {
        Code::EmptyMessage => RuntimeDiagnosticStage::EMPTY_MESSAGE,
        Code::GroupStateLoad => RuntimeDiagnosticStage::GROUP_STATE_LOAD,
        Code::SenderNotMember => RuntimeDiagnosticStage::SENDER_NOT_MEMBER,
        Code::CredentialTypeInvalid => RuntimeDiagnosticStage::CREDENTIAL_TYPE_INVALID,
        Code::AuthenticatedSenderMissing => RuntimeDiagnosticStage::AUTHENTICATED_SENDER_MISSING,
        Code::CredentialLeafKeyMismatch => RuntimeDiagnosticStage::CREDENTIAL_LEAF_KEY_MISMATCH,
        Code::ContentNotApplication => RuntimeDiagnosticStage::CONTENT_NOT_APPLICATION,
        Code::EmptyApplication => RuntimeDiagnosticStage::EMPTY_APPLICATION,
        Code::OwnLeafChanged => RuntimeDiagnosticStage::OWN_LEAF_CHANGED,
        Code::ExporterSecret => RuntimeDiagnosticStage::EXPORTER_SECRET,
        Code::GroupStatePersist => RuntimeDiagnosticStage::GROUP_STATE_PERSIST,
        Code::GroupStateCoordinates => RuntimeDiagnosticStage::GROUP_STATE_COORDINATES,
        Code::MessageTruncated => RuntimeDiagnosticStage::MESSAGE_TRUNCATED,
        Code::MessageTrailingData => RuntimeDiagnosticStage::MESSAGE_TRAILING_DATA,
        Code::MessageDecoding => RuntimeDiagnosticStage::MESSAGE_DECODING,
        Code::ProtocolMessageConversion => RuntimeDiagnosticStage::PROTOCOL_MESSAGE_CONVERSION,
        Code::AuthenticatedCredentialUnsupported => {
            RuntimeDiagnosticStage::AUTHENTICATED_CREDENTIAL_UNSUPPORTED
        }
        Code::AuthenticatedCredentialInvalid => {
            RuntimeDiagnosticStage::AUTHENTICATED_CREDENTIAL_INVALID
        }
        Code::ValidationWrongGroup => RuntimeDiagnosticStage::VALIDATION_WRONG_GROUP,
        Code::ValidationWrongEpoch => RuntimeDiagnosticStage::VALIDATION_WRONG_EPOCH,
        Code::ValidationUnknownMember => RuntimeDiagnosticStage::VALIDATION_UNKNOWN_MEMBER,
        Code::DecryptGenerationUnavailable => {
            RuntimeDiagnosticStage::DECRYPT_GENERATION_UNAVAILABLE
        }
        Code::DecryptGenerationTooDistantPast => {
            RuntimeDiagnosticStage::DECRYPT_GENERATION_TOO_DISTANT_PAST
        }
        Code::DecryptGenerationTooDistantFuture => {
            RuntimeDiagnosticStage::DECRYPT_GENERATION_TOO_DISTANT_FUTURE
        }
        Code::DecryptAuthentication => RuntimeDiagnosticStage::DECRYPT_AUTHENTICATION,
        Code::DecryptWireFormat => RuntimeDiagnosticStage::DECRYPT_WIRE_FORMAT,
        Code::DecryptMalformedContent => RuntimeDiagnosticStage::DECRYPT_MALFORMED_CONTENT,
        Code::DecryptSecretTree => RuntimeDiagnosticStage::DECRYPT_SECRET_TREE,
        Code::ValidationSignature => RuntimeDiagnosticStage::VALIDATION_SIGNATURE,
        Code::DecryptOwnMessage => RuntimeDiagnosticStage::DECRYPT_OWN_MESSAGE,
        Code::DecryptPastEpochUnavailable => RuntimeDiagnosticStage::DECRYPT_PAST_EPOCH_UNAVAILABLE,
        Code::ValidationWireFormat => RuntimeDiagnosticStage::VALIDATION_WIRE_FORMAT,
        Code::ValidationUnencryptedApplication => {
            RuntimeDiagnosticStage::VALIDATION_UNENCRYPTED_APPLICATION
        }
        Code::ValidationNonMemberApplication => {
            RuntimeDiagnosticStage::VALIDATION_NON_MEMBER_APPLICATION
        }
        Code::ValidationOther => RuntimeDiagnosticStage::VALIDATION_OTHER,
        Code::WireFormatPolicy => RuntimeDiagnosticStage::WIRE_FORMAT_POLICY,
        Code::GroupState => RuntimeDiagnosticStage::GROUP_STATE,
        Code::ProviderStorage => RuntimeDiagnosticStage::PROVIDER_STORAGE,
        Code::InvalidCommit => RuntimeDiagnosticStage::INVALID_COMMIT,
        Code::UnauthorizedExternalApplication => {
            RuntimeDiagnosticStage::UNAUTHORIZED_EXTERNAL_APPLICATION
        }
        Code::UnauthorizedExternalCommit => RuntimeDiagnosticStage::UNAUTHORIZED_EXTERNAL_COMMIT,
        Code::UnsupportedProposal => RuntimeDiagnosticStage::UNSUPPORTED_PROPOSAL,
        _ => RuntimeDiagnosticStage::OPENMLS_LIBRARY,
    }
}

pub fn runtime_invite_rejection_diagnostic_class(
    cause: facets_store::InviteAdmissionRejectionCause,
) -> RuntimeDiagnosticErrorClass {
    match cause {
        facets_store::InviteAdmissionRejectionCause::InviteRecordMissing => {
            RuntimeDiagnosticErrorClass::REJECTION_INVITE_RECORD_MISSING
        }
        facets_store::InviteAdmissionRejectionCause::LocalAccountNotPartyToInvite => {
            RuntimeDiagnosticErrorClass::REJECTION_LOCAL_ACCOUNT_NOT_PARTY
        }
        facets_store::InviteAdmissionRejectionCause::ConflictingRejectionEvidence => {
            RuntimeDiagnosticErrorClass::REJECTION_EVIDENCE_CONFLICT
        }
        facets_store::InviteAdmissionRejectionCause::InviterClaimNotApplicable => {
            RuntimeDiagnosticErrorClass::REJECTION_CLAIM_NOT_APPLICABLE
        }
        facets_store::InviteAdmissionRejectionCause::InviterAuthorityBindingMissing => {
            RuntimeDiagnosticErrorClass::REJECTION_AUTHORITY_BINDING_MISSING
        }
        facets_store::InviteAdmissionRejectionCause::InviterTrustQuarantined => {
            RuntimeDiagnosticErrorClass::REJECTION_INVITER_TRUST_QUARANTINED
        }
        facets_store::InviteAdmissionRejectionCause::InviterTrustPinMissing => {
            RuntimeDiagnosticErrorClass::REJECTION_INVITER_TRUST_PIN_MISSING
        }
        facets_store::InviteAdmissionRejectionCause::InvitationTimeUnavailable => {
            RuntimeDiagnosticErrorClass::REJECTION_INVITATION_TIME_UNAVAILABLE
        }
        facets_store::InviteAdmissionRejectionCause::SignedEnvelopeUnverified => {
            RuntimeDiagnosticErrorClass::REJECTION_SIGNED_ENVELOPE_UNVERIFIED
        }
        facets_store::InviteAdmissionRejectionCause::SignedEnvelopeBindingMismatch => {
            RuntimeDiagnosticErrorClass::REJECTION_SIGNED_ENVELOPE_BINDING_MISMATCH
        }
        facets_store::InviteAdmissionRejectionCause::RejectionSignatureUnverified => {
            RuntimeDiagnosticErrorClass::REJECTION_SIGNATURE_UNVERIFIED
        }
        facets_store::InviteAdmissionRejectionCause::RecipientUploadNotPermitted => {
            RuntimeDiagnosticErrorClass::REJECTION_RECIPIENT_UPLOAD_NOT_PERMITTED
        }
        facets_store::InviteAdmissionRejectionCause::UploadBindingMismatch => {
            RuntimeDiagnosticErrorClass::REJECTION_UPLOAD_BINDING_MISMATCH
        }
        facets_store::InviteAdmissionRejectionCause::InviterUploadMissing => {
            RuntimeDiagnosticErrorClass::REJECTION_INVITER_UPLOAD_MISSING
        }
        facets_store::InviteAdmissionRejectionCause::ClaimantParticipantMissing => {
            RuntimeDiagnosticErrorClass::REJECTION_CLAIMANT_PARTICIPANT_MISSING
        }
    }
}

pub fn runtime_cloud_session_refresh_proof_signing_diagnostic_class(
    error: &facets_crypto::CloudSessionRefreshProofSigningError,
) -> RuntimeDiagnosticErrorClass {
    match error {
        facets_crypto::CloudSessionRefreshProofSigningError::PayloadTypeInvalid => {
            RuntimeDiagnosticErrorClass::ACCOUNT_REFRESH_PAYLOAD_TYPE_INVALID
        }
        facets_crypto::CloudSessionRefreshProofSigningError::ProofVersionInvalid => {
            RuntimeDiagnosticErrorClass::ACCOUNT_REFRESH_PROOF_VERSION_INVALID
        }
        facets_crypto::CloudSessionRefreshProofSigningError::Serialize(error) => {
            crate::JsonFailureSite::AccountRefreshSerialization.class(error.classify())
        }
    }
}

pub fn runtime_vault_provider_diagnostic_class(
    class: facets_crypto::VaultProviderDiagnosticClass,
) -> RuntimeDiagnosticErrorClass {
    match class {
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockKeyRequired => {
            RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_KEY_REQUIRED
        }
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStageUnwrapPoisoned => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_STAGE_UNWRAP_POISONED,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStageCreatedKeyPoisoned => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_STAGE_CREATED_KEY_POISONED,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockTakeCreatedKeyPoisoned => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_TAKE_CREATED_KEY_POISONED,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockTakeUnwrapPoisoned => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_TAKE_UNWRAP_POISONED,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStagedDerivationMissing => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_STAGED_DERIVATION_MISSING,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStagedPeerMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_STAGED_PEER_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::ProviderStateUnavailable => {
            RuntimeDiagnosticErrorClass::PROVIDER_STATE_UNAVAILABLE
        }
        facets_crypto::VaultProviderDiagnosticClass::ProviderAccountMismatch => {
            RuntimeDiagnosticErrorClass::PROVIDER_ACCOUNT_MISMATCH
        }
        facets_crypto::VaultProviderDiagnosticClass::ProviderKindMismatch => {
            RuntimeDiagnosticErrorClass::PROVIDER_KIND_MISMATCH
        }
        facets_crypto::VaultProviderDiagnosticClass::ProviderPortabilityMismatch => {
            RuntimeDiagnosticErrorClass::PROVIDER_PORTABILITY_MISMATCH
        }
        facets_crypto::VaultProviderDiagnosticClass::WrapMetadataInvalid => {
            RuntimeDiagnosticErrorClass::WRAP_METADATA_INVALID
        }
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockKeyMissing => {
            RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_KEY_MISSING
        }
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidByte => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PUBLIC_KEY_BASE64_INVALID_BYTE,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidLength => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PUBLIC_KEY_BASE64_INVALID_LENGTH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidLastSymbol => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PUBLIC_KEY_BASE64_INVALID_LAST_SYMBOL,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyBase64InvalidPadding => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PUBLIC_KEY_BASE64_INVALID_PADDING,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyLengthInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PUBLIC_KEY_LENGTH_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyPrefixInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PUBLIC_KEY_PREFIX_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockPublicKeyCurveInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PUBLIC_KEY_CURVE_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockRetainedPublicKeyCurveInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_RETAINED_PUBLIC_KEY_CURVE_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockSecretInvalid => {
            RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_SECRET_INVALID
        }
        facets_crypto::VaultProviderDiagnosticClass::BackgroundOpenKeyShapeInvalid => {
            RuntimeDiagnosticErrorClass::BACKGROUND_OPEN_KEY_SHAPE_INVALID
        }
        facets_crypto::VaultProviderDiagnosticClass::BackgroundOpenWrapKindInvalid => {
            RuntimeDiagnosticErrorClass::BACKGROUND_OPEN_WRAP_KIND_INVALID
        }
        facets_crypto::VaultProviderDiagnosticClass::UnavailableProviderContext => RuntimeDiagnosticErrorClass::UNAVAILABLE_PROVIDER_CONTEXT,
        facets_crypto::VaultProviderDiagnosticClass::UnavailableProviderProvision => RuntimeDiagnosticErrorClass::UNAVAILABLE_PROVIDER_PROVISION,
        facets_crypto::VaultProviderDiagnosticClass::UnavailableProviderUnwrap => RuntimeDiagnosticErrorClass::UNAVAILABLE_PROVIDER_UNWRAP,
        facets_crypto::VaultProviderDiagnosticClass::WrapEncryptKeyUnavailable => RuntimeDiagnosticErrorClass::WRAP_ENCRYPT_KEY_UNAVAILABLE,
        facets_crypto::VaultProviderDiagnosticClass::WrapDecryptKeyUnavailable => RuntimeDiagnosticErrorClass::WRAP_DECRYPT_KEY_UNAVAILABLE,
        facets_crypto::VaultProviderDiagnosticClass::WrappedRootHeaderTruncated => RuntimeDiagnosticErrorClass::WRAPPED_ROOT_HEADER_TRUNCATED,
        facets_crypto::VaultProviderDiagnosticClass::WrappedRootLengthInvalid => RuntimeDiagnosticErrorClass::WRAPPED_ROOT_LENGTH_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::WrapMetadataJsonIo => RuntimeDiagnosticErrorClass::WRAP_METADATA_JSON_IO,
        facets_crypto::VaultProviderDiagnosticClass::WrapMetadataJsonSyntax => RuntimeDiagnosticErrorClass::WRAP_METADATA_JSON_SYNTAX,
        facets_crypto::VaultProviderDiagnosticClass::WrapMetadataJsonData => RuntimeDiagnosticErrorClass::WRAP_METADATA_JSON_DATA,
        facets_crypto::VaultProviderDiagnosticClass::WrapMetadataJsonEof => RuntimeDiagnosticErrorClass::WRAP_METADATA_JSON_EOF,
        facets_crypto::VaultProviderDiagnosticClass::WrapPlatformKeyIdMissing => RuntimeDiagnosticErrorClass::WRAP_PLATFORM_KEY_ID_MISSING,
        facets_crypto::VaultProviderDiagnosticClass::WrapPlatformEphemeralKeyMissing => RuntimeDiagnosticErrorClass::WRAP_PLATFORM_EPHEMERAL_KEY_MISSING,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidByte => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_BASE64_INVALID_BYTE,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidLength => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_BASE64_INVALID_LENGTH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidLastSymbol => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_BASE64_INVALID_LAST_SYMBOL,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyBase64InvalidPadding => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_BASE64_INVALID_PADDING,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyLengthInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_LENGTH_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyPrefixInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_PREFIX_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPublicKeyCurveInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_PUBLIC_KEY_CURVE_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryBindingMacCreateKeyUnavailable => RuntimeDiagnosticErrorClass::RECOVERY_BINDING_MAC_CREATE_KEY_UNAVAILABLE,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryBindingMacVerifyKeyUnavailable => RuntimeDiagnosticErrorClass::RECOVERY_BINDING_MAC_VERIFY_KEY_UNAVAILABLE,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryBindingProviderKindMismatch => RuntimeDiagnosticErrorClass::RECOVERY_BINDING_PROVIDER_KIND_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryBindingPortabilityMismatch => RuntimeDiagnosticErrorClass::RECOVERY_BINDING_PORTABILITY_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataVaultIdBlank => RuntimeDiagnosticErrorClass::RECOVERY_METADATA_VAULT_ID_BLANK,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataWrapIdMismatch => RuntimeDiagnosticErrorClass::RECOVERY_METADATA_WRAP_ID_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataGenerationZero => RuntimeDiagnosticErrorClass::RECOVERY_METADATA_GENERATION_ZERO,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataJsonIo => RuntimeDiagnosticErrorClass::RECOVERY_METADATA_JSON_IO,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataJsonSyntax => RuntimeDiagnosticErrorClass::RECOVERY_METADATA_JSON_SYNTAX,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataJsonData => RuntimeDiagnosticErrorClass::RECOVERY_METADATA_JSON_DATA,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataJsonEof => RuntimeDiagnosticErrorClass::RECOVERY_METADATA_JSON_EOF,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryMetadataLineageMissing => RuntimeDiagnosticErrorClass::RECOVERY_METADATA_LINEAGE_MISSING,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockKeyIdBlank => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_KEY_ID_BLANK,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockKeyIdTooLong => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_KEY_ID_TOO_LONG,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockKeyIdControlCharacter => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_KEY_ID_CONTROL_CHARACTER,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapProviderKindMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_PROVIDER_KIND_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapPortabilityMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_PORTABILITY_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonIo => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_METADATA_JSON_IO,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonSyntax => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_METADATA_JSON_SYNTAX,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonData => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_METADATA_JSON_DATA,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockWrapMetadataJsonEof => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_WRAP_METADATA_JSON_EOF,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockProofPeerMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PROOF_PEER_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockProofSecretMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PROOF_SECRET_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockContextReadPoisoned => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CONTEXT_READ_POISONED,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockContextWritePoisoned => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CONTEXT_WRITE_POISONED,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockContextAccountRequired => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CONTEXT_ACCOUNT_REQUIRED,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockContextDeviceRequired => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CONTEXT_DEVICE_REQUIRED,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockProvisionAccountMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_PROVISION_ACCOUNT_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapAccountMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_UNWRAP_ACCOUNT_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseIo => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CREATED_RESPONSE_IO,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseSyntax => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CREATED_RESPONSE_SYNTAX,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseData => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CREATED_RESPONSE_DATA,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedResponseEof => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CREATED_RESPONSE_EOF,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseIo => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_UNWRAP_RESPONSE_IO,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseSyntax => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_UNWRAP_RESPONSE_SYNTAX,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseData => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_UNWRAP_RESPONSE_DATA,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockUnwrapResponseEof => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_UNWRAP_RESPONSE_EOF,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseIo => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CHALLENGE_RESPONSE_IO,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseSyntax => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CHALLENGE_RESPONSE_SYNTAX,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseData => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CHALLENGE_RESPONSE_DATA,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockChallengeResponseEof => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CHALLENGE_RESPONSE_EOF,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockCreatedKeyIdMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_CREATED_KEY_ID_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidByte => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_BASE64_INVALID_BYTE,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidLength => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_BASE64_INVALID_LENGTH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidLastSymbol => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_BASE64_INVALID_LAST_SYMBOL,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyBase64InvalidPadding => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_BASE64_INVALID_PADDING,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyLengthInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_LENGTH_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyPrefixInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_PREFIX_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerPublicKeyCurveInvalid => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_PEER_PUBLIC_KEY_CURVE_INVALID,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerKeyIdMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_KEY_ID_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerPeerMismatch => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_PEER_MISMATCH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidByte => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_SECRET_INVALID_BYTE,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidLength => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_SECRET_INVALID_LENGTH,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidLastSymbol => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_SECRET_INVALID_LAST_SYMBOL,
        facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockAnswerSecretInvalidPadding => RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_ANSWER_SECRET_INVALID_PADDING,
        facets_crypto::VaultProviderDiagnosticClass::WrappedRootSuiteUnknown => {
            RuntimeDiagnosticErrorClass::WRAPPED_ROOT_SUITE_UNKNOWN
        }
        facets_crypto::VaultProviderDiagnosticClass::LocalRootShapeInvalid => {
            RuntimeDiagnosticErrorClass::LOCAL_ROOT_SHAPE_INVALID
        }
        facets_crypto::VaultProviderDiagnosticClass::WrapEncryptionFailed => {
            RuntimeDiagnosticErrorClass::WRAP_ENCRYPTION_FAILED
        }
        facets_crypto::VaultProviderDiagnosticClass::WrapDecryptionFailed => {
            RuntimeDiagnosticErrorClass::WRAP_DECRYPTION_FAILED
        }
        facets_crypto::VaultProviderDiagnosticClass::WrappedRootSuiteMismatch => {
            RuntimeDiagnosticErrorClass::WRAPPED_ROOT_SUITE_MISMATCH
        }
        facets_crypto::VaultProviderDiagnosticClass::WrappedRootFormatUnsupported => {
            RuntimeDiagnosticErrorClass::WRAPPED_ROOT_FORMAT_UNSUPPORTED
        }
        facets_crypto::VaultProviderDiagnosticClass::RecoveryWrapBindingMismatch => {
            RuntimeDiagnosticErrorClass::RECOVERY_WRAP_BINDING_MISMATCH
        }
        facets_crypto::VaultProviderDiagnosticClass::RecoveryWrapSuiteInvalid => {
            RuntimeDiagnosticErrorClass::RECOVERY_WRAP_SUITE_INVALID
        }
        facets_crypto::VaultProviderDiagnosticClass::UnknownProviderKind => {
            RuntimeDiagnosticErrorClass::UNKNOWN_PROVIDER_KIND
        }
        facets_crypto::VaultProviderDiagnosticClass::UnknownPortabilityClass => {
            RuntimeDiagnosticErrorClass::UNKNOWN_PORTABILITY_CLASS
        }
        facets_crypto::VaultProviderDiagnosticClass::ProviderContextFixed => {
            RuntimeDiagnosticErrorClass::PROVIDER_CONTEXT_FIXED
        }
        facets_crypto::VaultProviderDiagnosticClass::RecoveryProviderProvisionUnsupported => {
            RuntimeDiagnosticErrorClass::RECOVERY_PROVIDER_PROVISION_UNSUPPORTED
        }
        facets_crypto::VaultProviderDiagnosticClass::VaultBindingMismatch => {
            RuntimeDiagnosticErrorClass::VAULT_BINDING_MISMATCH
        }
        facets_crypto::VaultProviderDiagnosticClass::AccountBindingMismatch => {
            RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_MISMATCH
        }
        facets_crypto::VaultProviderDiagnosticClass::DeviceBindingMismatch => {
            RuntimeDiagnosticErrorClass::DEVICE_BINDING_MISMATCH
        }
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseInvalid => {
            RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_INVALID
        }
        facets_crypto::VaultProviderDiagnosticClass::RecoveryProviderSeedUnavailable => {
            RuntimeDiagnosticErrorClass::RECOVERY_PROVIDER_SEED_UNAVAILABLE
        }
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhrasePublicKeyUnavailable => {
            RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_PUBLIC_KEY_UNAVAILABLE
        }
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseXWingKeyUnavailable => {
            RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_XWING_KEY_UNAVAILABLE
        }
        facets_crypto::VaultProviderDiagnosticClass::ProviderUnavailable => {
            RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE
        }
        facets_crypto::VaultProviderDiagnosticClass::EmptyLocalRoot => {
            RuntimeDiagnosticErrorClass::EMPTY_LOCAL_ROOT
        }
        facets_crypto::VaultProviderDiagnosticClass::EmptyWrappedRoot => {
            RuntimeDiagnosticErrorClass::EMPTY_WRAPPED_ROOT
        }
        facets_crypto::VaultProviderDiagnosticClass::TestWrapMetadataJsonIo => RuntimeDiagnosticErrorClass::TEST_WRAP_METADATA_JSON_IO,
        facets_crypto::VaultProviderDiagnosticClass::TestWrapMetadataJsonSyntax => RuntimeDiagnosticErrorClass::TEST_WRAP_METADATA_JSON_SYNTAX,
        facets_crypto::VaultProviderDiagnosticClass::TestWrapMetadataJsonData => RuntimeDiagnosticErrorClass::TEST_WRAP_METADATA_JSON_DATA,
        facets_crypto::VaultProviderDiagnosticClass::TestWrapMetadataJsonEof => RuntimeDiagnosticErrorClass::TEST_WRAP_METADATA_JSON_EOF,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseBadWordCount => RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_BAD_WORD_COUNT,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseUnknownWord => RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_UNKNOWN_WORD,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseBadEntropyBitCount => RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_BAD_ENTROPY_BIT_COUNT,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseInvalidChecksum => RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_INVALID_CHECKSUM,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseAmbiguousLanguages => RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_AMBIGUOUS_LANGUAGES,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseNormalizationFailed => RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_NORMALIZATION_FAILED,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseRenderingFailed => RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_RENDERING_FAILED,
        facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseRestoreShapeInvalid => RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_RESTORE_SHAPE_INVALID,
    }
}

pub fn runtime_sync_access_error_class(
    error: &RuntimeStoreAccessError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        RuntimeStoreAccessError::Store(error) => runtime_sync_store_error_class(error),
        RuntimeStoreAccessError::LocalStoreNotOpen { .. } => {
            runtime_sync_store_error_class(&StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            })
        }
        RuntimeStoreAccessError::SyncGateFailed { reason, .. } => reason.diagnostic_class(),
    }
}

fn runtime_store_unavailable_cause_class(
    cause: facets_store::StoreUnavailableCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
        facets_store::StoreUnavailableCause::Direct => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_STORE_UNAVAILABLE
        }
        facets_store::StoreUnavailableCause::SqliteBusy => {
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE_SQLITE_BUSY
        }
        facets_store::StoreUnavailableCause::SqliteLocked => {
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE_SQLITE_LOCKED
        }
        facets_store::StoreUnavailableCause::ProcessLock(failure) => {
            IoFailureSite::StoreUnavailableProcessLock.class(failure)
        }
    }
}
fn runtime_store_sync_gate_cause_class(
    reason: facets_store::SyncGateReason,
    cause: &facets_store::StoreSyncGateCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
 facets_store::StoreSyncGateCause::Direct => runtime_store_gate_diagnostic_class(reason),
 facets_store::StoreSyncGateCause::DocumentReceiptShape(error) => EnvelopeShapeFailureSite::StoreOutboxReceiptShape.class(*error),
 facets_store::StoreSyncGateCause::OutboxInsert { .. } => match reason {
  facets_store::SyncGateReason::DuplicateLocator => crate::RuntimeDiagnosticErrorClass::STORE_OUTBOX_INSERT_DUPLICATE_AFTER_FAILURE,
  facets_store::SyncGateReason::StorageWriteFailed => crate::RuntimeDiagnosticErrorClass::STORE_OUTBOX_INSERT_WRITE_FAILED,
  facets_store::SyncGateReason::StorageInspectionFailed => crate::RuntimeDiagnosticErrorClass::STORE_OUTBOX_INSERT_INSPECTION_FAILED,
  reason @ (facets_store::SyncGateReason::DocumentLaneReceiptEnvelopeShapeInvalid|facets_store::SyncGateReason::DocumentLaneReceiptRetainedPublicationInvalid|facets_store::SyncGateReason::DocumentArriving|facets_store::SyncGateReason::DocumentFull|facets_store::SyncGateReason::DocumentsNotYetAvailable|facets_store::SyncGateReason::PublicAuthorityMismatch|facets_store::SyncGateReason::SpaceClosed|facets_store::SyncGateReason::SpaceClosing|facets_store::SyncGateReason::SpaceClosureArtifactConflict|facets_store::SyncGateReason::SpaceJoining|facets_store::SyncGateReason::TerminalCommitAppliedPathDenied) => runtime_store_gate_diagnostic_class(reason),
 }
}
}

pub fn runtime_sync_store_error_class(error: &StoreError) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        StoreError::StoreUnavailable { cause, .. } => runtime_store_unavailable_cause_class(*cause),
        StoreError::SyncGateFailed { reason, cause } => runtime_store_sync_gate_cause_class(*reason, cause),
        StoreError::InvalidInviteAdmissionState { cause } => runtime_store_invite_state_cause_class(cause),
        StoreError::InvalidSpaceAuthorityState { cause } => runtime_store_space_authority_cause_class(cause),
        StoreError::InvalidEnvelope { cause } => runtime_store_envelope_cause_class(cause),
        StoreError::InvalidAuthorityState { cause } => runtime_store_sync_authority_cause_class(*cause),
        StoreError::InvalidFileMaterializationState { cause } => runtime_store_file_materialization_cause_class(*cause),
        StoreError::Validation(facets_store::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid { cause }) => runtime_store_opaque_baseline_sequence_cause_class(*cause),
        StoreError::InvalidVaultAuthorityState { cause } => runtime_store_vault_authority_cause_class(*cause),
        error @ (StoreError::InvalidKeyingStateCrypto(_)
            | StoreError::InvalidEnvelopeScopeClosedNotice(_)
            | StoreError::InvalidFileMaterializationStateB2CleanupEnvelope(_)
            | StoreError::InvalidFileMaterializationStateB2SpaceNamespace(_)
            | StoreError::InvalidSpaceAuthorityStateScopeClosedNotice(_)
            | StoreError::InvalidInviteAdmissionStateCrypto(_)
            | StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial(_)
            | StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage(_)) => crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error),
        StoreError::EncryptionUnavailable { cause } => {
            runtime_store_encryption_unavailable_cause_class(*cause)
        }
        StoreError::SchemaMigrationHistoryInvalid { cause } => {
            runtime_store_schema_history_cause_class(*cause)
        }
        StoreError::InvalidClerkKeyHistoryState { cause } => {
            runtime_store_clerk_key_history_cause_class(*cause)
        }
        error @ (StoreError::EmptyFileId
        | StoreError::EmptyRevisionId
        | StoreError::EmptyVaultId
        | StoreError::EmptyAccountSubject
        | StoreError::InvalidAccountSubject
        | StoreError::EmptyDeviceBindingId
        | StoreError::EmptyWrapId
        | StoreError::EmptyWrappedRoot
        | StoreError::EmptySpaceId
        | StoreError::EmptyScopeId
        | StoreError::EmptyStreamId
        | StoreError::ScopeIdTooLong
        | StoreError::StreamIdTooLong
        | StoreError::EmptyParticipantId
        | StoreError::EmptyDeviceId
        | StoreError::EmptyUpdate
        | StoreError::SyncPayloadTooLarge
        | StoreError::EmptyClientMutationId
        | StoreError::ClientMutationConflict
        | StoreError::EmptyEncryptionKey
        | StoreError::InvalidEncryptionKey
        | StoreError::RetainedPublicationMismatch
        | StoreError::DeletedSurfaceStream
        | StoreError::SyncLaneWindowExhausted
        | StoreError::SyncSparseReceiptLimitExceeded
        | StoreError::HeadAttestationCoverageExceeded
        | StoreError::JoinerBaselineCoverageInvalid
        | StoreError::InvalidKeyingState
        | StoreError::DocumentLaneAuthorityGap(..)
        | StoreError::RelayHistoryReplaced
        | StoreError::InvalidFileAuthorityState
        | StoreError::InvalidSpaceMembershipState
        | StoreError::InvalidSpaceRole
        | StoreError::InvalidSpaceBillingState
        | StoreError::InvalidSpaceDeviceState
        | StoreError::InvalidTrustPinState
        | StoreError::InvalidLocalAccountState
        | StoreError::LocalAccountBootstrapConflict
        | StoreError::DeviceRetired(..)
        | StoreError::SequenceConflict { .. }
        | StoreError::NumericRange { .. }
        | StoreError::SchemaRebaselineRequired
        | StoreError::SchemaMigrationManifestInvalid
        | StoreError::SchemaMigrationVersionTooNew
        | StoreError::StoreAlreadyExists
        | StoreError::StoreMissing
        | StoreError::ProjectOutsideSpace
        | StoreError::Sqlite(..)
        | StoreError::Validation(..)
        | StoreError::Serialization(..)
        | StoreError::Filesystem { .. }
        | StoreError::TimeFormat
        | StoreError::InvariantViolation(..)) => runtime_sync_store_error_public_class(error),
    }
}

pub fn runtime_sync_store_error_public_class(
    error: &StoreError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        error @ (StoreError::InvalidKeyingStateCrypto(_)
            | StoreError::InvalidEnvelopeScopeClosedNotice(_)
            | StoreError::InvalidFileMaterializationStateB2CleanupEnvelope(_)
            | StoreError::InvalidFileMaterializationStateB2SpaceNamespace(_)
            | StoreError::InvalidSpaceAuthorityStateScopeClosedNotice(_)
            | StoreError::InvalidInviteAdmissionStateCrypto(_)
            | StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial(_)
            | StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage(_)) => runtime_sync_store_error_public_class(&error.public_parent()),
        StoreError::EmptyFileId
        | StoreError::EmptyRevisionId
        | StoreError::EmptyVaultId
        | StoreError::EmptyAccountSubject
        | StoreError::InvalidAccountSubject
        | StoreError::EmptyDeviceBindingId
        | StoreError::EmptyWrapId
        | StoreError::EmptyWrappedRoot
        | StoreError::EmptySpaceId
        | StoreError::EmptyScopeId
        | StoreError::EmptyStreamId
        | StoreError::ScopeIdTooLong
        | StoreError::StreamIdTooLong
        | StoreError::EmptyParticipantId
        | StoreError::EmptyDeviceId
        | StoreError::EmptyUpdate
        | StoreError::SyncPayloadTooLarge
        | StoreError::EmptyClientMutationId => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_FIELD
        }
        StoreError::ClientMutationConflict => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_CLIENT_MUTATION_CONFLICT
        }
        StoreError::EmptyEncryptionKey
        | StoreError::EncryptionUnavailable { .. }
        | StoreError::InvalidEncryptionKey => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_ENCRYPTION_STATE
        }
        StoreError::InvalidEnvelope { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_ENVELOPE
        }
        StoreError::SyncGateFailed { reason, .. } => {
            crate::diagnostics::runtime_store_gate_diagnostic_class(*reason)
        }
        StoreError::RetainedPublicationMismatch => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_RETAINED_PUBLICATION_MISMATCH
        }
        StoreError::DeletedSurfaceStream => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_DELETED_SURFACE_STREAM
        }
        StoreError::SyncLaneWindowExhausted => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_LANE_WINDOW_EXHAUSTED
        }
        StoreError::SyncSparseReceiptLimitExceeded => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_SPARSE_RECEIPT_LIMIT_EXCEEDED
        }
        StoreError::HeadAttestationCoverageExceeded => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_HEAD_ATTESTATION_COVERAGE_EXCEEDED
        }
        StoreError::JoinerBaselineCoverageInvalid => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_JOINER_BASELINE_COVERAGE_INVALID
        }
        StoreError::InvalidKeyingState => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_KEYING_STATE
        }
        StoreError::InvalidAuthorityState { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_AUTHORITY_STATE
        }
        StoreError::DocumentLaneAuthorityGap(gap) => {
            runtime_document_lane_authority_gap_class(*gap)
        }
        StoreError::RelayHistoryReplaced => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_RELAY_HISTORY_REPLACED
        }
        StoreError::InvalidFileMaterializationState { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_FILE_MATERIALIZATION_STATE
        }
        StoreError::InvalidFileAuthorityState => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_FILE_AUTHORITY_STATE
        }
        StoreError::InvalidSpaceAuthorityState { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_SPACE_AUTHORITY_STATE
        }
        StoreError::InvalidSpaceMembershipState => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_SPACE_MEMBERSHIP_STATE
        }
        StoreError::InvalidSpaceRole => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_SPACE_ROLE
        }
        StoreError::InvalidSpaceBillingState => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_SPACE_BILLING_STATE
        }
        StoreError::InvalidSpaceDeviceState => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_SPACE_DEVICE_STATE
        }
        StoreError::InvalidInviteAdmissionState { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_INVITE_ADMISSION_STATE
        }
        StoreError::InvalidTrustPinState => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_TRUST_PIN_STATE
        }
        StoreError::InvalidClerkKeyHistoryState { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_CLERK_KEY_HISTORY_STATE
        }
        StoreError::InvalidLocalAccountState | StoreError::LocalAccountBootstrapConflict => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_LOCAL_ACCOUNT_STATE
        }
        StoreError::InvalidVaultAuthorityState { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_VAULT_AUTHORITY_STATE
        }
        StoreError::DeviceRetired(reason) => {
            crate::runtime_foundation::runtime_store_failure_vocabulary::device_retirement_diagnostic_class(*reason)
        }
        StoreError::SequenceConflict { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_SEQUENCE_CONFLICT
        }
        StoreError::SchemaRebaselineRequired => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_SCHEMA_REBASELINE_REQUIRED
        }
        StoreError::SchemaMigrationManifestInvalid => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_SCHEMA_MIGRATION_MANIFEST_INVALID
        }
        StoreError::SchemaMigrationHistoryInvalid { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_SCHEMA_MIGRATION_HISTORY_INVALID
        }
        StoreError::SchemaMigrationVersionTooNew => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_SCHEMA_MIGRATION_VERSION_TOO_NEW
        }
        StoreError::StoreAlreadyExists => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_STORE_ALREADY_EXISTS
        }
        StoreError::StoreMissing => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_STORE_MISSING,
        StoreError::StoreUnavailable { .. } => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_STORE_UNAVAILABLE
        }
        StoreError::ProjectOutsideSpace => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_STORAGE,
        error @ (StoreError::Validation(_) | StoreError::Serialization(_) | StoreError::Filesystem { .. } | StoreError::TimeFormat | StoreError::InvariantViolation(_)) => crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error),
        StoreError::Sqlite(failure, ..) => SqliteFailureSite::ReplaySinkSqlite.class(*failure),
        error @ StoreError::NumericRange { .. } => crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error),
    }
}

fn runtime_store_opaque_baseline_sequence_cause_class(
    cause: facets_store::StoreOpaqueBaselineSequenceCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {facets_store::StoreOpaqueBaselineSequenceCause::Direct => crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION_OPAQUE_UPDATE_BASELINE_PREFIX_INVALID,facets_store::StoreOpaqueBaselineSequenceCause::Missing => crate::RuntimeDiagnosticErrorClass::STORE_OPAQUE_BASELINE_SEQUENCE_MISSING,facets_store::StoreOpaqueBaselineSequenceCause::Empty => crate::RuntimeDiagnosticErrorClass::STORE_OPAQUE_BASELINE_SEQUENCE_EMPTY,facets_store::StoreOpaqueBaselineSequenceCause::InvalidDigit => crate::RuntimeDiagnosticErrorClass::STORE_OPAQUE_BASELINE_SEQUENCE_INVALID_DIGIT,facets_store::StoreOpaqueBaselineSequenceCause::PositiveOverflow => crate::RuntimeDiagnosticErrorClass::STORE_OPAQUE_BASELINE_SEQUENCE_POSITIVE_OVERFLOW,facets_store::StoreOpaqueBaselineSequenceCause::NegativeOverflow => crate::RuntimeDiagnosticErrorClass::STORE_OPAQUE_BASELINE_SEQUENCE_NEGATIVE_OVERFLOW,facets_store::StoreOpaqueBaselineSequenceCause::ParseZero => crate::RuntimeDiagnosticErrorClass::STORE_OPAQUE_BASELINE_SEQUENCE_PARSE_ZERO,facets_store::StoreOpaqueBaselineSequenceCause::UnknownParse => crate::RuntimeDiagnosticErrorClass::STORE_OPAQUE_BASELINE_SEQUENCE_UNKNOWN_PARSE,facets_store::StoreOpaqueBaselineSequenceCause::Zero => crate::RuntimeDiagnosticErrorClass::STORE_OPAQUE_BASELINE_SEQUENCE_ZERO,}
}

fn runtime_store_file_materialization_cause_class(
    cause: facets_store::StoreFileMaterializationCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
        facets_store::StoreFileMaterializationCause::Direct => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_FILE_MATERIALIZATION_STATE
        }
        facets_store::StoreFileMaterializationCause::SignedCleanupRequestDecode(category) => {
            crate::JsonFailureSite::StoreFileMaterializationSignedCleanupRequestDecode
                .class(category)
        }
        facets_store::StoreFileMaterializationCause::CleanupEnvelopeDecode(category) => {
            crate::JsonFailureSite::StoreFileMaterializationCleanupEnvelopeDecode.class(category)
        }
    }
}

fn runtime_store_sync_authority_cause_class(
    cause: facets_store::StoreSyncAuthorityCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {facets_store::StoreSyncAuthorityCause::DeviceGrantHistoryDuplicateGrant => crate::RuntimeDiagnosticErrorClass::STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_DUPLICATE_GRANT,facets_store::StoreSyncAuthorityCause::DeviceGrantHistoryAccountMismatch => crate::RuntimeDiagnosticErrorClass::STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_ACCOUNT_MISMATCH,facets_store::StoreSyncAuthorityCause::DeviceGrantHistoryBindingMismatch => crate::RuntimeDiagnosticErrorClass::STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_BINDING_MISMATCH,facets_store::StoreSyncAuthorityCause::DeviceGrantHistoryDeviceIntervalsOverlap => crate::RuntimeDiagnosticErrorClass::STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_DEVICE_INTERVALS_OVERLAP,facets_store::StoreSyncAuthorityCause::DeviceGrantHistoryBindingIntervalsOverlap => crate::RuntimeDiagnosticErrorClass::STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_BINDING_INTERVALS_OVERLAP,facets_store::StoreSyncAuthorityCause::DeviceGrantHistorySigningKeyIntervalsOverlap => crate::RuntimeDiagnosticErrorClass::STORE_SYNC_AUTHORITY_DEVICE_GRANT_HISTORY_SIGNING_KEY_INTERVALS_OVERLAP,facets_store::StoreSyncAuthorityCause::Direct => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_AUTHORITY_STATE,facets_store::StoreSyncAuthorityCause::FrontierMetadataEncode(failure) => crate::JsonFailureSite::StoreSyncAuthorityFrontierMetadataEncode.class(failure),facets_store::StoreSyncAuthorityCause::ParticipantRoleHistoryEncode(failure) => crate::JsonFailureSite::StoreSyncAuthorityParticipantRoleHistoryEncode.class(failure),facets_store::StoreSyncAuthorityCause::ParticipantRoleHistoryDecode(failure) => crate::JsonFailureSite::StoreSyncAuthorityParticipantRoleHistoryDecode.class(failure),facets_store::StoreSyncAuthorityCause::OutboxYdocRangeMerge(failure) => YdocReadFailureSite::StoreSyncAuthorityOutboxYdocRangeMerge.class(JsonFailureSite::StoreSyncAuthorityOutboxYdocRangeMergeInvalidJson, failure),}
}

pub fn runtime_structure_snapshot_v2_codec_error_class(
    error: &facets_store::StructureSnapshotV2CodecError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        facets_store::StructureSnapshotV2CodecError::WrongSchema => {
            crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_WRONG_SCHEMA
        }
        facets_store::StructureSnapshotV2CodecError::ScopeMismatch => {
            crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_SCOPE_MISMATCH
        }
        facets_store::StructureSnapshotV2CodecError::ZeroEpoch => {
            crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_ZERO_EPOCH
        }
        facets_store::StructureSnapshotV2CodecError::EpochMismatch => {
            crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_EPOCH_MISMATCH
        }
        facets_store::StructureSnapshotV2CodecError::InvalidGeneration => {
            crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_INVALID_GENERATION
        }
        facets_store::StructureSnapshotV2CodecError::InvalidProject => {
            crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_INVALID_PROJECT
        }
        facets_store::StructureSnapshotV2CodecError::InvalidBinding => {
            crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_INVALID_BINDING
        }
        facets_store::StructureSnapshotV2CodecError::DuplicateBinding => {
            crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_DUPLICATE_BINDING
        }
        facets_store::StructureSnapshotV2CodecError::InvalidDocumentSet => {
            crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_INVALID_DOCUMENT_SET
        }
        facets_store::StructureSnapshotV2CodecError::Malformed { cause } => match cause {
            facets_store::StructureSnapshotV2MalformedCause::Direct => {
                crate::RuntimeDiagnosticErrorClass::STRUCTURE_SNAPSHOT_CODEC_MALFORMED_DIRECT
            }
            facets_store::StructureSnapshotV2MalformedCause::Encode(category) => {
                crate::JsonFailureSite::StructureSnapshotCodecMalformedEncode.class(*category)
            }
            facets_store::StructureSnapshotV2MalformedCause::Decode(category) => {
                crate::JsonFailureSite::StructureSnapshotCodecMalformedDecode.class(*category)
            }
            facets_store::StructureSnapshotV2MalformedCause::ClaimedCarrierDecode(category) => {
                crate::JsonFailureSite::StructureSnapshotCodecMalformedClaimedCarrierDecode
                    .class(*category)
            }
        },
    }
}

pub fn runtime_store_envelope_source_cause(
    cause: &facets_store::StoreEnvelopeCause,
) -> Option<crate::RuntimeDiagnosticErrorClass> {
    match cause {
        facets_store::StoreEnvelopeCause::JoinBundleSeal(error) => {
            Some(runtime_document_join_bundle_error_class(error))
        }
        facets_store::StoreEnvelopeCause::SnapshotSurfaceBindingValidation(error) => {
            Some(runtime_structure_snapshot_v2_codec_error_class(error))
        }
        facets_store::StoreEnvelopeCause::SpaceStructureReplayValidation(error) => {
            Some(runtime_sync_store_error_class(error))
        }
        facets_store::StoreEnvelopeCause::RouteReceiptBodyCanonical(error) => {
            Some(runtime_envelope_crypto_error_class(error))
        }
        facets_store::StoreEnvelopeCause::RouteReceiptContentIdentity(error) => {
            Some(runtime_envelope_crypto_error_class(error))
        }
        facets_store::StoreEnvelopeCause::ConfirmLaneContentIdentity(error) => {
            Some(runtime_envelope_crypto_error_class(error))
        }
        facets_store::StoreEnvelopeCause::HostInitialControlHeader(_) => None,
        facets_store::StoreEnvelopeCause::MembershipTransitionHeader(_) => None,
        facets_store::StoreEnvelopeCause::CandidateStageHeader(_) => None,
        facets_store::StoreEnvelopeCause::CandidateDiscardHeader(_) => None,
        facets_store::StoreEnvelopeCause::StructurePublicationFold(_) => None,
        facets_store::StoreEnvelopeCause::InstalledStructureCarrier(_) => None,
        facets_store::StoreEnvelopeCause::RetainedProjectionCarrier(_) => None,
        facets_store::StoreEnvelopeCause::NewSyncOutboxShape(_) => None,
        facets_store::StoreEnvelopeCause::NewDocumentOutboxShape(_) => None,
        facets_store::StoreEnvelopeCause::NewDocumentOutboxHeader(_) => None,
        facets_store::StoreEnvelopeCause::ComposedYdocRead(_) => None,
        facets_store::StoreEnvelopeCause::AdvanceWriterClocksRead(_) => None,
        facets_store::StoreEnvelopeCause::DocumentFileUseRead(_) => None,
        facets_store::StoreEnvelopeCause::EpochTransitionHeader(_) => None,
        facets_store::StoreEnvelopeCause::RouteReceiptHeader(_) => None,
        facets_store::StoreEnvelopeCause::ReplayedPublicationShape(_) => None,
        facets_store::StoreEnvelopeCause::ConfirmLaneHeader(_) => None,
        facets_store::StoreEnvelopeCause::ClaimedNativeShape(_) => None,
        facets_store::StoreEnvelopeCause::ClaimedNativeHeader(_) => None,
        facets_store::StoreEnvelopeCause::ClaimedDocumentShape(_) => None,
        facets_store::StoreEnvelopeCause::ClaimedDocumentHeader(_) => None,
        facets_store::StoreEnvelopeCause::ReservedOutboxHeader(_) => None,
        facets_store::StoreEnvelopeCause::OutboxEnvelopeEncode(_) => None,
        facets_store::StoreEnvelopeCause::InsertOutboxHeader(_) => None,
        facets_store::StoreEnvelopeCause::BoundedYdocRead(_) => None,
        facets_store::StoreEnvelopeCause::DocumentSearchRead(_) => None,
        facets_store::StoreEnvelopeCause::FilesJoinStateJsonDecode(_) => None,
        facets_store::StoreEnvelopeCause::FilesOperationPayloadEncode(_) => None,
        facets_store::StoreEnvelopeCause::FilesOperationRebindPayloadDecode(_) => None,
        facets_store::StoreEnvelopeCause::SpaceStructureReplayJsonDecode(_) => None,
        facets_store::StoreEnvelopeCause::Direct => None,
    }
}

pub fn runtime_store_space_authority_source_cause(
    cause: &facets_store::StoreSpaceAuthorityCause,
) -> Option<crate::RuntimeDiagnosticErrorClass> {
    match cause {
        facets_store::StoreSpaceAuthorityCause::Direct
        | facets_store::StoreSpaceAuthorityCause::ClosureNoticeDecode(_) => None,
        facets_store::StoreSpaceAuthorityCause::DeviceGrantHistory(error) => {
            Some(runtime_sync_store_error_class(error))
        }
        facets_store::StoreSpaceAuthorityCause::SnapshotSyncLink(error) => {
            Some(runtime_sync_store_error_class(error))
        }
    }
}
fn runtime_store_space_authority_cause_class(
    cause: &facets_store::StoreSpaceAuthorityCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
        facets_store::StoreSpaceAuthorityCause::Direct => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_SPACE_AUTHORITY_STATE
        }
        facets_store::StoreSpaceAuthorityCause::DeviceGrantHistory(..) => {
            crate::RuntimeDiagnosticErrorClass::STORE_SPACE_AUTHORITY_DEVICE_GRANT_HISTORY
        }
        facets_store::StoreSpaceAuthorityCause::SnapshotSyncLink(..) => {
            crate::RuntimeDiagnosticErrorClass::STORE_SPACE_AUTHORITY_SNAPSHOT_SYNC_LINK
        }
        facets_store::StoreSpaceAuthorityCause::ClosureNoticeDecode(category) => {
            crate::JsonFailureSite::StoreSpaceAuthorityClosureNoticeDecode.class(*category)
        }
    }
}

fn runtime_store_envelope_cause_class(
    cause: &facets_store::StoreEnvelopeCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {facets_store::StoreEnvelopeCause::FilesJoinStateJsonDecode(category) => crate::JsonFailureSite::StoreEnvelopeFilesJoinStateJsonDecode.class(*category),facets_store::StoreEnvelopeCause::FilesOperationPayloadEncode(error) => match error {facets_sync::FilesTreeAdmissionError::InvalidFilesTreeScope => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_INVALID_FILES_TREE_SCOPE,facets_sync::FilesTreeAdmissionError::InvalidRelaySequence => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_INVALID_RELAY_SEQUENCE,facets_sync::FilesTreeAdmissionError::EmptyOpaquePayload => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_EMPTY_OPAQUE_PAYLOAD,facets_sync::FilesTreeAdmissionError::PayloadLabelUtf8Invalid => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_PAYLOAD_LABEL_UTF8_INVALID,facets_sync::FilesTreeAdmissionError::PayloadLabelUtf8Incomplete => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_PAYLOAD_LABEL_UTF8_INCOMPLETE,facets_sync::FilesTreeAdmissionError::MalformedFilesTreePayload => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_MALFORMED_FILES_TREE_PAYLOAD,facets_sync::FilesTreeAdmissionError::UnknownFilesTreeEnvelopeKind => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_UNKNOWN_FILES_TREE_ENVELOPE_KIND,facets_sync::FilesTreeAdmissionError::PayloadEnvelopeMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_PAYLOAD_ENVELOPE_MISMATCH,facets_sync::FilesTreeAdmissionError::EnvelopeKindMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_PAYLOAD_ENCODE_ENVELOPE_KIND_MISMATCH,facets_sync::FilesTreeAdmissionError::Authority(error) => SyncAuthorityFailureSite::StoreEnvelopeFilesOperationPayloadEncodeAuthority.class(*error),},facets_store::StoreEnvelopeCause::FilesOperationRebindPayloadDecode(error) => match error {facets_sync::FilesTreeAdmissionError::InvalidFilesTreeScope => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_INVALID_FILES_TREE_SCOPE,facets_sync::FilesTreeAdmissionError::InvalidRelaySequence => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_INVALID_RELAY_SEQUENCE,facets_sync::FilesTreeAdmissionError::EmptyOpaquePayload => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_EMPTY_OPAQUE_PAYLOAD,facets_sync::FilesTreeAdmissionError::PayloadLabelUtf8Invalid => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_PAYLOAD_LABEL_UTF8_INVALID,facets_sync::FilesTreeAdmissionError::PayloadLabelUtf8Incomplete => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_PAYLOAD_LABEL_UTF8_INCOMPLETE,facets_sync::FilesTreeAdmissionError::MalformedFilesTreePayload => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_MALFORMED_FILES_TREE_PAYLOAD,facets_sync::FilesTreeAdmissionError::UnknownFilesTreeEnvelopeKind => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_UNKNOWN_FILES_TREE_ENVELOPE_KIND,facets_sync::FilesTreeAdmissionError::PayloadEnvelopeMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_PAYLOAD_ENVELOPE_MISMATCH,facets_sync::FilesTreeAdmissionError::EnvelopeKindMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_FILES_OPERATION_REBIND_PAYLOAD_DECODE_ENVELOPE_KIND_MISMATCH,facets_sync::FilesTreeAdmissionError::Authority(error) => SyncAuthorityFailureSite::StoreEnvelopeFilesOperationRebindPayloadDecodeAuthority.class(*error),},facets_store::StoreEnvelopeCause::JoinBundleSeal(..) => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_JOIN_BUNDLE_SEAL_CONTEXT,facets_store::StoreEnvelopeCause::SnapshotSurfaceBindingValidation(..) => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_SNAPSHOT_SURFACE_BINDING_VALIDATION_CONTEXT,facets_store::StoreEnvelopeCause::SpaceStructureReplayJsonDecode(category) => crate::JsonFailureSite::StoreEnvelopeSpaceStructureReplayJsonDecode.class(*category),facets_store::StoreEnvelopeCause::SpaceStructureReplayValidation(..) => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_SPACE_STRUCTURE_REPLAY_VALIDATION_CONTEXT,facets_store::StoreEnvelopeCause::Direct => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_ENVELOPE,facets_store::StoreEnvelopeCause::HostInitialControlHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeHostInitialControlHeader.class(*failure),facets_store::StoreEnvelopeCause::MembershipTransitionHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeMembershipTransitionHeader.class(*failure),facets_store::StoreEnvelopeCause::CandidateStageHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeCandidateStageHeader.class(*failure),facets_store::StoreEnvelopeCause::CandidateDiscardHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeCandidateDiscardHeader.class(*failure),facets_store::StoreEnvelopeCause::StructurePublicationFold(failure) => match failure {facets_store::StructureSnapshotV2CodecError::Malformed { cause } => match cause {facets_store::StructureSnapshotV2MalformedCause::Direct => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_MALFORMED,facets_store::StructureSnapshotV2MalformedCause::Encode(category) => crate::JsonFailureSite::StoreEnvelopeStructurePublicationFoldMalformedEncode.class(*category),facets_store::StructureSnapshotV2MalformedCause::Decode(category) => crate::JsonFailureSite::StoreEnvelopeStructurePublicationFoldMalformedDecode.class(*category),facets_store::StructureSnapshotV2MalformedCause::ClaimedCarrierDecode(category) => crate::JsonFailureSite::StoreEnvelopeStructurePublicationFoldMalformedClaimedCarrierDecode.class(*category),},facets_store::StructureSnapshotV2CodecError::WrongSchema => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_WRONG_SCHEMA,facets_store::StructureSnapshotV2CodecError::ScopeMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_SCOPE_MISMATCH,facets_store::StructureSnapshotV2CodecError::ZeroEpoch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_ZERO_EPOCH,facets_store::StructureSnapshotV2CodecError::EpochMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_EPOCH_MISMATCH,facets_store::StructureSnapshotV2CodecError::InvalidGeneration => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_INVALID_GENERATION,facets_store::StructureSnapshotV2CodecError::InvalidProject => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_INVALID_PROJECT,facets_store::StructureSnapshotV2CodecError::InvalidBinding => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_INVALID_BINDING,facets_store::StructureSnapshotV2CodecError::DuplicateBinding => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_DUPLICATE_BINDING,facets_store::StructureSnapshotV2CodecError::InvalidDocumentSet => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_STRUCTURE_PUBLICATION_FOLD_INVALID_DOCUMENT_SET,},facets_store::StoreEnvelopeCause::InstalledStructureCarrier(failure) => match failure {facets_store::StructureSnapshotV2CodecError::Malformed { cause } => match cause {facets_store::StructureSnapshotV2MalformedCause::Direct => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_MALFORMED,facets_store::StructureSnapshotV2MalformedCause::Encode(category) => crate::JsonFailureSite::StoreEnvelopeInstalledStructureCarrierMalformedEncode.class(*category),facets_store::StructureSnapshotV2MalformedCause::Decode(category) => crate::JsonFailureSite::StoreEnvelopeInstalledStructureCarrierMalformedDecode.class(*category),facets_store::StructureSnapshotV2MalformedCause::ClaimedCarrierDecode(category) => crate::JsonFailureSite::StoreEnvelopeInstalledStructureCarrierMalformedClaimedCarrierDecode.class(*category),},facets_store::StructureSnapshotV2CodecError::WrongSchema => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_WRONG_SCHEMA,facets_store::StructureSnapshotV2CodecError::ScopeMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_SCOPE_MISMATCH,facets_store::StructureSnapshotV2CodecError::ZeroEpoch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_ZERO_EPOCH,facets_store::StructureSnapshotV2CodecError::EpochMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_EPOCH_MISMATCH,facets_store::StructureSnapshotV2CodecError::InvalidGeneration => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_INVALID_GENERATION,facets_store::StructureSnapshotV2CodecError::InvalidProject => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_INVALID_PROJECT,facets_store::StructureSnapshotV2CodecError::InvalidBinding => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_INVALID_BINDING,facets_store::StructureSnapshotV2CodecError::DuplicateBinding => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_DUPLICATE_BINDING,facets_store::StructureSnapshotV2CodecError::InvalidDocumentSet => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_INSTALLED_STRUCTURE_CARRIER_INVALID_DOCUMENT_SET,},facets_store::StoreEnvelopeCause::RetainedProjectionCarrier(failure) => match failure {facets_store::StructureSnapshotV2CodecError::Malformed { cause } => match cause {facets_store::StructureSnapshotV2MalformedCause::Direct => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_MALFORMED,facets_store::StructureSnapshotV2MalformedCause::Encode(category) => crate::JsonFailureSite::StoreEnvelopeRetainedProjectionCarrierMalformedEncode.class(*category),facets_store::StructureSnapshotV2MalformedCause::Decode(category) => crate::JsonFailureSite::StoreEnvelopeRetainedProjectionCarrierMalformedDecode.class(*category),facets_store::StructureSnapshotV2MalformedCause::ClaimedCarrierDecode(category) => crate::JsonFailureSite::StoreEnvelopeRetainedProjectionCarrierMalformedClaimedCarrierDecode.class(*category),},facets_store::StructureSnapshotV2CodecError::WrongSchema => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_WRONG_SCHEMA,facets_store::StructureSnapshotV2CodecError::ScopeMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_SCOPE_MISMATCH,facets_store::StructureSnapshotV2CodecError::ZeroEpoch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_ZERO_EPOCH,facets_store::StructureSnapshotV2CodecError::EpochMismatch => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_EPOCH_MISMATCH,facets_store::StructureSnapshotV2CodecError::InvalidGeneration => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_INVALID_GENERATION,facets_store::StructureSnapshotV2CodecError::InvalidProject => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_INVALID_PROJECT,facets_store::StructureSnapshotV2CodecError::InvalidBinding => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_INVALID_BINDING,facets_store::StructureSnapshotV2CodecError::DuplicateBinding => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_DUPLICATE_BINDING,facets_store::StructureSnapshotV2CodecError::InvalidDocumentSet => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_RETAINED_PROJECTION_CARRIER_INVALID_DOCUMENT_SET,},facets_store::StoreEnvelopeCause::NewSyncOutboxShape(failure) => EnvelopeShapeFailureSite::StoreEnvelopeNewSyncOutboxShape.class(*failure),facets_store::StoreEnvelopeCause::NewDocumentOutboxShape(failure) => EnvelopeShapeFailureSite::StoreEnvelopeNewDocumentOutboxShape.class(*failure),facets_store::StoreEnvelopeCause::NewDocumentOutboxHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeNewDocumentOutboxHeader.class(*failure),facets_store::StoreEnvelopeCause::ComposedYdocRead(failure) => YdocReadFailureSite::StoreEnvelopeComposedYdocRead.class(JsonFailureSite::StoreEnvelopeComposedYdocReadInvalidJson, *failure),facets_store::StoreEnvelopeCause::AdvanceWriterClocksRead(failure) => YdocReadFailureSite::StoreEnvelopeAdvanceWriterClocksRead.class(JsonFailureSite::StoreEnvelopeAdvanceWriterClocksReadInvalidJson, *failure),facets_store::StoreEnvelopeCause::DocumentFileUseRead(failure) => YdocReadFailureSite::StoreEnvelopeDocumentFileUseRead.class(JsonFailureSite::StoreEnvelopeDocumentFileUseReadInvalidJson, *failure),facets_store::StoreEnvelopeCause::EpochTransitionHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeEpochTransitionHeader.class(*failure),facets_store::StoreEnvelopeCause::RouteReceiptHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeRouteReceiptHeader.class(*failure),facets_store::StoreEnvelopeCause::RouteReceiptBodyCanonical(..) => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_ROUTE_RECEIPT_BODY_CANONICAL,facets_store::StoreEnvelopeCause::RouteReceiptContentIdentity(..) => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_ROUTE_RECEIPT_CONTENT_IDENTITY,facets_store::StoreEnvelopeCause::ReplayedPublicationShape(failure) => EnvelopeShapeFailureSite::StoreEnvelopeReplayedPublicationShape.class(*failure),facets_store::StoreEnvelopeCause::ConfirmLaneHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeConfirmLaneHeader.class(*failure),facets_store::StoreEnvelopeCause::ConfirmLaneContentIdentity(..) => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_CONFIRM_LANE_CONTENT_IDENTITY,facets_store::StoreEnvelopeCause::ClaimedNativeShape(failure) => EnvelopeShapeFailureSite::StoreEnvelopeClaimedNativeShape.class(*failure),facets_store::StoreEnvelopeCause::ClaimedNativeHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeClaimedNativeHeader.class(*failure),facets_store::StoreEnvelopeCause::ClaimedDocumentShape(failure) => EnvelopeShapeFailureSite::StoreEnvelopeClaimedDocumentShape.class(*failure),facets_store::StoreEnvelopeCause::ClaimedDocumentHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeClaimedDocumentHeader.class(*failure),facets_store::StoreEnvelopeCause::ReservedOutboxHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeReservedOutboxHeader.class(*failure),facets_store::StoreEnvelopeCause::OutboxEnvelopeEncode(failure) => crate::JsonFailureSite::StoreEnvelopeOutboxEnvelopeEncode.class(*failure),facets_store::StoreEnvelopeCause::InsertOutboxHeader(failure) => SyncAuthorityFailureSite::StoreEnvelopeInsertOutboxHeader.class(*failure),facets_store::StoreEnvelopeCause::BoundedYdocRead(failure) => match failure {facets_store::StoreBoundedYdocReadFailure::Read(failure) => YdocReadFailureSite::StoreEnvelopeBoundedYdocRead.class(JsonFailureSite::StoreEnvelopeBoundedYdocReadInvalidJson, *failure),facets_store::StoreBoundedYdocReadFailure::ClientIdTooLarge => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_BOUNDED_YDOC_READ_CLIENT_ID_TOO_LARGE,facets_store::StoreBoundedYdocReadFailure::DeleteSetClientIdTooLarge => crate::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_BOUNDED_YDOC_READ_DELETE_SET_CLIENT_ID_TOO_LARGE,facets_store::StoreBoundedYdocReadFailure::DeleteSetClientIdRead(failure) => YdocReadFailureSite::StoreEnvelopeBoundedYdocReadDeleteSetClientIdRead.class(JsonFailureSite::StoreEnvelopeBoundedYdocReadDeleteSetClientIdReadInvalidJson, *failure),},facets_store::StoreEnvelopeCause::DocumentSearchRead(failure) => YdocReadFailureSite::StoreEnvelopeDocumentSearchRead.class(JsonFailureSite::StoreEnvelopeDocumentSearchReadInvalidJson, *failure),}
}

fn runtime_store_vault_authority_cause_class(
    cause: facets_store::StoreVaultAuthorityCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
        facets_store::StoreVaultAuthorityCause::Direct => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_VAULT_AUTHORITY_STATE
        }
        facets_store::StoreVaultAuthorityCause::LoadedMetadataValidation(cause) => {
            VaultValidationFailureSite::StoreVaultLoadedMetadataValidation.class(cause)
        }
        facets_store::StoreVaultAuthorityCause::LoadedAccountBindingValidation(cause) => {
            VaultValidationFailureSite::StoreVaultLoadedAccountBindingValidation.class(cause)
        }
        facets_store::StoreVaultAuthorityCause::LoadedDeviceBindingValidation(cause) => {
            VaultValidationFailureSite::StoreVaultLoadedDeviceBindingValidation.class(cause)
        }
        facets_store::StoreVaultAuthorityCause::LoadedSessionCheckpointValidation(cause) => {
            VaultValidationFailureSite::StoreVaultLoadedSessionCheckpointValidation.class(cause)
        }
        facets_store::StoreVaultAuthorityCause::RootWrapMetadataDecode(category) => {
            crate::JsonFailureSite::StoreVaultRootWrapMetadataDecode.class(category)
        }
        facets_store::StoreVaultAuthorityCause::RootWrapMetadataEncode(category) => {
            crate::JsonFailureSite::StoreVaultRootWrapMetadataEncode.class(category)
        }
    }
}

fn runtime_store_encryption_unavailable_cause_class(
    cause: facets_store::StoreEncryptionUnavailableCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
        facets_store::StoreEncryptionUnavailableCause::ApplyKey(failure) => {
            SqliteFailureSite::StoreSqlcipherApplyKey.class(failure)
        }
        facets_store::StoreEncryptionUnavailableCause::ReadCipherVersion(failure) => {
            SqliteFailureSite::StoreSqlcipherReadCipherVersion.class(failure)
        }
        facets_store::StoreEncryptionUnavailableCause::EmptyCipherVersion => {
            crate::RuntimeDiagnosticErrorClass::STORE_SQLCIPHER_CIPHER_VERSION_EMPTY
        }
        facets_store::StoreEncryptionUnavailableCause::FileCipherCreate => {
            crate::RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHER_CREATE
        }
        facets_store::StoreEncryptionUnavailableCause::FileCipherEncrypt => {
            crate::RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHER_ENCRYPT
        }
        facets_store::StoreEncryptionUnavailableCause::FileCiphertextEmpty => {
            crate::RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHERTEXT_EMPTY
        }
        facets_store::StoreEncryptionUnavailableCause::FileNonceDrawExhausted => {
            crate::RuntimeDiagnosticErrorClass::FILES_INGEST_NONCE_DRAW_EXHAUSTED
        }
    }
}

fn runtime_store_schema_history_cause_class(
    cause: facets_store::StoreSchemaHistoryCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
        facets_store::StoreSchemaHistoryCause::VersionRead(failure) => {
            SqliteFailureSite::StoreSchemaHistoryVersionRead.class(failure)
        }

        facets_store::StoreSchemaHistoryCause::NameRead(failure) => {
            SqliteFailureSite::StoreSchemaHistoryNameRead.class(failure)
        }

        facets_store::StoreSchemaHistoryCause::DigestRead(failure) => {
            SqliteFailureSite::StoreSchemaHistoryDigestRead.class(failure)
        }

        facets_store::StoreSchemaHistoryCause::JournalSqlMissing => {
            crate::RuntimeDiagnosticErrorClass::STORE_SCHEMA_HISTORY_JOURNAL_SQL_MISSING
        }
        facets_store::StoreSchemaHistoryCause::JournalSchemaInvalid => {
            crate::RuntimeDiagnosticErrorClass::STORE_SCHEMA_HISTORY_JOURNAL_SCHEMA_INVALID
        }
        facets_store::StoreSchemaHistoryCause::MigrationUnknown => {
            crate::RuntimeDiagnosticErrorClass::STORE_SCHEMA_HISTORY_MIGRATION_UNKNOWN
        }
        facets_store::StoreSchemaHistoryCause::VersionOrDigestMismatch => {
            crate::RuntimeDiagnosticErrorClass::STORE_SCHEMA_HISTORY_VERSION_OR_DIGEST_MISMATCH
        }
        facets_store::StoreSchemaHistoryCause::AppliedPrefixEmpty => {
            crate::RuntimeDiagnosticErrorClass::STORE_SCHEMA_HISTORY_APPLIED_PREFIX_EMPTY
        }
    }
}

fn runtime_store_clerk_key_history_cause_class(
    cause: facets_store::StoreClerkKeyHistoryCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
facets_store::StoreClerkKeyHistoryCause::DirectSnapshotEmpty => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_DIRECT_SNAPSHOT_EMPTY,
facets_store::StoreClerkKeyHistoryCause::LoadedCreationTimeInvalid => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_LOADED_CREATION_TIME_INVALID,
facets_store::StoreClerkKeyHistoryCause::LoadedJwkFieldsInvalid => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_LOADED_JWK_FIELDS_INVALID,
facets_store::StoreClerkKeyHistoryCause::DigestShapeInvalid => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_DIGEST_SHAPE_INVALID,
facets_store::StoreClerkKeyHistoryCause::DigestUppercase => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_DIGEST_UPPERCASE,
facets_store::StoreClerkKeyHistoryCause::EntryFieldsInvalid => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_ENTRY_FIELDS_INVALID,
facets_store::StoreClerkKeyHistoryCause::EntryIdConflict => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_ENTRY_ID_CONFLICT,
facets_store::StoreClerkKeyHistoryCause::SnapshotHashConflict => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_SNAPSHOT_HASH_CONFLICT,
facets_store::StoreClerkKeyHistoryCause::InsertedEntryMissing => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_INSERTED_ENTRY_MISSING,
facets_store::StoreClerkKeyHistoryCause::DirectTrustKeysEmpty => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_DIRECT_TRUST_KEYS_EMPTY,
facets_store::StoreClerkKeyHistoryCause::DirectTrustMarkerMismatch => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_DIRECT_TRUST_MARKER_MISMATCH,
facets_store::StoreClerkKeyHistoryCause::IssuerInvalid => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_ISSUER_INVALID,
facets_store::StoreClerkKeyHistoryCause::PresentedSnapshotBindingInvalid => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_PRESENTED_SNAPSHOT_BINDING_INVALID,
facets_store::StoreClerkKeyHistoryCause::LookupEntryIdInvalid => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_LOOKUP_ENTRY_ID_INVALID,
facets_store::StoreClerkKeyHistoryCause::SnapshotKeysMissing => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_SNAPSHOT_KEYS_MISSING,
facets_store::StoreClerkKeyHistoryCause::SnapshotKeyIdMissing => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_SNAPSHOT_KEY_ID_MISSING,
facets_store::StoreClerkKeyHistoryCause::SnapshotDuplicateKeyId => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_SNAPSHOT_DUPLICATE_KEY_ID,
facets_store::StoreClerkKeyHistoryCause::LookupIssuerOrKeyIdInvalid => crate::RuntimeDiagnosticErrorClass::STORE_CLERK_KEY_HISTORY_LOOKUP_ISSUER_OR_KEY_ID_INVALID,
facets_store::StoreClerkKeyHistoryCause::EntryJsonDecode(category) => crate::JsonFailureSite::StoreClerkKeyHistoryEntryJsonDecode.class(category),
facets_store::StoreClerkKeyHistoryCause::SnapshotJsonDecode(category) => crate::JsonFailureSite::StoreClerkKeyHistorySnapshotJsonDecode.class(category),
facets_store::StoreClerkKeyHistoryCause::SnapshotKeyEncode(category) => crate::JsonFailureSite::StoreClerkKeyHistorySnapshotKeyEncode.class(category),

}
}

use facets_store::{StoreError, TrustPinStoreError};
use std::sync::Arc;

#[path = "diagnostics/runtime_foundation_diagnostics_performance.rs"]
pub mod performance;
#[path = "diagnostics/runtime_diagnostics_recorder.rs"]
pub mod runtime_diagnostics_recorder;

pub trait RuntimeDiagnosticsSink: Send + Sync {
    fn clear_local_diagnostics(&self) -> Result<(), std::io::ErrorKind> {
        Ok(())
    }

    fn record_performance_measurement(&self, _event: performance::PerformanceMeasurement) {}
    fn record_performance_measurements(&self, events: Vec<performance::PerformanceMeasurement>) {
        for event in events {
            self.record_performance_measurement(event);
        }
    }
    fn record_runtime_store_error(&self, event: RuntimeStoreErrorDiagnostic);
    fn record_runtime_operation_error(&self, event: RuntimeOperationErrorDiagnostic);
    fn record_runtime_operation_transition(&self, _event: RuntimeOperationTransitionDiagnostic) {}
    fn record_runtime_sync_pass_summary(&self, _event: RuntimeSyncPassSummaryDiagnostic) {}
    fn record_runtime_document_lane(&self, _event: RuntimeDocumentLaneDiagnostic) {}
    fn record_runtime_outbox_publish(&self, _event: RuntimeOutboxPublishDiagnostic) {}
    fn record_runtime_admission_timing(&self, _event: RuntimeAdmissionTimingDiagnostic) {}
    fn record_runtime_document_lane_replay_timing(
        &self,
        _rows: u64,
        _elapsed: std::time::Duration,
    ) {
    }
    fn record_runtime_openmls_application(&self, _event: RuntimeOpenMlsApplicationDiagnostic) {}
}

pub type RuntimeDiagnosticsHandle = Arc<dyn RuntimeDiagnosticsSink>;

pub const APP_RUNTIME_SURFACE_READ_OPERATION: &str = "app-runtime-surface-read";

pub const RUNTIME_DIAGNOSTIC_OPERATIONS: &[&str] = &[
    "desktop-updater",
    RuntimeDiagnosticErrorClass::SYNC_SOURCE_STORE_AUTHORITY_REPLAY_CONTROL_JSON_ENCODE.as_str(),
    RuntimeDiagnosticErrorClass::SYNC_SOURCE_STORE_AUTHORITY_MLS_KEY_TRUST_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::SYNC_SOURCE_STORE_AUTHORITY_MLS_APPLICATION_NATIVE_STREAM.as_str(),
    "account-delete-request-invalid",
    "account-delete-serialization-failed",
    "account-set-setting-request-invalid",
    "account-set-setting-serialization-failed",
    "account-settings-request-invalid",
    "account-settings-serialization-failed",
    "account-status-serialization-failed",
    "backup-cloud-status-serialization-failed",
    "backend-status-serialization-failed",
    "bridge-connection",
    "bridge-grant-action-parse",
    "bridge-host-response-encode",
    "bridge-membership-decode",
    "bridge-peer-executable-read-link",
    "bridge-peer-executable-utf8",
    "bridge-space-delete-request-decode",
    "capture-apply-durable-save",
    "capture-apply-durable-save-pending-lock-poisoned",
    "capture-apply-request-invalid",
    "capture-apply-serialization-failed",
    "capture-resolve-request-invalid",
    "capture-resolve-serialization-failed",
    "capture-submit-request-invalid",
    "capture-submit-serialization-failed",
    "desktop-billing-base-url",
    "desktop-billing-base-url-env",
    "desktop-billing-spaces-query",
    "desktop-bootstrap-app-data-dir",
    "desktop-bootstrap-env-not-unicode",
    "desktop-bootstrap-resource-dir",
    "desktop-bridge-app-data-dir",
    "desktop-embed-read",
    "desktop-embed-response",
    "desktop-link-ack-decode",
    "desktop-link-ack-request",
    "desktop-link-api-url",
    "desktop-link-countersignature-request",
    "desktop-link-expiry",
    "desktop-link-signed-at-format",
    "desktop-link-signed-at-range",
    "desktop-link-signed-at-render",
    "desktop-manual-verification-worker",
    "desktop-markdown-open",
    "desktop-markdown-read",
    "desktop-markdown-utf8",
    "desktop-markdown-write",
    "desktop-membership-retry",
    "desktop-notification-route-emit",
    "desktop-notification-route-lookup",
    "desktop-notification-route-window-focus",
    "desktop-notification-route-window-open",
    "desktop-spaces-response",
    "desktop-vault-crypto-worker",
    "desktop-word-write",
    "diagnostic-export",
    "diagnostic-web-measurement-batch",
    "dispatch-body-range-invalid",
    "documents-create-request-invalid",
    "documents-create-serialization-failed",
    "documents-delete-request-invalid",
    "documents-delete-serialization-failed",
    "documents-get-request-invalid",
    "documents-get-serialization-failed",
    "documents-list-request-invalid",
    "documents-list-serialization-failed",
    "documents-save-request-invalid",
    "documents-save-serialization-failed",
    "files-associate-project-request-invalid",
    "files-associate-project-serialization-failed",
    "files-delete-permanently-request-invalid",
    "files-delete-permanently-serialization-failed",
    "files-prepare-delete-request-invalid",
    "files-prepare-delete-serialization-failed",
    "files-preview-decision-request-invalid",
    "files-preview-decision-serialization-failed",
    "files-project-query-request-invalid",
    "files-project-query-serialization-failed",
    "files-project-upload-request-invalid",
    "files-project-upload-serialization-failed",
    "files-remove-project-request-invalid",
    "files-remove-project-serialization-failed",
    "files-space-query-request-invalid",
    "files-space-query-serialization-failed",
    "files-tree-create-folder-request-invalid",
    "files-tree-create-folder-serialization-failed",
    "files-tree-move-node-request-invalid",
    "files-tree-move-node-serialization-failed",
    "files-tree-move-node-to-trash-request-invalid",
    "files-tree-move-node-to-trash-serialization-failed",
    "files-tree-query-request-invalid",
    "files-tree-query-serialization-failed",
    "files-tree-rename-node-request-invalid",
    "files-tree-rename-node-serialization-failed",
    "files-tree-restore-node-request-invalid",
    "files-tree-restore-node-serialization-failed",
    "home-read-model-request-invalid",
    "home-read-model-unavailable-serialization-failed",
    "native-manual-request-nul",
    "native-manual-request-serialization",
    "native-manual-response-json",
    "native-manual-window-unavailable",
    "native-recovery-authority-poisoned",
    "native-recovery-browser-open",
    "native-recovery-ceremony-counter-exhausted",
    "native-recovery-restore-request-serialization",
    "native-recovery-restore-response-json",
    "native-recovery-restore-worker",
    "native-recovery-reveal-request-serialization",
    "native-recovery-reveal-response-json",
    "native-recovery-reveal-worker",
    "process-exit-pending",
    "relay-status-serialization-failed",
    "shell-dismiss-quick-thought-request-invalid",
    "shell-dismiss-quick-thought-serialization-failed",
    "shell-mark-notification-read-request-invalid",
    "shell-mark-notification-read-serialization-failed",
    "shell-profile-request-invalid",
    "shell-profile-unavailable-serialization-failed",
    "space-operational-surface-save-request-invalid",
    "space-operational-surface-save-serialization-failed",
    "space-operational-surfaces-load-request-invalid",
    "space-operational-surfaces-load-serialization-failed",
    "spaces-accept-invite-request-invalid",
    "spaces-accept-invite-serialization-failed",
    "spaces-approve-member-return-request-invalid",
    "spaces-approve-member-return-serialization-failed",
    "spaces-cancel-invite-request-invalid",
    "spaces-cancel-invite-serialization-failed",
    "spaces-create-project-request-invalid",
    "spaces-create-project-serialization-failed",
    "spaces-create-space-request-invalid",
    "spaces-create-space-serialization-failed",
    "spaces-delete-space-request-invalid",
    "spaces-delete-space-serialization-failed",
    "spaces-forget-space-request-invalid",
    "spaces-forget-space-serialization-failed",
    "spaces-invite-member-request-invalid",
    "spaces-invite-member-serialization-failed",
    "spaces-member-returns-request-invalid",
    "spaces-member-returns-unavailable-serialization-failed",
    "spaces-own-member-returns-request-invalid",
    "spaces-own-member-returns-unavailable-serialization-failed",
    "spaces-pending-invites-request-invalid",
    "spaces-pending-invites-unavailable-serialization-failed",
    "spaces-query-storage-request-invalid",
    "spaces-query-storage-unavailable-serialization-failed",
    "spaces-read-model-request-invalid",
    "spaces-read-model-serialization-failed",
    "spaces-remove-member-request-invalid",
    "spaces-remove-member-serialization-failed",
    "spaces-reorder-projects-request-invalid",
    "spaces-reorder-projects-serialization-failed",
    "spaces-update-member-role-request-invalid",
    "spaces-update-member-role-serialization-failed",
    "sync-status-serialization-failed",

    "sync-source-mls-receipt-local-publish-receipt-1",
    "sync-source-document-result-document-head-continuity-1",
    "sync-source-document-result-document-lane-self-publish-receipt-1",
    "sync-source-persist-result-keying-epoch-check-1",
    "sync-source-persist-result-authority-load-1",
    "sync-source-persist-result-control-cursor-1",
    "sync-source-persist-result-application-authority-1",
    "sync-source-persist-result-control-commit-1",
    "sync-source-persist-result-application-authority-2",
    "sync-source-persist-result-deleted-stream-check-1",
    "sync-source-persist-result-deleted-stream-commit-1",
    "sync-source-persist-result-removal-cutoff-required-1",
    "sync-source-persist-result-removal-cutoff-required-2",
    "sync-source-persist-result-member-display-commit-1",
    "sync-source-persist-result-files-tree-commit-1",
    "sync-source-persist-result-projection-commit-1",
    "sync-source-persist-result-update-commit-1",
    "sync-source-fetch-result-native-head-continuity-1",
    "sync-source-fetch-result-history-generation-1",
    "sync-source-fetch-result-generation-check-1",
    "sync-source-fetch-result-generation-check-2",
    "sync-source-fetch-result-generation-check-3",
    "sync-source-fetch-result-history-generation-2",
    "sync-source-fetch-result-generation-check-4",
    "sync-source-fetch-result-account-authority-1",
    "sync-source-fetch-result-authority-coordinate-1",
    "sync-source-replay-native-author-open",
    "sync-source-replay-retained-author-authenticate",
    "sync-source-invite-progress-observe-work",

    "sync-source-eager-live-session-disconnected",
    "sync-source-eager-live-actor-unavailable",
    "sync-source-eager-load-authority",
    "sync-source-eager-author-grant",
    "sync-source-eager-claim-clock",
    "sync-source-eager-claim-not-available",
    "sync-source-eager-refused-settlement",
    "sync-source-eager-acknowledged-settlement",
    "sync-source-eager-lost-publish-settlement",
    "sync-source-eager-wait-settlement",
    "sync-source-eager-confirmation-unsettled",
    "sync-source-eager-transmission-unsettled",
    "sync-source-eager-sender-state-read",
    "sync-source-eager-claim-store",
    "sync-source-eager-fence-before-transport",
    "sync-source-eager-fence-after-transport-checkout",
    "sync-source-eager-fence-after-publish",
    "sync-source-eager-prepare-transmission-store",
    "sync-source-eager-preparation-unsettled",
    "sync-source-eager-settlement-resolution-absent",
    "sync-source-eager-settlement-store",

    "sync-source-space-authorized-structure-mutation-context-account-binding-poisoned-1",
    "sync-source-space-reconcile-surface-bindings-for-space-inner-space-grant-absent-1",
    "sync-source-space-reconcile-surface-bindings-for-space-inner-space-grant-absent-2",
    "sync-source-space-authorized-structure-mutation-context-account-binding-absent-1",
    "sync-source-space-validate-structure-publish-context-space-grant-absent-1",
    "sync-source-mls-local-authorize-local-publish-for-grant-account-binding-poisoned-1",
    "sync-source-mls-local-select-grant-selection-poisoned-1",
    "sync-source-mls-local-author-application-crypto-authoring-1",
    "sync-source-mls-local-author-application-crypto-authoring-2",
    "sync-source-mls-local-author-application-bound-leaf-application-1",
    "sync-source-mls-local-author-application-header-json-1",
    "sync-source-mls-local-authorize-local-publish-for-grant-account-binding-absent-1",
    "sync-source-mls-local-transport-grant-for-local-update-space-grant-absent-1",
    "sync-source-mls-local-native-stream-authority-absent-1",
    "sync-source-mls-local-select-grant-selected-grant-absent-1",
    "sync-source-mls-local-select-grant-selected-grant-scope-or-route-mismatch-1",
    "sync-source-mls-local-transport-grant-for-local-update-requested-scope-mismatch-1",
    "sync-source-mls-local-prepare-update-publish-grant-absent-1",
    "sync-source-mls-local-prepare-envelope-coordinate-refusal-1",
    "sync-source-mls-local-author-application-coordinate-refusal-1",
    "sync-source-mls-local-author-application-coordinate-refusal-2",
    "sync-source-mls-control-prepare-epoch-account-binding-poisoned-1",
    "sync-source-mls-control-author-runtime-control-envelope-account-binding-poisoned-1",
    "sync-source-mls-control-author-runtime-control-envelope-crypto-authoring-1",
    "sync-source-mls-control-author-runtime-control-envelope-crypto-authoring-2",
    "sync-source-mls-control-author-runtime-control-envelope-crypto-authoring-3",
    "sync-source-mls-control-author-runtime-control-envelope-header-json-1",
    "sync-source-mls-control-prepare-epoch-account-binding-absent-1",
    "sync-source-mls-control-author-runtime-control-envelope-account-binding-absent-1",
    "sync-source-mls-control-author-runtime-control-envelope-coordinate-refusal-1",
    "sync-source-replay-apply-scheduled-native-replay-envelope-capability-authorization-1",
    "sync-source-replay-plan-native-lane-capability-authorization-1",
    "sync-source-replay-after-keying-catchup-capability-authorization-1",
    "sync-source-replay-after-keying-catchup-outer-stream-lookup-1",
    "sync-source-cycle-run-ordered-sync-cycle-in-scope-async-outer-stream-lookup-1",
    "sync-source-outbox-drain-generation-capability-authorization-1",
    "sync-source-document-replay-for-generation-capability-authorization-1",
    "sync-source-document-replay-receive-authority-capability-authorization-1",
    "sync-source-document-replay-receive-authority-coordinate-refusal-1",
    "sync-source-document-replay-receive-authority-coordinate-refusal-2",
    "sync-source-document-replay-receive-authority-coordinate-refusal-3",

    "sync-source-control-received-codec-decode",
    "sync-source-mls-control-codec-encode",
    "sync-source-mls-installed-keying-codec-decode",
    "sync-source-mls-joiner-codec-decode",
    "sync-source-mls-received-epoch-codec-decode",
    "sync-source-space-account-key-absent",
    "sync-source-space-account-key-empty",
    "sync-source-space-account-key-read",
    "sync-source-space-application-message",
    "sync-source-space-control-codec-encode",
    "sync-source-space-control-encode",
    "sync-source-space-frontier-bootstrap",
    "sync-source-space-frontier-digest",
    "sync-source-space-frontier-metadata",
    "sync-source-space-header-json",
    "sync-source-space-head-digest",
    "sync-source-space-initial-epoch-crypto",
    "sync-source-space-initial-epoch-mismatch",
    "sync-source-space-issued-at-clock",
    "sync-source-space-payload-issue",

    "test-host",
    RuntimeDiagnosticErrorClass::AVATAR_COMMIT_ASSET_SAVE.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_IMAGE_DECODER_CREATE.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_IMAGE_FORMAT_GUESS.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_IMAGE_ORIENTATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_IMAGE_PIXELS_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_PICK_FILE_METADATA.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_PICK_FILE_READ.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_PREVIEW_JPEG_ENCODE.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_RECROP_ASSET_READ.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_REMOVE_ASSET_DELETE.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_STATUS_ACCOUNT_READ.as_str(),
    RuntimeDiagnosticErrorClass::AVATAR_STATUS_ASSET_READ.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_COMPLETION_REQUEST_SEND.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_COMPLETION_RESPONSE_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_INSTALL_AUTHORITY_TRANSITION.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_INSTALL_HEADERS.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_INSTALL_RELAY_CONFIG.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_MEMBERSHIP_BASE_URL_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_REFRESH_RELAY_CONFIG.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_RESTORE_HEADERS.as_str(),
    RuntimeDiagnosticErrorClass::CLOUD_SESSION_RESTORE_RELAY_CONFIG.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_ATTACH_COUNTERSIGNATURE.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_BASE_URL_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_EXTRACT_COUNTERSIGNATURE.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_EXTRACT_ISSUER.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_FETCH_URL_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_ISSUE_SELF_SIGNED.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_MARK_FAILED_STORE_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_MARK_PUBLISHED_STORE_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_PUBLISH_URL_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_RESOLVE_URL_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_SNAPSHOT_STORE_READ.as_str(),
    RuntimeDiagnosticErrorClass::IDENTITY_PUBLICATION_VERIFY_ARCHIVED_FALLBACK.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_CLAIMED_PROCESS_EVENT_ID.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_CLAIM_AWAITING_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_CLAIM_PROCESS_EVENT_ID.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_COMPLETED_JOIN_CONTEXT.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_COMPLETED_JOIN_DEVICE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_DELIVERED_CLAIM_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_DELIVERED_CLAIM_SIBLINGS_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_DISCOVERY_ACCOUNT_LIST.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_DISCOVERY_CLAIM_HANDLE_LIST.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_DISCOVERY_ENVELOPE_ACK.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_DISCOVERY_RELAY_CREATE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_EXPIRY_INVITES_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_EXPIRY_INVITE_EXPIRE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_EXPIRY_JOB_LIST.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_EXPIRY_LAPSED_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_EXPIRY_ROSTER_AUTHORITY.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_ISSUANCE_EXISTING_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_ISSUANCE_OPTIONAL_TRANSPORT.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_ISSUANCE_SCOPE_ENTER.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_JOIN_ATTENTION_RETRY.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_JOIN_CANDIDATE_KEY_PACKAGE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_JOIN_REGISTRATION_PACKAGE_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_NEXT_CLAIM_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_PENDING_RECIPIENT_MATERIAL_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_PENDING_RECIPIENT_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PRE_ADMITTED_CLAIM_SAVE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_PRE_ADMITTED_DEVICE_LOOKUP.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_PRE_ADMITTED_READER_CREATE.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RECIPIENT_ACCOUNT_RESOLVE.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RECIPIENT_ASSERTION_VERIFY.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_CLAIM_ISSUE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_CLAIM_UPLOAD_LIST.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_DELIVERED_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_DISPLAY_SEAL.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_EXISTING_INTENT.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_EXISTING_KEY_IDENTITY.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_EXISTING_MATERIAL_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_INVITER_PIN_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RECIPIENT_KEY_CONSUME.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_KEY_GENERATE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_KEY_PACKAGE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_POOL_KEY_IDENTITY.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_PROFILE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_SCOPE_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_RETURNING_MEMBER_KEY_PACKAGE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_ACCEPTANCE_VALIDATE.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_ADMISSION_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_COMPETING_CANDIDATE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_COMPETING_JOBS_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_REJECTED_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_REJECTION_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITES_SETTLEMENT_STAGED_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_CLAIM_LOAD_PINS.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_CLAIM_EVIDENCE_STORE_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_CLAIM_EVIDENCE_UNVERIFIABLE.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_CLAIM_TRUST_QUARANTINED.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_CLAIM_TRUST_HISTORY_UNREADABLE.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_CLAIM_ACCOUNT_AMBIGUOUS.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_CLAIM_EVIDENCE_NOT_IDENTITY.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_SEAL_INTENDED_ACCOUNT_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_SEAL_ACCOUNT_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_SEAL_TRUST_QUARANTINED.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_SEAL_TRUST_HISTORY_UNREADABLE.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_SEAL_LOAD_PIN_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PIN_SEAL_BINDING_KEY_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_CONSUMED_TIME_OUT_OF_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_STORE_TRANSITION_LOCK_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_STORE_PROVIDER_REFUSED.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_STORE_STATE_REFUSED.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_LOCAL_IDENTITY_VERIFY_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_CONFIGURED_ISSUER_NORMALIZE.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ASSERTED_ISSUER_NORMALIZE.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ARCHIVE_ISSUER_NORMALIZE.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_CONFIGURATION_ISSUER_NORMALIZE.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ARCHIVE_ISSUER_INVALID.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_FETCH_SHAPE.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_PRESENTED_SHAPE.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_DIRECTLY_FETCHED_SHAPE.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_FETCH_INVALID.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_CONFIGURATION_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_BUILD_CONFIGURATION_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ORIGIN_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ENDPOINT_PARSE_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_SEND_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_STATUS_REFUSED.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ADVERTISED_LIMIT.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_BODY_READ_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ACTUAL_LIMIT.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ARCHIVE_ENTRY_ID_EMPTY.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ARCHIVE_CAPTURE_TIME_ZERO.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ARCHIVE_ASSERTION_VERIFY_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_ARCHIVE_STORE_APPEND_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_SIGNING_KID_UNOBSERVED.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_SIGNING_KEY_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_SIGNING_KEY_DUPLICATE.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_SIGNING_SNAPSHOT_ENCODE_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::CLERK_JWKS_LOOKUP_KEY_ENCODE_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_OPEN_SEAT_LABEL_INVALID.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_RECIPIENT_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_ISSUANCE_RECIPIENT_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RENEWED_RECIPIENT_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_CONSUME_AFTER_CLAIM_INVITE_INVALID_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_CONSUME_AFTER_CLAIM_STORE_UNAVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_CONSUME_AFTER_CLAIM_STORE_UNAVAILABLE_2.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_DRAIN_CLAIM_STORE_UNAVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_DRAIN_CLAIM_STORE_WRITE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_DRAIN_CLAIM_STORE_WRITE_2.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_DRAIN_CLAIM_STORE_WRITE_3.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_MARK_ACCEPTED_STORE_UNAVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_MARK_ACCEPTED_STORE_WRITE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_MARK_AWAITING_RECIPIENT_STORE_UNAVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_MARK_AWAITING_RECIPIENT_STORE_WRITE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_MARK_RETRYABLE_STORE_UNAVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_MARK_RETRYABLE_STORE_WRITE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_MARK_TERMINAL_STORE_UNAVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_MARK_TERMINAL_STORE_WRITE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SEAL_AUTHORITY_MAIN_STORE_READ_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_EXPIRY_STORE_UNAVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_EXPIRY_STORE_READ_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_2.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_3.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_4.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_5.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_6.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_7.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_MAIN_STORE_READ_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_10.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_11.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_12.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_2.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_3.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_4.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_5.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_6.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_7.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_8.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SUBMIT_PROTOCOL_9.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_MISSING_INVITE_INVALID_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_MISSING_SPACE_AUTHORITY_REQUIRED_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_UNAVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_WRITE_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_WRITE_2.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_WRITE_3.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_WORKER_BUILD_LOCAL_STORE_NOT_OPEN_1.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_WORKER_BUILD_LOCAL_STORE_NOT_OPEN_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_WIDTH_EMPTY.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_HEIGHT_EMPTY.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_READER_CREATE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_ORIENTATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_PIXELS_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_DIMENSION_LIMIT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_ALLOCATION_LIMIT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_LUMA_BUFFER_INVALID.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_RGB_BUFFER_INVALID.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_CMYK_BUFFER_INVALID.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SIXTEEN_BIT_UNSUPPORTED.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_SOURCE_READ.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_RESULT_SEND_DISCONNECTED.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_THREAD_SPAWN.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WAIT_TIMEOUT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WAIT_DISCONNECTED.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_DEADLINE_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_PAGE_COUNT_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WIDTH_NONFINITE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_HEIGHT_NONFINITE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WIDTH_NONPOSITIVE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_HEIGHT_NONPOSITIVE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_RGBA_BUFFER_INVALID.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_ENCODE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_EMPTY.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_OVER_LIMIT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_LIMIT_EXHAUSTED.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_PROJECT_ID_EMPTY.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_SOURCE_EMPTY.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_SPACE_ID.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_ORIGIN_PROJECT_ID.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_REVISION_ID.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_DISPLAY_NAME.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_MEDIA_TYPE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_PLAINTEXT_SIZE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHER_ENCRYPT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHER_CREATE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_PLAINTEXT_SIZE_OVERFLOW.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_PLAINTEXT_EXCEEDS_DECLARED_SIZE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_NONCE_DRAW_EXHAUSTED.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHERTEXT_TOTAL_SIZE_OVERFLOW.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_FRAME_PADDING_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_FRAME_COUNT_EMPTY.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_FINAL_PLAINTEXT_SIZE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_FINAL_CIPHERTEXT_SIZE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHERTEXT_EMPTY.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_FRAME_RECORD_LIMIT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_FRAME_RECORD_SIZE_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_CONTENT_KEY_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_STORED_FRAME_COUNT_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::FILES_INGEST_PICKED_SOURCE_NOT_REGULAR.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_3.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_4.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_5.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_BINDING_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_BINDING_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_BINDING_3.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_3.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_4.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_5.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILE_SCOPE_ID_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILE_SCOPE_ID_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILE_PREVIEW_AUTHORITY_STATE_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_MATERIALIZED_FILE_ACCESS_AUTHORITY_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_MATERIALIZED_FILE_ACCESS_AUTHORITY_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_MATERIALIZED_FILE_ACCESS_AUTHORITY_3.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_PERSIST_FILE_AUTHORITY_CONTEXT_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILES_RUNTIME_LOAD_FILE_AUTHORITY_RECORD_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILES_RUNTIME_LOAD_FILE_AUTHORITY_RECORD_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_AUTHORITY_CLEAR_FILE_RESTORE_PENDING_REVALIDATION_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_EMBED_DECRYPT_LOCAL_RENDITION_FRAME_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_CREATE_FILE_FOLDER.as_str(),
    RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_RENAME_FILE_NODE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_MOVE_FILE_NODE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_MOVE_FILE_NODE_TO_TRASH.as_str(),
    RuntimeDiagnosticErrorClass::FILES_TREE_RESPONSE_RESTORE_FILE_NODE_FROM_TRASH.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_SIGN_ROOT_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_ENVELOPE_SERIALIZE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_OBJECT_KEY_ROOT_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_TRANSITION_REFUSED.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_SIGNING_SPACE_OWNERSHIP_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_DRAIN_PENDING_FILE_UPLOADS_AGAINST_CONFIGURED_RELAY_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_UPLOAD_PROJECT_FILE_AGAINST_CONFIGURED_RELAY_IF_AVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_FETCH_EMBEDDED_FILE_PREVIEWS_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_MATERIALIZE_FILE_AGAINST_CONFIGURED_RELAY_IF_AVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_CLOUD_LIFECYCLE_OPERATIONS_DRAIN_PENDING_FILE_DELETES_AGAINST_CONFIGURED_RELAY_IF_AVAILABLE_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_DOCUMENT_EMBED_OPERATIONS_WRITE_FILE_EMBED_ORIGINAL_TO_WRITER_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_5.as_str(),
    RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_3.as_str(),
    RuntimeDiagnosticErrorClass::FILES_FRAME_LOCAL_ORIGINAL_DECRYPT_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_DOWNLOAD_CAPABILITY_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_DRAIN_OWNED_SPACE_CLEANUPS.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_DRAIN_ACCOUNT_BACKUP_CLEANUP.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_SEND_SIGNED_PROVIDER_CLEANUP.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_CALL_DRAIN_SPACE_CLEANUP_REQUESTS.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_3.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_4.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_5.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_COMPLETION_CLAIMED_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_3.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_COMPLETION_CLAIMED_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_ENSURE_UPLOAD_CONTINUES_6.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_UPLOAD_FILE_JOB_WITH_BROKER_UPLOAD_STORE_TICKET_4.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_ENSURE_UPLOAD_CONTINUES_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_BEGIN_UPLOAD_SESSION_UPLOAD_STORE_TICKET_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_WAIT_FOR_ACCOUNT_UPLOAD_SLOT_ENSURE_UPLOAD_CONTINUES_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_BROKER_UPLOAD_ORCHESTRATION_WAIT_FOR_ACCOUNT_UPLOAD_SLOT_ENSURE_UPLOAD_CONTINUES_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_CLOUD_LIFECYCLE_OPERATIONS_DRAIN_PENDING_FILE_UPLOADS_WITH_BROKER_UPLOAD_STORE_TICKET_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_CLOUD_LIFECYCLE_OPERATIONS_UPLOAD_PROJECT_FILE_WITH_BROKER_UPLOAD_STORE_TICKET_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_CALL_FILES_CLOUD_LIFECYCLE_OPERATIONS_UPLOAD_FILE_JOB_WITH_AUTHORITY_UPLOAD_STORE_TICKET_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_OBSERVER_CONTEXT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_STORED_SOURCE_CONTEXT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_RUNTIME_ENTRY_CONTEXT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_QUARANTINE_OPEN_EXTERNAL_CONTEXT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_QUARANTINE_EXPORT_CONTEXT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_SCOPE_PLAINTEXT_CLEANUP_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_REVOKED_SCOPE_PLAINTEXT_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_CLEANUP_FILE_PLAINTEXT_FOR_SCOPE_AND_GRANT_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_CLEANUP_FILE_PLAINTEXT_FOR_SCOPE_AND_GRANT_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_CLEANUP_FILE_PLAINTEXT_FOR_SCOPE_AND_GRANT_3.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_2.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_3.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_RECOVER_FILE_MATERIALIZATIONS_4.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DEFERRED_CLEANUP_DRAIN_RECOVERED_ACCESS_SESSION_1.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_SETTLEMENT_RETRY_LIMIT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_CLEANUP_AUTHORITY_UPDATE_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_WINDOW_SHOW.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_WINDOW_UNMINIMIZE.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_WINDOW_SET_FOCUS.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_REVEAL_PHRASE_REFRESH.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_CONFIRM_VERIFICATION_REFRESH.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_MUTATION_ALL_SURFACES_REFRESH.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_MEMBERSHIP_CHANGE_REFRESH.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_BRIDGE_UNLOCK_REFRESH.as_str(),
    RuntimeDiagnosticErrorClass::BRIDGE_LOCAL_CHANGE_REFRESH.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_REMINDER_RECONCILE_RETRY.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_CAPTURE_PARSER_RESOURCE_ROOT.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_MAIN_WINDOW_PRESENTATION.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_OFFLINE.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_TOO_LARGE.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_REJECTED.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_PRODUCT_ENCODE.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_BUNDLE_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_ENDPOINT_PARSE.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_ENDPOINT_JOIN.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_CLIENT_BUILD.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_RECEIPT_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_SEND.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_READ.as_str(),
    JsonFailureSite::FeedbackJson.code(serde_json::error::Category::Io),
    JsonFailureSite::FeedbackJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::FeedbackJson.code(serde_json::error::Category::Data),
    JsonFailureSite::FeedbackJson.code(serde_json::error::Category::Eof),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::EmptyHost),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::IdnaError),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::InvalidPort),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::InvalidIpv4Address),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::InvalidIpv6Address),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::InvalidDomainCharacter),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::RelativeUrlWithoutBase),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::RelativeUrlWithCannotBeABaseBase),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::SetHostOnCannotBeABaseUrl),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::Overflow),
    UrlFailureSite::FeedbackUrl.code(UrlParseFailure::Unrecognized),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_BUILDER.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_CONNECT.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_TIMEOUT.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_REDIRECT.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_STATUS.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_BODY.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_REQUEST.as_str(),
    RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_OTHER.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_FEEDBACK_WINDOW_FOCUS.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_FEEDBACK_WINDOW_OPEN.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_FEEDBACK_EVENT_EMIT.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_LEGAL_NOTICES_EVENT_EMIT.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_MENU_SHORTCUT_WINDOW_OPEN.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_MENU_SHORTCUT_WINDOW_FOCUS.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_MENU_SHORTCUT_EVENT_EMIT.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_MENU_SHORTCUT_ENABLE.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_DOCUMENT_PDF_WEBVIEW.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_WORD_IMAGE_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_WORD_PACKAGE_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_MAIN_WINDOW_RESTORE.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_OUTBOX_RESTART_RECONCILIATION.as_str(),
    RuntimeDiagnosticErrorClass::DESKTOP_BACKGROUND_RESTART_RECONCILIATION.as_str(),
    "desktop-host-refresh",
    "desktop-search-thread-spawn",
    "desktop-bridge-server",
    "sync-membership-lifecycle-observation",
    "sync-service-host",
    RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_STATE_READ_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_STATE_WRITE_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_NOT_LIVE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_GRANT_EPOCH_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_GRANT_VALIDATION_REFUSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_POLICY_PROVIDER_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_RUNTIME_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_RUNTIME_ERROR.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_PROVIDER_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORITY_BINDING_OR_DEVICE_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_HOME_ACCOUNT_RECOVERY_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_HOME_LOCAL_SPACE_NOTICE_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_HOME_MEMBERSHIP_RETRY_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_TIMESTAMP_HOME_INVITE_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_LOSS_AUTHORITY_STATE_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_RUNTIME_AUTHORITY_ACCOUNT_BINDING_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_RUNTIME_AUTHORITY_PROVIDER_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_KERNEL_STATUS_SELECTION_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_REQUEST_STORE_GATE_CLOSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_REQUEST_RUNTIME_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_ACCOUNT_BINDING_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PROVIDER_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PRESENTATION_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_RUNTIME_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_RUNTIME_ERROR.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PROVIDER_ACCOUNT_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_READINESS_STORE_GATE_CLOSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_BEFORE_AUTHORIZATION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AFTER_AUTHORIZATION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_LEASE_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AUTHORIZATION_DENIED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AUTHORIZATION_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_LEASE_CLOSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_BEFORE_AUTHORIZATION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AFTER_AUTHORIZATION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_LEASE_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AUTHORIZATION_DENIED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AUTHORIZATION_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_LEASE_CLOSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_READINESS_STORE_GATE_CLOSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_READINESS_RUNTIME_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_RECEIPT_ZERO_DELIVERY_TIME.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_CLOCK_BEFORE_UNIX_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_CLOCK_NUMERIC_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_CLOCK_NOT_POSITIVE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_ACCOUNT_RECOVERY_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_CONFLICTING_CARRIER_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_CONFLICTING_CARRIER_AUTHOR_DEVICE_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_LINKED_FILE_DELETED_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_REMOVAL_STUCK_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_MEMBERSHIP_RETRY_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_PRODUCT_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_WORKSPACE_AUTHORITY_ACCOUNT_BINDING_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_WORKSPACE_AUTHORITY_PROVIDER_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_STORE_OPEN_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_COLLECT_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_LOCKED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_STORE_GATE_CLOSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_EXISTING_CANCELLATION_BEFORE_UNIX_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_EXISTING_CANCELLATION_NUMERIC_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_EXISTING_CANCELLATION_NOT_POSITIVE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CONTEXT_LOAD_RECORD_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_BEFORE_UNIX_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_NUMERIC_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_NOT_POSITIVE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_RECORD_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_DENIAL_COMMIT_CONTEXT_RETRY_EXHAUSTED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_DELIVERY_RECORD_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_COMMIT_RECORD_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_COMMIT_CONTEXT_RETRY_EXHAUSTED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_BEFORE_UNIX_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_NUMERIC_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_NOT_POSITIVE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_ALREADY_DISMISSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_ALREADY_CANCELLED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_RECORD_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_ROUTE_PATH_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_COMMIT_CONTEXT_RETRY_EXHAUSTED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DISMISS_COMMIT_BEFORE_UNIX_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DISMISS_COMMIT_NUMERIC_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DISMISS_COMMIT_NOT_POSITIVE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_DISMISS_COMMIT_CONTEXT_RETRY_EXHAUSTED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_COMMIT_MEMBERSHIP_RETRY_ROW_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_COMMIT_ACCOUNT_RECOVERY_ROW_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_COMMIT_LOCAL_SPACE_ROW_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_RECOVERY_BEFORE_UNIX_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_RECOVERY_NUMERIC_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_RECOVERY_NOT_POSITIVE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DELIVERY_COMMIT_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DELIVERY_COMMIT_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DELIVERY_COMMIT_REGISTRATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DELIVERY_COMMIT_RECORD_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_REGISTRATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_INTENT_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_SPACE_NAME_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PRODUCT_READINESS_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PRODUCT_READINESS_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PROVIDER_DENIAL_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PROVIDER_DENIAL_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PROVIDER_DENIAL_REGISTRATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_PROVIDER_DENIAL_RECORD_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_REMINDER_REQUEST_LOCKED_AUTHORITY.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_EPOCH_STEP.as_str(),
    RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_INITIAL_EPOCH_CLOSED_DETAIL.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_HEAD_DIGEST_STEP.as_str(),
    RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_INITIAL_HEAD_DIGEST_CLOSED_DETAIL.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_SIGNATURE_STEP.as_str(),
    RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_INITIAL_SIGNATURE_CLOSED_DETAIL.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_MESSAGE_STEP.as_str(),
    RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_INITIAL_MESSAGE_CLOSED_DETAIL.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETIRE_DEVICE_MLS_STEP.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SELF_UPDATE_MLS_STEP.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_REMOVE_MEMBER_MLS_STEP.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_CLOSURE_MLS_STEP.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_STEP.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_STEP.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_HELD_CONTENT_IDENTITY_STEP.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_SIGNATURE_MALFORMED_ENCODING.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_SIGNATURE_UNSUPPORTED_VERSION.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_SIGNATURE_UNSUPPORTED_CANONICALIZATION.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_SIGNATURE_EMPTY_FIELD.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_SIGNATURE_PAYLOAD_HASH_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_SIGNATURE_SIGNATURE_INVALID.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_MALFORMED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_WRONG_SCHEMA.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_SCOPE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_ZERO_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_EPOCH_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_GENERATION.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_PROJECT.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_DUPLICATE_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_DOCUMENT_SET.as_str(),
    RuntimeDiagnosticErrorClass::BACKGROUND_OPTIONAL_GRANT.as_str(),
    RuntimeDiagnosticErrorClass::BACKGROUND_DELIVERY_MILLIS_EMPTY.as_str(),
    RuntimeDiagnosticErrorClass::BACKGROUND_DELIVERY_MILLIS_INVALID_DIGIT.as_str(),
    RuntimeDiagnosticErrorClass::BACKGROUND_DELIVERY_MILLIS_POS_OVERFLOW.as_str(),
    RuntimeDiagnosticErrorClass::BACKGROUND_DELIVERY_MILLIS_NEG_OVERFLOW.as_str(),
    RuntimeDiagnosticErrorClass::BACKGROUND_DELIVERY_MILLIS_ZERO.as_str(),
    RuntimeDiagnosticErrorClass::BACKGROUND_DELIVERY_MILLIS_OTHER.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DELETE_DRAIN_OUTCOME.as_str(),
    RuntimeDiagnosticErrorClass::FILES_SPACE_MANIFEST.as_str(),
    RuntimeDiagnosticErrorClass::FILES_MEMBER_NAME.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DELETION_TITLE_USAGE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_DELETION_TITLE_STATE.as_str(),
    RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_INSUFFICIENT_INFORMATION.as_str(),
    RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_INVALID_COMPONENT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_IO.as_str(),
    RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_OTHER.as_str(),
    RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT.as_str(),
    RuntimeDiagnosticErrorClass::FILES_OUTBOX_LINK_JSON.as_str(),
    RuntimeDiagnosticErrorClass::FILES_ENTRY_AUTHOR.as_str(),
    RuntimeDiagnosticErrorClass::FILES_TARGET_METADATA.as_str(),
    RuntimeDiagnosticErrorClass::FILES_KEY_COMMITMENT_METADATA.as_str(),
    JsonFailureSite::FilesFolderLinkJson.code(serde_json::error::Category::Io),
    JsonFailureSite::FilesFolderLinkJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::FilesFolderLinkJson.code(serde_json::error::Category::Data),
    JsonFailureSite::FilesFolderLinkJson.code(serde_json::error::Category::Eof),
    RuntimeDiagnosticErrorClass::FILES_FOLDER_LINK_JSON.as_str(),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::EmptyScopeId),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::EmptyStreamId),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::ScopeIdTooLong),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::StreamIdTooLong),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::InvalidScopeId),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::InvalidStreamId),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::EmptyPayload),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::EmptyPublicData),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::PublicDataTooLong),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::EmptyKeyMaterial),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::InvalidEpoch),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::InvalidSequence),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::KeyDerivationFailed),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::SignatureMismatch),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::InvalidPublicData),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::InvalidHeadAttestation),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::ParticipantNotGranted),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::EmptyParticipantId),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::EmptySerializedGroupState),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::InvalidSerializedGroupState),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::InvalidKeyPackageBinding),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::WelcomeNotAddressed),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::WelcomeScopeMismatch),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch),
    EnvelopeFailureSite::DocumentHeldContentIdentity.code(EnvelopeFailure::OpenMlsLifecycleFailed),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::EmptyScopeId),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::EmptyStreamId),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::EmptyFileId),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::EmptyRevisionId),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::ScopeIdTooLong),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::StreamIdTooLong),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::InvalidScopeId),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::InvalidStreamId),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::InvalidEpoch),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::InvalidSequence),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::EmptyProtectedBody),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::EmptyPublicData),
    EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape.code(facets_crypto::EnvelopeShapeError::PublicDataTooLong),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_INVALID_COORDINATES.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_INVALID_BODY.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_INVALID_PART_SET.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_INVALID_PART_ENCODING.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_PART_DIGEST_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_BUNDLE_ID_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_KEY_DERIVATION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_ENCRYPTION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_AUTHENTICATION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_NONCE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_MALFORMED_PADDING.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_DEVICE_SIGNING_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_OPEN_DEVICE_SIGNATURE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_INVALID_COORDINATES.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_INVALID_BODY.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_INVALID_PART_SET.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_INVALID_PART_ENCODING.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_PART_DIGEST_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_BUNDLE_ID_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_KEY_DERIVATION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_ENCRYPTION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_AUTHENTICATION_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_NONCE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_MALFORMED_PADDING.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_DEVICE_SIGNING_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_JOIN_PART_DECODE_DEVICE_SIGNATURE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_INVALID_PUBLIC_DATA.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_INVALID_AUTHORITY_STATE.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_MISSING_AUTHOR_PARTICIPANT_ID.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_MISSING_AUTHOR_DEVICE_ID.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_MISSING_AUTHORITY_FRONTIER_ID.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_MISSING_AUTHOR_DEVICE_SIGNATURE.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_MALFORMED_AUTHORITY_FRONTIER_ID.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_MISSING_FRONTIER_STATE.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_SCOPE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_STREAM_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_FRONTIER_EPOCH_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_UNKNOWN_AUTHORITY_FRONTIER.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_AUTHORITY_FRONTIER_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_PARTICIPANT_NOT_GRANTED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_PARTICIPANT_PUBLISH_DENIED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_PARTICIPANT_REMOVED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_DEVICE_NOT_GRANTED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_DEVICE_REVOKED.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REFUSAL_HEADER_DEVICE_SIGNATURE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REPLAY_CURSOR_STORE.as_str(),
    RuntimeDiagnosticErrorClass::DOCUMENT_REPLAY_CURSOR.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_ADMISSION_TERMINALIZE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_ADMISSION_DISCARD.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_ADMISSION_RESET.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_ADMISSION_CANDIDATE_READ.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_ADMISSION_JOBS_READ.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_ADMISSION_AUTHORITY_READ.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_RELAY_CONFIG.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_HOLD_STORE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_MALFORMED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_WRONG_SCHEMA.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_SCOPE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_ZERO_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_EPOCH_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_INVALID_GENERATION.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_INVALID_PROJECT.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_INVALID_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_DUPLICATE_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_JOIN_STRUCTURE_ENCODE_INVALID_DOCUMENT_SET.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_REMOVED_CATCHUP_OUTCOME.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_DELETE_AUTHOR_STORE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_DELETE_REQUEST_STORE.as_str(),
    JsonFailureSite::SpacesNoticeEncodeJson.code(serde_json::error::Category::Io),
    JsonFailureSite::SpacesNoticeEncodeJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::SpacesNoticeEncodeJson.code(serde_json::error::Category::Data),
    JsonFailureSite::SpacesNoticeEncodeJson.code(serde_json::error::Category::Eof),
    RuntimeDiagnosticErrorClass::SPACES_NOTICE_LOCAL_ROOT.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_NOTICE_DELIVERY_BINDING_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_NOTICE_PENDING_BINDING_POISONED.as_str(),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::EmptyScopeId),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::EmptyStreamId),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::ScopeIdTooLong),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::StreamIdTooLong),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::InvalidScopeId),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::InvalidStreamId),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::EmptyPayload),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::EmptyPublicData),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::PublicDataTooLong),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::EmptyKeyMaterial),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::InvalidEpoch),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::InvalidSequence),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::KeyDerivationFailed),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::SignatureMismatch),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::InvalidPublicData),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::InvalidHeadAttestation),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::ParticipantNotGranted),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::EmptyParticipantId),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::EmptySerializedGroupState),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::InvalidSerializedGroupState),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::InvalidKeyPackageBinding),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::WelcomeNotAddressed),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::WelcomeScopeMismatch),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch),
    EnvelopeFailureSite::SpacesClosureMls.code(EnvelopeFailure::OpenMlsLifecycleFailed),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyScopeId),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyStreamId),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyFileId),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyRevisionId),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::ScopeIdTooLong),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::StreamIdTooLong),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidScopeId),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidStreamId),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidEpoch),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidSequence),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyProtectedBody),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyPublicData),
    EnvelopeShapeFailureSite::SpacesClosureMlsShape.code(facets_crypto::EnvelopeShapeError::PublicDataTooLong),
    RuntimeDiagnosticErrorClass::SPACES_CLOSURE_WORKER_BINDING_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_CLOSURE_PROOF_BINDING_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_CLOSURE_EXISTING_BINDING_POISONED.as_str(),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::EmptyScopeId),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::EmptyStreamId),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::EmptyFileId),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::EmptyRevisionId),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::ScopeIdTooLong),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::StreamIdTooLong),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::InvalidScopeId),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::InvalidStreamId),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::InvalidEpoch),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::InvalidSequence),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::EmptyProtectedBody),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::EmptyPublicData),
    EnvelopeShapeFailureSite::SpacesClosureScopeShape.code(facets_crypto::EnvelopeShapeError::PublicDataTooLong),
    RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_STALE_NOTICE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_ROSTER.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_CUTOFF.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INVITE_UPLOAD_JOIN_CANCELLED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INVITE_UPLOAD_JOIN_PANICKED.as_str(),
    JsonFailureSite::SpacesRemovalManifestJson.code(serde_json::error::Category::Io),
    JsonFailureSite::SpacesRemovalManifestJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::SpacesRemovalManifestJson.code(serde_json::error::Category::Data),
    JsonFailureSite::SpacesRemovalManifestJson.code(serde_json::error::Category::Eof),
    RuntimeDiagnosticErrorClass::SPACES_REMOVE_MEMBER_CONTROL_AUTHORIZE.as_str(),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::EmptyScopeId),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::EmptyStreamId),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::ScopeIdTooLong),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::StreamIdTooLong),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::InvalidScopeId),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::InvalidStreamId),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::EmptyPayload),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::EmptyPublicData),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::PublicDataTooLong),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::EmptyKeyMaterial),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::InvalidEpoch),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::InvalidSequence),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::KeyDerivationFailed),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::SignatureMismatch),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::InvalidPublicData),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::InvalidHeadAttestation),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::ParticipantNotGranted),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::EmptyParticipantId),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::EmptySerializedGroupState),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::InvalidSerializedGroupState),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::InvalidKeyPackageBinding),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::WelcomeNotAddressed),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::WelcomeScopeMismatch),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch),
    EnvelopeFailureSite::SpacesRemoveMemberMls.code(EnvelopeFailure::OpenMlsLifecycleFailed),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyScopeId),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyStreamId),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyFileId),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyRevisionId),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::ScopeIdTooLong),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::StreamIdTooLong),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidScopeId),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidStreamId),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidEpoch),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidSequence),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyProtectedBody),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyPublicData),
    EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape.code(facets_crypto::EnvelopeShapeError::PublicDataTooLong),
    RuntimeDiagnosticErrorClass::SPACES_SELF_UPDATE_CONTROL_AUTHORIZE.as_str(),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::EmptyScopeId),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::EmptyStreamId),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::ScopeIdTooLong),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::StreamIdTooLong),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::InvalidScopeId),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::InvalidStreamId),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::EmptyPayload),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::EmptyPublicData),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::PublicDataTooLong),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::EmptyKeyMaterial),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::InvalidEpoch),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::InvalidSequence),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::KeyDerivationFailed),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::SignatureMismatch),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::InvalidPublicData),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::InvalidHeadAttestation),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::ParticipantNotGranted),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::EmptyParticipantId),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::EmptySerializedGroupState),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::InvalidSerializedGroupState),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::InvalidKeyPackageBinding),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::WelcomeNotAddressed),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::WelcomeScopeMismatch),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch),
    EnvelopeFailureSite::SpacesSelfUpdateMls.code(EnvelopeFailure::OpenMlsLifecycleFailed),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyScopeId),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyStreamId),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyFileId),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyRevisionId),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::ScopeIdTooLong),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::StreamIdTooLong),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidScopeId),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidStreamId),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidEpoch),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidSequence),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyProtectedBody),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyPublicData),
    EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape.code(facets_crypto::EnvelopeShapeError::PublicDataTooLong),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::EmptyScopeId),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::EmptyStreamId),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::ScopeIdTooLong),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::StreamIdTooLong),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::InvalidScopeId),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::InvalidStreamId),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::EmptyPayload),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::EmptyPublicData),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::PublicDataTooLong),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::EmptyKeyMaterial),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::InvalidEpoch),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::InvalidSequence),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::KeyDerivationFailed),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::SignatureMismatch),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::InvalidPublicData),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::InvalidHeadAttestation),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::ParticipantNotGranted),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::EmptyParticipantId),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::EmptySerializedGroupState),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::InvalidSerializedGroupState),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::InvalidKeyPackageBinding),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::WelcomeNotAddressed),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::WelcomeScopeMismatch),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch),
    EnvelopeFailureSite::SpacesRetireDeviceMls.code(EnvelopeFailure::OpenMlsLifecycleFailed),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyScopeId),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyStreamId),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyFileId),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyRevisionId),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::ScopeIdTooLong),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::StreamIdTooLong),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidScopeId),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidStreamId),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidEpoch),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::InvalidSequence),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyProtectedBody),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::EmptyPublicData),
    EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape.code(facets_crypto::EnvelopeShapeError::PublicDataTooLong),
    RuntimeDiagnosticErrorClass::SPACES_CANONICAL_BINDING_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_OUTCOME.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RECONCILIATION_BINDING_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_MALFORMED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_WRONG_SCHEMA.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_SCOPE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_ZERO_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_EPOCH_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_GENERATION.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_PROJECT.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_DUPLICATE_BINDING.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_DOCUMENT_SET.as_str(),
    JsonFailureSite::SpacesRetainedSchemaJson.code(serde_json::error::Category::Io),
    JsonFailureSite::SpacesRetainedSchemaJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::SpacesRetainedSchemaJson.code(serde_json::error::Category::Data),
    JsonFailureSite::SpacesRetainedSchemaJson.code(serde_json::error::Category::Eof),
    JsonFailureSite::SpacesProjectReplayJson.code(serde_json::error::Category::Io),
    JsonFailureSite::SpacesProjectReplayJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::SpacesProjectReplayJson.code(serde_json::error::Category::Data),
    JsonFailureSite::SpacesProjectReplayJson.code(serde_json::error::Category::Eof),
    JsonFailureSite::SpacesBindingRemoveJson.code(serde_json::error::Category::Io),
    JsonFailureSite::SpacesBindingRemoveJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::SpacesBindingRemoveJson.code(serde_json::error::Category::Data),
    JsonFailureSite::SpacesBindingRemoveJson.code(serde_json::error::Category::Eof),
    JsonFailureSite::SpacesBindingStructureJson.code(serde_json::error::Category::Io),
    JsonFailureSite::SpacesBindingStructureJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::SpacesBindingStructureJson.code(serde_json::error::Category::Data),
    JsonFailureSite::SpacesBindingStructureJson.code(serde_json::error::Category::Eof),
    JsonFailureSite::SpacesProjectStructureJson.code(serde_json::error::Category::Io),
    JsonFailureSite::SpacesProjectStructureJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::SpacesProjectStructureJson.code(serde_json::error::Category::Data),
    JsonFailureSite::SpacesProjectStructureJson.code(serde_json::error::Category::Eof),
    RuntimeDiagnosticErrorClass::SPACES_STRUCTURE_BINDING_POISONED.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_REORDER_STORE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_PROJECT_COMMIT_STORE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_PROJECT_RECONCILE_STORE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_PROJECT_REPLAY_STORE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_CREATE_RESULT_STORE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_CREATE_FAILURE_STORE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_CREATE_COMMIT_STORE.as_str(),
    JsonFailureSite::SpacesInitialHeaderJson.code(serde_json::error::Category::Io),
    JsonFailureSite::SpacesInitialHeaderJson.code(serde_json::error::Category::Syntax),
    JsonFailureSite::SpacesInitialHeaderJson.code(serde_json::error::Category::Data),
    JsonFailureSite::SpacesInitialHeaderJson.code(serde_json::error::Category::Eof),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::EmptyScopeId),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::EmptyStreamId),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::ScopeIdTooLong),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::StreamIdTooLong),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::InvalidScopeId),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::InvalidStreamId),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::EmptyPayload),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::EmptyPublicData),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::PublicDataTooLong),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::EmptyKeyMaterial),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::InvalidEpoch),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::InvalidSequence),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::KeyDerivationFailed),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::SignatureMismatch),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::InvalidPublicData),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::InvalidHeadAttestation),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::ParticipantNotGranted),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::EmptyParticipantId),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::EmptySerializedGroupState),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::InvalidSerializedGroupState),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::InvalidKeyPackageBinding),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::WelcomeNotAddressed),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::WelcomeScopeMismatch),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch),
    EnvelopeFailureSite::SpacesInitialMessage.code(EnvelopeFailure::OpenMlsLifecycleFailed),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::EmptyScopeId),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::EmptyStreamId),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::EmptyFileId),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::EmptyRevisionId),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::ScopeIdTooLong),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::StreamIdTooLong),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::InvalidScopeId),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::InvalidStreamId),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::InvalidEpoch),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::InvalidSequence),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::EmptyProtectedBody),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::EmptyPublicData),
    EnvelopeShapeFailureSite::SpacesInitialMessageShape.code(facets_crypto::EnvelopeShapeError::PublicDataTooLong),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::EmptyScopeId),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::EmptyStreamId),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::ScopeIdTooLong),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::StreamIdTooLong),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::InvalidScopeId),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::InvalidStreamId),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::EmptyPayload),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::EmptyPublicData),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::PublicDataTooLong),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::EmptyKeyMaterial),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::InvalidEpoch),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::InvalidSequence),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::KeyDerivationFailed),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::SignatureMismatch),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::InvalidPublicData),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::InvalidHeadAttestation),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::ParticipantNotGranted),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::EmptyParticipantId),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::EmptySerializedGroupState),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::InvalidSerializedGroupState),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::InvalidKeyPackageBinding),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::WelcomeNotAddressed),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::WelcomeScopeMismatch),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch),
    EnvelopeFailureSite::SpacesInitialHeadDigest.code(EnvelopeFailure::OpenMlsLifecycleFailed),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::EmptyScopeId),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::EmptyStreamId),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::EmptyFileId),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::EmptyRevisionId),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::ScopeIdTooLong),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::StreamIdTooLong),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::InvalidScopeId),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::InvalidStreamId),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::InvalidEpoch),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::InvalidSequence),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::EmptyProtectedBody),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::EmptyPublicData),
    EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape.code(facets_crypto::EnvelopeShapeError::PublicDataTooLong),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_CONTROL.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_BINDING_KEY.as_str(),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::EmptyScopeId),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::EmptyStreamId),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::ScopeIdTooLong),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::StreamIdTooLong),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::InvalidScopeId),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::InvalidStreamId),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::EmptyPayload),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::EmptyPublicData),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::PublicDataTooLong),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::EmptyKeyMaterial),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::InvalidEpoch),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::InvalidSequence),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::KeyDerivationFailed),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::SignatureMismatch),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::InvalidPublicData),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::InvalidHeadAttestation),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::ParticipantNotGranted),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::EmptyParticipantId),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::EmptySerializedGroupState),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::InvalidSerializedGroupState),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::InvalidKeyPackageBinding),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::WelcomeNotAddressed),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::WelcomeScopeMismatch),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::OpenMlsOwnLeafSigningKeyMismatch),
    EnvelopeFailureSite::SpacesInitialEpoch.code(EnvelopeFailure::OpenMlsLifecycleFailed),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::EmptyScopeId),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::EmptyStreamId),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::EmptyFileId),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::EmptyRevisionId),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::ScopeIdTooLong),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::StreamIdTooLong),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::InvalidScopeId),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::InvalidStreamId),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::InvalidEpoch),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::InvalidSequence),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::EmptyProtectedBody),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::ProtectedBodyTooLong),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::EmptyPublicData),
    EnvelopeShapeFailureSite::SpacesInitialEpochShape.code(facets_crypto::EnvelopeShapeError::PublicDataTooLong),
    RuntimeDiagnosticErrorClass::SPACES_CREATE_REPLAY_STORE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_FRONTIER_METADATA.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_INITIAL_FRONTIER_DIGEST.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_REPLAY_SPACE_VALIDATE.as_str(),
    RuntimeDiagnosticErrorClass::SPACES_REPLAY_PROJECT_VALIDATE.as_str(),
    DateParseFailureSite::CaptureScheduleDateParse.code(facets_capture_parser::DateParseFailure::OutOfRange),
    DateParseFailureSite::CaptureScheduleDateParse.code(facets_capture_parser::DateParseFailure::Impossible),
    DateParseFailureSite::CaptureScheduleDateParse.code(facets_capture_parser::DateParseFailure::NotEnough),
    DateParseFailureSite::CaptureScheduleDateParse.code(facets_capture_parser::DateParseFailure::Invalid),
    DateParseFailureSite::CaptureScheduleDateParse.code(facets_capture_parser::DateParseFailure::TooShort),
    DateParseFailureSite::CaptureScheduleDateParse.code(facets_capture_parser::DateParseFailure::TooLong),
    DateParseFailureSite::CaptureScheduleDateParse.code(facets_capture_parser::DateParseFailure::BadFormat),
    DateParseFailureSite::CaptureScheduleDateParse.code(facets_capture_parser::DateParseFailure::Other),
    DateParseFailureSite::CaptureScheduleRfc3339Probe.code(facets_capture_parser::DateParseFailure::OutOfRange),
    DateParseFailureSite::CaptureScheduleRfc3339Probe.code(facets_capture_parser::DateParseFailure::Impossible),
    DateParseFailureSite::CaptureScheduleRfc3339Probe.code(facets_capture_parser::DateParseFailure::NotEnough),
    DateParseFailureSite::CaptureScheduleRfc3339Probe.code(facets_capture_parser::DateParseFailure::Invalid),
    DateParseFailureSite::CaptureScheduleRfc3339Probe.code(facets_capture_parser::DateParseFailure::TooShort),
    DateParseFailureSite::CaptureScheduleRfc3339Probe.code(facets_capture_parser::DateParseFailure::TooLong),
    DateParseFailureSite::CaptureScheduleRfc3339Probe.code(facets_capture_parser::DateParseFailure::BadFormat),
    DateParseFailureSite::CaptureScheduleRfc3339Probe.code(facets_capture_parser::DateParseFailure::Other),
    DateParseFailureSite::CaptureSchedulePreviewTaskDate.code(facets_capture_parser::DateParseFailure::OutOfRange),
    DateParseFailureSite::CaptureSchedulePreviewTaskDate.code(facets_capture_parser::DateParseFailure::Impossible),
    DateParseFailureSite::CaptureSchedulePreviewTaskDate.code(facets_capture_parser::DateParseFailure::NotEnough),
    DateParseFailureSite::CaptureSchedulePreviewTaskDate.code(facets_capture_parser::DateParseFailure::Invalid),
    DateParseFailureSite::CaptureSchedulePreviewTaskDate.code(facets_capture_parser::DateParseFailure::TooShort),
    DateParseFailureSite::CaptureSchedulePreviewTaskDate.code(facets_capture_parser::DateParseFailure::TooLong),
    DateParseFailureSite::CaptureSchedulePreviewTaskDate.code(facets_capture_parser::DateParseFailure::BadFormat),
    DateParseFailureSite::CaptureSchedulePreviewTaskDate.code(facets_capture_parser::DateParseFailure::Other),
    DateParseFailureSite::CaptureSchedulePreviewReminderLocal.code(facets_capture_parser::DateParseFailure::OutOfRange),
    DateParseFailureSite::CaptureSchedulePreviewReminderLocal.code(facets_capture_parser::DateParseFailure::Impossible),
    DateParseFailureSite::CaptureSchedulePreviewReminderLocal.code(facets_capture_parser::DateParseFailure::NotEnough),
    DateParseFailureSite::CaptureSchedulePreviewReminderLocal.code(facets_capture_parser::DateParseFailure::Invalid),
    DateParseFailureSite::CaptureSchedulePreviewReminderLocal.code(facets_capture_parser::DateParseFailure::TooShort),
    DateParseFailureSite::CaptureSchedulePreviewReminderLocal.code(facets_capture_parser::DateParseFailure::TooLong),
    DateParseFailureSite::CaptureSchedulePreviewReminderLocal.code(facets_capture_parser::DateParseFailure::BadFormat),
    DateParseFailureSite::CaptureSchedulePreviewReminderLocal.code(facets_capture_parser::DateParseFailure::Other),
    RuntimeDiagnosticErrorClass::CAPTURE_SCHEDULE_TIMEZONE_UNKNOWN.as_str(),
    RuntimeDiagnosticErrorClass::CAPTURE_SCHEDULE_UTC_YEAR_OUT_OF_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::CAPTURE_SCHEDULE_DATE_YEAR_OUT_OF_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::CAPTURE_SCHEDULE_EVENT_END_BEFORE_START.as_str(),
    RuntimeDiagnosticErrorClass::CAPTURE_SCHEDULE_WALL_CLOCK_DST_GAP.as_str(),
    RuntimeDiagnosticErrorClass::FILES_MANIFEST_TIME_FORMAT_COMPONENT_RANGE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_EXISTS_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_EXISTS_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_ENQUEUE_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_ENQUEUE_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_ENQUEUE_HOME_RECORD_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_ENQUEUE_RECORD_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_ENQUEUE_REGISTRATIONS_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_ENQUEUE_RECORDS_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_SNAPSHOT_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_SNAPSHOT_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_SNAPSHOT_REGISTRATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_COMMIT_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_COMMIT_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_COMMIT_REGISTRATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_DISMISS_COMMIT_RECORD_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CLICK_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CLICK_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CLICK_REGISTRATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CLICK_RECORD_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CONTEXT_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CONTEXT_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_CONTEXT_REGISTRATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_LOCK.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_MARKERS_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_REGISTRATIONS_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_SESSION_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_SESSION_RECORD_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_REMINDER_RECORD_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_REMINDER_RECORD_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_MARKER_DELETE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_ROUTER_RESTART_RECORDS_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INTENT_GRANT_EPOCH_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INTENT_HEAD_READ_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INTENT_HEAD_UNCONFIRMED.as_str(),
    JsonFailureSite::NotificationStoreIntentSerialization.code(serde_json::error::Category::Io),
    JsonFailureSite::NotificationStoreIntentSerialization.code(serde_json::error::Category::Syntax),
    JsonFailureSite::NotificationStoreIntentSerialization.code(serde_json::error::Category::Data),
    JsonFailureSite::NotificationStoreIntentSerialization.code(serde_json::error::Category::Eof),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INTENT_WRITE_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_ACCOUNT_BINDING_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_AUTHORITY_READ_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_AUTHORITY_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_RECORD_MISSING.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_AUTHORITY_SPACE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_TUPLE_MISMATCH.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_RECORD_READ_FAILED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_PROVIDER_REFUSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_GRANT_VALIDATION_REFUSED.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_PERSIST_SPACE_REMINDER_INTENTS.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_REMINDER_INTENT_IS_CURRENT.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_ALL_BACKGROUND_REMINDER_INTENTS.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_REMINDER_SPACE_NAMES.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_ALL_REMINDER_SCHEDULE_REGISTRATIONS.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_SCHEDULE_BACKGROUND_REMINDER_OCCURRENCE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_UPSERT_BACKGROUND_NOTIFICATION_RECORD.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_UPSERT_BACKGROUND_NOTIFICATION_RECORD_WITH_ACCOUNT_NOTIFICATION.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_INSERT_ACCOUNT_NOTIFICATION.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_MARK_ACCOUNT_NOTIFICATION_READ.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LOAD_BACKGROUND_NOTIFICATION_RECORD.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LOAD_REMINDER_SCHEDULE_REGISTRATION_BY_NOTIFICATION.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_ALL_BACKGROUND_NOTIFICATION_RECORDS.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_UPSERT_BACKGROUND_CLEANUP_MARKER.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_LIST_BACKGROUND_CLEANUP_MARKERS.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_DELETE_BACKGROUND_CLEANUP_MARKER.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_AVAILABLE_SPACE_GRANT_FOR_SPACE.as_str(),
    RuntimeDiagnosticErrorClass::NOTIFICATION_STORE_VALIDATED_SPACE_GRANT_FOR_SPACE.as_str(),
    "native-notification-worker",
    "native-notification-init",
    "native-notification-submit",
    "native-notification-authorize",
    "bridge-runtime-authority",
    "bridge-response-gate",
    "desktop-avatar-edit",
    "desktop-sync-activity",
    "spaces-read-model-unavailable",
    "shell-profile-unavailable",
    "home-read-model-unavailable",
    "spaces-own-member-returns-unavailable",
    "spaces-member-returns-unavailable",
    "spaces-pending-invites-unavailable",
    "spaces-query-storage-unavailable",
    APP_RUNTIME_SURFACE_READ_OPERATION,
    "background-kernel-status",
    "cloud-relay-configuration",
    "device-admission",
    "document-editor",
    "existing-device-unlock",
    "file-cleanup",
    "file-upload",
    "files-operation",
    "identity-assertion-publication",
    "invite-claim-processing",
    "invite-discovery",
    "invite-membership-admission",
    "invite-recipient-acceptance",
    "invite-relay-upload",
    "join-bundle-send",
    "live-sync",
    "local-bridge-dispatch",
    "manual-verification",
    "membership-authority-catchup",
    "membership-reconciliation",
    "membership-transition",
    "mls-artifact-receive",
    "native-account-ceremony",
    "product-sync",
    "recipient-invite-join",
    "account-check",
    "recipient-key-package-pool",
    "removed-member-catchup",
    "relay-health-check",
    "search",
    "space-forget",
    "sync-cycle",
    "sync-link",
    "sync-tick",

    RuntimeDiagnosticErrorClass::SECURITY_LINK_PUBLICATION_INTENT.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_LINK_PENDING_REQUEST_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_LINK_PUBLICATION_STATE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_LINK_COUNTERSIGNATURE_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_LINK_AUTHORITY_GENERATION_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_BOOTSTRAP_RECORD_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_PROFILE_MANIFEST_APPLY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_PROFILE_MANIFEST_COMMIT.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_PROFILE_MANIFEST_STAGE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_UNLOCK_BINDING_MANIFEST_APPLY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_UNLOCK_BINDING_MANIFEST_COMMIT.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_LOCKED_BOOTSTRAP_PROFILE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_LOCKED_BOOTSTRAP_MANIFEST_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_UNLOCK_BINDING_MANIFEST_STAGE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_INVITE_MATERIALIZATION_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_INVITE_MATERIALIZATION_RELAY_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_INVITE_MATERIALIZATION_CAPABILITY_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_INVITE_RECHECK_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_RELAY_RECHECK_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIM_LIVE_AUTHORITY_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIM_LIVE_SYNC_AUTHORITY_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_RESULT_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_CAPABILITY_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_SYNC_AUTHORITY_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_KEYING_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_SIBLINGS_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_PROFILE_KEY_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_INVITE_ISSUANCE_BOOTSTRAP_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_INVITE_ISSUANCE_PRUNE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_INVITE_ENVELOPE_RECORD_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_INVITE_CLAIM_RECORD_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_INVITE_RESULT_RECORD_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MANUAL_VERIFICATION_STORE_OPEN.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_VAULT_UNLOCK_ONBOARDING_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_FIXTURE_INVITE_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_FIXTURE_DELIVERED_INVITE_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_FIXTURE_ACCOUNT_KEY_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_PROVIDER_RESTORE_PENDING_MANIFEST_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_PROVIDER_RESTORE_MANIFEST_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_EXIT_NOTIFICATIONS_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_EXIT_CLEANUP_MARKER_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_LOCKED_BOOTSTRAP_PENDING_MANIFEST_LOAD.as_str(),

    RuntimeDiagnosticErrorClass::SECURITY_LINK_CHALLENGE_SIGNATURE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_UNLOCK_BINDING_STATEMENT.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_NOTICE_RELAY_CONFIG.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_NOTICE_REQUEST_FENCE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_NOTICE_ENQUEUE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_REMOTE_ACCOUNT_VERIFICATION.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MATERIALIZATION_ROUTING_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_ISSUANCE_DEVICE_SIGNER.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_ISSUANCE_MEMBERSHIP_OBSERVATION.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_INVITE_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_ACCOUNT_KEY_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_ACCOUNT_GENERATION_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_PIN_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_PIN_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_KEY_IDENTITY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_KEY_CHAIN.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_BOOTSTRAP_MARKER_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_CLAIM_SEAT_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MANUAL_BEGIN_PIN_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MANUAL_BEGIN_FINGERPRINT.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MANUAL_SESSION_DISMISS.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MANUAL_CONSUMED_PIN_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MANUAL_CONFIRM_PIN_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MANUAL_CONFIRM_FINGERPRINT.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_PRODUCT_JOIN_ATTENTION_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SECURITY_PREADMISSION_ASSERTION_RELAY_CLIENT.as_str(),
    RuntimeDiagnosticErrorClass::INVITE_UPLOAD_SECURITY_PREADMISSION_INVITE_RELAY_CLIENT.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_NATIVE_HANDOFF_LIVE_AUTHORITY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_HOME_AUTHORIZED_GRANTS_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_FIXTURE_INVITE_RELAY_PREPARATION.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_FIXTURE_KEYING_GROUP_RELOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_FIXTURE_KEYING_INITIAL_EPOCH.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_FIXTURE_FRONTIER_METADATA.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_FIXTURE_FRONTIER_METADATA_ENCODE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_GRANT_AUTHORITY_RECORD_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_ROOT_BINDING_VERIFY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_PROVISIONED_PLATFORM_KEY_FIELD.as_str(),

    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_OPENMLS_MEMBER_ADD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_ADMISSION_TRANSITION.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_ACTIVATION_TRANSITION.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLAIMED_INVITE_NEXT_AUTHORITY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_RECIPIENT_KEY_PACKAGE_GENERATE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_RECIPIENT_KEY_PACKAGE_CONTENT_IDENTITY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CURRENT_DEVICE_KEY_PACKAGE_SAVE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBER_RETURN_NEXT_AUTHORITY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBER_RETURN_KEY_PACKAGE_IDENTITY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MANUAL_VERIFICATION_PRESENCE_CONFIRM.as_str(),

    RuntimeDiagnosticErrorClass::SECURITY_CLOUD_ASYNC_REQUEST_FENCE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLOUD_ASYNC_RESPONSE_FENCE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLOUD_SYNC_REQUEST_FENCE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLOUD_ADMISSION_PREFLIGHT_RESPONSE_FENCE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLOUD_MEMBERSHIP_RESPONSE_FENCE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLOUD_EPOCH_RESERVATION_RESPONSE_FENCE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CLOUD_ADMISSION_PARTS_RESPONSE_FENCE.as_str(),

    RuntimeDiagnosticErrorClass::SECURITY_LINK_ACKNOWLEDGEMENT_BASE64.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_LINK_ACKNOWLEDGEMENT_JSON.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_LINK_CALLBACK_MAC_BASE64.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CONTROL_PAYLOAD_ENCODE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CONTROL_PAYLOAD_DECODE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_CONTROL_AUTHORITY_HEADER_ENCODE.as_str(),
    RuntimeDiagnosticErrorClass::SYNC_SOURCE_SECURITY_CONTROL_AUTHORITY_HEADER_ENCODE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_REPLAY_FALLBACK_KEYING_VALIDATE.as_str(),

    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_INTERRUPTED_DATABASE_REMOVE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_KEPT_VAULT_HEADER_OPEN.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_KEPT_VAULT_HEADER_READ.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_TRANSFER_DIRECTORY_CREATE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_TRANSFER_BOOTSTRAP_SIDECAR_MOVE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_TRANSFER_STAGING_INSTALL.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_SET_ASIDE_DIRECTORY_CREATE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_SET_ASIDE_FILES_MOVE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_SET_ASIDE_VAULT_MOVE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_START_OVER_REQUEST_WRITE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_START_OVER_REQUEST_READ.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_START_OVER_REQUEST_REMOVE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_EARLIER_VAULT_FILES_REMOVE.as_str(),

    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_RECOVERY_ROUND.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_PRESENTATION_ROUND.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_READ_CHANGE_PRESENTATION.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_PRODUCT_ROUND.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_FILE_UPLOAD_WORKER.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_JOIN_BUNDLE_WORKER.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_FILE_CLEANUP_WORKER.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_MISSING_RELAY_CONFIG.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_RELAY_CONFIG.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_RELAY_UNAVAILABLE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_ACCOUNT_VERIFICATION.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_CLOUD_SESSION.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_MEMBERSHIP_RECONCILIATION.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_MLS_ARTIFACT_RECEIVE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_CYCLE.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_KIND.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_CLAIM.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_RECEIPT.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_RESPONSE_EVENT.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_FROZEN_NATIVE_CUTOFF.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_CATCH_UP.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_CLOSURE_ATTEMPT_LOAD.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PROMOTION_AUTHORITY.as_str(),
    RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_CONTROL_RECEIPT.as_str(),

    RuntimeDiagnosticErrorClass::SECURITY_FIXTURE_PLATFORM_UNLOCK_RESPONSE.as_str(),
];

pub const RUNTIME_SYNC_ATTENTION_SOURCES: &[&str] = &[
    "account-invite-obligation",
    "claimed-invite-admission",
    "claimed-invite-join",
    "no-progress-backoff",
    "none",
    "pass-attention",
    "pass-follow-up",
    "transport-backoff",
];

pub const RUNTIME_SYNC_IMMEDIATE_REASONS: &[&str] = &[
    "attention-due",
    "bounded-no-progress",
    "durable-work-created",
    "follow-up-scheduled",
];

pub const RUNTIME_REPLAY_LANE_CARRIER_DETAILS: &[&str] = &[
    "native-carrier-consumed-ordinal-body-mismatch",
    "native-carrier-consumed-ordinal-receipt-ambiguous",
    "native-carrier-consumed-frontier-receipt-missing",
    "native-carrier-consumed-pre-frontier-receipt-missing",
    "native-carrier-pre-frontier-published-after-receipted-successor",
    "native-carrier-invalid-ordinal",
    "native-carrier-invalid-relay-sequence",
    "native-carrier-invalid-sender-facts",
    "native-carrier-conflicting-bodies-for-ordinal",
    "native-carrier-multiple-ordinal-claims",
    "native-carrier-wrong-author",
    "native-carrier-wrong-epoch",
    "native-carrier-wrong-lane",
    "native-carrier-wrong-profile",
    "native-carrier-wrong-scope",
    "native-carrier-wrong-space",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeStoreErrorDiagnostic {
    pub operation: &'static str,
    pub invite_id: Option<String>,
    pub space_id: Option<facets_sync::SpaceId>,
    pub error_variant: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeOperationErrorDiagnostic {
    pub operation: &'static str,
    pub stage: RuntimeDiagnosticStage,
    pub error_class: RuntimeDiagnosticErrorClass,
    pub relay_correlation_id: Option<String>,
    pub retryable: bool,
    pub http_status: Option<u16>,
    pub relay_response: Option<facets_sync::SafeRelayResponseCoordinates>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeOperationTransitionDiagnostic {
    pub operation: &'static str,
    pub stage: RuntimeDiagnosticStage,
    pub status: &'static str,
    pub scope_kind: &'static str,
    pub grant_epoch: Option<u64>,
    pub accepted_epoch: Option<u64>,
    pub base_epoch: Option<u64>,
    pub target_epoch: Option<u64>,
    pub relay_head_sequence: Option<u64>,
    pub accepted_cursor_sequence: Option<u64>,
    pub detail: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementOutcome {
    Success,
    Refused,
    Failed,
    Cancelled,
    Incomplete,
}

impl MeasurementOutcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Refused => "refused",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Incomplete => "incomplete",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeAdmissionTimingDiagnostic {
    pub stage: &'static str,
    pub epoch: u64,
    pub elapsed_ms: u64,
    pub outcome: MeasurementOutcome,
    pub reserve_ms: Option<u64>,
    pub preparation_ms: Option<u64>,
    pub author_seal_ms: Option<u64>,
    pub settlement_ms: Option<u64>,
    pub accepted_ms: Option<u64>,
    pub preflight_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeAdmissionTimingStage {
    Reserve,
    AuthorSeal,
    Preflight,
    Preparation,
    Settlement,
    Accepted,
}

impl RuntimeOperationTransitionDiagnostic {
    pub fn stage(
        operation: &'static str,
        stage: RuntimeDiagnosticStage,
        status: &'static str,
        scope_kind: &'static str,
    ) -> Self {
        Self {
            operation,
            stage,
            status,
            scope_kind,
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            detail: None,
        }
    }
}

impl RuntimeAdmissionTimingDiagnostic {
    pub fn measurements(&self) -> Vec<performance::PerformanceMeasurement> {
        use performance::{MeasurementCommand, MeasurementStage, PerformanceMeasurement};
        [
            (MeasurementStage::AdmissionTotal, Some(self.elapsed_ms)),
            (MeasurementStage::Preflight, self.preflight_ms),
            (MeasurementStage::Reserve, self.reserve_ms),
            (MeasurementStage::Preparation, self.preparation_ms),
            (MeasurementStage::AuthorSeal, self.author_seal_ms),
            (MeasurementStage::Settlement, self.settlement_ms),
            (MeasurementStage::Accepted, self.accepted_ms),
        ]
        .into_iter()
        .filter_map(|(stage, elapsed)| {
            let elapsed = elapsed?;
            let mut event = PerformanceMeasurement::new(
                MeasurementCommand::Admission,
                stage,
                std::time::Duration::from_millis(elapsed),
            );
            event.outcome = self.outcome;
            Some(event)
        })
        .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSyncPassSummaryDiagnostic {
    pub space_count: u64,
    pub waiting_space_count: u64,
    pub transport_unavailable: bool,
    pub follow_up_scheduled: bool,
    pub work_progressed: bool,
    pub obligations_durable_work_created: bool,
    pub obligations_unexpected_reason: Option<&'static str>,
    pub join_attention_delay_ms: Option<u64>,
    pub pass_attention_delay_ms: Option<u64>,
    pub final_attention_delay_ms: Option<u64>,
    pub selected_attention_source: &'static str,
    pub immediate_continuation_reason: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeDocumentLaneDiagnostic {
    pub message_code: &'static str,
    pub status: &'static str,
    pub error_category: Option<&'static str>,
    pub expected_part_count: Option<u64>,
    pub authored_part_count: Option<u64>,
    pub receipted_part_count: Option<u64>,
    pub fetched_count: Option<u64>,
    pub applied_count: Option<u64>,
    pub denied_count: Option<u64>,
    pub document_count: Option<u64>,
    pub outbox_count: Option<u64>,
    pub opaque_update_count: Option<u64>,
    pub mutation_ledger_count: Option<u64>,
    pub search_projection_count: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RuntimeOutboxPublishStatus {
    Attempting,
    Accepted,
    Rejected,
}

impl RuntimeOutboxPublishStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Attempting => "attempting",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
        }
    }
}

impl std::fmt::Debug for RuntimeOutboxPublishStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.as_str(), f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeOutboxPublishDiagnostic {
    pub status: RuntimeOutboxPublishStatus,
    pub lane_kind: &'static str,
    pub envelope_kind: &'static str,
    pub protection_profile: &'static str,
    pub epoch: u64,
    pub lane_sequence: u64,
    pub serialized_envelope_bytes: u64,
    pub serialized_payload_limit_bytes: u64,
    pub retryable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeOpenMlsApplicationDiagnostic {
    pub status: &'static str,
    pub diagnostic_ordinal: u64,
    pub application_semantic: &'static str,
    pub stream_role: &'static str,
    pub public_epoch_relation: &'static str,
    pub shared_group_state_persisted: bool,
    pub rejection_code: Option<&'static str>,
    pub prior_persisted_diagnostic_ordinal: Option<u64>,
    pub prior_persisted_stream_relation: Option<&'static str>,
    pub prior_persisted_stream_role: Option<&'static str>,
}

impl RuntimeDiagnosticErrorClass {
    pub fn sync_start_source_cause_diagnostic_class(error: &crate::RuntimeSyncStartError) -> Self {
        match error {
            crate::RuntimeSyncStartError::LocalStoreNotOpen { .. } => {
                Self::SYNC_CAUSE_START_LOCAL_STORE_NOT_OPEN
            }
            crate::RuntimeSyncStartError::InvalidSyncLocator => {
                Self::SYNC_CAUSE_START_INVALID_SYNC_LOCATOR
            }
            crate::RuntimeSyncStartError::AccountBindingRequired => {
                Self::SYNC_CAUSE_START_ACCOUNT_BINDING_REQUIRED
            }
            crate::RuntimeSyncStartError::SpaceGrantRequired => {
                Self::SYNC_CAUSE_START_SPACE_GRANT_REQUIRED
            }
            crate::RuntimeSyncStartError::SpaceCapabilityRequired => {
                Self::SYNC_CAUSE_START_SPACE_CAPABILITY_REQUIRED
            }
            crate::RuntimeSyncStartError::RuntimeMaterialRequired => {
                Self::SYNC_CAUSE_START_RUNTIME_MATERIAL_REQUIRED
            }
            crate::RuntimeSyncStartError::SpaceGrantMismatch => {
                Self::SYNC_CAUSE_START_SPACE_GRANT_MISMATCH
            }
            crate::RuntimeSyncStartError::SpaceCapabilityMismatch => {
                Self::SYNC_CAUSE_START_SPACE_CAPABILITY_MISMATCH
            }
            crate::RuntimeSyncStartError::RuntimeMaterialMismatch => {
                Self::SYNC_CAUSE_START_RUNTIME_MATERIAL_MISMATCH
            }
            crate::RuntimeSyncStartError::SyncKeyingStateMismatch => {
                Self::SYNC_CAUSE_START_SYNC_KEYING_STATE_MISMATCH
            }
            crate::RuntimeSyncStartError::SyncAuthorityRequired => {
                Self::SYNC_CAUSE_START_SYNC_AUTHORITY_REQUIRED
            }
            crate::RuntimeSyncStartError::AcceptedEpochMismatch { .. } => {
                Self::SYNC_CAUSE_START_ACCEPTED_EPOCH_MISMATCH
            }
            crate::RuntimeSyncStartError::RuntimePaused => Self::SYNC_CAUSE_START_RUNTIME_PAUSED,
            crate::RuntimeSyncStartError::ScopeSyncBusy => Self::SYNC_CAUSE_START_SCOPE_SYNC_BUSY,
            crate::RuntimeSyncStartError::AccountVerificationRequired => {
                Self::SYNC_CAUSE_START_ACCOUNT_VERIFICATION_REQUIRED
            }
            crate::RuntimeSyncStartError::AccountVerificationUnavailable => {
                Self::SYNC_CAUSE_START_ACCOUNT_VERIFICATION_UNAVAILABLE
            }
            crate::RuntimeSyncStartError::AccountFrozen => Self::SYNC_CAUSE_START_ACCOUNT_FROZEN,
            crate::RuntimeSyncStartError::AccountSessionInvalid => {
                Self::SYNC_CAUSE_START_ACCOUNT_SESSION_INVALID
            }
            crate::RuntimeSyncStartError::AccountSessionExpired => {
                Self::SYNC_CAUSE_START_ACCOUNT_SESSION_EXPIRED
            }
            crate::RuntimeSyncStartError::UnknownSyncGate { reason, .. } => {
                Self::sync_gate_source_cause_diagnostic_class(reason)
            }
        }
    }
    pub fn sync_gate_source_cause_diagnostic_class(reason: &crate::SyncGateRefusal) -> Self {
        match reason {
            crate::SyncGateRefusal::SyncAuthority(error) => {
                SyncAuthorityFailureSite::SyncCauseAuthority.class(*error)
            }
            reason @ (crate::SyncGateRefusal::AccountBootstrapRequired
            | crate::SyncGateRefusal::AccountFrozen
            | crate::SyncGateRefusal::AccountLinkRequired
            | crate::SyncGateRefusal::AccountSessionExpired
            | crate::SyncGateRefusal::AccountSessionInvalid
            | crate::SyncGateRefusal::AccountVerificationRequired
            | crate::SyncGateRefusal::AccountVerificationUnavailable
            | crate::SyncGateRefusal::BindingStatementRequired
            | crate::SyncGateRefusal::CaptureDefaultSpaceUnavailable
            | crate::SyncGateRefusal::CaptureThoughtIsNotSpaceScoped
            | crate::SyncGateRefusal::CliGrantStale
            | crate::SyncGateRefusal::CloudSessionDenied
            | crate::SyncGateRefusal::CloudSessionExpired
            | crate::SyncGateRefusal::CloudSessionInvalid
            | crate::SyncGateRefusal::CloudSessionRequired
            | crate::SyncGateRefusal::CloudSessionUnavailable
            | crate::SyncGateRefusal::DeviceRevoked
            | crate::SyncGateRefusal::DeviceSigningKeyUnavailable
            | crate::SyncGateRefusal::DocumentLaneBaselineAlreadySettled
            | crate::SyncGateRefusal::DocumentLaneBaselineAuthorityChanged
            | crate::SyncGateRefusal::DocumentLaneBaselineAuthorityUnavailable
            | crate::SyncGateRefusal::DocumentLaneBaselinePartInvalid
            | crate::SyncGateRefusal::DocumentLaneBodyAuthenticationFailed
            | crate::SyncGateRefusal::DocumentLaneBodyCanonicalizationInvalid
            | crate::SyncGateRefusal::DocumentLaneBodyKindUnsupported
            | crate::SyncGateRefusal::DocumentLaneBodyRequiresDocumentRoute
            | crate::SyncGateRefusal::DocumentLaneBodySealFailed
            | crate::SyncGateRefusal::DocumentLaneContentIdentityInvalid
            | crate::SyncGateRefusal::DocumentLaneCoordinateRequired
            | crate::SyncGateRefusal::DocumentLaneEnvelopeOversized
            | crate::SyncGateRefusal::DocumentLaneEnvelopeShapeInvalid
            | crate::SyncGateRefusal::DocumentLaneEpochKeyDerivationFailed
            | crate::SyncGateRefusal::DocumentLaneEpochMismatch
            | crate::SyncGateRefusal::DocumentLaneEpochSuperseded
            | crate::SyncGateRefusal::DocumentLaneIneligibleBody
            | crate::SyncGateRefusal::DocumentLaneProfileRequired
            | crate::SyncGateRefusal::DocumentLaneRelayPositionRequired
            | crate::SyncGateRefusal::DocumentLaneRemovedAuthorRow
            | crate::SyncGateRefusal::DocumentLaneUnboundDocument
            | crate::SyncGateRefusal::DocumentLaneUpdatePartCountInvalid
            | crate::SyncGateRefusal::DocumentLaneUpdatePartInvalid
            | crate::SyncGateRefusal::FileUploadCancelled
            | crate::SyncGateRefusal::FileUploadUnfinished
            | crate::SyncGateRefusal::GrantRevoked
            | crate::SyncGateRefusal::InvalidAccountBinding
            | crate::SyncGateRefusal::InvalidRole
            | crate::SyncGateRefusal::InvalidSyncLocator
            | crate::SyncGateRefusal::LocalStoreNotOpen
            | crate::SyncGateRefusal::Locked
            | crate::SyncGateRefusal::MemberLimitExceeded
            | crate::SyncGateRefusal::MemberRevoked
            | crate::SyncGateRefusal::MembershipTransitionStale
            | crate::SyncGateRefusal::NativeReplayContentIdentityInvalid
            | crate::SyncGateRefusal::OnboardingSessionUnavailable
            | crate::SyncGateRefusal::OpenmlsRemoveMemberFailed
            | crate::SyncGateRefusal::OpenmlsRoleUpdateFailed
            | crate::SyncGateRefusal::OwnerTransferUnavailable
            | crate::SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable
            | crate::SyncGateRefusal::RelayConfigInvalid
            | crate::SyncGateRefusal::RelayUnavailable
            | crate::SyncGateRefusal::RemovalFreezeBoundaryInvalid
            | crate::SyncGateRefusal::RemovalManifestSigningFailed
            | crate::SyncGateRefusal::ReplaySpaceCapabilityAuthorizationFailed
            | crate::SyncGateRefusal::RestorePendingRevalidation
            | crate::SyncGateRefusal::RuntimeAccountBindingUnavailable
            | crate::SyncGateRefusal::RuntimeBusy
            | crate::SyncGateRefusal::RuntimeError
            | crate::SyncGateRefusal::RuntimeMaterialMismatch
            | crate::SyncGateRefusal::RuntimeMaterialRequired
            | crate::SyncGateRefusal::RuntimePaused
            | crate::SyncGateRefusal::RuntimeRecoveryProofUnavailable
            | crate::SyncGateRefusal::RuntimeStateUnavailable
            | crate::SyncGateRefusal::SpaceAuthorityRequired
            | crate::SyncGateRefusal::SpaceClosureAuthorityCatchupPending
            | crate::SyncGateRefusal::SpaceRelayHistoryStopped
            | crate::SyncGateRefusal::SpaceClosureEvidenceMissing
            | crate::SyncGateRefusal::SpaceMemberNotFound
            | crate::SyncGateRefusal::SpacesReadModelUnavailable
            | crate::SyncGateRefusal::StaleFileUploadJob
            | crate::SyncGateRefusal::StoreFailed(..)
            | crate::SyncGateRefusal::StructureUpdateEncodeFailed
            | crate::SyncGateRefusal::SurfaceAcceptedEpochStale
            | crate::SyncGateRefusal::SyncAcceptedEpochMismatch
            | crate::SyncGateRefusal::SyncAuthorityInvalid
            | crate::SyncGateRefusal::SyncAuthorityMismatch
            | crate::SyncGateRefusal::SyncControlEnvelopeInvalid
            | crate::SyncGateRefusal::SyncDeviceSigningKeyMismatch
            | crate::SyncGateRefusal::SyncEnvelopeAuthoringFailed
            | crate::SyncGateRefusal::SyncEnvelopeNotAuthorized
            | crate::SyncGateRefusal::SyncKeyingStateMismatch
            | crate::SyncGateRefusal::SyncOpenmlsOwnLeafSigningKeyMismatch
            | crate::SyncGateRefusal::SyncOutboxReservedAuthorMismatch
            | crate::SyncGateRefusal::SyncOutboxSpaceGrantAuthorizationFailed
            | crate::SyncGateRefusal::SyncScopeBusy
            | crate::SyncGateRefusal::SyncServiceUnavailable
            | crate::SyncGateRefusal::Unavailable
            | crate::SyncGateRefusal::UnknownSyncGate
            | crate::SyncGateRefusal::SpaceGrantMismatch
            | crate::SyncGateRefusal::SpaceGrantRequired
            | crate::SyncGateRefusal::SpaceGrantUnavailable
            | crate::SyncGateRefusal::Security(..)
            | crate::SyncGateRefusal::Store(..)
            | crate::SyncGateRefusal::StoreFailure(..)
            | crate::SyncGateRefusal::Files(..)) => reason.diagnostic_class(),
        }
    }
    pub fn sync_access_source_cause_diagnostic_class(
        error: &crate::RuntimeStoreAccessError,
    ) -> Self {
        match error {
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { .. } => Self::LOCAL_STORE_NOT_OPEN,
            crate::RuntimeStoreAccessError::SyncGateFailed { reason, .. } => Self::sync_gate_source_cause_diagnostic_class(reason),
            crate::RuntimeStoreAccessError::Store(error) => crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error),
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn sync_cloud_source_cause_diagnostic_class(
        error: crate::RuntimeCloudSessionError,
    ) -> Self {
        match error {
            crate::RuntimeCloudSessionError::Missing => Self::SYNC_CAUSE_CLOUD_MISSING,
            crate::RuntimeCloudSessionError::Expired => Self::SYNC_CAUSE_CLOUD_EXPIRED,
            crate::RuntimeCloudSessionError::RefreshUnavailable => {
                Self::SYNC_CAUSE_CLOUD_REFRESH_UNAVAILABLE
            }
            crate::RuntimeCloudSessionError::HardDenied => Self::SYNC_CAUSE_CLOUD_HARD_DENIED,
            crate::RuntimeCloudSessionError::AccountLinkRequired => {
                Self::SYNC_CAUSE_CLOUD_ACCOUNT_LINK_REQUIRED
            }
            crate::RuntimeCloudSessionError::VerificationRequired => {
                Self::SYNC_CAUSE_CLOUD_VERIFICATION_REQUIRED
            }
            crate::RuntimeCloudSessionError::InvalidCredential => {
                Self::SYNC_CAUSE_CLOUD_INVALID_CREDENTIAL
            }
            crate::RuntimeCloudSessionError::StaleRefresh => Self::SYNC_CAUSE_CLOUD_STALE_REFRESH,
            crate::RuntimeCloudSessionError::StaleRequest => Self::SYNC_CAUSE_CLOUD_STALE_REQUEST,
        }
    }
    pub fn sync_cycle_source_cause_diagnostic_class(
        error: &crate::RuntimeSyncCycleError<facets_sync::RelayClientError>,
    ) -> Self {
        match error {
            crate::RuntimeSyncCycleError::Start(error) => {
                Self::sync_start_source_cause_diagnostic_class(error)
            }
            crate::RuntimeSyncCycleError::Drain(facets_sync::DrainError::Transport(error))
            | crate::RuntimeSyncCycleError::Replay(facets_sync::ReplayApplyError::Transport(
                error,
            )) => {
                crate::diagnostics::runtime_relay_diagnostic_class(error.source_diagnostic_class())
            }
            crate::RuntimeSyncCycleError::Drain(facets_sync::DrainError::Invariant(reason)) => {
                *reason
            }
            crate::RuntimeSyncCycleError::Drain(facets_sync::DrainError::Outbox(error))
            | crate::RuntimeSyncCycleError::Replay(facets_sync::ReplayApplyError::Sink(error)) => {
                Self::sync_access_source_cause_diagnostic_class(error)
            }
            crate::RuntimeSyncCycleError::Drain(facets_sync::DrainError::NumericRange) => {
                Self::SYNC_OUTBOX_NUMERIC_RANGE
            }
            crate::RuntimeSyncCycleError::Replay(
                facets_sync::ReplayApplyError::HistoryReplaced,
            ) => Self::REPLAY_HISTORY_REPLACED,
            crate::RuntimeSyncCycleError::Replay(facets_sync::ReplayApplyError::NumericRange) => {
                Self::REPLAY_NUMERIC_RANGE
            }
        }
    }
}

impl RuntimeOperationErrorDiagnostic {
    pub fn local(stage: RuntimeDiagnosticStage, error_class: RuntimeDiagnosticErrorClass) -> Self {
        Self::local_for_operation("invite-claim-processing", stage, error_class, false)
    }

    pub fn local_for_operation(
        operation: &'static str,
        stage: RuntimeDiagnosticStage,
        error_class: RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) -> Self {
        #[cfg(test)]
        {
            assert!(
                RUNTIME_DIAGNOSTIC_OPERATIONS.contains(&operation),
                "{operation}"
            );
        }
        Self {
            operation,
            stage,
            error_class,
            relay_correlation_id: None,
            retryable,
            http_status: None,
            relay_response: None,
        }
    }

    pub fn from_relay_failure(
        stage: RuntimeDiagnosticStage,
        error: &impl crate::InvitePackageRelayFailure,
    ) -> Self {
        Self::from_relay_failure_for_operation("invite-claim-processing", stage, error)
    }

    pub fn from_relay_failure_for_operation(
        operation: &'static str,
        stage: RuntimeDiagnosticStage,
        error: &impl crate::InvitePackageRelayFailure,
    ) -> Self {
        Self {
            operation,
            stage,
            error_class: runtime_relay_diagnostic_class(error.source_error_class()),
            relay_correlation_id: error.safe_correlation_id().map(str::to_string),
            retryable: error.is_retryable(),
            http_status: error.safe_http_status(),
            relay_response: error.safe_response_coordinates().cloned(),
        }
    }

    pub fn from_sync_store_failure(
        stage: RuntimeDiagnosticStage,
        error: &crate::RuntimeStoreAccessError,
    ) -> Self {
        Self::sync_progress(
            stage,
            crate::runtime_sync_access_error_class(error),
            matches!(
                error,
                crate::RuntimeStoreAccessError::LocalStoreNotOpen { .. }
                    | crate::RuntimeStoreAccessError::Store(StoreError::StoreUnavailable { .. })
            ),
        )
    }

    pub fn sync_progress(
        stage: RuntimeDiagnosticStage,
        error_class: RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) -> Self {
        Self::local_for_operation("sync-cycle", stage, error_class, retryable)
    }
}

impl RuntimeStoreErrorDiagnostic {
    pub fn from_invite_admission_error(
        operation: &'static str,
        invite_id: impl Into<String>,
        space_id: facets_sync::SpaceId,
        error: &facets_store::InviteAdmissionError,
    ) -> Self {
        let error_variant = match error {
            facets_store::InviteAdmissionError::Store(error) => {
                crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_reason(
                    error,
                )
            }
            _ => invite_admission_error_class(&error.public_parent()).as_str(),
        };
        Self {
            operation,
            invite_id: Some(invite_id.into()),
            space_id: Some(space_id),
            error_variant,
        }
    }

    pub fn from_trust_pin_error(
        operation: &'static str,
        invite_id: impl Into<String>,
        space_id: facets_sync::SpaceId,
        error: &TrustPinStoreError,
    ) -> Self {
        let error_variant = match error {
            TrustPinStoreError::Store(error) => {
                crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_reason(
                    error,
                )
            }
            TrustPinStoreError::ActivePinRequired => "active-pin-required",
            TrustPinStoreError::StaleGeneration { .. } => "stale-generation",
            TrustPinStoreError::ReapprovalWithoutQuarantine => "reapproval-without-quarantine",
            TrustPinStoreError::ManualVerificationStalePin => "manual-verification-stale-pin",
        };
        Self {
            operation,
            invite_id: Some(invite_id.into()),
            space_id: Some(space_id),
            error_variant,
        }
    }
}

pub fn invite_admission_error_diagnostic_retryable(
    error: &facets_store::InviteAdmissionError,
) -> bool {
    match error {
        facets_store::InviteAdmissionError::Store(error) => {
            RuntimeStoreAccessError::Store(error.clone()).diagnostic_retryable()
        }
        facets_store::InviteAdmissionError::InviteRequired
        | facets_store::InviteAdmissionError::InviteInvalid { .. }
        | facets_store::InviteAdmissionError::InviteInvalidCrypto(_)
        | facets_store::InviteAdmissionError::InviteInvalidDeliveredInviteMaterial(_)
        | facets_store::InviteAdmissionError::InviteInvalidCrossAccountClaimPackage(_)
        | facets_store::InviteAdmissionError::InviteRecipientMismatch
        | facets_store::InviteAdmissionError::InviteEmailMismatch
        | facets_store::InviteAdmissionError::InviteRevoked
        | facets_store::InviteAdmissionError::InviteExpired
        | facets_store::InviteAdmissionError::InviteDenied
        | facets_store::InviteAdmissionError::InviteSuperseded
        | facets_store::InviteAdmissionError::InviteAlreadyPreAdmitted
        | facets_store::InviteAdmissionError::DeviceAdmissionRequired
        | facets_store::InviteAdmissionError::DeviceAdmissionAccountMismatch
        | facets_store::InviteAdmissionError::DeviceAdmissionDeviceMismatch
        | facets_store::InviteAdmissionError::DeviceAdmissionSpaceMismatch
        | facets_store::InviteAdmissionError::DeviceAdmissionRevoked
        | facets_store::InviteAdmissionError::DeviceAdmissionExpired
        | facets_store::InviteAdmissionError::DeviceAdmissionDenied
        | facets_store::InviteAdmissionError::DeviceAdmissionDeniedCrypto(_)
        | facets_store::InviteAdmissionError::AdminAuthorityRequired { .. }
        | facets_store::InviteAdmissionError::AuthorityEventConflict => false,
    }
}

fn runtime_invite_invalid_cause_class(
    cause: &facets_store::InviteInvalidCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause { facets_store::InviteInvalidCause::Direct => crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,facets_store::InviteInvalidCause::CanonicalPayloadEncode(category) => crate::JsonFailureSite::StoreInviteCanonicalPayloadEncode.class(*category),facets_store::InviteInvalidCause::ClaimEpoch(cause) => match cause {facets_store::AuthorityClaimEpochRejection::AuthorityUnavailable => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_CLAIM_EPOCH_AUTHORITY_UNAVAILABLE,facets_store::AuthorityClaimEpochRejection::EpochRejected => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_CLAIM_EPOCH_EPOCH_REJECTED,facets_store::AuthorityClaimEpochRejection::RequestedDeviceRevoked => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_CLAIM_EPOCH_REQUESTED_DEVICE_REVOKED,},facets_store::InviteInvalidCause::ValidateClaimantIdentityForInviteRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_CLAIMANT_IDENTITY_FOR_INVITE_REFUSAL1,facets_store::InviteInvalidCause::ValidateVerifiedDeliveredInviteRecordRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_VERIFIED_DELIVERED_INVITE_RECORD_REFUSAL1,facets_store::InviteInvalidCause::ValidateVerifiedDeliveredInviteRecordRefusal2 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_VERIFIED_DELIVERED_INVITE_RECORD_REFUSAL2,facets_store::InviteInvalidCause::SaveInviteAuthorityRecordWithRelayPackageUploadToConnectionRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_SAVE_INVITE_AUTHORITY_RECORD_WITH_RELAY_PACKAGE_UPLOAD_TO_CONNECTION_REFUSAL1,facets_store::InviteInvalidCause::SaveInviteAuthorityRecordWithRelayPackageUploadToConnectionRefusal2 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_SAVE_INVITE_AUTHORITY_RECORD_WITH_RELAY_PACKAGE_UPLOAD_TO_CONNECTION_REFUSAL2,facets_store::InviteInvalidCause::RecordVerifiedDeliveredInviteAcceptanceIntentToConnectionRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_RECORD_VERIFIED_DELIVERED_INVITE_ACCEPTANCE_INTENT_TO_CONNECTION_REFUSAL1,facets_store::InviteInvalidCause::RecordVerifiedDeliveredInviteAcceptanceIntentToConnectionRefusal2 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_RECORD_VERIFIED_DELIVERED_INVITE_ACCEPTANCE_INTENT_TO_CONNECTION_REFUSAL2,facets_store::InviteInvalidCause::SaveVerifiedDeliveredInviteAuthorityRecordWithRelayMaterialToConnectionRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_SAVE_VERIFIED_DELIVERED_INVITE_AUTHORITY_RECORD_WITH_RELAY_MATERIAL_TO_CONNECTION_REFUSAL1,facets_store::InviteInvalidCause::SaveInviteAuthorityRecordInConnectionWithAuthorizationRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_SAVE_INVITE_AUTHORITY_RECORD_IN_CONNECTION_WITH_AUTHORIZATION_REFUSAL1,facets_store::InviteInvalidCause::SaveInviteAuthorityRecordInConnectionWithAuthorizationRefusal2 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_SAVE_INVITE_AUTHORITY_RECORD_IN_CONNECTION_WITH_AUTHORIZATION_REFUSAL2,facets_store::InviteInvalidCause::ClassifyPreAdmittedResendRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_CLASSIFY_PRE_ADMITTED_RESEND_REFUSAL1,facets_store::InviteInvalidCause::ClassifyPreAdmittedResendRefusal2 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_CLASSIFY_PRE_ADMITTED_RESEND_REFUSAL2,facets_store::InviteInvalidCause::ClassifyPreAdmittedResendRefusal3 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_CLASSIFY_PRE_ADMITTED_RESEND_REFUSAL3,facets_store::InviteInvalidCause::SignedInviteIssuedAtUnixMsRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_SIGNED_INVITE_ISSUED_AT_UNIX_MS_REFUSAL1,facets_store::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL1,facets_store::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal2 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL2,facets_store::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal3 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL3,facets_store::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal4 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL4,facets_store::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal5 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL5,facets_store::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal6 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL6,facets_store::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal7 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_CLAIMED_INVITE_KEY_PACKAGE_CHAIN_IN_CONNECTION_REFUSAL7,facets_store::InviteInvalidCause::ClaimInviteAuthorityInTransactionRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_CLAIM_INVITE_AUTHORITY_IN_TRANSACTION_REFUSAL1,facets_store::InviteInvalidCause::InviteClaimAuthorizationForRecipientAdmissionRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_INVITE_CLAIM_AUTHORIZATION_FOR_RECIPIENT_ADMISSION_REFUSAL1,facets_store::InviteInvalidCause::ValidateVerifiedDeliveredInviteAcceptanceIntentRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_VERIFIED_DELIVERED_INVITE_ACCEPTANCE_INTENT_REFUSAL1,facets_store::InviteInvalidCause::BindInviteCanonicalPayloadRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_BIND_INVITE_CANONICAL_PAYLOAD_REFUSAL1,facets_store::InviteInvalidCause::BindInviteCanonicalPayloadRefusal2 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_BIND_INVITE_CANONICAL_PAYLOAD_REFUSAL2,facets_store::InviteInvalidCause::BindInviteCanonicalPayloadRefusal3 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_BIND_INVITE_CANONICAL_PAYLOAD_REFUSAL3,facets_store::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL1,facets_store::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal2 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL2,facets_store::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal3 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL3,facets_store::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal4 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL4,facets_store::InviteInvalidCause::NormalizeOptionalClaimHandleRefusal5 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_NORMALIZE_OPTIONAL_CLAIM_HANDLE_REFUSAL5,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL1,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal2 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL2,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal3 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL3,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal4 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL4,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal5 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL5,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal6 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL6,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal7 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL7,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal8 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL8,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal9 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL9,facets_store::InviteInvalidCause::ValidateInviteRecordRefusal10 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_INVITE_RECORD_REFUSAL10,facets_store::InviteInvalidCause::ValidateSpaceSnapshotForInviteRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_SPACE_SNAPSHOT_FOR_INVITE_REFUSAL1,facets_store::InviteInvalidCause::ValidateSpaceSnapshotForInviteRefusal3 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_SPACE_SNAPSHOT_FOR_INVITE_REFUSAL3,facets_store::InviteInvalidCause::ValidateSpaceSnapshotForInviteRefusal4 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_VALIDATE_SPACE_SNAPSHOT_FOR_INVITE_REFUSAL4,facets_store::InviteInvalidCause::MapInviteTerminalRefusal1 => crate::RuntimeDiagnosticErrorClass::STORE_INVITE_INVALID_MAP_INVITE_TERMINAL_REFUSAL1, }
}
fn runtime_invite_admin_cause_class(
    cause: &facets_store::InviteAdminAuthorityCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
        facets_store::InviteAdminAuthorityCause::Direct => {
            crate::RuntimeDiagnosticErrorClass::ADMIN_AUTHORITY_REQUIRED
        }
        facets_store::InviteAdminAuthorityCause::NewInviteSnapshot(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_ADMIN_NEW_INVITE_SNAPSHOT
        }
        facets_store::InviteAdminAuthorityCause::NewDeviceApprovalSnapshot(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_ADMIN_NEW_DEVICE_APPROVAL_SNAPSHOT
        }
    }
}
fn runtime_store_invite_state_cause_class(
    cause: &facets_store::StoreInviteAdmissionCause,
) -> crate::RuntimeDiagnosticErrorClass {
    match cause {
        facets_store::StoreInviteAdmissionCause::Direct => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_INVITE_ADMISSION_STATE
        }
        facets_store::StoreInviteAdmissionCause::PendingClaimHandles(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_STATE_PENDING_CLAIM_HANDLES
        }
        facets_store::StoreInviteAdmissionCause::LoadedProvenance(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_STATE_LOADED_PROVENANCE
        }
        facets_store::StoreInviteAdmissionCause::LoadedInvite(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_STATE_LOADED_INVITE
        }
        facets_store::StoreInviteAdmissionCause::PrunedKeyPackageHash(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_STATE_PRUNED_KEY_PACKAGE_HASH
        }
        facets_store::StoreInviteAdmissionCause::PrunedAssertionHash(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_STATE_PRUNED_ASSERTION_HASH
        }
        facets_store::StoreInviteAdmissionCause::ClaimedSummaryHandle(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_STATE_CLAIMED_SUMMARY_HANDLE
        }
        facets_store::StoreInviteAdmissionCause::LoadedRequest(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_STATE_LOADED_REQUEST
        }
        facets_store::StoreInviteAdmissionCause::LoadedApproval(_) => {
            crate::RuntimeDiagnosticErrorClass::STORE_INVITE_STATE_LOADED_APPROVAL
        }
    }
}

pub fn invite_admission_error_class(
    error: &facets_store::InviteAdmissionError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        facets_store::InviteAdmissionError::InviteInvalidCrypto(error)
        | facets_store::InviteAdmissionError::DeviceAdmissionDeniedCrypto(error) => {
            runtime_envelope_crypto_error_class(error)
        }
        facets_store::InviteAdmissionError::InviteInvalidDeliveredInviteMaterial(error) => {
            runtime_delivered_invite_material_error_class(error)
        }
        facets_store::InviteAdmissionError::InviteInvalidCrossAccountClaimPackage(error) => {
            runtime_cross_account_claim_package_error_class(error)
        }
        facets_store::InviteAdmissionError::Store(error) => {
            crate::runtime_sync_store_error_class(error)
        }
        facets_store::InviteAdmissionError::InviteRequired => {
            crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED
        }
        facets_store::InviteAdmissionError::InviteInvalid { cause } => {
            runtime_invite_invalid_cause_class(cause)
        }
        facets_store::InviteAdmissionError::InviteRecipientMismatch => {
            crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_MISMATCH
        }
        facets_store::InviteAdmissionError::InviteEmailMismatch => {
            crate::RuntimeDiagnosticErrorClass::INVITE_EMAIL_MISMATCH
        }
        facets_store::InviteAdmissionError::InviteRevoked => {
            crate::RuntimeDiagnosticErrorClass::INVITE_REVOKED
        }
        facets_store::InviteAdmissionError::InviteExpired => {
            crate::RuntimeDiagnosticErrorClass::INVITE_EXPIRED
        }
        facets_store::InviteAdmissionError::InviteDenied => {
            crate::RuntimeDiagnosticErrorClass::INVITE_DENIED
        }
        facets_store::InviteAdmissionError::InviteSuperseded => {
            crate::RuntimeDiagnosticErrorClass::INVITE_SUPERSEDED
        }
        facets_store::InviteAdmissionError::InviteAlreadyPreAdmitted => {
            crate::RuntimeDiagnosticErrorClass::INVITE_ALREADY_PRE_ADMITTED
        }
        facets_store::InviteAdmissionError::DeviceAdmissionRequired => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_REQUIRED
        }
        facets_store::InviteAdmissionError::DeviceAdmissionAccountMismatch => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_ACCOUNT_MISMATCH
        }
        facets_store::InviteAdmissionError::DeviceAdmissionDeviceMismatch => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DEVICE_MISMATCH
        }
        facets_store::InviteAdmissionError::DeviceAdmissionSpaceMismatch => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_SPACE_MISMATCH
        }
        facets_store::InviteAdmissionError::DeviceAdmissionRevoked => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_REVOKED
        }
        facets_store::InviteAdmissionError::DeviceAdmissionExpired => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_EXPIRED
        }
        facets_store::InviteAdmissionError::DeviceAdmissionDenied => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED
        }
        facets_store::InviteAdmissionError::AdminAuthorityRequired { cause } => {
            runtime_invite_admin_cause_class(cause)
        }
        facets_store::InviteAdmissionError::AuthorityEventConflict => {
            crate::RuntimeDiagnosticErrorClass::AUTHORITY_EVENT_CONFLICT
        }
    }
}

pub const DOCUMENT_EDITOR_DIAGNOSTIC_STATUSES: &[&str] =
    &["selection-diverged", "inspection-failed"];

pub fn is_document_editor_diagnostic_stage(value: &str) -> bool {
    value == RuntimeDiagnosticStage::DOCUMENT_EDITOR_SELECTION_FAULT.as_str()
}

#[path = "diagnostics/membership_reservation_diagnostic.rs"]
pub mod membership_reservation_diagnostic;

pub fn runtime_io_failure_code(kind: std::io::ErrorKind) -> &'static str {
    facets_store::StoreIoFailure::from(kind).diagnostic_code()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeychainStatus {
    Unimplemented,
    Io,
    InvalidParameter,
    BadRequest,
    AuthenticationFailed,
    DuplicateItem,
    ItemNotFound,
    InternalComponent,
    AllocationFailed,
    UserCancelled,
    NotAvailable,
    InteractionNotAllowed,
    InteractionRequired,
    MissingEntitlement,
    DecodeFailed,
    DiskFull,
    OpWr,
    WrPerm,
    CoreFoundationUnknown,
    RestrictedAPI,
    ReadOnly,
    NoSuchKeychain,
    InvalidKeychain,
    DuplicateKeychain,
    DuplicateCallback,
    InvalidCallback,
    BufferTooSmall,
    DataTooLarge,
    NoSuchAttr,
    InvalidItemRef,
    InvalidSearchRef,
    NoSuchClass,
    NoDefaultKeychain,
    ReadOnlyAttr,
    WrongSecVersion,
    KeySizeNotAllowed,
    NoStorageModule,
    NoCertificateModule,
    NoPolicyModule,
    DataNotAvailable,
    DataNotModifiable,
    CreateChainFailed,
    InvalidPrefsDomain,
    InDarkWake,
    UnknownStatus,
}

impl KeychainStatus {
    const fn from_status(status: i32) -> Self {
        match status {
            -4 => Self::Unimplemented,
            -36 => Self::Io,
            -50 => Self::InvalidParameter,
            -909 => Self::BadRequest,
            -25293 => Self::AuthenticationFailed,
            -25299 => Self::DuplicateItem,
            -25300 => Self::ItemNotFound,
            -2070 => Self::InternalComponent,
            -108 => Self::AllocationFailed,
            -128 => Self::UserCancelled,
            -25291 => Self::NotAvailable,
            -25308 => Self::InteractionNotAllowed,
            -25315 => Self::InteractionRequired,
            -34018 => Self::MissingEntitlement,
            -26275 => Self::DecodeFailed,
            -34 => Self::DiskFull,
            -49 => Self::OpWr,
            -61 => Self::WrPerm,
            -4960 => Self::CoreFoundationUnknown,
            -34020 => Self::RestrictedAPI,
            -25292 => Self::ReadOnly,
            -25294 => Self::NoSuchKeychain,
            -25295 => Self::InvalidKeychain,
            -25296 => Self::DuplicateKeychain,
            -25297 => Self::DuplicateCallback,
            -25298 => Self::InvalidCallback,
            -25301 => Self::BufferTooSmall,
            -25302 => Self::DataTooLarge,
            -25303 => Self::NoSuchAttr,
            -25304 => Self::InvalidItemRef,
            -25305 => Self::InvalidSearchRef,
            -25306 => Self::NoSuchClass,
            -25307 => Self::NoDefaultKeychain,
            -25309 => Self::ReadOnlyAttr,
            -25310 => Self::WrongSecVersion,
            -25311 => Self::KeySizeNotAllowed,
            -25312 => Self::NoStorageModule,
            -25313 => Self::NoCertificateModule,
            -25314 => Self::NoPolicyModule,
            -25316 => Self::DataNotAvailable,
            -25317 => Self::DataNotModifiable,
            -25318 => Self::CreateChainFailed,
            -25319 => Self::InvalidPrefsDomain,
            -25320 => Self::InDarkWake,
            _ => Self::UnknownStatus,
        }
    }
}

failure_sites!(KeychainFailureSite, KeychainStatus, {
    KeychainStatus::Unimplemented => "unimplemented",
    KeychainStatus::Io => "io",
    KeychainStatus::InvalidParameter => "invalid-parameter",
    KeychainStatus::BadRequest => "bad-request",
    KeychainStatus::AuthenticationFailed => "authentication-failed",
    KeychainStatus::DuplicateItem => "duplicate-item",
    KeychainStatus::ItemNotFound => "item-not-found",
    KeychainStatus::InternalComponent => "internal-component",
    KeychainStatus::AllocationFailed => "allocation-failed",
    KeychainStatus::UserCancelled => "user-cancelled",
    KeychainStatus::NotAvailable => "not-available",
    KeychainStatus::InteractionNotAllowed => "interaction-not-allowed",
    KeychainStatus::InteractionRequired => "interaction-required",
    KeychainStatus::MissingEntitlement => "missing-entitlement",
    KeychainStatus::DecodeFailed => "decode-failed",
    KeychainStatus::DiskFull => "disk-full",
    KeychainStatus::OpWr => "op-wr",
    KeychainStatus::WrPerm => "wr-perm",
    KeychainStatus::CoreFoundationUnknown => "core-foundation-unknown",
    KeychainStatus::RestrictedAPI => "restricted-a-p-i",
    KeychainStatus::ReadOnly => "read-only",
    KeychainStatus::NoSuchKeychain => "no-such-keychain",
    KeychainStatus::InvalidKeychain => "invalid-keychain",
    KeychainStatus::DuplicateKeychain => "duplicate-keychain",
    KeychainStatus::DuplicateCallback => "duplicate-callback",
    KeychainStatus::InvalidCallback => "invalid-callback",
    KeychainStatus::BufferTooSmall => "buffer-too-small",
    KeychainStatus::DataTooLarge => "data-too-large",
    KeychainStatus::NoSuchAttr => "no-such-attr",
    KeychainStatus::InvalidItemRef => "invalid-item-ref",
    KeychainStatus::InvalidSearchRef => "invalid-search-ref",
    KeychainStatus::NoSuchClass => "no-such-class",
    KeychainStatus::NoDefaultKeychain => "no-default-keychain",
    KeychainStatus::ReadOnlyAttr => "read-only-attr",
    KeychainStatus::WrongSecVersion => "wrong-sec-version",
    KeychainStatus::KeySizeNotAllowed => "key-size-not-allowed",
    KeychainStatus::NoStorageModule => "no-storage-module",
    KeychainStatus::NoCertificateModule => "no-certificate-module",
    KeychainStatus::NoPolicyModule => "no-policy-module",
    KeychainStatus::DataNotAvailable => "data-not-available",
    KeychainStatus::DataNotModifiable => "data-not-modifiable",
    KeychainStatus::CreateChainFailed => "create-chain-failed",
    KeychainStatus::InvalidPrefsDomain => "invalid-prefs-domain",
    KeychainStatus::InDarkWake => "in-dark-wake",
    KeychainStatus::UnknownStatus => "unknown-status",
}, {
    BootstrapKeychainFind => "bootstrap-keychain-find",
    BootstrapKeychainAccessControl => "bootstrap-keychain-access-control",
    BootstrapKeychainAdd => "bootstrap-keychain-add",
    BootstrapKeychainDelete => "bootstrap-keychain-delete",
});

impl KeychainFailureSite {
    pub fn class(self, status: i32) -> RuntimeDiagnosticErrorClass {
        RuntimeDiagnosticErrorClass::Keychain(self, KeychainStatus::from_status(status))
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn keychain_locked_until_device_unlock(self) -> bool {
        matches!(
            self,
            Self::Keychain(_, KeychainStatus::InteractionNotAllowed)
        )
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn write_diagnostic_to_stderr(self) {
        use std::io::Write;
        if writeln!(std::io::stderr().lock(), "{}", self.as_str()).is_err() {
            panic!("diagnostic-stderr-write-failed");
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn files_remote_broker_retry_status_diagnostic_class(
        class: facets_sync::RelayClientDiagnosticClass,
    ) -> Self {
        match class {
            facets_sync::RelayClientDiagnosticClass::Response(class) => {
                crate::diagnostics::runtime_relay_response_diagnostic_class(class)
            }
            facets_sync::RelayClientDiagnosticClass::RelayTransportBody
            | facets_sync::RelayClientDiagnosticClass::SourceHttpBoundedBodyRead(..) => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_BODY
            }
            facets_sync::RelayClientDiagnosticClass::RelayTransportConnect => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_CONNECT
            }
            facets_sync::RelayClientDiagnosticClass::RelayTransportDecode => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_DECODE
            }
            facets_sync::RelayClientDiagnosticClass::RelayTransport
            | facets_sync::RelayClientDiagnosticClass::SourceWsConnectReadyReceiveTimeout
            | facets_sync::RelayClientDiagnosticClass::SourceWsConnectReadyReceiveDisconnected => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT
            }
            facets_sync::RelayClientDiagnosticClass::RelayTransportRedirect => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_REDIRECT
            }
            facets_sync::RelayClientDiagnosticClass::RelayTransportRequest => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_REQUEST
            }
            facets_sync::RelayClientDiagnosticClass::RelayTransportTimeout => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_TRANSPORT_TIMEOUT
            }
            facets_sync::RelayClientDiagnosticClass::RelayConfigInvalid
            | facets_sync::RelayClientDiagnosticClass::SourceHttpNormalizeBaseUrl(..)
            | facets_sync::RelayClientDiagnosticClass::SourceHttpReadMlsArtifactsUrl(..)
            | facets_sync::RelayClientDiagnosticClass::SourceHttpReadMlsArtifactsAsyncUrl(..)
            | facets_sync::RelayClientDiagnosticClass::SourceWsNormalizeUrl(..) => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_CONFIG_INVALID
            }
            facets_sync::RelayClientDiagnosticClass::RelayPathInvalid
            | facets_sync::RelayClientDiagnosticClass::SourceHttpValidateLocator(..)
            | facets_sync::RelayClientDiagnosticClass::SourceWsSubscribeLocator(..)
            | facets_sync::RelayClientDiagnosticClass::SourceWsSubscribeAsyncLocator(..)
            | facets_sync::RelayClientDiagnosticClass::SourceWsUnsubscribeLocator(..)
            | facets_sync::RelayClientDiagnosticClass::SourceWsUnsubscribeAsyncLocator(..)
            | facets_sync::RelayClientDiagnosticClass::SourceWsPublishLocator(..) => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_PATH_INVALID
            }
            facets_sync::RelayClientDiagnosticClass::RelayEnvelopeInvalid
            | facets_sync::RelayClientDiagnosticClass::SourcePayloadEnvelopeShape(..)
            | facets_sync::RelayClientDiagnosticClass::SourcePayloadEnvelopeLocator(..)
            | facets_sync::RelayClientDiagnosticClass::SourceResponsePushLocator(..) => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_ENVELOPE_INVALID
            }
            facets_sync::RelayClientDiagnosticClass::RelayPayloadTooLarge => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_PAYLOAD_TOO_LARGE
            }
            facets_sync::RelayClientDiagnosticClass::RelayErrorResponseInvalid => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_ERROR_RESPONSE_INVALID
            }
            facets_sync::RelayClientDiagnosticClass::RelayResponseDecode => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_RESPONSE_DECODE
            }
            facets_sync::RelayClientDiagnosticClass::RelayProtocol => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_PROTOCOL
            }
            facets_sync::RelayClientDiagnosticClass::RelayDisconnected => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_DISCONNECTED
            }
            facets_sync::RelayClientDiagnosticClass::RelayRequestInvalidated => {
                Self::FILES_REMOTE_BROKER_RETRY_STATUS_RELAY_REQUEST_INVALIDATED
            }
        }
    }

    pub fn files_cloud_session_fence_diagnostic_class(
        error: crate::RuntimeCloudSessionError,
    ) -> Self {
        match error {
            crate::RuntimeCloudSessionError::Missing => Self::FILES_CLOUD_SESSION_FENCE_MISSING,
            crate::RuntimeCloudSessionError::Expired => Self::FILES_CLOUD_SESSION_FENCE_EXPIRED,
            crate::RuntimeCloudSessionError::RefreshUnavailable => {
                Self::FILES_CLOUD_SESSION_FENCE_REFRESH_UNAVAILABLE
            }
            crate::RuntimeCloudSessionError::HardDenied => {
                Self::FILES_CLOUD_SESSION_FENCE_HARD_DENIED
            }
            crate::RuntimeCloudSessionError::AccountLinkRequired => {
                Self::FILES_CLOUD_SESSION_FENCE_ACCOUNT_LINK_REQUIRED
            }
            crate::RuntimeCloudSessionError::VerificationRequired => {
                Self::FILES_CLOUD_SESSION_FENCE_VERIFICATION_REQUIRED
            }
            crate::RuntimeCloudSessionError::InvalidCredential => {
                Self::FILES_CLOUD_SESSION_FENCE_INVALID_CREDENTIAL
            }
            crate::RuntimeCloudSessionError::StaleRefresh => {
                Self::FILES_CLOUD_SESSION_FENCE_STALE_REFRESH
            }
            crate::RuntimeCloudSessionError::StaleRequest => {
                Self::FILES_CLOUD_SESSION_FENCE_STALE_REQUEST
            }
        }
    }

    fn for_int_error_kind(kind: &std::num::IntErrorKind, classes: [Self; 6]) -> Self {
        let [empty, invalid_digit, pos_overflow, neg_overflow, zero, unknown] = classes;
        if kind == &std::num::IntErrorKind::Empty {
            empty
        } else if kind == &std::num::IntErrorKind::InvalidDigit {
            invalid_digit
        } else if kind == &std::num::IntErrorKind::PosOverflow {
            pos_overflow
        } else if kind == &std::num::IntErrorKind::NegOverflow {
            neg_overflow
        } else if kind == &std::num::IntErrorKind::Zero {
            zero
        } else {
            unknown
        }
    }
    pub fn files_edge_cleanup_retry_after_integer_diagnostic_class(
        kind: &std::num::IntErrorKind,
    ) -> Self {
        Self::for_int_error_kind(
            kind,
            [
                Self::FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_EMPTY,
                Self::FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_INVALID_DIGIT,
                Self::FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_POS_OVERFLOW,
                Self::FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_NEG_OVERFLOW,
                Self::FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_ZERO,
                Self::FILES_CLEANUP_EDGE_RETRY_AFTER_INTEGER_OTHER,
            ],
        )
    }
}

pub fn runtime_envelope_crypto_error_class(
    error: &facets_crypto::EnvelopeCryptoError,
) -> RuntimeDiagnosticErrorClass {
    EnvelopeFailureSite::CryptoEnvelope.class(
        EnvelopeShapeFailureSite::CryptoEnvelopeShape,
        None,
        error,
    )
}

pub fn runtime_mls_application_message_error_class(
    error: &facets_crypto::MlsApplicationMessageError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::MlsApplicationMessageError;
    match error {
        MlsApplicationMessageError::MalformedEncoding => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_MALFORMED_ENCODING,
        MlsApplicationMessageError::UnsupportedVersion => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_UNSUPPORTED_VERSION,
        MlsApplicationMessageError::UnsupportedCanonicalization => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_UNSUPPORTED_CANONICALIZATION,
        MlsApplicationMessageError::EmptyField => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_EMPTY_FIELD,
        MlsApplicationMessageError::PayloadHashMismatch => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_PAYLOAD_HASH_MISMATCH,
        MlsApplicationMessageError::SyncHeadAttestationEncodingEof => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_ENCODING_EOF,
        MlsApplicationMessageError::SyncHeadAttestationEncodingData => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_ENCODING_DATA,
        MlsApplicationMessageError::SyncHeadAttestationEncodingSyntax => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_ENCODING_SYNTAX,
        MlsApplicationMessageError::SyncHeadAttestationEncodingIo => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_ENCODING_IO,
        MlsApplicationMessageError::SyncPayloadEncoding(failure) => TlsCodecFailureSite::CryptoMlsApplicationSyncPayloadEncoding.class(*failure),
        MlsApplicationMessageError::VerifiedSyncPayloadDecoding(failure) => TlsCodecFailureSite::CryptoMlsApplicationVerifiedSyncPayloadDecoding.class(*failure),
        MlsApplicationMessageError::SyncHeadAttestationDecodingEof => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_DECODING_EOF,
        MlsApplicationMessageError::SyncHeadAttestationDecodingData => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_DECODING_DATA,
        MlsApplicationMessageError::SyncHeadAttestationDecodingSyntax => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_DECODING_SYNTAX,
        MlsApplicationMessageError::SyncHeadAttestationDecodingIo => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_SYNC_HEAD_ATTESTATION_DECODING_IO,
        MlsApplicationMessageError::VerifiedSyncHeadAttestationValidation(cause) => runtime_envelope_crypto_error_class(cause),
        MlsApplicationMessageError::UnverifiedMessageDecoding(failure) => TlsCodecFailureSite::CryptoMlsApplicationUnverifiedMessageDecoding.class(*failure),
        MlsApplicationMessageError::UnverifiedSyncPayloadDecoding(failure) => TlsCodecFailureSite::CryptoMlsApplicationUnverifiedSyncPayloadDecoding.class(*failure),
        MlsApplicationMessageError::IssueSyncHeadAttestationValidation(cause) => runtime_envelope_crypto_error_class(cause),
        MlsApplicationMessageError::ApplicationSigning(cause) => runtime_envelope_crypto_error_class(cause),
        MlsApplicationMessageError::ApplicationEncoding(failure) => TlsCodecFailureSite::CryptoMlsApplicationApplicationEncoding.class(*failure),
        MlsApplicationMessageError::RoutingMessageDecoding(failure) => TlsCodecFailureSite::CryptoMlsApplicationRoutingMessageDecoding.class(*failure),
        MlsApplicationMessageError::VerifiedMessageDecoding(failure) => TlsCodecFailureSite::CryptoMlsApplicationVerifiedMessageDecoding.class(*failure),
        MlsApplicationMessageError::ApplicationVerification(cause) => runtime_envelope_crypto_error_class(cause),
        MlsApplicationMessageError::ApplicationPayloadEncoding(failure) => TlsCodecFailureSite::CryptoMlsApplicationApplicationPayloadEncoding.class(*failure),
        MlsApplicationMessageError::Utf8Incomplete => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_UTF8_INCOMPLETE,
        MlsApplicationMessageError::Utf8Invalid => RuntimeDiagnosticErrorClass::CRYPTO_MLS_APPLICATION_UTF8_INVALID,
    }
}

pub fn runtime_mls_certificate_error_class(
    error: &facets_crypto::FacetsMlsCertificateError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::FacetsMlsCertificateError;
    match error {
        FacetsMlsCertificateError::MalformedEncoding => crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateMalformedEncoding),
        FacetsMlsCertificateError::UnsupportedVersion => RuntimeDiagnosticErrorClass::CRYPTO_MLS_CERTIFICATE_UNSUPPORTED_VERSION,
        FacetsMlsCertificateError::VersionMismatch => RuntimeDiagnosticErrorClass::CRYPTO_MLS_CERTIFICATE_VERSION_MISMATCH,
        FacetsMlsCertificateError::UnsupportedAlgorithmSuite => RuntimeDiagnosticErrorClass::CRYPTO_MLS_CERTIFICATE_UNSUPPORTED_ALGORITHM_SUITE,
        FacetsMlsCertificateError::AuthorityGenerationRejected => crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateAuthorityGenerationRejected),
        FacetsMlsCertificateError::FieldInconsistency => crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateFieldInconsistency),
        FacetsMlsCertificateError::EmptyField => crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateEmptyField),
        FacetsMlsCertificateError::TlsCodec(site, cause) => crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::TlsCodec(*site, *cause)),
        FacetsMlsCertificateError::LeafSigning(cause) => runtime_envelope_crypto_error_class(cause),
        FacetsMlsCertificateError::DeviceSignatureVerification(cause) => runtime_recovery_proof_artifact_error_class(cause),
        FacetsMlsCertificateError::LeafVerification(cause) => runtime_envelope_crypto_error_class(cause),
        FacetsMlsCertificateError::Utf8Incomplete => crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateUtf8Incomplete),
        FacetsMlsCertificateError::Utf8Invalid => crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateUtf8Invalid),
    }
}

pub fn runtime_recovery_proof_artifact_error_class(
    error: &facets_crypto::RecoveryProofArtifactVerificationError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::RecoveryProofArtifactVerificationError;
    match error {
        RecoveryProofArtifactVerificationError::InvalidEncoding => {
            crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationInvalidEncoding)
        }
        RecoveryProofArtifactVerificationError::InvalidSignature => {
            crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationInvalidSignature)
        }
        RecoveryProofArtifactVerificationError::PublicKeyLengthInvalid => {
            crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationPublicKeyLengthInvalid)
        }
        RecoveryProofArtifactVerificationError::PublicKeyPointInvalid => {
            crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationPublicKeyPointInvalid)
        }
        RecoveryProofArtifactVerificationError::SignatureLengthInvalid => {
            crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationSignatureLengthInvalid)
        }
        RecoveryProofArtifactVerificationError::SignatureVerificationFailed => {
            crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CredentialCertificateDeviceSignatureVerificationSignatureVerificationFailed)
        }
    }
}

pub fn runtime_b2_cleanup_envelope_error_class(
    error: &facets_crypto::B2CleanupEnvelopeError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::B2CleanupEnvelopeError;
    match error {
        B2CleanupEnvelopeError::InvalidEnvelope => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_INVALID_ENVELOPE,
        B2CleanupEnvelopeError::EnvelopeFieldsInvalid => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_ENVELOPE_FIELDS_INVALID,
        B2CleanupEnvelopeError::FileCoordinatesInvalid => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_FILE_COORDINATES_INVALID,
        B2CleanupEnvelopeError::SignerMismatch => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_SIGNER_MISMATCH,
        B2CleanupEnvelopeError::CanonicalJsonIo => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_CANONICAL_JSON_IO,
        B2CleanupEnvelopeError::CanonicalJsonSyntax => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_CANONICAL_JSON_SYNTAX,
        B2CleanupEnvelopeError::CanonicalJsonData => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_CANONICAL_JSON_DATA,
        B2CleanupEnvelopeError::CanonicalJsonEof => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_CANONICAL_JSON_EOF,
        B2CleanupEnvelopeError::NamespaceValidation(cause) => runtime_b2_space_namespace_error_class(cause),
        B2CleanupEnvelopeError::ValidationSignerKeyBase64InvalidByte => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_VALIDATION_SIGNER_KEY_BASE64_INVALID_BYTE,
        B2CleanupEnvelopeError::ValidationSignerKeyBase64InvalidLength => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_VALIDATION_SIGNER_KEY_BASE64_INVALID_LENGTH,
        B2CleanupEnvelopeError::ValidationSignerKeyBase64InvalidLastSymbol => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_VALIDATION_SIGNER_KEY_BASE64_INVALID_LAST_SYMBOL,
        B2CleanupEnvelopeError::ValidationSignerKeyBase64InvalidPadding => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_VALIDATION_SIGNER_KEY_BASE64_INVALID_PADDING,
        B2CleanupEnvelopeError::VerificationSignerKeyBase64InvalidByte => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_VERIFICATION_SIGNER_KEY_BASE64_INVALID_BYTE,
        B2CleanupEnvelopeError::VerificationSignerKeyBase64InvalidLength => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_VERIFICATION_SIGNER_KEY_BASE64_INVALID_LENGTH,
        B2CleanupEnvelopeError::VerificationSignerKeyBase64InvalidLastSymbol => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_VERIFICATION_SIGNER_KEY_BASE64_INVALID_LAST_SYMBOL,
        B2CleanupEnvelopeError::VerificationSignerKeyBase64InvalidPadding => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_VERIFICATION_SIGNER_KEY_BASE64_INVALID_PADDING,
        B2CleanupEnvelopeError::SignatureBase64InvalidByte => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_SIGNATURE_BASE64_INVALID_BYTE,
        B2CleanupEnvelopeError::SignatureBase64InvalidLength => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_SIGNATURE_BASE64_INVALID_LENGTH,
        B2CleanupEnvelopeError::SignatureBase64InvalidLastSymbol => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_SIGNATURE_BASE64_INVALID_LAST_SYMBOL,
        B2CleanupEnvelopeError::SignatureBase64InvalidPadding => RuntimeDiagnosticErrorClass::CRYPTO_B2_CLEANUP_SIGNATURE_BASE64_INVALID_PADDING,
        B2CleanupEnvelopeError::SignatureVerification(cause) => runtime_recovery_proof_artifact_error_class(cause),
    }
}

pub fn runtime_b2_space_namespace_error_class(
    error: &facets_crypto::B2SpaceNamespaceError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::B2SpaceNamespaceError;
    match error {
        B2SpaceNamespaceError::InvalidNamespace => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_INVALID_NAMESPACE
        }
        B2SpaceNamespaceError::ObjectIdInvalid => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_OBJECT_ID_INVALID
        }
        B2SpaceNamespaceError::ObjectIdPrefixMissing => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_OBJECT_ID_PREFIX_MISSING
        }
        B2SpaceNamespaceError::SpacePathInvalid => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_SPACE_PATH_INVALID
        }
        B2SpaceNamespaceError::CommitmentPrefixMissing => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_COMMITMENT_PREFIX_MISSING
        }
        B2SpaceNamespaceError::CommitmentShapeInvalid => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_COMMITMENT_SHAPE_INVALID
        }
        B2SpaceNamespaceError::CommitmentBase64InvalidByte => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_COMMITMENT_BASE64_INVALID_BYTE
        }
        B2SpaceNamespaceError::CommitmentBase64InvalidLength => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_COMMITMENT_BASE64_INVALID_LENGTH
        }
        B2SpaceNamespaceError::CommitmentBase64InvalidLastSymbol => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_COMMITMENT_BASE64_INVALID_LAST_SYMBOL
        }
        B2SpaceNamespaceError::CommitmentBase64InvalidPadding => {
            RuntimeDiagnosticErrorClass::CRYPTO_B2_NAMESPACE_COMMITMENT_BASE64_INVALID_PADDING
        }
    }
}

pub fn runtime_scope_closed_notice_error_class(
    error: &facets_crypto::ScopeClosedNoticeError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::ScopeClosedNoticeError;
    match error {
        ScopeClosedNoticeError::InvalidNotice => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_INVALID_NOTICE,
        ScopeClosedNoticeError::EnvelopeFieldsInvalid => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_ENVELOPE_FIELDS_INVALID,
        ScopeClosedNoticeError::NonCanonicalEncoding => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_NON_CANONICAL_ENCODING,
        ScopeClosedNoticeError::CanonicalJsonIo => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_CANONICAL_JSON_IO,
        ScopeClosedNoticeError::CanonicalJsonSyntax => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_CANONICAL_JSON_SYNTAX,
        ScopeClosedNoticeError::CanonicalJsonData => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_CANONICAL_JSON_DATA,
        ScopeClosedNoticeError::CanonicalJsonEof => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_CANONICAL_JSON_EOF,
        ScopeClosedNoticeError::MemberPublicKeyBase64InvalidByte => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_MEMBER_PUBLIC_KEY_BASE64_INVALID_BYTE,
        ScopeClosedNoticeError::MemberPublicKeyBase64InvalidLength => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_MEMBER_PUBLIC_KEY_BASE64_INVALID_LENGTH,
        ScopeClosedNoticeError::MemberPublicKeyBase64InvalidLastSymbol => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_MEMBER_PUBLIC_KEY_BASE64_INVALID_LAST_SYMBOL,
        ScopeClosedNoticeError::MemberPublicKeyBase64InvalidPadding => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_MEMBER_PUBLIC_KEY_BASE64_INVALID_PADDING,
        ScopeClosedNoticeError::SignatureBase64InvalidByte => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_SIGNATURE_BASE64_INVALID_BYTE,
        ScopeClosedNoticeError::SignatureBase64InvalidLength => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_SIGNATURE_BASE64_INVALID_LENGTH,
        ScopeClosedNoticeError::SignatureBase64InvalidLastSymbol => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_SIGNATURE_BASE64_INVALID_LAST_SYMBOL,
        ScopeClosedNoticeError::SignatureBase64InvalidPadding => RuntimeDiagnosticErrorClass::CRYPTO_SCOPE_CLOSED_NOTICE_SIGNATURE_BASE64_INVALID_PADDING,
        ScopeClosedNoticeError::MemberSignatureVerification(cause) => runtime_space_request_signature_error_class(cause),
    }
}

pub fn runtime_space_request_signature_error_class(
    error: &facets_crypto::SpaceRequestSignatureError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::SpaceRequestSignatureError;
    match error {
        SpaceRequestSignatureError::InvalidPublicKey => {
            RuntimeDiagnosticErrorClass::CRYPTO_SPACE_REQUEST_SIGNATURE_INVALID_PUBLIC_KEY
        }
        SpaceRequestSignatureError::InvalidSignature => {
            RuntimeDiagnosticErrorClass::CRYPTO_SPACE_REQUEST_SIGNATURE_INVALID_SIGNATURE
        }
        SpaceRequestSignatureError::SignatureRefused => {
            RuntimeDiagnosticErrorClass::CRYPTO_SPACE_REQUEST_SIGNATURE_SIGNATURE_REFUSED
        }
    }
}

pub fn runtime_cross_account_claim_package_error_class(
    error: &facets_crypto::CrossAccountClaimPackageError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::CrossAccountClaimPackageError;
    match error {
        CrossAccountClaimPackageError::MalformedEncoding => RuntimeDiagnosticErrorClass::CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_MALFORMED_ENCODING,
        CrossAccountClaimPackageError::UnsupportedVersion => RuntimeDiagnosticErrorClass::CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_UNSUPPORTED_VERSION,
        CrossAccountClaimPackageError::EmptyField => RuntimeDiagnosticErrorClass::CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_EMPTY_FIELD,
        CrossAccountClaimPackageError::SignatureInvalid => RuntimeDiagnosticErrorClass::CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_SIGNATURE_INVALID,
        CrossAccountClaimPackageError::IssueSignature(cause) => runtime_envelope_crypto_error_class(cause),
        CrossAccountClaimPackageError::IssueWire(failure) => TlsCodecFailureSite::CryptoCrossAccountClaimPackageIssueWire.class(*failure),
        CrossAccountClaimPackageError::ParseWire(failure) => TlsCodecFailureSite::CryptoCrossAccountClaimPackageParseWire.class(*failure),
        CrossAccountClaimPackageError::EncodeWire(failure) => TlsCodecFailureSite::CryptoCrossAccountClaimPackageEncodeWire.class(*failure),
        CrossAccountClaimPackageError::VerifySignature(cause) => runtime_envelope_crypto_error_class(cause),
        CrossAccountClaimPackageError::PayloadWire(failure) => TlsCodecFailureSite::CryptoCrossAccountClaimPackagePayloadWire.class(*failure),
        CrossAccountClaimPackageError::EnvelopeIdUtf8Invalid => RuntimeDiagnosticErrorClass::CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_ENVELOPE_ID_UTF8_INVALID,
        CrossAccountClaimPackageError::EnvelopeIdUtf8Incomplete => RuntimeDiagnosticErrorClass::CRYPTO_CROSS_ACCOUNT_CLAIM_PACKAGE_ENVELOPE_ID_UTF8_INCOMPLETE,
    }
}

pub fn runtime_delivered_invite_material_error_class(
    error: &facets_crypto::DeliveredInviteMaterialError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::DeliveredInviteMaterialError;
    match error {
        DeliveredInviteMaterialError::MalformedEncoding => RuntimeDiagnosticErrorClass::CRYPTO_DELIVERED_INVITE_MATERIAL_MALFORMED_ENCODING,
        DeliveredInviteMaterialError::UnsupportedVersion => RuntimeDiagnosticErrorClass::CRYPTO_DELIVERED_INVITE_MATERIAL_UNSUPPORTED_VERSION,
        DeliveredInviteMaterialError::EmptyField => RuntimeDiagnosticErrorClass::CRYPTO_DELIVERED_INVITE_MATERIAL_EMPTY_FIELD,
        DeliveredInviteMaterialError::InvalidLifecycleState => RuntimeDiagnosticErrorClass::CRYPTO_DELIVERED_INVITE_MATERIAL_INVALID_LIFECYCLE_STATE,
        DeliveredInviteMaterialError::InvalidLifecycleTimestamps => RuntimeDiagnosticErrorClass::CRYPTO_DELIVERED_INVITE_MATERIAL_INVALID_LIFECYCLE_TIMESTAMPS,
        DeliveredInviteMaterialError::EncodeWire(failure) => TlsCodecFailureSite::CryptoDeliveredInviteMaterialEncodeWire.class(*failure),
        DeliveredInviteMaterialError::ParseWire(failure) => TlsCodecFailureSite::CryptoDeliveredInviteMaterialParseWire.class(*failure),
        DeliveredInviteMaterialError::EnvelopeIdUtf8Invalid => RuntimeDiagnosticErrorClass::CRYPTO_DELIVERED_INVITE_MATERIAL_ENVELOPE_ID_UTF8_INVALID,
        DeliveredInviteMaterialError::EnvelopeIdUtf8Incomplete => RuntimeDiagnosticErrorClass::CRYPTO_DELIVERED_INVITE_MATERIAL_ENVELOPE_ID_UTF8_INCOMPLETE,
        DeliveredInviteMaterialError::RecipientClaimHandleUtf8Invalid => RuntimeDiagnosticErrorClass::CRYPTO_DELIVERED_INVITE_MATERIAL_RECIPIENT_CLAIM_HANDLE_UTF8_INVALID,
        DeliveredInviteMaterialError::RecipientClaimHandleUtf8Incomplete => RuntimeDiagnosticErrorClass::CRYPTO_DELIVERED_INVITE_MATERIAL_RECIPIENT_CLAIM_HANDLE_UTF8_INCOMPLETE,
    }
}

pub fn runtime_signed_invite_envelope_error_class(
    error: &facets_crypto::SignedInviteEnvelopeError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::SignedInviteEnvelopeError;
    match error {
        SignedInviteEnvelopeError::MalformedEncoding => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_MALFORMED_ENCODING,
        SignedInviteEnvelopeError::UnsupportedVersion => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_UNSUPPORTED_VERSION,
        SignedInviteEnvelopeError::EmptyField => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_EMPTY_FIELD,
        SignedInviteEnvelopeError::InvalidCommitment => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_INVALID_COMMITMENT,
        SignedInviteEnvelopeError::InvalidLifetime => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_INVALID_LIFETIME,
        SignedInviteEnvelopeError::Expired => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_EXPIRED,
        SignedInviteEnvelopeError::DeviceCertificateRejected => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_DEVICE_CERTIFICATE_REJECTED,
        SignedInviteEnvelopeError::DeviceCertificatePayloadMismatch => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_DEVICE_CERTIFICATE_PAYLOAD_MISMATCH,
        SignedInviteEnvelopeError::SignatureInvalid => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_SIGNATURE_INVALID,
        SignedInviteEnvelopeError::Consumed => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_CONSUMED,
        SignedInviteEnvelopeError::Revoked => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_REVOKED,
        SignedInviteEnvelopeError::WrongClaimSecretPreimage => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_WRONG_CLAIM_SECRET_PREIMAGE,
        SignedInviteEnvelopeError::IssueSignature(cause) => runtime_envelope_crypto_error_class(cause),
        SignedInviteEnvelopeError::IssueWire(failure) => TlsCodecFailureSite::CryptoSignedInviteEnvelopeIssueWire.class(*failure),
        SignedInviteEnvelopeError::VerifyWire(failure) => TlsCodecFailureSite::CryptoSignedInviteEnvelopeVerifyWire.class(*failure),
        SignedInviteEnvelopeError::EnvelopeDeviceCertificate(cause) => runtime_mls_certificate_error_class(cause),
        SignedInviteEnvelopeError::VerifySignature(cause) => runtime_envelope_crypto_error_class(cause),
        SignedInviteEnvelopeError::RoutingWire(failure) => TlsCodecFailureSite::CryptoSignedInviteEnvelopeRoutingWire.class(*failure),
        SignedInviteEnvelopeError::PayloadWire(failure) => TlsCodecFailureSite::CryptoSignedInviteEnvelopePayloadWire.class(*failure),
        SignedInviteEnvelopeError::FieldUtf8Invalid => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_FIELD_UTF8_INVALID,
        SignedInviteEnvelopeError::FieldUtf8Incomplete => RuntimeDiagnosticErrorClass::CRYPTO_SIGNED_INVITE_ENVELOPE_FIELD_UTF8_INCOMPLETE,
        SignedInviteEnvelopeError::WithdrawalIssueSignature(cause) => runtime_envelope_crypto_error_class(cause),
        SignedInviteEnvelopeError::WithdrawalIssueWire(failure) => TlsCodecFailureSite::CryptoSignedInviteEnvelopeWithdrawalIssueWire.class(*failure),
        SignedInviteEnvelopeError::WithdrawalVerifyWire(failure) => TlsCodecFailureSite::CryptoSignedInviteEnvelopeWithdrawalVerifyWire.class(*failure),
        SignedInviteEnvelopeError::WithdrawalDeviceCertificate(cause) => runtime_mls_certificate_error_class(cause),
        SignedInviteEnvelopeError::WithdrawalVerifySignature(cause) => runtime_envelope_crypto_error_class(cause),
    }
}

pub fn runtime_document_epoch_envelope_error_class(
    error: &facets_crypto::DocumentEpochEnvelopeError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::DocumentEpochEnvelopeError;
    match error {
        DocumentEpochEnvelopeError::InvalidCoordinates => {
            RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_EPOCH_INVALID_COORDINATES
        }
        DocumentEpochEnvelopeError::InvalidBody => {
            RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_EPOCH_INVALID_BODY
        }
        DocumentEpochEnvelopeError::InvalidBodyUtf8InvalidSequence => {
            crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CryptoDocumentEpochKeyDeriveInvalidBodyUtf8InvalidSequence)
        }
        DocumentEpochEnvelopeError::InvalidBodyUtf8IncompleteSequence => {
            crate::RuntimeDiagnosticErrorClass::OpenMls(facets_crypto::OpenMlsApplicationRejectionCode::CryptoDocumentEpochKeyDeriveInvalidBodyUtf8IncompleteSequence)
        }
        DocumentEpochEnvelopeError::KeyDerivationFailed => {
            RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_EPOCH_KEY_DERIVATION_FAILED
        }
        DocumentEpochEnvelopeError::EncryptionFailed => {
            RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_EPOCH_ENCRYPTION_FAILED
        }
        DocumentEpochEnvelopeError::AuthenticationFailed => {
            RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_EPOCH_AUTHENTICATION_FAILED
        }
        DocumentEpochEnvelopeError::NonceMismatch => {
            RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_EPOCH_NONCE_MISMATCH
        }
        DocumentEpochEnvelopeError::MalformedPadding => {
            RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_EPOCH_MALFORMED_PADDING
        }
    }
}

pub fn runtime_document_join_bundle_error_class(
    error: &facets_crypto::DocumentJoinBundleError,
) -> RuntimeDiagnosticErrorClass {
    use facets_crypto::DocumentJoinBundleError;
    match error {
        DocumentJoinBundleError::InvalidCoordinates => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_INVALID_COORDINATES,
        DocumentJoinBundleError::InvalidBody => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_INVALID_BODY,
        DocumentJoinBundleError::InvalidPartSet => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_INVALID_PART_SET,
        DocumentJoinBundleError::InvalidPartEncoding => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_INVALID_PART_ENCODING,
        DocumentJoinBundleError::PartDigestMismatch => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_DIGEST_MISMATCH,
        DocumentJoinBundleError::BundleIdMismatch => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_BUNDLE_ID_MISMATCH,
        DocumentJoinBundleError::KeyDerivationFailed => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_KEY_DERIVATION_FAILED,
        DocumentJoinBundleError::EncryptionFailed => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_ENCRYPTION_FAILED,
        DocumentJoinBundleError::AuthenticationFailed => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_AUTHENTICATION_FAILED,
        DocumentJoinBundleError::NonceMismatch => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_NONCE_MISMATCH,
        DocumentJoinBundleError::MalformedPadding => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_MALFORMED_PADDING,
        DocumentJoinBundleError::DeviceSigningFailed => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_DEVICE_SIGNING_FAILED,
        DocumentJoinBundleError::DeviceSignatureMismatch => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_DEVICE_SIGNATURE_MISMATCH,
        DocumentJoinBundleError::BodyUtf8InvalidSequence => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_BODY_UTF8_INVALID_SEQUENCE,
        DocumentJoinBundleError::BodyUtf8IncompleteSequence => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_BODY_UTF8_INCOMPLETE_SEQUENCE,
        DocumentJoinBundleError::PartScopeUtf8InvalidSequence => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_SCOPE_UTF8_INVALID_SEQUENCE,
        DocumentJoinBundleError::PartScopeUtf8IncompleteSequence => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_SCOPE_UTF8_INCOMPLETE_SEQUENCE,
        DocumentJoinBundleError::PartAuthorUtf8InvalidSequence => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_AUTHOR_UTF8_INVALID_SEQUENCE,
        DocumentJoinBundleError::PartAuthorUtf8IncompleteSequence => RuntimeDiagnosticErrorClass::CRYPTO_DOCUMENT_JOIN_BUNDLE_PART_AUTHOR_UTF8_INCOMPLETE_SEQUENCE,
        DocumentJoinBundleError::PartFieldRead(cause) => runtime_document_epoch_envelope_error_class(cause),
        DocumentJoinBundleError::DeviceSigningCause(cause) => runtime_envelope_crypto_error_class(cause),
        DocumentJoinBundleError::DeviceSignatureCause(cause) => runtime_envelope_crypto_error_class(cause),
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn background_delivery_millis_diagnostic_class(kind: &std::num::IntErrorKind) -> Self {
        Self::for_int_error_kind(
            kind,
            [
                Self::BACKGROUND_DELIVERY_MILLIS_EMPTY,
                Self::BACKGROUND_DELIVERY_MILLIS_INVALID_DIGIT,
                Self::BACKGROUND_DELIVERY_MILLIS_POS_OVERFLOW,
                Self::BACKGROUND_DELIVERY_MILLIS_NEG_OVERFLOW,
                Self::BACKGROUND_DELIVERY_MILLIS_ZERO,
                Self::BACKGROUND_DELIVERY_MILLIS_OTHER,
            ],
        )
    }
    pub fn files_folder_link_json_diagnostic_class(category: serde_json::error::Category) -> Self {
        crate::JsonFailureSite::FilesFolderLinkJson.class(category)
    }
    pub fn document_join_part_open_diagnostic_class(
        error: &facets_crypto::DocumentJoinBundleError,
    ) -> Self {
        match error {
            facets_crypto::DocumentJoinBundleError::InvalidCoordinates => {
                Self::DOCUMENT_JOIN_PART_OPEN_INVALID_COORDINATES
            }
            facets_crypto::DocumentJoinBundleError::InvalidBody => {
                Self::DOCUMENT_JOIN_PART_OPEN_INVALID_BODY
            }
            facets_crypto::DocumentJoinBundleError::InvalidPartSet => {
                Self::DOCUMENT_JOIN_PART_OPEN_INVALID_PART_SET
            }
            facets_crypto::DocumentJoinBundleError::InvalidPartEncoding => {
                Self::DOCUMENT_JOIN_PART_OPEN_INVALID_PART_ENCODING
            }
            facets_crypto::DocumentJoinBundleError::PartDigestMismatch => {
                Self::DOCUMENT_JOIN_PART_OPEN_PART_DIGEST_MISMATCH
            }
            facets_crypto::DocumentJoinBundleError::BundleIdMismatch => {
                Self::DOCUMENT_JOIN_PART_OPEN_BUNDLE_ID_MISMATCH
            }
            facets_crypto::DocumentJoinBundleError::KeyDerivationFailed => {
                Self::DOCUMENT_JOIN_PART_OPEN_KEY_DERIVATION_FAILED
            }
            facets_crypto::DocumentJoinBundleError::EncryptionFailed => {
                Self::DOCUMENT_JOIN_PART_OPEN_ENCRYPTION_FAILED
            }
            facets_crypto::DocumentJoinBundleError::AuthenticationFailed => {
                Self::DOCUMENT_JOIN_PART_OPEN_AUTHENTICATION_FAILED
            }
            facets_crypto::DocumentJoinBundleError::NonceMismatch => {
                Self::DOCUMENT_JOIN_PART_OPEN_NONCE_MISMATCH
            }
            facets_crypto::DocumentJoinBundleError::MalformedPadding => {
                Self::DOCUMENT_JOIN_PART_OPEN_MALFORMED_PADDING
            }
            facets_crypto::DocumentJoinBundleError::DeviceSigningFailed => {
                Self::DOCUMENT_JOIN_PART_OPEN_DEVICE_SIGNING_FAILED
            }
            facets_crypto::DocumentJoinBundleError::DeviceSignatureMismatch => {
                Self::DOCUMENT_JOIN_PART_OPEN_DEVICE_SIGNATURE_MISMATCH
            }
            facets_crypto::DocumentJoinBundleError::BodyUtf8InvalidSequence
            | facets_crypto::DocumentJoinBundleError::BodyUtf8IncompleteSequence
            | facets_crypto::DocumentJoinBundleError::PartScopeUtf8InvalidSequence
            | facets_crypto::DocumentJoinBundleError::PartScopeUtf8IncompleteSequence
            | facets_crypto::DocumentJoinBundleError::PartAuthorUtf8InvalidSequence
            | facets_crypto::DocumentJoinBundleError::PartAuthorUtf8IncompleteSequence
            | facets_crypto::DocumentJoinBundleError::PartFieldRead(..)
            | facets_crypto::DocumentJoinBundleError::DeviceSigningCause(..)
            | facets_crypto::DocumentJoinBundleError::DeviceSignatureCause(..) => {
                Self::DOCUMENT_JOIN_PART_OPEN_STEP
            }
        }
    }
    pub fn document_join_part_decode_diagnostic_class(
        error: &facets_crypto::DocumentJoinBundleError,
    ) -> Self {
        match error {
            facets_crypto::DocumentJoinBundleError::InvalidCoordinates => {
                Self::DOCUMENT_JOIN_PART_DECODE_INVALID_COORDINATES
            }
            facets_crypto::DocumentJoinBundleError::InvalidBody => {
                Self::DOCUMENT_JOIN_PART_DECODE_INVALID_BODY
            }
            facets_crypto::DocumentJoinBundleError::InvalidPartSet => {
                Self::DOCUMENT_JOIN_PART_DECODE_INVALID_PART_SET
            }
            facets_crypto::DocumentJoinBundleError::InvalidPartEncoding => {
                Self::DOCUMENT_JOIN_PART_DECODE_INVALID_PART_ENCODING
            }
            facets_crypto::DocumentJoinBundleError::PartDigestMismatch => {
                Self::DOCUMENT_JOIN_PART_DECODE_PART_DIGEST_MISMATCH
            }
            facets_crypto::DocumentJoinBundleError::BundleIdMismatch => {
                Self::DOCUMENT_JOIN_PART_DECODE_BUNDLE_ID_MISMATCH
            }
            facets_crypto::DocumentJoinBundleError::KeyDerivationFailed => {
                Self::DOCUMENT_JOIN_PART_DECODE_KEY_DERIVATION_FAILED
            }
            facets_crypto::DocumentJoinBundleError::EncryptionFailed => {
                Self::DOCUMENT_JOIN_PART_DECODE_ENCRYPTION_FAILED
            }
            facets_crypto::DocumentJoinBundleError::AuthenticationFailed => {
                Self::DOCUMENT_JOIN_PART_DECODE_AUTHENTICATION_FAILED
            }
            facets_crypto::DocumentJoinBundleError::NonceMismatch => {
                Self::DOCUMENT_JOIN_PART_DECODE_NONCE_MISMATCH
            }
            facets_crypto::DocumentJoinBundleError::MalformedPadding => {
                Self::DOCUMENT_JOIN_PART_DECODE_MALFORMED_PADDING
            }
            facets_crypto::DocumentJoinBundleError::DeviceSigningFailed => {
                Self::DOCUMENT_JOIN_PART_DECODE_DEVICE_SIGNING_FAILED
            }
            facets_crypto::DocumentJoinBundleError::DeviceSignatureMismatch => {
                Self::DOCUMENT_JOIN_PART_DECODE_DEVICE_SIGNATURE_MISMATCH
            }
            facets_crypto::DocumentJoinBundleError::BodyUtf8InvalidSequence
            | facets_crypto::DocumentJoinBundleError::BodyUtf8IncompleteSequence
            | facets_crypto::DocumentJoinBundleError::PartScopeUtf8InvalidSequence
            | facets_crypto::DocumentJoinBundleError::PartScopeUtf8IncompleteSequence
            | facets_crypto::DocumentJoinBundleError::PartAuthorUtf8InvalidSequence
            | facets_crypto::DocumentJoinBundleError::PartAuthorUtf8IncompleteSequence
            | facets_crypto::DocumentJoinBundleError::PartFieldRead(..)
            | facets_crypto::DocumentJoinBundleError::DeviceSigningCause(..)
            | facets_crypto::DocumentJoinBundleError::DeviceSignatureCause(..) => {
                Self::DOCUMENT_JOIN_PART_DECODE_STEP
            }
        }
    }
    pub fn document_refusal_header_diagnostic_class(
        error: &facets_sync::SyncAuthorityError,
    ) -> Self {
        match error {
            facets_sync::SyncAuthorityError::PublicDataJsonIo => {
                Self::DOCUMENT_REFUSAL_HEADER_JSON_IO
            }
            facets_sync::SyncAuthorityError::PublicDataJsonSyntax => {
                Self::DOCUMENT_REFUSAL_HEADER_JSON_SYNTAX
            }
            facets_sync::SyncAuthorityError::PublicDataJsonData => {
                Self::DOCUMENT_REFUSAL_HEADER_JSON_DATA
            }
            facets_sync::SyncAuthorityError::PublicDataJsonEof => {
                Self::DOCUMENT_REFUSAL_HEADER_JSON_EOF
            }
            facets_sync::SyncAuthorityError::InvalidPublicData => {
                Self::DOCUMENT_REFUSAL_HEADER_INVALID_PUBLIC_DATA
            }
            facets_sync::SyncAuthorityError::InvalidAuthorityState => {
                Self::DOCUMENT_REFUSAL_HEADER_INVALID_AUTHORITY_STATE
            }
            facets_sync::SyncAuthorityError::MissingAuthorParticipantId => {
                Self::DOCUMENT_REFUSAL_HEADER_MISSING_AUTHOR_PARTICIPANT_ID
            }
            facets_sync::SyncAuthorityError::MissingAuthorDeviceId => {
                Self::DOCUMENT_REFUSAL_HEADER_MISSING_AUTHOR_DEVICE_ID
            }
            facets_sync::SyncAuthorityError::MissingAuthorityFrontierId => {
                Self::DOCUMENT_REFUSAL_HEADER_MISSING_AUTHORITY_FRONTIER_ID
            }
            facets_sync::SyncAuthorityError::MissingAuthorDeviceSignature => {
                Self::DOCUMENT_REFUSAL_HEADER_MISSING_AUTHOR_DEVICE_SIGNATURE
            }
            facets_sync::SyncAuthorityError::MalformedAuthorityFrontierId => {
                Self::DOCUMENT_REFUSAL_HEADER_MALFORMED_AUTHORITY_FRONTIER_ID
            }
            facets_sync::SyncAuthorityError::MissingFrontierState => {
                Self::DOCUMENT_REFUSAL_HEADER_MISSING_FRONTIER_STATE
            }
            facets_sync::SyncAuthorityError::ScopeMismatch => {
                Self::DOCUMENT_REFUSAL_HEADER_SCOPE_MISMATCH
            }
            facets_sync::SyncAuthorityError::StreamMismatch => {
                Self::DOCUMENT_REFUSAL_HEADER_STREAM_MISMATCH
            }
            facets_sync::SyncAuthorityError::FrontierEpochMismatch => {
                Self::DOCUMENT_REFUSAL_HEADER_FRONTIER_EPOCH_MISMATCH
            }
            facets_sync::SyncAuthorityError::UnknownAuthorityFrontier => {
                Self::DOCUMENT_REFUSAL_HEADER_UNKNOWN_AUTHORITY_FRONTIER
            }
            facets_sync::SyncAuthorityError::AuthorityFrontierMismatch => {
                Self::DOCUMENT_REFUSAL_HEADER_AUTHORITY_FRONTIER_MISMATCH
            }
            facets_sync::SyncAuthorityError::ParticipantNotGranted => {
                Self::DOCUMENT_REFUSAL_HEADER_PARTICIPANT_NOT_GRANTED
            }
            facets_sync::SyncAuthorityError::ParticipantPublishDenied => {
                Self::DOCUMENT_REFUSAL_HEADER_PARTICIPANT_PUBLISH_DENIED
            }
            facets_sync::SyncAuthorityError::ParticipantRemoved => {
                Self::DOCUMENT_REFUSAL_HEADER_PARTICIPANT_REMOVED
            }
            facets_sync::SyncAuthorityError::DeviceNotGranted => {
                Self::DOCUMENT_REFUSAL_HEADER_DEVICE_NOT_GRANTED
            }
            facets_sync::SyncAuthorityError::DeviceRevoked => {
                Self::DOCUMENT_REFUSAL_HEADER_DEVICE_REVOKED
            }
            facets_sync::SyncAuthorityError::DeviceSignatureMismatch => {
                Self::DOCUMENT_REFUSAL_HEADER_DEVICE_SIGNATURE_MISMATCH
            }
        }
    }
    pub fn spaces_join_structure_encode_diagnostic_class(
        error: &facets_store::StructureSnapshotV2CodecError,
    ) -> Self {
        match error {
            facets_store::StructureSnapshotV2CodecError::Malformed { .. } => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_MALFORMED
            }
            facets_store::StructureSnapshotV2CodecError::WrongSchema => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_WRONG_SCHEMA
            }
            facets_store::StructureSnapshotV2CodecError::ScopeMismatch => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_SCOPE_MISMATCH
            }
            facets_store::StructureSnapshotV2CodecError::ZeroEpoch => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_ZERO_EPOCH
            }
            facets_store::StructureSnapshotV2CodecError::EpochMismatch => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_EPOCH_MISMATCH
            }
            facets_store::StructureSnapshotV2CodecError::InvalidGeneration => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_INVALID_GENERATION
            }
            facets_store::StructureSnapshotV2CodecError::InvalidProject => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_INVALID_PROJECT
            }
            facets_store::StructureSnapshotV2CodecError::InvalidBinding => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_INVALID_BINDING
            }
            facets_store::StructureSnapshotV2CodecError::DuplicateBinding => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_DUPLICATE_BINDING
            }
            facets_store::StructureSnapshotV2CodecError::InvalidDocumentSet => {
                Self::SPACES_JOIN_STRUCTURE_ENCODE_INVALID_DOCUMENT_SET
            }
        }
    }
    pub fn spaces_retained_snapshot_decode_diagnostic_class(
        error: &facets_store::StructureSnapshotV2CodecError,
    ) -> Self {
        match error {
            facets_store::StructureSnapshotV2CodecError::Malformed { .. } => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_MALFORMED
            }
            facets_store::StructureSnapshotV2CodecError::WrongSchema => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_WRONG_SCHEMA
            }
            facets_store::StructureSnapshotV2CodecError::ScopeMismatch => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_SCOPE_MISMATCH
            }
            facets_store::StructureSnapshotV2CodecError::ZeroEpoch => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_ZERO_EPOCH
            }
            facets_store::StructureSnapshotV2CodecError::EpochMismatch => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_EPOCH_MISMATCH
            }
            facets_store::StructureSnapshotV2CodecError::InvalidGeneration => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_GENERATION
            }
            facets_store::StructureSnapshotV2CodecError::InvalidProject => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_PROJECT
            }
            facets_store::StructureSnapshotV2CodecError::InvalidBinding => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_BINDING
            }
            facets_store::StructureSnapshotV2CodecError::DuplicateBinding => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_DUPLICATE_BINDING
            }
            facets_store::StructureSnapshotV2CodecError::InvalidDocumentSet => {
                Self::SPACES_RETAINED_SNAPSHOT_DECODE_INVALID_DOCUMENT_SET
            }
        }
    }
    pub fn spaces_project_replay_json_diagnostic_class(
        category: serde_json::error::Category,
    ) -> Self {
        crate::JsonFailureSite::SpacesProjectReplayJson.class(category)
    }
    pub fn spaces_binding_structure_json_diagnostic_class(
        category: serde_json::error::Category,
    ) -> Self {
        crate::JsonFailureSite::SpacesBindingStructureJson.class(category)
    }
    pub fn spaces_initial_header_json_diagnostic_class(
        category: serde_json::error::Category,
    ) -> Self {
        crate::JsonFailureSite::SpacesInitialHeaderJson.class(category)
    }
    pub fn spaces_initial_signature_diagnostic_class(
        error: &facets_crypto::MlsApplicationMessageError,
    ) -> Self {
        match error {
            facets_crypto::MlsApplicationMessageError::MalformedEncoding => {
                Self::SPACES_INITIAL_SIGNATURE_MALFORMED_ENCODING
            }
            facets_crypto::MlsApplicationMessageError::UnsupportedVersion => {
                Self::SPACES_INITIAL_SIGNATURE_UNSUPPORTED_VERSION
            }
            facets_crypto::MlsApplicationMessageError::UnsupportedCanonicalization => {
                Self::SPACES_INITIAL_SIGNATURE_UNSUPPORTED_CANONICALIZATION
            }
            facets_crypto::MlsApplicationMessageError::EmptyField => {
                Self::SPACES_INITIAL_SIGNATURE_EMPTY_FIELD
            }
            facets_crypto::MlsApplicationMessageError::PayloadHashMismatch => {
                Self::SPACES_INITIAL_SIGNATURE_PAYLOAD_HASH_MISMATCH
            }
            facets_crypto::MlsApplicationMessageError::ApplicationSigning(..)
            | facets_crypto::MlsApplicationMessageError::ApplicationVerification(..) => {
                Self::SPACES_INITIAL_SIGNATURE_SIGNATURE_INVALID
            }
            facets_crypto::MlsApplicationMessageError::SyncHeadAttestationEncodingEof
            | facets_crypto::MlsApplicationMessageError::SyncHeadAttestationEncodingData
            | facets_crypto::MlsApplicationMessageError::SyncHeadAttestationEncodingSyntax
            | facets_crypto::MlsApplicationMessageError::SyncHeadAttestationEncodingIo
            | facets_crypto::MlsApplicationMessageError::SyncPayloadEncoding(_)
            | facets_crypto::MlsApplicationMessageError::VerifiedSyncPayloadDecoding(_)
            | facets_crypto::MlsApplicationMessageError::SyncHeadAttestationDecodingEof
            | facets_crypto::MlsApplicationMessageError::SyncHeadAttestationDecodingData
            | facets_crypto::MlsApplicationMessageError::SyncHeadAttestationDecodingSyntax
            | facets_crypto::MlsApplicationMessageError::SyncHeadAttestationDecodingIo
            | facets_crypto::MlsApplicationMessageError::VerifiedSyncHeadAttestationValidation(
                ..,
            )
            | facets_crypto::MlsApplicationMessageError::UnverifiedMessageDecoding(_)
            | facets_crypto::MlsApplicationMessageError::UnverifiedSyncPayloadDecoding(_)
            | facets_crypto::MlsApplicationMessageError::IssueSyncHeadAttestationValidation(..)
            | facets_crypto::MlsApplicationMessageError::ApplicationEncoding(_)
            | facets_crypto::MlsApplicationMessageError::RoutingMessageDecoding(_)
            | facets_crypto::MlsApplicationMessageError::VerifiedMessageDecoding(_)
            | facets_crypto::MlsApplicationMessageError::ApplicationPayloadEncoding(_)
            | facets_crypto::MlsApplicationMessageError::Utf8Incomplete
            | facets_crypto::MlsApplicationMessageError::Utf8Invalid => {
                Self::SPACES_INITIAL_SIGNATURE_STEP
            }
        }
    }
    pub fn spaces_snapshot_binding_validate_diagnostic_class(
        error: &facets_store::StructureSnapshotV2CodecError,
    ) -> Self {
        match error {
            facets_store::StructureSnapshotV2CodecError::Malformed { .. } => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_MALFORMED
            }
            facets_store::StructureSnapshotV2CodecError::WrongSchema => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_WRONG_SCHEMA
            }
            facets_store::StructureSnapshotV2CodecError::ScopeMismatch => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_SCOPE_MISMATCH
            }
            facets_store::StructureSnapshotV2CodecError::ZeroEpoch => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_ZERO_EPOCH
            }
            facets_store::StructureSnapshotV2CodecError::EpochMismatch => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_EPOCH_MISMATCH
            }
            facets_store::StructureSnapshotV2CodecError::InvalidGeneration => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_GENERATION
            }
            facets_store::StructureSnapshotV2CodecError::InvalidProject => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_PROJECT
            }
            facets_store::StructureSnapshotV2CodecError::InvalidBinding => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_BINDING
            }
            facets_store::StructureSnapshotV2CodecError::DuplicateBinding => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_DUPLICATE_BINDING
            }
            facets_store::StructureSnapshotV2CodecError::InvalidDocumentSet => {
                Self::SPACES_SNAPSHOT_BINDING_VALIDATE_INVALID_DOCUMENT_SET
            }
        }
    }
    pub fn capture_schedule_error_diagnostic_class(
        error: facets_capture_parser::CaptureScheduleError,
    ) -> Self {
        match error {
            facets_capture_parser::CaptureScheduleError::TimestampRequired => {
                crate::runtime_sync_store_error_class(&facets_store::StoreError::Validation(
                    facets_store::StoreValidationFailure::CaptureTimestampRequired,
                ))
            }
            facets_capture_parser::CaptureScheduleError::TimestampInvalid => {
                crate::runtime_sync_store_error_class(&facets_store::StoreError::Validation(
                    facets_store::StoreValidationFailure::CaptureTimestampInvalid,
                ))
            }
            facets_capture_parser::CaptureScheduleError::TextNotUnderstood => {
                crate::runtime_sync_store_error_class(&facets_store::StoreError::Validation(
                    facets_store::StoreValidationFailure::CaptureScheduleTextNotUnderstood,
                ))
            }
            facets_capture_parser::CaptureScheduleError::DateParse(failure) => {
                DateParseFailureSite::CaptureScheduleDateParse.class(failure)
            }
            facets_capture_parser::CaptureScheduleError::Rfc3339Probe(failure) => {
                DateParseFailureSite::CaptureScheduleRfc3339Probe.class(failure)
            }
            facets_capture_parser::CaptureScheduleError::PreviewTaskDate(failure) => {
                DateParseFailureSite::CaptureSchedulePreviewTaskDate.class(failure)
            }
            facets_capture_parser::CaptureScheduleError::PreviewReminderLocal(failure) => {
                DateParseFailureSite::CaptureSchedulePreviewReminderLocal.class(failure)
            }
            facets_capture_parser::CaptureScheduleError::TimezoneUnknown => {
                Self::CAPTURE_SCHEDULE_TIMEZONE_UNKNOWN
            }
            facets_capture_parser::CaptureScheduleError::UtcYearOutOfRange => {
                Self::CAPTURE_SCHEDULE_UTC_YEAR_OUT_OF_RANGE
            }
            facets_capture_parser::CaptureScheduleError::DateYearOutOfRange => {
                Self::CAPTURE_SCHEDULE_DATE_YEAR_OUT_OF_RANGE
            }
            facets_capture_parser::CaptureScheduleError::EventEndBeforeStart => {
                Self::CAPTURE_SCHEDULE_EVENT_END_BEFORE_START
            }
            facets_capture_parser::CaptureScheduleError::WallClockDstGap => {
                Self::CAPTURE_SCHEDULE_WALL_CLOCK_DST_GAP
            }
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invite_upload_capsule_crypto_diagnostic_class(
        error: &facets_crypto::InviteInboxCryptoError,
    ) -> Self {
        match error {
            facets_crypto::InviteInboxCryptoError::InvalidRequest => {
                Self::INVITE_UPLOAD_CAPSULE_INVALID_REQUEST
            }
            facets_crypto::InviteInboxCryptoError::MalformedEncoding => {
                Self::INVITE_UPLOAD_CAPSULE_MALFORMED_ENCODING
            }
            facets_crypto::InviteInboxCryptoError::WrongRecipient => {
                Self::INVITE_UPLOAD_CAPSULE_WRONG_RECIPIENT
            }
            facets_crypto::InviteInboxCryptoError::EncryptionFailed => {
                Self::INVITE_UPLOAD_CAPSULE_ENCRYPTION_FAILED
            }
            facets_crypto::InviteInboxCryptoError::DecryptionFailed => {
                Self::INVITE_UPLOAD_CAPSULE_DECRYPTION_FAILED
            }
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invite_upload_numeric_range_diagnostic_class(
        _error: std::num::TryFromIntError,
        context: Self,
    ) -> Self {
        context
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invite_upload_identity_crypto_diagnostic_class(
        error: facets_crypto::IdentityAssertionVerificationError,
    ) -> Self {
        crate::runtime_foundation::identity_verification_contracts::runtime_identity_assertion_verification_error_class(&error)
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invite_upload_archived_identity_diagnostic_class(
        error:&crate::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError,
    ) -> Self {
        match error{crate::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError::Store(error)=>crate::runtime_sync_store_error_class(error),crate::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError::Verification(error)=>Self::invite_upload_identity_crypto_diagnostic_class(*error)}
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invite_upload_store_guard_state_diagnostic_class(
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Self {
        match state {
            crate::runtime_foundation::command_status::LocalRuntimeState::Locked => {
                Self::INVITE_UPLOAD_STORE_STATE_LOCKED
            }
            crate::runtime_foundation::command_status::LocalRuntimeState::Unlocked => {
                Self::INVITE_UPLOAD_STORE_STATE_UNLOCKED
            }
            crate::runtime_foundation::command_status::LocalRuntimeState::AccountBound => {
                Self::INVITE_UPLOAD_STORE_STATE_ACCOUNT_BOUND
            }
            crate::runtime_foundation::command_status::LocalRuntimeState::SpaceGranted => {
                Self::INVITE_UPLOAD_STORE_STATE_SPACE_GRANTED
            }
            crate::runtime_foundation::command_status::LocalRuntimeState::LocalStoreOpen => {
                Self::INVITE_UPLOAD_STORE_STATE_LOCAL_STORE_OPEN
            }
            crate::runtime_foundation::command_status::LocalRuntimeState::SyncEnrolled => {
                Self::INVITE_UPLOAD_STORE_STATE_SYNC_ENROLLED
            }
            crate::runtime_foundation::command_status::LocalRuntimeState::RuntimeMaterialReady => {
                Self::INVITE_UPLOAD_STORE_STATE_RUNTIME_MATERIAL_READY
            }
            crate::runtime_foundation::command_status::LocalRuntimeState::Paused => {
                Self::INVITE_UPLOAD_STORE_STATE_PAUSED
            }
            crate::runtime_foundation::command_status::LocalRuntimeState::Offline => {
                Self::INVITE_UPLOAD_STORE_STATE_OFFLINE
            }
            crate::runtime_foundation::command_status::LocalRuntimeState::Error => {
                Self::INVITE_UPLOAD_STORE_STATE_ERROR
            }
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invite_upload_delivered_material_diagnostic_class(
        error: facets_crypto::DeliveredInviteMaterialError,
    ) -> Self {
        runtime_delivered_invite_material_error_class(&error)
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn cloud_session_membership_response_body_read_diagnostic_class(
        error: &std::io::Error,
    ) -> Self {
        if let Some(error) = error
            .get_ref()
            .and_then(|source| source.downcast_ref::<reqwest::Error>())
        {
            return if error.is_timeout() {
                Self::CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_TIMEOUT
            } else if error.is_connect() {
                Self::CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_CONNECT
            } else if error.is_redirect() {
                Self::CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_REDIRECT
            } else if error.is_body() {
                Self::CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_BODY
            } else if error.is_decode() {
                Self::CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_DECODE
            } else if error.is_request() {
                Self::CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_REQUEST
            } else {
                Self::CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ_TRANSPORT_OTHER
            };
        }
        IoFailureSite::CloudSessionMembershipResponseBodyRead.class(error.kind())
    }
    pub fn cloud_session_completion_response_decode_diagnostic_class(
        error: &reqwest::Error,
    ) -> Self {
        use std::error::Error;
        if let Some(error) = error
            .source()
            .and_then(|source| source.downcast_ref::<serde_json::Error>())
        {
            return crate::JsonFailureSite::CloudSessionCompletionResponseDecodeJson
                .class(error.classify());
        }
        if error.is_timeout() {
            Self::CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_TIMEOUT
        } else if error.is_connect() {
            Self::CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_CONNECT
        } else if error.is_redirect() {
            Self::CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_REDIRECT
        } else if error.is_body() {
            Self::CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_BODY
        } else if error.is_decode() {
            Self::CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_DECODE
        } else if error.is_request() {
            Self::CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_REQUEST
        } else {
            Self::CLOUD_SESSION_COMPLETION_RESPONSE_DECODE_OTHER
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invites_cross_account_claim_diagnostic_class(
        error: facets_crypto::CrossAccountClaimPackageError,
    ) -> Self {
        match error {
            facets_crypto::CrossAccountClaimPackageError::MalformedEncoding => {
                Self::INVITES_CROSS_ACCOUNT_CLAIM_MALFORMED_ENCODING
            }
            facets_crypto::CrossAccountClaimPackageError::UnsupportedVersion => {
                Self::INVITES_CROSS_ACCOUNT_CLAIM_UNSUPPORTED_VERSION
            }
            facets_crypto::CrossAccountClaimPackageError::EmptyField => {
                Self::INVITES_CROSS_ACCOUNT_CLAIM_EMPTY_FIELD
            }
            facets_crypto::CrossAccountClaimPackageError::SignatureInvalid => {
                Self::INVITES_CROSS_ACCOUNT_CLAIM_SIGNATURE_INVALID
            }
            added_error @ (facets_crypto::CrossAccountClaimPackageError::IssueSignature(..)
            | facets_crypto::CrossAccountClaimPackageError::IssueWire(_)
            | facets_crypto::CrossAccountClaimPackageError::ParseWire(_)
            | facets_crypto::CrossAccountClaimPackageError::EncodeWire(_)
            | facets_crypto::CrossAccountClaimPackageError::VerifySignature(..)
            | facets_crypto::CrossAccountClaimPackageError::PayloadWire(_)
            | facets_crypto::CrossAccountClaimPackageError::EnvelopeIdUtf8Invalid
            | facets_crypto::CrossAccountClaimPackageError::EnvelopeIdUtf8Incomplete) => {
                runtime_cross_account_claim_package_error_class(&added_error)
            }
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invites_admission_diagnostic_class(error: &facets_store::InviteAdmissionError) -> Self {
        match error {
            facets_store::InviteAdmissionError::InviteInvalidCrypto(error)
            | facets_store::InviteAdmissionError::DeviceAdmissionDeniedCrypto(error) => {
                crate::diagnostics::runtime_envelope_crypto_error_class(error)
            }
            facets_store::InviteAdmissionError::InviteInvalidDeliveredInviteMaterial(error) => {
                crate::diagnostics::runtime_delivered_invite_material_error_class(error)
            }
            facets_store::InviteAdmissionError::InviteInvalidCrossAccountClaimPackage(error) => {
                crate::diagnostics::runtime_cross_account_claim_package_error_class(error)
            }
            facets_store::InviteAdmissionError::Store(error) => {
                crate::runtime_sync_store_error_class(error)
            }
            facets_store::InviteAdmissionError::InviteRequired => {
                crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED
            }
            facets_store::InviteAdmissionError::InviteInvalid { cause } => {
                runtime_invite_invalid_cause_class(cause)
            }
            facets_store::InviteAdmissionError::InviteRecipientMismatch => {
                crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_MISMATCH
            }
            facets_store::InviteAdmissionError::InviteEmailMismatch => {
                crate::RuntimeDiagnosticErrorClass::INVITE_EMAIL_MISMATCH
            }
            facets_store::InviteAdmissionError::InviteRevoked => {
                crate::RuntimeDiagnosticErrorClass::INVITE_REVOKED
            }
            facets_store::InviteAdmissionError::InviteExpired => {
                crate::RuntimeDiagnosticErrorClass::INVITE_EXPIRED
            }
            facets_store::InviteAdmissionError::InviteDenied => {
                crate::RuntimeDiagnosticErrorClass::INVITE_DENIED
            }
            facets_store::InviteAdmissionError::InviteSuperseded => {
                crate::RuntimeDiagnosticErrorClass::INVITE_SUPERSEDED
            }
            facets_store::InviteAdmissionError::InviteAlreadyPreAdmitted => {
                crate::RuntimeDiagnosticErrorClass::INVITE_ALREADY_PRE_ADMITTED
            }
            facets_store::InviteAdmissionError::DeviceAdmissionRequired => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_REQUIRED
            }
            facets_store::InviteAdmissionError::DeviceAdmissionAccountMismatch => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_ACCOUNT_MISMATCH
            }
            facets_store::InviteAdmissionError::DeviceAdmissionDeviceMismatch => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DEVICE_MISMATCH
            }
            facets_store::InviteAdmissionError::DeviceAdmissionSpaceMismatch => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_SPACE_MISMATCH
            }
            facets_store::InviteAdmissionError::DeviceAdmissionRevoked => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_REVOKED
            }
            facets_store::InviteAdmissionError::DeviceAdmissionExpired => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_EXPIRED
            }
            facets_store::InviteAdmissionError::DeviceAdmissionDenied => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED
            }
            facets_store::InviteAdmissionError::AdminAuthorityRequired { cause } => {
                runtime_invite_admin_cause_class(cause)
            }
            facets_store::InviteAdmissionError::AuthorityEventConflict => {
                crate::RuntimeDiagnosticErrorClass::AUTHORITY_EVENT_CONFLICT
            }
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invites_recipient_display_seal_crypto_diagnostic_class(
        error: &facets_crypto::InviteInboxCryptoError,
    ) -> Self {
        match error {
            facets_crypto::InviteInboxCryptoError::InvalidRequest => {
                Self::INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_INVALID_REQUEST
            }
            facets_crypto::InviteInboxCryptoError::MalformedEncoding => {
                Self::INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_MALFORMED_ENCODING
            }
            facets_crypto::InviteInboxCryptoError::WrongRecipient => {
                Self::INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_WRONG_RECIPIENT
            }
            facets_crypto::InviteInboxCryptoError::EncryptionFailed => {
                Self::INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_ENCRYPTION_FAILED
            }
            facets_crypto::InviteInboxCryptoError::DecryptionFailed => {
                Self::INVITES_RECIPIENT_DISPLAY_SEAL_CRYPTO_DECRYPTION_FAILED
            }
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn invites_join_registration_package_diagnostic_class(
        error: facets_crypto::DeliveredInviteMaterialError,
    ) -> Self {
        crate::runtime_delivered_invite_material_error_class(&error)
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn ipc_membership_work_join_diagnostic_class(error: &tokio::task::JoinError) -> Self {
        if error.is_cancelled() {
            Self::IPC_MEMBERSHIP_WORK_JOIN_CANCELLED
        } else if error.is_panic() {
            Self::IPC_MEMBERSHIP_WORK_JOIN_PANICKED
        } else {
            Self::IPC_MEMBERSHIP_WORK_JOIN_UNKNOWN
        }
    }

    pub fn ipc_account_binding_public_key_diagnostic_class(
        error: &facets_crypto::VaultProviderFailure,
    ) -> Self {
        runtime_vault_provider_diagnostic_class(error.diagnostic_class())
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn desktop_spaces_response_json_diagnostic_class(
        error: serde_json::error::Category,
    ) -> Self {
        if error == serde_json::error::Category::Io {
            return Self::DESKTOP_SPACES_RESPONSE_JSON_IO;
        }
        if error == serde_json::error::Category::Syntax {
            return Self::DESKTOP_SPACES_RESPONSE_JSON_SYNTAX;
        }
        if error == serde_json::error::Category::Data {
            return Self::DESKTOP_SPACES_RESPONSE_JSON_DATA;
        }
        Self::DESKTOP_SPACES_RESPONSE_JSON_EOF
    }
    pub fn desktop_link_expiry_diagnostic_class(error: time::error::Parse) -> Self {
        if matches!(
            error,
            time::error::Parse::TryFromParsed(time::error::TryFromParsed::InsufficientInformation)
        ) {
            return Self::DESKTOP_LINK_EXPIRY_INSUFFICIENT_INFORMATION;
        }
        if matches!(
            error,
            time::error::Parse::TryFromParsed(time::error::TryFromParsed::ComponentRange(_))
        ) {
            return Self::DESKTOP_LINK_EXPIRY_COMPONENT_RANGE;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidLiteral { .. }
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_LITERAL;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("year")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_YEAR;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("month")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_MONTH;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("day")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_DAY;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("ordinal")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_ORDINAL;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("week number")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_WEEK_NUMBER;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("weekday")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_WEEKDAY;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("hour")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_HOUR;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("minute")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_MINUTE;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("second")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_SECOND;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("subsecond")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_SUBSECOND;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("offset hour")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_OFFSET_HOUR;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("offset minute")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_OFFSET_MINUTE;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("offset second")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_OFFSET_SECOND;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("period")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_PERIOD;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::InvalidComponent("unix timestamp")
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_UNIX_TIMESTAMP;
        }
        if matches!(
            error,
            time::error::Parse::ParseFromDescription(
                time::error::ParseFromDescription::UnexpectedTrailingCharacters { .. }
            )
        ) {
            return Self::DESKTOP_LINK_EXPIRY_TRAILING_CHARACTERS;
        }
        Self::DESKTOP_LINK_EXPIRY_UNRECOGNIZED
    }
    pub fn desktop_link_signed_at_format_diagnostic_class(
        error: time::error::InvalidFormatDescription,
    ) -> Self {
        if matches!(
            error,
            time::error::InvalidFormatDescription::UnclosedOpeningBracket { .. }
        ) {
            return Self::DESKTOP_LINK_SIGNED_AT_FORMAT_UNCLOSED_BRACKET;
        }
        if matches!(
            error,
            time::error::InvalidFormatDescription::InvalidComponentName { .. }
        ) {
            return Self::DESKTOP_LINK_SIGNED_AT_FORMAT_INVALID_COMPONENT;
        }
        if matches!(
            error,
            time::error::InvalidFormatDescription::InvalidModifier { .. }
        ) {
            return Self::DESKTOP_LINK_SIGNED_AT_FORMAT_INVALID_MODIFIER;
        }
        if matches!(
            error,
            time::error::InvalidFormatDescription::MissingComponentName { .. }
        ) {
            return Self::DESKTOP_LINK_SIGNED_AT_FORMAT_MISSING_COMPONENT;
        }
        if matches!(
            error,
            time::error::InvalidFormatDescription::MissingRequiredModifier { .. }
        ) {
            return Self::DESKTOP_LINK_SIGNED_AT_FORMAT_MISSING_MODIFIER;
        }
        if matches!(
            error,
            time::error::InvalidFormatDescription::Expected { .. }
        ) {
            return Self::DESKTOP_LINK_SIGNED_AT_FORMAT_EXPECTED;
        }
        if matches!(
            error,
            time::error::InvalidFormatDescription::NotSupported { .. }
        ) {
            return Self::DESKTOP_LINK_SIGNED_AT_FORMAT_UNSUPPORTED;
        }
        Self::DESKTOP_LINK_SIGNED_AT_FORMAT_UNRECOGNIZED
    }
    pub fn desktop_link_signed_at_render_io_cause(error: &time::error::Format) -> Option<Self> {
        if let time::error::Format::StdIo(error) = error {
            Some(IoFailureSite::DesktopLinkSignedAtRenderIo.class(error.kind()))
        } else {
            None
        }
    }
    pub fn desktop_link_signed_at_render_diagnostic_class(error: &time::error::Format) -> Self {
        if matches!(
            error,
            time::error::Format::InsufficientTypeInformation { .. }
        ) {
            return Self::DESKTOP_LINK_SIGNED_AT_RENDER_INSUFFICIENT_INFORMATION;
        }
        if matches!(error, time::error::Format::InvalidComponent(_)) {
            return Self::DESKTOP_LINK_SIGNED_AT_RENDER_INVALID_COMPONENT;
        }
        if matches!(error, time::error::Format::ComponentRange(_)) {
            return Self::DESKTOP_LINK_SIGNED_AT_RENDER_COMPONENT_RANGE;
        }
        Self::DESKTOP_LINK_SIGNED_AT_RENDER_UNRECOGNIZED
    }
    fn reqwest_error_classes(error: &reqwest::Error, classes: [Self; 9]) -> [Option<Self>; 9] {
        let [timeout, connect, redirect, body, decode, request, builder, status, other] = classes;
        let named = [
            error.is_timeout().then_some(timeout),
            error.is_connect().then_some(connect),
            error.is_redirect().then_some(redirect),
            error.is_body().then_some(body),
            error.is_decode().then_some(decode),
            error.is_request().then_some(request),
            error.is_builder().then_some(builder),
            error.is_status().then_some(status),
        ];
        let unnamed = named.iter().all(Option::is_none).then_some(other);
        let [timeout, connect, redirect, body, decode, request, builder, status] = named;
        [
            timeout, connect, redirect, body, decode, request, builder, status, unnamed,
        ]
    }
    pub fn desktop_link_ack_request_diagnostic_classes(
        error: &reqwest::Error,
    ) -> [Option<Self>; 9] {
        Self::reqwest_error_classes(
            error,
            [
                Self::DESKTOP_LINK_ACK_REQUEST_TIMEOUT,
                Self::DESKTOP_LINK_ACK_REQUEST_CONNECT,
                Self::DESKTOP_LINK_ACK_REQUEST_REDIRECT,
                Self::DESKTOP_LINK_ACK_REQUEST_BODY,
                Self::DESKTOP_LINK_ACK_REQUEST_DECODE,
                Self::DESKTOP_LINK_ACK_REQUEST_REQUEST,
                Self::DESKTOP_LINK_ACK_REQUEST_BUILDER,
                Self::DESKTOP_LINK_ACK_REQUEST_STATUS,
                Self::DESKTOP_LINK_ACK_REQUEST_OTHER,
            ],
        )
    }
    pub fn desktop_link_ack_decode_diagnostic_classes(error: &reqwest::Error) -> [Option<Self>; 9] {
        Self::reqwest_error_classes(
            error,
            [
                Self::DESKTOP_LINK_ACK_DECODE_TIMEOUT,
                Self::DESKTOP_LINK_ACK_DECODE_CONNECT,
                Self::DESKTOP_LINK_ACK_DECODE_REDIRECT,
                Self::DESKTOP_LINK_ACK_DECODE_BODY,
                Self::DESKTOP_LINK_ACK_DECODE_DECODE,
                Self::DESKTOP_LINK_ACK_DECODE_REQUEST,
                Self::DESKTOP_LINK_ACK_DECODE_BUILDER,
                Self::DESKTOP_LINK_ACK_DECODE_STATUS,
                Self::DESKTOP_LINK_ACK_DECODE_OTHER,
            ],
        )
    }
    pub fn desktop_link_countersignature_request_diagnostic_classes(
        error: &reqwest::Error,
    ) -> [Option<Self>; 9] {
        Self::reqwest_error_classes(
            error,
            [
                Self::DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_TIMEOUT,
                Self::DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_CONNECT,
                Self::DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_REDIRECT,
                Self::DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_BODY,
                Self::DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_DECODE,
                Self::DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_REQUEST,
                Self::DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_BUILDER,
                Self::DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_STATUS,
                Self::DESKTOP_LINK_COUNTERSIGNATURE_REQUEST_OTHER,
            ],
        )
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn bridge_grant_uid_parse_int_diagnostic_class(kind: &std::num::IntErrorKind) -> Self {
        Self::for_int_error_kind(
            kind,
            [
                Self::BRIDGE_GRANT_UID_PARSE_INT_EMPTY,
                Self::BRIDGE_GRANT_UID_PARSE_INT_INVALID_DIGIT,
                Self::BRIDGE_GRANT_UID_PARSE_INT_POS_OVERFLOW,
                Self::BRIDGE_GRANT_UID_PARSE_INT_NEG_OVERFLOW,
                Self::BRIDGE_GRANT_UID_PARSE_INT_ZERO,
                Self::BRIDGE_GRANT_UID_PARSE_INT_NON_EXHAUSTIVE_UNKNOWN,
            ],
        )
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn bridge_grant_gid_parse_int_diagnostic_class(kind: &std::num::IntErrorKind) -> Self {
        Self::for_int_error_kind(
            kind,
            [
                Self::BRIDGE_GRANT_GID_PARSE_INT_EMPTY,
                Self::BRIDGE_GRANT_GID_PARSE_INT_INVALID_DIGIT,
                Self::BRIDGE_GRANT_GID_PARSE_INT_POS_OVERFLOW,
                Self::BRIDGE_GRANT_GID_PARSE_INT_NEG_OVERFLOW,
                Self::BRIDGE_GRANT_GID_PARSE_INT_ZERO,
                Self::BRIDGE_GRANT_GID_PARSE_INT_NON_EXHAUSTIVE_UNKNOWN,
            ],
        )
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn bridge_grant_pid_parse_int_diagnostic_class(kind: &std::num::IntErrorKind) -> Self {
        Self::for_int_error_kind(
            kind,
            [
                Self::BRIDGE_GRANT_PID_PARSE_INT_EMPTY,
                Self::BRIDGE_GRANT_PID_PARSE_INT_INVALID_DIGIT,
                Self::BRIDGE_GRANT_PID_PARSE_INT_POS_OVERFLOW,
                Self::BRIDGE_GRANT_PID_PARSE_INT_NEG_OVERFLOW,
                Self::BRIDGE_GRANT_PID_PARSE_INT_ZERO,
                Self::BRIDGE_GRANT_PID_PARSE_INT_NON_EXHAUSTIVE_UNKNOWN,
            ],
        )
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn test_host_file_export_result_json_diagnostic_class(
        category: serde_json::error::Category,
    ) -> Self {
        crate::JsonFailureSite::TestHostFileExportResultJson.class(category)
    }
    pub fn test_host_reminder_result_json_diagnostic_class(
        category: serde_json::error::Category,
    ) -> Self {
        crate::JsonFailureSite::TestHostReminderResultJson.class(category)
    }
    pub fn test_host_reminder_intents_request_json_diagnostic_class(
        category: serde_json::error::Category,
    ) -> Self {
        crate::JsonFailureSite::TestHostReminderIntentsRequestJson.class(category)
    }
    pub fn test_host_account_delete_request_json_diagnostic_class(
        category: serde_json::error::Category,
    ) -> Self {
        crate::JsonFailureSite::TestHostAccountDeleteRequestJson.class(category)
    }
    pub fn test_host_space_delete_request_json_diagnostic_class(
        category: serde_json::error::Category,
    ) -> Self {
        crate::JsonFailureSite::TestHostSpaceDeleteRequestJson.class(category)
    }
    pub fn test_host_cancel_invite_response_json_diagnostic_class(
        category: serde_json::error::Category,
    ) -> Self {
        crate::JsonFailureSite::TestHostCancelInviteResponseJson.class(category)
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn test_host_control_text_utf8_diagnostic_class(error: std::str::Utf8Error) -> Self {
        if error.error_len().is_some() {
            Self::TEST_HOST_CONTROL_TEXT_UTF8_INVALID
        } else {
            Self::TEST_HOST_CONTROL_TEXT_UTF8_TRUNCATED
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn security_fingerprint_diagnostic_class(
        error: facets_crypto::ManualVerificationFingerprintError,
    ) -> Self {
        match error {
            facets_crypto::ManualVerificationFingerprintError::InvalidParty => {
                Self::SECURITY_FINGERPRINT_INVALID_PARTY
            }
            facets_crypto::ManualVerificationFingerprintError::DuplicateParty => {
                Self::SECURITY_FINGERPRINT_DUPLICATE_PARTY
            }
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn security_bootstrap_passphrase_utf8_diagnostic_class(error: std::str::Utf8Error) -> Self {
        if error.error_len().is_some() {
            Self::SECURITY_BOOTSTRAP_PASSPHRASE_UTF8_INVALID_SEQUENCE
        } else {
            Self::SECURITY_BOOTSTRAP_PASSPHRASE_UTF8_INCOMPLETE_SEQUENCE
        }
    }
}

pub fn security_trust_pin_store_diagnostic(
    error: &facets_store::TrustPinStoreError,
) -> (RuntimeDiagnosticErrorClass, bool) {
    match error {
        facets_store::TrustPinStoreError::Store(error) => {
            let error = crate::RuntimeStoreAccessError::Store(error.clone());
            (error.diagnostic_class(), error.diagnostic_retryable())
        }
        facets_store::TrustPinStoreError::ActivePinRequired => (
            crate::RuntimeDiagnosticErrorClass::ACTIVE_PIN_REQUIRED,
            false,
        ),
        facets_store::TrustPinStoreError::StaleGeneration { .. } => {
            (crate::RuntimeDiagnosticErrorClass::STALE_GENERATION, false)
        }
        facets_store::TrustPinStoreError::ReapprovalWithoutQuarantine => (
            crate::RuntimeDiagnosticErrorClass::REAPPROVAL_WITHOUT_QUARANTINE,
            false,
        ),
        facets_store::TrustPinStoreError::ManualVerificationStalePin => (
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_STALE_PIN,
            false,
        ),
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn security_sync_host_join_diagnostic_class(error: &tokio::task::JoinError) -> Self {
        if error.is_cancelled() {
            crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_WORKER_CANCELLED
        } else {
            crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_WORKER_PANICKED
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn spaces_removed_catchup_source_cause_diagnostic_class(
        error: &crate::runtime_foundation::spaces_membership_catchup_contracts::MembershipAuthorityCatchupError,
    ) -> Self {
        use crate::runtime_foundation::spaces_membership_catchup_contracts::MembershipAuthorityCatchupError;
        use crate::runtime_foundation::spaces_mls_artifact_receive_contracts::MlsArtifactReceiveError;
        match error {
            MembershipAuthorityCatchupError::Cycle(error) => {
                Self::sync_cycle_source_cause_diagnostic_class(error)
            }
            MembershipAuthorityCatchupError::ArtifactReceive(error) => match error {
                MlsArtifactReceiveError::Store(error) => {
                    Self::sync_access_source_cause_diagnostic_class(error)
                }
                MlsArtifactReceiveError::Decode(class) => *class,
                MlsArtifactReceiveError::Crypto(error) => error.diagnostic_class(),
                MlsArtifactReceiveError::ClosureGate(reason) => {
                    Self::sync_gate_source_cause_diagnostic_class(reason)
                }
                MlsArtifactReceiveError::Relay { error, .. } => {
                    crate::diagnostics::runtime_relay_diagnostic_class(
                        error.source_diagnostic_class(),
                    )
                }
                MlsArtifactReceiveError::RemovalCatchupPending => Self::REMOVAL_CATCHUP_PENDING,
                MlsArtifactReceiveError::OwnStagedCommitSettling => {
                    Self::OWN_STAGED_COMMIT_SETTLING
                }
            },
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn sync_files_tree_admission_source_cause_diagnostic_class(
        error: &facets_sync::FilesTreeAdmissionError,
    ) -> Self {
        match error {
            facets_sync::FilesTreeAdmissionError::InvalidFilesTreeScope => {
                Self::SYNC_CAUSE_FILES_TREE_ADMISSION_INVALID_SCOPE
            }
            facets_sync::FilesTreeAdmissionError::InvalidRelaySequence => {
                Self::SYNC_CAUSE_FILES_TREE_ADMISSION_INVALID_RELAY_SEQUENCE
            }
            facets_sync::FilesTreeAdmissionError::EmptyOpaquePayload => {
                Self::SYNC_CAUSE_FILES_TREE_ADMISSION_EMPTY_OPAQUE_PAYLOAD
            }
            facets_sync::FilesTreeAdmissionError::MalformedFilesTreePayload => {
                Self::SYNC_CAUSE_FILES_TREE_ADMISSION_MALFORMED_PAYLOAD
            }
            facets_sync::FilesTreeAdmissionError::PayloadLabelUtf8Invalid => {
                Self::SYNC_CAUSE_FILES_TREE_ADMISSION_LABEL_UTF8_INVALID
            }
            facets_sync::FilesTreeAdmissionError::PayloadLabelUtf8Incomplete => {
                Self::SYNC_CAUSE_FILES_TREE_ADMISSION_LABEL_UTF8_INCOMPLETE
            }
            facets_sync::FilesTreeAdmissionError::UnknownFilesTreeEnvelopeKind => {
                Self::SYNC_CAUSE_FILES_TREE_ADMISSION_UNKNOWN_ENVELOPE_KIND
            }
            facets_sync::FilesTreeAdmissionError::PayloadEnvelopeMismatch => {
                Self::SYNC_CAUSE_FILES_TREE_ADMISSION_PAYLOAD_ENVELOPE_MISMATCH
            }
            facets_sync::FilesTreeAdmissionError::EnvelopeKindMismatch => {
                Self::SYNC_CAUSE_FILES_TREE_ADMISSION_ENVELOPE_KIND_MISMATCH
            }
            facets_sync::FilesTreeAdmissionError::Authority(cause) => {
                SyncAuthorityFailureSite::SyncCauseAuthority.class(*cause)
            }
        }
    }
}

impl RuntimeDiagnosticErrorClass {
    pub fn feedback_http_diagnostic_class(error: &reqwest::Error) -> Self {
        if error.is_builder() {
            Self::FEEDBACK_HTTP_BUILDER
        } else if error.is_connect() {
            Self::FEEDBACK_HTTP_CONNECT
        } else if error.is_timeout() {
            Self::FEEDBACK_HTTP_TIMEOUT
        } else if error.is_redirect() {
            Self::FEEDBACK_HTTP_REDIRECT
        } else if error.is_status() {
            Self::FEEDBACK_HTTP_STATUS
        } else if error.is_body() {
            Self::FEEDBACK_HTTP_BODY
        } else if error.is_decode() {
            Self::FEEDBACK_HTTP_DECODE
        } else if error.is_request() {
            Self::FEEDBACK_HTTP_REQUEST
        } else {
            Self::FEEDBACK_HTTP_OTHER
        }
    }
}
