use std::collections::BTreeMap;

use tls_codec::Serialize as _;

use crate::{
    load_openmls_group_from_canonical_state, EnvelopeCryptoError, OpenMlsCanonicalGroupState,
};

#[derive(Clone, PartialEq, Eq)]
pub struct OpenMlsLeafIdentity {
    pub leaf_index: u32,
    pub signature_key: Vec<u8>,
    pub credential_bytes: Vec<u8>,
}

pub struct OpenMlsMergedCommitPreview {
    pub next_group: OpenMlsCanonicalGroupState,
    pub leaves: Vec<OpenMlsLeafIdentity>,
    pub changed_leaf_identities: Vec<u32>,
}

pub fn preview_merged_openmls_commit(
    previous_group: &OpenMlsCanonicalGroupState,
    next_group: OpenMlsCanonicalGroupState,
) -> Result<OpenMlsMergedCommitPreview, EnvelopeCryptoError> {
    if previous_group.scope_id != next_group.scope_id
        || previous_group.epoch.checked_add(1) != Some(next_group.epoch)
    {
        return Err(EnvelopeCryptoError::OpenMlsLifecycleFailed);
    }
    let previous = leaf_identities(previous_group)?
        .into_iter()
        .map(|(leaf, encoded_credential)| {
            (leaf.leaf_index, (leaf.signature_key, encoded_credential))
        })
        .collect::<BTreeMap<_, _>>();
    let next = leaf_identities(&next_group)?;
    let changed_leaf_identities = next
        .iter()
        .filter(|(leaf, encoded_credential)| {
            previous
                .get(&leaf.leaf_index)
                .is_some_and(|(signature_key, previous_credential)| {
                    *signature_key != leaf.signature_key
                        || previous_credential != encoded_credential
                })
        })
        .map(|(leaf, _)| leaf.leaf_index)
        .collect();
    Ok(OpenMlsMergedCommitPreview {
        next_group,
        leaves: next.into_iter().map(|(leaf, _)| leaf).collect(),
        changed_leaf_identities,
    })
}

pub fn openmls_group_leaf_identities(
    group: &OpenMlsCanonicalGroupState,
) -> Result<Vec<OpenMlsLeafIdentity>, EnvelopeCryptoError> {
    Ok(leaf_identities(group)?
        .into_iter()
        .map(|(leaf, _)| leaf)
        .collect())
}

fn leaf_identities(
    group: &OpenMlsCanonicalGroupState,
) -> Result<Vec<(OpenMlsLeafIdentity, Vec<u8>)>, EnvelopeCryptoError> {
    let loaded = load_openmls_group_from_canonical_state(group)?;
    loaded
        .group()
        .members()
        .map(|member| {
            let encoded_credential =
                member
                    .credential
                    .tls_serialize_detached()
                    .map_err(|error| {
                        EnvelopeCryptoError::MlsLifecycleFailure(
                            crate::TlsCodecFailureSite::CryptoPreviewMemberCredentialEncode
                                .rejection(error),
                        )
                    })?;
            Ok((
                OpenMlsLeafIdentity {
                    leaf_index: member.index.u32(),
                    signature_key: member.signature_key,
                    credential_bytes: member.credential.serialized_content().to_vec(),
                },
                encoded_credential,
            ))
        })
        .collect()
}
