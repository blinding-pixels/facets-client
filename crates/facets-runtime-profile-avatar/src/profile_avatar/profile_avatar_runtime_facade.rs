use crate::profile_avatar::ProfileAvatarRuntimeHost;
use facets_store::{NewLocalProfileAvatarAsset, MAX_LOCAL_PROFILE_AVATAR_ORIGINAL_BYTES};
use image::{DynamicImage, GenericImageView};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex},
};
use uuid::Uuid;

use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::{RuntimeProfileAvatar, RuntimeStoreAccessError};

use super::image_processing::{
    decode_oriented_image, encode_jpeg, jpeg_data_url, normalize_avatar, preview_image, valid_crop,
};

const MAX_EDIT_SESSIONS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeProfileAvatarState {
    Initials,
    Custom,
    CustomSetElsewhere,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeProfileAvatarEditStatus {
    Selected,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeProfileAvatarStatus {
    pub state: RuntimeProfileAvatarState,
    pub preview_data_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeProfileAvatarEditReport {
    pub status: RuntimeProfileAvatarEditStatus,
    pub command: RuntimeCommandReport,
    pub session_id: Option<String>,
    pub preview_data_url: Option<String>,
    pub pixel_width: Option<u32>,
    pub pixel_height: Option<u32>,
    pub crop_x_bps: u16,
    pub crop_y_bps: u16,
    pub crop_size_bps: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeProfileAvatarCrop {
    pub x_bps: u16,
    pub y_bps: u16,
    pub size_bps: u16,
}

struct ProfileAvatarEditSession {
    account_id: String,
    original_media_type: String,
    original_bytes: Vec<u8>,
    oriented_image: DynamicImage,
}

impl std::fmt::Debug for ProfileAvatarEditSession {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProfileAvatarEditSession")
            .field("account_id", &"<redacted>")
            .field("original_media_type", &self.original_media_type)
            .field(
                "original_bytes",
                &format_args!("<redacted:{}>", self.original_bytes.len()),
            )
            .field("dimensions", &self.oriented_image.dimensions())
            .finish()
    }
}

#[derive(Default)]
pub struct ProfileAvatarRuntime {
    edit_sessions: Mutex<BTreeMap<String, Arc<ProfileAvatarEditSession>>>,
}

impl ProfileAvatarRuntime {
    pub fn clear_sessions(&self) {
        let mut sessions = self
            .edit_sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        sessions.clear();
    }
}

impl<H: ProfileAvatarRuntimeHost + ?Sized> RuntimeProfileAvatar<'_, H> {
    pub fn query_profile_avatar_status(&self) -> RuntimeProfileAvatarStatus {
        let account_id = match self.current_avatar_account_id() {
            Ok(Some(account_id)) => account_id,
            Ok(None) => return initials_avatar_status(),
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                    crate::RuntimeDiagnosticErrorClass::AVATAR_STATUS_ACCOUNT_READ,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    true,
                );
                return RuntimeProfileAvatarStatus::unavailable();
            }
        };
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            self.diagnostics.record_runtime_local_failure(
                "files-operation",
                crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                true,
            );
            return RuntimeProfileAvatarStatus::unavailable();
        };
        let shown = store
            .load_local_profile_avatar_asset(&account_id)
            .and_then(|asset| {
                let local = asset.map(|asset| asset.normalized_bytes);
                let held = <facets_runtime_foundation::ProfileContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)?;
                let shown = held.shown_picture(local.clone())?;
                Ok(shown.map(|picture| {
                    let original_here = local.as_ref() == Some(&picture);
                    (picture, original_here)
                }))
            });
        match shown {
            Ok(Some((picture, original_here))) => RuntimeProfileAvatarStatus {
                state: if original_here {
                    RuntimeProfileAvatarState::Custom
                } else {
                    RuntimeProfileAvatarState::CustomSetElsewhere
                },
                preview_data_url: Some(jpeg_data_url(&picture)),
            },
            Ok(None) => initials_avatar_status(),
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS, crate::RuntimeDiagnosticErrorClass::AVATAR_STATUS_ASSET_READ, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, true);
                RuntimeProfileAvatarStatus::unavailable()
            }
        }
    }

    pub fn begin_profile_avatar_edit_from_path(
        &self,
        path: &Path,
    ) -> RuntimeProfileAvatarEditReport {
        let account_id = match self.current_avatar_account_id() {
            Ok(Some(account_id)) => account_id,
            Ok(None) => {
                return RuntimeProfileAvatarEditReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
                );
            }
            Err(error) => {
                return RuntimeProfileAvatarEditReport::unavailable(self.authority.state(), {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                        &error,
                    );
                    error.diagnostic_class()
                });
            }
        };
        let Ok(metadata) = std::fs::metadata(path).inspect_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                crate::RuntimeDiagnosticErrorClass::AVATAR_PICK_FILE_METADATA,
                crate::IoFailureSite::AvatarPickFileMetadataIo.class(error.kind()),
                true,
            );
        }) else {
            return RuntimeProfileAvatarEditReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::AVATAR_FILE_UNAVAILABLE,
            );
        };
        if metadata.len() > MAX_LOCAL_PROFILE_AVATAR_ORIGINAL_BYTES as u64 {
            return RuntimeProfileAvatarEditReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::AVATAR_FILE_TOO_LARGE,
            );
        }
        if !metadata.is_file() || metadata.len() == 0 {
            return RuntimeProfileAvatarEditReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::AVATAR_FILE_INVALID,
            );
        }
        let Ok(original_bytes) = std::fs::read(path).inspect_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                crate::RuntimeDiagnosticErrorClass::AVATAR_PICK_FILE_READ,
                crate::IoFailureSite::AvatarPickFileReadIo.class(error.kind()),
                true,
            );
        }) else {
            return RuntimeProfileAvatarEditReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::AVATAR_FILE_UNAVAILABLE,
            );
        };
        let Ok((oriented_image, media_type)) =
            decode_oriented_image(&original_bytes, self.diagnostics)
        else {
            return RuntimeProfileAvatarEditReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::AVATAR_IMAGE_UNSUPPORTED,
            );
        };
        self.begin_profile_avatar_edit_session(
            account_id,
            media_type,
            original_bytes,
            oriented_image,
            None,
        )
    }

    pub fn begin_profile_avatar_recrop(&self) -> RuntimeProfileAvatarEditReport {
        let account_id = match self.current_avatar_account_id() {
            Ok(Some(account_id)) => account_id,
            Ok(None) => {
                return RuntimeProfileAvatarEditReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
                );
            }
            Err(error) => {
                return RuntimeProfileAvatarEditReport::unavailable(self.authority.state(), {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                        &error,
                    );
                    error.diagnostic_class()
                });
            }
        };
        let runtime_state_snapshot = self.authority.state();
        let asset = {
            let Ok(mut store) = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
            else {
                return RuntimeProfileAvatarEditReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                );
            };
            let shown = <facets_runtime_foundation::ProfileContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)
                .and_then(|held| held.shown_picture(None));
            match store.load_local_profile_avatar_asset(&account_id) {
                Ok(Some(asset))
                    if shown.as_ref().is_ok_and(|shown| {
                        shown
                            .as_ref()
                            .is_none_or(|shown| *shown == asset.normalized_bytes)
                    }) =>
                {
                    asset
                }
                Ok(Some(_)) => {
                    return RuntimeProfileAvatarEditReport::unavailable(
                        runtime_state_snapshot,
                        crate::RuntimeDiagnosticErrorClass::AVATAR_IMAGE_REQUIRED,
                    );
                }
                Ok(None) => {
                    return RuntimeProfileAvatarEditReport::unavailable(
                        runtime_state_snapshot,
                        crate::RuntimeDiagnosticErrorClass::AVATAR_IMAGE_REQUIRED,
                    );
                }
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS, crate::RuntimeDiagnosticErrorClass::AVATAR_RECROP_ASSET_READ, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, true);
                    return RuntimeProfileAvatarEditReport::unavailable(
                        runtime_state_snapshot,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
            }
        };
        let Ok((oriented_image, _)) =
            decode_oriented_image(&asset.original_bytes, self.diagnostics)
        else {
            return RuntimeProfileAvatarEditReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::AVATAR_IMAGE_UNSUPPORTED,
            );
        };
        self.begin_profile_avatar_edit_session(
            account_id,
            asset.original_media_type,
            asset.original_bytes,
            oriented_image,
            Some(RuntimeProfileAvatarCrop {
                x_bps: asset.crop_x_bps,
                y_bps: asset.crop_y_bps,
                size_bps: asset.crop_size_bps,
            }),
        )
    }

    pub fn cancel_profile_avatar_edit(&self, session_id: &str) -> RuntimeCommandReport {
        let removed = match self.profile_avatar.edit_sessions.lock() {
            Ok(mut sessions) => {
                sessions.remove(session_id);
                true
            }
            Err(std::sync::PoisonError { .. }) => false,
        };
        let state = self.authority.state();
        if !removed {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        }
        RuntimeCommandReport::applied(state)
    }

    pub fn commit_profile_avatar_edit(
        &self,
        session_id: &str,
        crop: RuntimeProfileAvatarCrop,
    ) -> RuntimeCommandReport {
        let account_id = match self.current_avatar_account_id() {
            Ok(Some(account_id)) => account_id,
            Ok(None) => {
                return RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
                );
            }
            Err(error) => {
                return RuntimeCommandReport::unavailable(self.authority.state(), {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                        &error,
                    );
                    error.diagnostic_class()
                });
            }
        };
        let lookup = match self.profile_avatar.edit_sessions.lock() {
            Ok(sessions) => sessions
                .get(session_id)
                .cloned()
                .ok_or(crate::RuntimeDiagnosticErrorClass::AVATAR_EDIT_EXPIRED),
            Err(std::sync::PoisonError { .. }) => {
                Err(crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE)
            }
        };
        let session = match lookup {
            Ok(session) => session,
            Err(reason) => {
                return RuntimeCommandReport::unavailable(self.authority.state(), reason);
            }
        };
        if session.account_id != account_id || !valid_crop(crop) {
            return RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::AVATAR_CROP_INVALID,
            );
        }
        let Ok(normalized_bytes) =
            normalize_avatar(&session.oriented_image, crop, self.diagnostics)
        else {
            return RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::AVATAR_NORMALIZATION_FAILED,
            );
        };
        let normalized_sha256_hex = facets_crypto::account_picture_sha256_hex(&normalized_bytes);
        let runtime_state_snapshot = self.authority.state();
        let mut store = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(store) => store,
            Err(()) => {
                return RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                );
            }
        };
        if stamp_profile_picture(&mut **store, Some(&normalized_bytes)).is_err()
            || store
            .save_local_profile_avatar_asset(NewLocalProfileAvatarAsset {
                account_id,
                asset_id: format!("avatar-{}", Uuid::new_v4().simple()),
                original_media_type: session.original_media_type.clone(),
                original_bytes: session.original_bytes.clone(),
                normalized_media_type: "image/jpeg".to_string(),
                normalized_bytes,
                normalized_sha256_hex,
                crop_x_bps: crop.x_bps,
                crop_y_bps: crop.y_bps,
                crop_size_bps: crop.size_bps,
            })
            .inspect_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS, crate::RuntimeDiagnosticErrorClass::AVATAR_COMMIT_ASSET_SAVE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) }, true); })
            .is_err()
        {
            return RuntimeCommandReport::unavailable(
                runtime_state_snapshot,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            );
        }
        drop(store);
        self.profile_avatar
            .edit_sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(session_id);
        RuntimeCommandReport::applied(self.authority.state())
    }

    pub fn remove_profile_avatar(&self) -> RuntimeCommandReport {
        let account_id = match self.current_avatar_account_id() {
            Ok(Some(account_id)) => account_id,
            Ok(None) => {
                return RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
                );
            }
            Err(error) => {
                return RuntimeCommandReport::unavailable(self.authority.state(), {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                        &error,
                    );
                    error.diagnostic_class()
                });
            }
        };
        let runtime_state_snapshot = self.authority.state();
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            );
        };
        if stamp_profile_picture(&mut **store, None).is_err()
            || store
            .delete_local_profile_avatar_asset(&account_id)
            .inspect_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS, crate::RuntimeDiagnosticErrorClass::AVATAR_REMOVE_ASSET_DELETE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) }, true); })
            .is_err()
        {
            return RuntimeCommandReport::unavailable(
                runtime_state_snapshot,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            );
        }
        drop(store);
        RuntimeCommandReport::applied(self.authority.state())
    }

    fn begin_profile_avatar_edit_session(
        &self,
        account_id: String,
        original_media_type: String,
        original_bytes: Vec<u8>,
        oriented_image: DynamicImage,
        existing_crop: Option<RuntimeProfileAvatarCrop>,
    ) -> RuntimeProfileAvatarEditReport {
        let (pixel_width, pixel_height) = oriented_image.dimensions();
        let preview = preview_image(&oriented_image);
        let Ok(preview_bytes) = encode_jpeg(&preview, 82, self.diagnostics) else {
            return RuntimeProfileAvatarEditReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::AVATAR_NORMALIZATION_FAILED,
            );
        };
        let axis_fill = ((u64::from(pixel_width.min(pixel_height)) * 10_000)
            / u64::from(pixel_width.max(pixel_height))) as u16;
        let crop = existing_crop.unwrap_or(RuntimeProfileAvatarCrop {
            x_bps: if pixel_width > pixel_height {
                (10_000 - axis_fill) / 2
            } else {
                0
            },
            y_bps: if pixel_height > pixel_width {
                (10_000 - axis_fill) / 2
            } else {
                0
            },
            size_bps: 10_000,
        });
        let session_id = format!("avatar-edit-{}", Uuid::new_v4().simple());
        let inserted = match self.profile_avatar.edit_sessions.lock() {
            Ok(mut sessions) => {
                if sessions.len() >= MAX_EDIT_SESSIONS {
                    sessions.clear();
                }
                sessions.insert(
                    session_id.clone(),
                    Arc::new(ProfileAvatarEditSession {
                        account_id,
                        original_media_type,
                        original_bytes,
                        oriented_image,
                    }),
                );
                true
            }
            Err(std::sync::PoisonError { .. }) => false,
        };
        if !inserted {
            return RuntimeProfileAvatarEditReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        }
        RuntimeProfileAvatarEditReport {
            status: RuntimeProfileAvatarEditStatus::Selected,
            command: RuntimeCommandReport::applied(self.authority.state()),
            session_id: Some(session_id),
            preview_data_url: Some(jpeg_data_url(&preview_bytes)),
            pixel_width: Some(pixel_width),
            pixel_height: Some(pixel_height),
            crop_x_bps: crop.x_bps,
            crop_y_bps: crop.y_bps,
            crop_size_bps: crop.size_bps,
        }
    }

    pub(super) fn current_avatar_account_id(
        &self,
    ) -> Result<Option<String>, RuntimeStoreAccessError> {
        if matches!(
            self.authority.state(),
            LocalRuntimeState::Locked | LocalRuntimeState::Error
        ) {
            return Ok(None);
        }
        match self.authority.required_account_binding() {
            Ok(binding) => Ok(Some(binding.account_id)),
            Err(crate::RuntimeSyncStartError::AccountBindingRequired) => self
                .host
                .query_account_bootstrap_record()
                .map(|record| record.map(|record| record.facets_account_id)),
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "files-operation",
                    crate::RuntimeDiagnosticStage::PROFILE_AVATAR_ACCOUNT,
                    error.diagnostic_class(),
                    true,
                );
                Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: error.into(),
                })
            }
        }
    }
}

fn stamp_profile_picture<S: facets_store::AccountRecordContentsStore + ?Sized>(
    store: &mut S,
    picture: Option<&[u8]>,
) -> Result<(), facets_store::StoreError> {
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(
        facets_store::StoreError::NumericRange {
            field: facets_store::StoreNumericField::ProfileEditCheckClock,
            prior_cause: None,
        },
    )?;
    facets_runtime_foundation::ProfileContents::edit_held(store, |held| {
        held.picture = Some(facets_runtime_foundation::Stamped::edit_after(
            held.picture.as_ref(),
            now,
            picture.map(|jpeg| {
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, jpeg)
            }),
        ));
    })
}

fn initials_avatar_status() -> RuntimeProfileAvatarStatus {
    RuntimeProfileAvatarStatus {
        state: RuntimeProfileAvatarState::Initials,
        preview_data_url: None,
    }
}

impl RuntimeProfileAvatarStatus {
    fn unavailable() -> Self {
        Self {
            state: RuntimeProfileAvatarState::Unavailable,
            preview_data_url: None,
        }
    }
}

impl RuntimeProfileAvatarEditReport {
    fn unavailable(state: LocalRuntimeState, reason: crate::RuntimeDiagnosticErrorClass) -> Self {
        Self {
            status: RuntimeProfileAvatarEditStatus::Unavailable,
            command: RuntimeCommandReport::unavailable(state, reason),
            session_id: None,
            preview_data_url: None,
            pixel_width: None,
            pixel_height: None,
            crop_x_bps: 0,
            crop_y_bps: 0,
            crop_size_bps: 0,
        }
    }
}
