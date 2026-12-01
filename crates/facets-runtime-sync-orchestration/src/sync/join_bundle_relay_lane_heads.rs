use facets_sync::{
    AsyncRelayTransport as _, HttpRelayClient, RelayClientError, SpaceAdmissionDocumentPartDigest,
    SpaceAdmissionDocumentPartListing, SpaceAdmissionDocumentPartsDeleteRequest,
    SpaceAdmissionDocumentPartsListRequest, StreamHeadRequest,
};

pub fn fetch_join_bundle_relay_lane_heads(
    config: facets_sync::RelayClientConfig,
    scope_id: &facets_sync::ScopeId,
    native_lane_id: &str,
    document_lane_id: &str,
) -> Result<facets_runtime_foundation::JoinBundleLaneHeads, RelayClientError> {
    with_join_bundle_relay_client(config, |executor, relay| {
        let mut head = |stream_id: &str| {
            executor
                .block_on(relay.head_async(StreamHeadRequest::new(scope_id.clone(), stream_id)))
                .map(|head| head.relay_sequence.unwrap_or(0))
        };
        Ok(facets_runtime_foundation::JoinBundleLaneHeads {
            native_relay_sequence: head(native_lane_id)?,
            document_relay_sequence: head(document_lane_id)?,
        })
    })
}

pub fn list_join_bundle_relay_parts(
    config: facets_sync::RelayClientConfig,
    space_id: &facets_sync::SpaceId,
    target_epoch: u64,
) -> Result<Vec<SpaceAdmissionDocumentPartListing>, RelayClientError> {
    config
        .space_request_signer
        .as_ref()
        .ok_or(RelayClientError::InvalidConfig)?;
    with_join_bundle_relay_client(config, |executor, relay| {
        let mut listed = Vec::new();
        let mut after = None;
        let mut pages_remaining = facets_sync::RELAY_MAX_ADMISSION_DOCUMENT_PARTS_PER_TARGET_EPOCH
            .div_ceil(facets_sync::RELAY_ADMISSION_DOCUMENT_PART_LIST_PAGE_SIZE as u64);
        loop {
            let page = executor.block_on(relay.list_space_admission_document_parts_async(
                space_id,
                SpaceAdmissionDocumentPartsListRequest {
                    target_epoch,
                    after,
                },
            ))?;
            listed.extend(page.parts);
            match page.next_after {
                Some(next)
                    if pages_remaining > 1 && after.is_none_or(|previous| next > previous) =>
                {
                    pages_remaining -= 1;
                    after = Some(next);
                }
                Some(_) => {
                    return Err(RelayClientError::Protocol(
                        "join bundle part listing exceeds the per-epoch part bound",
                    ))
                }
                None => return Ok(listed),
            }
        }
    })
}

pub fn delete_own_unfinished_join_bundle_relay_parts(
    config: facets_sync::RelayClientConfig,
    space_id: &facets_sync::SpaceId,
    target_epoch: u64,
    parts: Vec<SpaceAdmissionDocumentPartDigest>,
) -> Result<(), RelayClientError> {
    config
        .space_request_signer
        .as_ref()
        .ok_or(RelayClientError::InvalidConfig)?;
    with_join_bundle_relay_client(config, |executor, relay| {
        executor
            .block_on(relay.delete_space_admission_document_parts_async(
                space_id,
                SpaceAdmissionDocumentPartsDeleteRequest {
                    target_epoch,
                    parts,
                },
            ))
            .map(|_| ())
    })
}

fn with_join_bundle_relay_client<R: Send>(
    config: facets_sync::RelayClientConfig,
    request: impl FnOnce(&tokio::runtime::Runtime, &mut HttpRelayClient) -> Result<R, RelayClientError>
        + Send,
) -> Result<R, RelayClientError> {
    std::thread::scope(|scope| {
        scope
            .spawn(move || {
                let executor = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| RelayClientError::Transport(error.into()))?;
                let mut relay = executor.block_on(async { HttpRelayClient::new(config) })?;
                request(&executor, &mut relay)
            })
            .join()
            .unwrap_or_else(|_| {
                Err(RelayClientError::Transport(
                    "join-bundle-relay-worker-join-failed".into(),
                ))
            })
    })
}
