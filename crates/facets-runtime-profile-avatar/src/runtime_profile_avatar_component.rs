#[path = "profile_avatar/profile_avatar_image_processing.rs"]
mod image_processing;
#[path = "profile_avatar/profile_avatar_runtime_facade.rs"]
mod runtime_facade;

pub use image_processing::jpeg_data_url;

pub use runtime_facade::ProfileAvatarRuntime;
pub use runtime_facade::{
    RuntimeProfileAvatarCrop, RuntimeProfileAvatarEditReport, RuntimeProfileAvatarEditStatus,
    RuntimeProfileAvatarState, RuntimeProfileAvatarStatus,
};

pub struct RuntimeProfileAvatar<'a, H: ProfileAvatarRuntimeHost + ?Sized> {
    profile_avatar: &'a ProfileAvatarRuntime,
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    host: &'a H,
}

impl<'a, H: ProfileAvatarRuntimeHost + ?Sized> RuntimeProfileAvatar<'a, H> {
    pub fn new(
        profile_avatar: &'a ProfileAvatarRuntime,
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        host: &'a H,
    ) -> Self {
        Self {
            profile_avatar,
            authority,
            store,
            diagnostics,
            host,
        }
    }
}

pub trait ProfileAvatarRuntimeHost:
    crate::runtime_capabilities::RuntimeAccountBootstrapRead
{
}
