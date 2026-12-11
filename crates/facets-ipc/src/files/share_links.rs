use super::{Deserialize, FacetsRuntime, Serialize};
use facets_runtime::{
    CreateFileShareLinkRequest, FileShareAccess, FileShareLinkRefusal, FileShareLinkSummary,
    FilesAuthorityError, FilesRuntimeError,
};
use facets_sync::{RelayErrorCode, SpaceId};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FileShareAccessDto {
    View,
    Download,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FileShareLinkUnavailableReasonDto {
    Offline,
    Locked,
    SubscriptionRequired,
    StillUploading,
    PreviewStillUploading,
    ViewNotOffered,
    FileInTrash,
    Removed,
    NotAllowed,
    NotOnThisDevice,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateFileShareLinkRequestDto {
    pub space_id: SpaceId,
    pub file_id: String,
    pub access: FileShareAccessDto,
    pub expires_in_days: u32,
    pub password: Option<String>,
}

impl std::fmt::Debug for CreateFileShareLinkRequestDto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CreateFileShareLinkRequestDto")
            .field("access", &self.access)
            .field("expires_in_days", &self.expires_in_days)
            .finish_non_exhaustive()
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileShareLinkUrlResponseDto {
    pub share_id: Option<String>,
    pub url: Option<String>,
    pub expires_at_epoch_seconds: Option<i64>,
    pub unavailable_reason: Option<FileShareLinkUnavailableReasonDto>,
}

impl std::fmt::Debug for FileShareLinkUrlResponseDto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FileShareLinkUrlResponseDto")
            .field("unavailable_reason", &self.unavailable_reason)
            .finish_non_exhaustive()
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileShareLinksRequestDto {
    pub space_id: SpaceId,
    pub file_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileShareLinkDto {
    pub share_id: String,
    pub access: FileShareAccessDto,
    pub has_password: bool,
    pub expires_at_epoch_seconds: i64,
    pub made_by_you: bool,
    pub can_copy: bool,
    pub can_revoke: bool,
    pub revoking: bool,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileShareLinksResponseDto {
    pub links: Option<Vec<FileShareLinkDto>>,
    pub unavailable_reason: Option<FileShareLinkUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileShareLinkRequestDto {
    pub space_id: SpaceId,
    pub share_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FileShareLinkRevokeResponseDto {
    pub unavailable_reason: Option<FileShareLinkUnavailableReasonDto>,
}

fn unavailable_reason(error: &FilesRuntimeError) -> FileShareLinkUnavailableReasonDto {
    use FileShareLinkUnavailableReasonDto as Reason;
    match error {
        FilesRuntimeError::ShareLink(FileShareLinkRefusal::PreviewStillUploading) => {
            Reason::PreviewStillUploading
        }
        FilesRuntimeError::ShareLink(FileShareLinkRefusal::ViewNotOffered) => {
            Reason::ViewNotOffered
        }
        FilesRuntimeError::ShareLink(FileShareLinkRefusal::FileInTrash) => Reason::FileInTrash,
        FilesRuntimeError::ShareLink(FileShareLinkRefusal::NotMadeOnThisDevice) => {
            Reason::NotOnThisDevice
        }
        FilesRuntimeError::ShareLink(
            FileShareLinkRefusal::ExpiryOutOfRange
            | FileShareLinkRefusal::PasswordUnusable
            | FileShareLinkRefusal::KeysUnavailable,
        ) => Reason::Unavailable,
        FilesRuntimeError::RelayDenied(RelayErrorCode::EntitlementDenied) => {
            Reason::SubscriptionRequired
        }
        FilesRuntimeError::RelayDenied(RelayErrorCode::MemberRemoved)
        | FilesRuntimeError::Authority(FilesAuthorityError::MemberRevoked) => Reason::Removed,
        FilesRuntimeError::Authority(FilesAuthorityError::RuntimeUnavailable(
            facets_runtime::SyncGateRefusal::FileUploadUnfinished,
        )) => Reason::StillUploading,
        FilesRuntimeError::Authority(
            FilesAuthorityError::LocalUnlockRequired | FilesAuthorityError::LocalStoreRequired(_),
        )
        | FilesRuntimeError::LocalStoreNotOpen { .. } => Reason::Locked,
        FilesRuntimeError::Authority(
            FilesAuthorityError::InvalidFileAuthority | FilesAuthorityError::PublishDenied,
        )
        | FilesRuntimeError::RelayDenied(RelayErrorCode::ScopeDenied) => Reason::NotAllowed,
        FilesRuntimeError::RemoteObjectStoreUnavailable(_)
        | FilesRuntimeError::ObjectBroker { .. }
        | FilesRuntimeError::Io { .. }
        | FilesRuntimeError::MissingRelayConfig => Reason::Offline,
        FilesRuntimeError::Authority(_)
        | FilesRuntimeError::RelayDenied(_)
        | FilesRuntimeError::ProviderCleanup { .. }
        | FilesRuntimeError::Store(_)
        | FilesRuntimeError::FileTooLarge { .. }
        | FilesRuntimeError::MaterializationInProgress
        | FilesRuntimeError::MissingFileMetadata(_)
        | FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(_)
        | FilesRuntimeError::QuotaDenied
        | FilesRuntimeError::StaleQuotaReservation
        | FilesRuntimeError::RemoteMaterializationUnavailable { .. }
        | FilesRuntimeError::ObjectEdge { .. }
        | FilesRuntimeError::PathEscape => Reason::Unavailable,
    }
}

pub fn create_file_share_link(
    runtime: &FacetsRuntime,
    request: CreateFileShareLinkRequestDto,
) -> FileShareLinkUrlResponseDto {
    let created = runtime
        .files()
        .create_file_share_link(CreateFileShareLinkRequest {
            space_id: request.space_id,
            file_id: request.file_id,
            access: match request.access {
                FileShareAccessDto::View => FileShareAccess::View,
                FileShareAccessDto::Download => FileShareAccess::Download,
            },
            expires_in_days: request.expires_in_days,
            password: request.password.map(facets_crypto::Zeroizing::new),
        });
    match created {
        Ok(created) => FileShareLinkUrlResponseDto {
            share_id: Some(created.share_id),
            url: Some(created.url.to_string()),
            expires_at_epoch_seconds: Some(created.expires_at_epoch_seconds),
            unavailable_reason: None,
        },
        Err(error) => url_refused(&error),
    }
}

fn url_refused(error: &FilesRuntimeError) -> FileShareLinkUrlResponseDto {
    FileShareLinkUrlResponseDto {
        share_id: None,
        url: None,
        expires_at_epoch_seconds: None,
        unavailable_reason: Some(unavailable_reason(error)),
    }
}

pub fn file_share_links(
    runtime: &FacetsRuntime,
    request: FileShareLinksRequestDto,
) -> FileShareLinksResponseDto {
    match runtime
        .files()
        .list_file_share_links(&request.space_id, &request.file_id)
    {
        Ok(links) => FileShareLinksResponseDto {
            links: Some(links.into_iter().map(share_link_dto).collect()),
            unavailable_reason: None,
        },
        Err(error) => FileShareLinksResponseDto {
            links: None,
            unavailable_reason: Some(unavailable_reason(&error)),
        },
    }
}

fn share_link_dto(link: FileShareLinkSummary) -> FileShareLinkDto {
    FileShareLinkDto {
        share_id: link.share_id,
        access: match link.access {
            FileShareAccess::View => FileShareAccessDto::View,
            FileShareAccess::Download => FileShareAccessDto::Download,
        },
        has_password: link.has_password,
        expires_at_epoch_seconds: link.expires_at_epoch_seconds,
        made_by_you: link.made_by_caller,
        can_copy: link.can_copy,
        can_revoke: link.can_revoke,
        revoking: link.revoking,
    }
}

pub fn copy_file_share_link(
    runtime: &FacetsRuntime,
    request: FileShareLinkRequestDto,
) -> FileShareLinkUrlResponseDto {
    match runtime.files().copy_file_share_link(&request.share_id) {
        Ok(url) => FileShareLinkUrlResponseDto {
            share_id: Some(request.share_id),
            url: Some(url.to_string()),
            expires_at_epoch_seconds: None,
            unavailable_reason: None,
        },
        Err(error) => url_refused(&error),
    }
}

pub fn revoke_file_share_link(
    runtime: &FacetsRuntime,
    request: FileShareLinkRequestDto,
) -> FileShareLinkRevokeResponseDto {
    FileShareLinkRevokeResponseDto {
        unavailable_reason: runtime
            .files()
            .revoke_file_share_link(&request.space_id, &request.share_id)
            .err()
            .as_ref()
            .map(unavailable_reason),
    }
}
