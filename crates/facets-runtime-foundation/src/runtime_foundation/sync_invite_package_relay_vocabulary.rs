use facets_sync::RelayClientError;

pub trait InvitePackageRelayFailure {
    fn safe_error_class(&self) -> facets_sync::RelayClientDiagnosticClass;
    fn source_error_class(&self) -> facets_sync::RelayClientDiagnosticClass {
        self.safe_error_class()
    }
    fn safe_correlation_id(&self) -> Option<&str>;
    fn is_retryable(&self) -> bool;
    fn is_scope_denied(&self) -> bool {
        false
    }
    fn is_scope_closed(&self) -> bool {
        false
    }
    fn invite_claim_fetch_reason(&self) -> crate::RuntimeDiagnosticErrorClass;
    fn safe_http_status(&self) -> Option<u16> {
        None
    }
    fn safe_response_coordinates(&self) -> Option<&facets_sync::SafeRelayResponseCoordinates> {
        None
    }
}

impl InvitePackageRelayFailure for RelayClientError {
    fn source_error_class(&self) -> facets_sync::RelayClientDiagnosticClass {
        self.source_diagnostic_class()
    }

    fn safe_error_class(&self) -> facets_sync::RelayClientDiagnosticClass {
        self.diagnostic_class()
    }

    fn safe_correlation_id(&self) -> Option<&str> {
        self.relay_correlation_id()
    }

    fn is_retryable(&self) -> bool {
        RelayClientError::is_retryable(self)
    }

    fn is_scope_denied(&self) -> bool {
        RelayClientError::is_scope_denied(self)
    }

    fn is_scope_closed(&self) -> bool {
        RelayClientError::is_scope_closed(self)
    }

    fn safe_http_status(&self) -> Option<u16> {
        RelayClientError::safe_http_status(self)
    }

    fn safe_response_coordinates(&self) -> Option<&facets_sync::SafeRelayResponseCoordinates> {
        RelayClientError::safe_response_coordinates(self)
    }

    fn invite_claim_fetch_reason(&self) -> crate::RuntimeDiagnosticErrorClass {
        use facets_sync::RelayClientDiagnosticClass as Class;
        match self.safe_error_class() {
            Class::Response(facets_sync::RelayErrorClass::RequestInvalid)
            | Class::RelayConfigInvalid
            | Class::SourceHttpNormalizeBaseUrl(..)
            | Class::SourceHttpReadMlsArtifactsUrl(..)
            | Class::SourceHttpReadMlsArtifactsAsyncUrl(..)
            | Class::SourceWsNormalizeUrl(..)
            | Class::RelayPathInvalid
            | Class::SourceHttpValidateLocator(..)
            | Class::SourceWsSubscribeLocator(..)
            | Class::SourceWsSubscribeAsyncLocator(..)
            | Class::SourceWsUnsubscribeLocator(..)
            | Class::SourceWsUnsubscribeAsyncLocator(..)
            | Class::SourceWsPublishLocator(..)
            | Class::RelayEnvelopeInvalid
            | Class::SourcePayloadEnvelopeShape(..)
            | Class::SourcePayloadEnvelopeLocator(..)
            | Class::SourceResponsePushLocator(..)
            | Class::RelayPayloadTooLarge
            | Class::RelayProtocol => {
                crate::RuntimeDiagnosticErrorClass::INVITE_CLAIM_PACKAGE_FETCH_INVALID
            }
            Class::Response(facets_sync::RelayErrorClass::CloudSessionExpired) => {
                crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_EXPIRED
            }
            Class::Response(facets_sync::RelayErrorClass::DeviceRelinkRequired) => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_RELINK_REQUIRED
            }
            Class::Response(facets_sync::RelayErrorClass::AccountVerificationRequired) => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_REQUIRED
            }
            Class::Response(
                facets_sync::RelayErrorClass::ScopeDenied
                | facets_sync::RelayErrorClass::MemberRemoved,
            ) => crate::RuntimeDiagnosticErrorClass::INVITE_CLAIM_PACKAGE_FETCH_DENIED,
            Class::Response(facets_sync::RelayErrorClass::ScopeClosed)
            | Class::Response(facets_sync::RelayErrorClass::RateLimited)
            | Class::Response(facets_sync::RelayErrorClass::EpochReservationHeadMoved)
            | Class::Response(facets_sync::RelayErrorClass::AdmissionFrozen)
            | Class::Response(facets_sync::RelayErrorClass::SyncEpochSuperseded)
            | Class::Response(facets_sync::RelayErrorClass::RelayBehind)
            | Class::Response(facets_sync::RelayErrorClass::MembershipProofRequired)
            | Class::Response(facets_sync::RelayErrorClass::AccountReconciliationRequired)
            | Class::Response(facets_sync::RelayErrorClass::StaleQuotaReservation)
            | Class::Response(facets_sync::RelayErrorClass::SyncLinkExpired)
            | Class::Response(facets_sync::RelayErrorClass::ObjectNotDeleted)
            | Class::Response(facets_sync::RelayErrorClass::ObjectUnavailable)
            | Class::Response(facets_sync::RelayErrorClass::Unavailable)
            | Class::Response(facets_sync::RelayErrorClass::SubscriptionLapsed)
            | Class::Response(facets_sync::RelayErrorClass::EntitlementExpired)
            | Class::Response(facets_sync::RelayErrorClass::EntitlementUnavailable)
            | Class::Response(facets_sync::RelayErrorClass::EntitlementPending)
            | Class::Response(facets_sync::RelayErrorClass::LimitRejected)
            | Class::Response(facets_sync::RelayErrorClass::UpdateRequired)
            | Class::RelayTransportBody
            | Class::SourceHttpBoundedBodyRead(..)
            | Class::RelayTransportConnect
            | Class::RelayTransportDecode
            | Class::RelayTransport
            | Class::SourceWsConnectReadyReceiveTimeout
            | Class::SourceWsConnectReadyReceiveDisconnected
            | Class::RelayTransportRedirect
            | Class::RelayTransportRequest
            | Class::RelayTransportTimeout
            | Class::RelayResponseDecode
            | Class::RelayDisconnected
            | Class::RelayRequestInvalidated => {
                if self.is_retryable() {
                    crate::RuntimeDiagnosticErrorClass::INVITE_CLAIM_PACKAGE_FETCH_RETRYABLE
                } else {
                    crate::RuntimeDiagnosticErrorClass::INVITE_CLAIM_PACKAGE_FETCH_FAILED
                }
            }
            Class::Response(facets_sync::RelayErrorClass::EntitlementDenied) => {
                crate::RuntimeDiagnosticErrorClass::RELAY_ENTITLEMENT_DENIED
            }
            Class::Response(facets_sync::RelayErrorClass::SeatOverage) => {
                crate::RuntimeDiagnosticErrorClass::SEAT_OVERAGE
            }
            Class::Response(facets_sync::RelayErrorClass::StorageOverage) => {
                crate::RuntimeDiagnosticErrorClass::STORAGE_OVERAGE
            }
            Class::Response(facets_sync::RelayErrorClass::Conflict) => {
                crate::RuntimeDiagnosticErrorClass::INVITE_CLAIM_PACKAGE_FETCH_CONFLICT
            }
            Class::Response(facets_sync::RelayErrorClass::NotFound) => {
                crate::RuntimeDiagnosticErrorClass::INVITE_CLAIM_PACKAGE_FETCH_NOT_FOUND
            }
            Class::Response(facets_sync::RelayErrorClass::MemberLimitExceeded) => {
                crate::RuntimeDiagnosticErrorClass::MEMBER_LIMIT_EXCEEDED
            }
            Class::RelayErrorResponseInvalid => {
                crate::RuntimeDiagnosticErrorClass::INVITE_CLAIM_PACKAGE_FETCH_INVALID_RESPONSE
            }
        }
    }
}

impl InvitePackageRelayFailure for () {
    fn safe_error_class(&self) -> facets_sync::RelayClientDiagnosticClass {
        facets_sync::RelayClientDiagnosticClass::Response(facets_sync::RelayErrorClass::Unavailable)
    }

    fn safe_correlation_id(&self) -> Option<&str> {
        None
    }

    fn is_retryable(&self) -> bool {
        true
    }

    fn invite_claim_fetch_reason(&self) -> crate::RuntimeDiagnosticErrorClass {
        crate::RuntimeDiagnosticErrorClass::INVITE_CLAIM_PACKAGE_FETCH_RETRYABLE
    }
}
