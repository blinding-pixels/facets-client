use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FacetsNodeKind {
    Folder,
    File,
    Trash,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FacetsTreeMetadata {
    kind: FacetsNodeKind,
    display_name: String,
    sibling_order_key: String,
}

impl FacetsTreeMetadata {
    pub fn new(
        kind: FacetsNodeKind,
        display_name: impl Into<String>,
        sibling_order_key: impl Into<String>,
    ) -> Result<Self, crate::FacetsTreeError> {
        let display_name = display_name.into();
        let sibling_order_key = sibling_order_key.into();
        crate::facets_validation::validate_metadata(&display_name, &sibling_order_key)?;
        Ok(Self {
            kind,
            display_name,
            sibling_order_key,
        })
    }

    pub fn kind(&self) -> &FacetsNodeKind {
        &self.kind
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub fn sibling_order_key(&self) -> &str {
        &self.sibling_order_key
    }
}
