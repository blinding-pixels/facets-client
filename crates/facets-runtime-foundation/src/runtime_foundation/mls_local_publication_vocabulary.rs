use facets_store::{NewOpaqueUpdate, NewSyncOutboxItem};
pub struct PreparedLocalOpaquePublish {
    pub update: NewOpaqueUpdate,
    pub outbox_item: NewSyncOutboxItem,
}

impl PreparedLocalOpaquePublish {
    pub fn into_parts(self) -> (NewOpaqueUpdate, NewSyncOutboxItem) {
        (self.update, self.outbox_item)
    }
}
