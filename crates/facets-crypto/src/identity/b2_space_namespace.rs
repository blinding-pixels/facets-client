use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};

use super::public_key_commitments::{
    account_public_key_commitment, space_member_public_key_commitment,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum B2SpaceNamespaceError {
    InvalidNamespace,
    ObjectIdInvalid,
    ObjectIdPrefixMissing,
    SpacePathInvalid,
    CommitmentPrefixMissing,
    CommitmentShapeInvalid,
    CommitmentBase64InvalidByte,
    CommitmentBase64InvalidLength,
    CommitmentBase64InvalidLastSymbol,
    CommitmentBase64InvalidPadding,
}

impl B2SpaceNamespaceError {
    pub fn public_error(self) -> Self {
        match self {
            Self::InvalidNamespace
            | Self::ObjectIdInvalid
            | Self::ObjectIdPrefixMissing
            | Self::SpacePathInvalid
            | Self::CommitmentPrefixMissing
            | Self::CommitmentShapeInvalid
            | Self::CommitmentBase64InvalidByte
            | Self::CommitmentBase64InvalidLength
            | Self::CommitmentBase64InvalidLastSymbol
            | Self::CommitmentBase64InvalidPadding => Self::InvalidNamespace,
        }
    }
}

impl From<base64::DecodeError> for B2SpaceNamespaceError {
    fn from(error: base64::DecodeError) -> Self {
        match error {
            base64::DecodeError::InvalidByte(..) => Self::CommitmentBase64InvalidByte,
            base64::DecodeError::InvalidLength(..) => Self::CommitmentBase64InvalidLength,
            base64::DecodeError::InvalidLastSymbol(..) => Self::CommitmentBase64InvalidLastSymbol,
            base64::DecodeError::InvalidPadding => Self::CommitmentBase64InvalidPadding,
        }
    }
}

pub fn b2_space_namespace(founder_member_public_key: &str) -> String {
    format_space_namespace(&space_member_public_key_commitment(
        founder_member_public_key,
    ))
}

pub fn b2_space_namespace_from_commitment(
    founder_commitment: &str,
) -> Result<String, B2SpaceNamespaceError> {
    let path = format_space_namespace(founder_commitment);
    validate_b2_space_namespace(&path)?;
    Ok(path)
}

pub fn validate_b2_revision_object_id(object_id: &str) -> Result<(), B2SpaceNamespaceError> {
    object_id
        .strip_prefix("fobj_")
        .filter(|opaque| {
            opaque.len() == 32
                && opaque
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        })
        .map(|_| ())
        .ok_or(B2SpaceNamespaceError::ObjectIdInvalid)
}

pub fn b2_revision_object_key(
    namespace: &str,
    object_id: &str,
) -> Result<String, B2SpaceNamespaceError> {
    validate_b2_space_namespace(namespace)?;
    validate_b2_revision_object_id(object_id)?;
    let opaque = object_id
        .strip_prefix("fobj_")
        .ok_or(B2SpaceNamespaceError::ObjectIdPrefixMissing)?;
    Ok(format!("{namespace}revision-objects/{opaque}.bin"))
}

pub fn b2_backup_namespace(owner_account_public_key: &str) -> String {
    format!(
        "accounts/{}/backups/",
        account_public_key_commitment(owner_account_public_key)
    )
}

pub fn b2_backup_namespace_from_commitment(
    owner_commitment: &str,
) -> Result<String, B2SpaceNamespaceError> {
    let path = format!("accounts/{owner_commitment}/backups/");
    validate_b2_cleanup_namespace(&path)?;
    Ok(path)
}

pub fn validate_b2_cleanup_namespace(path: &str) -> Result<(), B2SpaceNamespaceError> {
    match path.split('/').collect::<Vec<_>>().as_slice() {
        ["accounts", commitment, "backups", ""] if *commitment != "spaces" => {
            validate_commitment(commitment)
        }
        _ => validate_b2_space_namespace(path),
    }
}

fn format_space_namespace(founder_commitment: &str) -> String {
    format!("accounts/spaces/{founder_commitment}/")
}

pub fn validate_b2_space_namespace(path: &str) -> Result<(), B2SpaceNamespaceError> {
    let components: Vec<_> = path.split('/').collect();
    let ["accounts", "spaces", commitment, ""] = components.as_slice() else {
        return Err(B2SpaceNamespaceError::SpacePathInvalid);
    };
    validate_commitment(commitment)
}

fn validate_commitment(commitment: &str) -> Result<(), B2SpaceNamespaceError> {
    let digest = commitment
        .strip_prefix("sha256:")
        .ok_or(B2SpaceNamespaceError::CommitmentPrefixMissing)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(digest)
        .map_err(B2SpaceNamespaceError::from)?;
    if bytes.len() != 32 || URL_SAFE_NO_PAD.encode(&bytes) != digest {
        return Err(B2SpaceNamespaceError::CommitmentShapeInvalid);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_namespaces_commit_to_the_founder_member_key_and_carry_no_account_or_space_id() {
        let path = b2_space_namespace("public-key");
        assert_eq!(
            path,
            "accounts/spaces/sha256:Sgzk97ZomwGxLfCsMmhhjXT9s5Uvi86zJ_mOlJD4p0A/"
        );
        assert!(validate_b2_space_namespace(&path).is_ok());
        assert!(validate_b2_cleanup_namespace(&path).is_ok());
        assert_ne!(
            path.trim_start_matches("accounts/spaces/"),
            format!("{}/", account_public_key_commitment("public-key")),
            "a member-key namespace must not equal the account-key commitment of the same bytes",
        );
        let backups = b2_backup_namespace("public-key");
        assert_eq!(
            backups,
            "accounts/sha256:PcOT4oJVjY7nv3b6f5xvU2BltkJxgPcR54Y9j5pstkw/backups/"
        );
        assert!(validate_b2_cleanup_namespace(&backups).is_ok());
        assert!(validate_b2_space_namespace(&backups).is_err());
        for bad in [
            path.trim_end_matches('/').to_owned(),
            path.replace("sha256:", "sha256:%"),
            path.replace("sha256:", ""),
            format!("{path}space-a/"),
            "accounts/sha256:PcOT4oJVjY7nv3b6f5xvU2BltkJxgPcR54Y9j5pstkw/spaces/space-a/"
                .to_owned(),
            "accounts/spaces/sha256:PcOT4oJVjY7nv3b6f5xvU2BltkJxgPcR54Y9j5pstk/".to_owned(),
            "spaces/sha256:Sgzk97ZomwGxLfCsMmhhjXT9s5Uvi86zJ_mOlJD4p0A/".to_owned(),
            "accounts/spaces/backups/".to_owned(),
        ] {
            assert!(validate_b2_space_namespace(&bad).is_err(), "{bad}");
            assert!(validate_b2_cleanup_namespace(&bad).is_err(), "{bad}");
        }
        assert_eq!(
            b2_revision_object_key(&path, "fobj_0123456789abcdef0123456789abcdef").unwrap(),
            format!("{path}revision-objects/0123456789abcdef0123456789abcdef.bin")
        );
        assert!(b2_revision_object_key(&backups, "fobj_0123456789abcdef0123456789abcdef").is_err());
        for object_id in [
            "0123456789abcdef0123456789abcdef",
            "fobj_0123456789abcdef0123456789abcde",
            "fobj_0123456789ABCDEF0123456789ABCDEF",
            "fobj_0123456789abcdef0123456789abcdeg",
        ] {
            assert!(
                validate_b2_revision_object_id(object_id).is_err(),
                "{object_id}"
            );
        }
    }
}
