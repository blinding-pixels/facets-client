use crate::ProcessDeliveredClaimPackageRequest;

pub(crate) fn delivered_claim_package_request_is_complete(
    request: &ProcessDeliveredClaimPackageRequest,
) -> bool {
    !request.invite_id.trim().is_empty()
        && !request.delivered_envelope_package_bytes.is_empty()
        && !request.claim_package_bytes.is_empty()
        && request.claimed_at_unix_ms > 0
        && !request.claim_authority_event_id.trim().is_empty()
        && !request.process_authority_event_id.trim().is_empty()
}
