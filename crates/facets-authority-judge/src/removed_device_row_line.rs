use facets_sync::{
    RemovalManifest, RemovedDeviceRowLine, ScopeFrozenRelayHead, SyncAuthorityState,
};

pub fn removal_manifest_signed_message(
    manifest: &RemovalManifest,
    remover_device_id: &str,
) -> Vec<u8> {
    let frozen_heads = manifest
        .frozen_heads
        .iter()
        .map(|head| facets_crypto::RemovalManifestRelayHead {
            stream_id: &head.stream_id,
            relay_sequence: head.relay_sequence,
        })
        .collect::<Vec<_>>();
    facets_crypto::removal_manifest_message(
        &manifest.scope_id,
        manifest.removal_epoch,
        &manifest.commit_identity,
        remover_device_id,
        &frozen_heads,
    )
}

pub fn removed_device_row_line<E>(
    authority: &SyncAuthorityState,
    author_participant_id: &str,
    row_epoch: u64,
    row_stream_id: &str,
    row_relay_sequence: u64,
    applied_removal_frozen_heads: impl FnOnce(u64) -> Result<Vec<ScopeFrozenRelayHead>, E>,
) -> Result<RemovedDeviceRowLine, E> {
    let Some(removed_at_epoch) = authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == author_participant_id)
        .and_then(|participant| participant.removed_at_epoch)
    else {
        return Ok(RemovedDeviceRowLine::AuthorNotRemoved);
    };
    if row_epoch >= removed_at_epoch {
        return Ok(RemovedDeviceRowLine::AtOrAfterRemoval);
    }
    let within_frozen_head = applied_removal_frozen_heads(removed_at_epoch)?
        .iter()
        .any(|head| head.stream_id == row_stream_id && row_relay_sequence <= head.relay_sequence);
    Ok(if within_frozen_head {
        RemovedDeviceRowLine::WithinRemovalFrozenHead
    } else {
        RemovedDeviceRowLine::AboveRemovalFrozenHead
    })
}
