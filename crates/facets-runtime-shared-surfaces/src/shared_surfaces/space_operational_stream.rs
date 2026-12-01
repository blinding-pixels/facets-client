use crate::shared_surfaces::SharedSurfacesRuntimeHost;
use crate::{RuntimeSharedSurfaces, RuntimeStoreAccessError};
use facets_store::space_operational_stream_id;

impl<H: SharedSurfacesRuntimeHost + ?Sized> RuntimeSharedSurfaces<'_, H> {
    pub fn enroll_space_derived_streams_if_absent(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let stream_id = space_operational_stream_id(space_id);
        if self
            .host
            .persisted_active_space_grant_for_stream(space_id, &stream_id)?
            .is_some()
        {
            return Ok(false);
        }
        self.host
            .enroll_derived_sync_stream_from_verified_authority(space_id, &stream_id)?;
        Ok(true)
    }
}
