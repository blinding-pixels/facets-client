#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceBindingProvenance {
    AuthoredHere,
    Received,
}

impl SurfaceBindingProvenance {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::AuthoredHere => "authored-here",
            Self::Received => "received",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewSurfaceBinding {
    pub scope_id: facets_sync::ScopeId,
    pub binding_key: String,
    pub stream_id: String,
    pub display_id: String,
}

impl std::fmt::Debug for NewSurfaceBinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewSurfaceBinding")
            .field("scope_id", &self.scope_id)
            .field("binding_key", &self.binding_key)
            .field("stream_id", &self.stream_id)
            .field("display_id", &self.display_id)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredSurfaceBinding {
    pub scope_id: facets_sync::ScopeId,
    pub binding_key: String,
    pub stream_id: String,
    pub display_id: String,
    pub updated_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredSurfaceBinding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredSurfaceBinding")
            .field("scope_id", &self.scope_id)
            .field("binding_key", &self.binding_key)
            .field("stream_id", &self.stream_id)
            .field("display_id", &self.display_id)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredDeletedSurfaceStream {
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub binding_key: String,
    pub display_id: String,
    pub deleted_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredDeletedSurfaceStream {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredDeletedSurfaceStream")
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("binding_key", &self.binding_key)
            .field("display_id", &self.display_id)
            .field("deleted_at_unix_ms", &self.deleted_at_unix_ms)
            .finish()
    }
}
