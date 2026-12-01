use crate::StoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptSettlement {
    PendingMultipart,
    Applied,
    ExactDuplicate,
    Tombstoned,
    Refused,
    Held,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiptDependency {
    Binding,
    File {
        embedded_file_ids: std::collections::BTreeSet<String>,
    },
    Project,
}

impl ReceiptSettlement {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::PendingMultipart => "pending-multipart",
            Self::Applied => "applied",
            Self::ExactDuplicate => "exact-duplicate",
            Self::Tombstoned => "tombstoned",
            Self::Refused => "refused",
            Self::Held => "held",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "pending-multipart" => Ok(Self::PendingMultipart),
            "applied" => Ok(Self::Applied),
            "exact-duplicate" => Ok(Self::ExactDuplicate),
            "tombstoned" => Ok(Self::Tombstoned),
            "refused" => Ok(Self::Refused),
            "held" => Ok(Self::Held),
            _ => Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            }),
        }
    }
}
