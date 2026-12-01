use facets_store::NewSyncMlsArtifactUpload;

pub fn package_mls_commit_artifact_upload(
    identity: MlsCommitStreamIdentity<'_>,
    commit_bytes: Vec<u8>,
    trigger: MlsCommitArtifactTrigger,
) -> Result<NewSyncMlsArtifactUpload, MlsCommitArtifactPackagingRejected> {
    if identity.space_id.trim().is_empty() {
        return Err(MlsCommitArtifactPackagingRejected::SpaceIdEmpty);
    }
    if identity.scope_id.trim().is_empty() {
        return Err(MlsCommitArtifactPackagingRejected::ScopeIdEmpty);
    }
    if identity.stream_id.trim().is_empty() {
        return Err(MlsCommitArtifactPackagingRejected::StreamIdEmpty);
    }
    if identity.epoch == 0 {
        return Err(MlsCommitArtifactPackagingRejected::EpochZero);
    }
    if commit_bytes.is_empty() {
        return Err(MlsCommitArtifactPackagingRejected::CommitBytesEmpty);
    }
    let MlsCommitStreamIdentity {
        space_id,
        scope_id,
        stream_id,
        epoch,
    } = identity;
    let (upload_id, welcome_target_device_id, welcome_bytes, manifest_bytes) = match trigger {
        MlsCommitArtifactTrigger::AdmissionWelcome {
            welcome_target_device_id,
            welcome_bytes,
        } => {
            if welcome_target_device_id.trim().is_empty() {
                return Err(MlsCommitArtifactPackagingRejected::WelcomeTargetDeviceIdEmpty);
            }
            if welcome_bytes.is_empty() {
                return Err(MlsCommitArtifactPackagingRejected::WelcomeBytesEmpty);
            }
            (
                    format!(
                        "mls-artifact:{scope_id}:{stream_id}:{epoch}:welcome:{welcome_target_device_id}"
                    ),
                    Some(welcome_target_device_id),
                    Some(welcome_bytes),
                    None,
                )
        }
        MlsCommitArtifactTrigger::RevocationRemoval {
            removal_manifest_bytes,
        }
        | MlsCommitArtifactTrigger::SpaceClosure {
            removal_manifest_bytes,
        } => {
            if removal_manifest_bytes.is_empty() {
                return Err(MlsCommitArtifactPackagingRejected::RemovalManifestBytesEmpty);
            }
            (
                format!("mls-artifact:{scope_id}:{stream_id}:{epoch}:commit"),
                None,
                None,
                Some(removal_manifest_bytes),
            )
        }
        MlsCommitArtifactTrigger::SelfUpdate => (
            format!("mls-artifact:{scope_id}:{stream_id}:{epoch}:commit"),
            None,
            None,
            None,
        ),
    };
    Ok(NewSyncMlsArtifactUpload {
        upload_id,
        space_id: space_id.clone(),
        scope_id: scope_id.clone(),
        stream_id: stream_id.to_string(),
        epoch,
        commit_bytes,
        welcome_target_device_id,
        welcome_bytes,
        removal_manifest_bytes: manifest_bytes,
    })
}

pub use facets_runtime_foundation::runtime_foundation::spaces_mls_commit_packaging_contracts::{
    MlsCommitArtifactPackagingRejected, MlsCommitArtifactTrigger, MlsCommitStreamIdentity,
};
