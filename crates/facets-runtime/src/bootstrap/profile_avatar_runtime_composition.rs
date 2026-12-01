use crate::profile_avatar::{ProfileAvatarRuntimeHost, RuntimeProfileAvatar};
use crate::FacetsRuntime;

impl FacetsRuntime {
    pub fn profile_avatar(&self) -> RuntimeProfileAvatar<'_, Self> {
        RuntimeProfileAvatar::new(
            &self.profile_avatar,
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            self,
        )
    }
}

impl ProfileAvatarRuntimeHost for FacetsRuntime {}
