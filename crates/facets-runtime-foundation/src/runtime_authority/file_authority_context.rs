use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::FilesAuthorityError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAuthorityPurpose {
    Act,
    Read,
}

#[derive(PartialEq, Eq)]
pub struct FileAuthorityContext {
    binding: RuntimeAccountBinding,
    device_binding_id: String,
    grant: SpaceSyncGrant,
    can_publish: bool,
    can_permanently_delete_files: bool,
    can_manage_roster: bool,
    closed_space_read_only: bool,
}

impl FileAuthorityContext {
    pub fn mint_by_authority_checks(
        binding: RuntimeAccountBinding,
        device_binding_id: String,
        grant: SpaceSyncGrant,
        can_publish: bool,
        can_permanently_delete_files: bool,
        can_manage_roster: bool,
    ) -> Self {
        Self {
            binding,
            device_binding_id,
            grant,
            can_publish,
            can_permanently_delete_files,
            can_manage_roster,
            closed_space_read_only: false,
        }
    }

    pub fn mint_closed_space_read_only_by_authority_checks(
        binding: RuntimeAccountBinding,
        device_binding_id: String,
        grant: SpaceSyncGrant,
    ) -> Self {
        Self {
            binding,
            device_binding_id,
            grant,
            can_publish: false,
            can_permanently_delete_files: false,
            can_manage_roster: false,
            closed_space_read_only: true,
        }
    }

    pub fn is_closed_space_read_only(&self) -> bool {
        self.closed_space_read_only
    }

    pub fn purpose(&self) -> FileAuthorityPurpose {
        if self.closed_space_read_only {
            FileAuthorityPurpose::Read
        } else {
            FileAuthorityPurpose::Act
        }
    }

    pub fn require_relay_access(&self) -> Result<(), FilesAuthorityError> {
        if self.closed_space_read_only {
            Err(FilesAuthorityError::SpaceClosed)
        } else {
            Ok(())
        }
    }

    pub fn binding(&self) -> &RuntimeAccountBinding {
        &self.binding
    }

    pub fn device_binding_id(&self) -> &str {
        &self.device_binding_id
    }

    pub fn grant(&self) -> &SpaceSyncGrant {
        &self.grant
    }

    pub fn file_action_caller(&self, uploader_account_id: &str) -> crate::FileActionCaller {
        crate::FileActionCaller {
            can_publish: self.can_publish,
            can_permanently_delete_files: self.can_permanently_delete_files,
            is_uploader: self.binding.account_id == uploader_account_id,
        }
    }

    pub fn require_publish(&self) -> Result<(), FilesAuthorityError> {
        if self.can_publish {
            Ok(())
        } else {
            Err(FilesAuthorityError::PublishDenied)
        }
    }

    pub fn can_permanently_delete_files(&self) -> bool {
        self.can_permanently_delete_files
    }

    pub fn can_revoke_any_share_link(&self) -> bool {
        self.can_manage_roster
    }
}

impl std::fmt::Debug for FileAuthorityContext {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FileAuthorityContext")
            .field("binding", &"<redacted>")
            .field("device_binding_id", &"<redacted>")
            .field("grant_space_id", &self.grant.space_id)
            .field("grant_scope_id", &self.grant.scope_id)
            .field("grant_stream_id", &self.grant.stream_id)
            .field("accepted_epoch", &self.grant.accepted_epoch)
            .field("can_publish", &self.can_publish)
            .field("closed_space_read_only", &self.closed_space_read_only)
            .field(
                "can_permanently_delete_files",
                &self.can_permanently_delete_files,
            )
            .finish()
    }
}
