pub const MAX_ACCOUNT_SUBJECT_BYTES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSubjectValidationError {
    Empty,
    TooLong,
    InvalidCharacter,
}

pub fn validate_account_subject(
    account_subject: &str,
) -> Result<(), AccountSubjectValidationError> {
    if account_subject.is_empty() {
        return Err(AccountSubjectValidationError::Empty);
    }
    if account_subject.len() > MAX_ACCOUNT_SUBJECT_BYTES {
        return Err(AccountSubjectValidationError::TooLong);
    }
    if !account_subject
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(AccountSubjectValidationError::InvalidCharacter);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_subject_accepts_current_opaque_id_shapes() {
        for subject in [
            "account-a",
            "account-client-1172fd1f56919180bc03a5ccd37d14b57",
            "membership-test-owner-account",
        ] {
            assert_eq!(validate_account_subject(subject), Ok(()));
        }
    }

    #[test]
    fn account_subject_rejects_empty_oversized_and_presentation_text() {
        assert_eq!(
            validate_account_subject(""),
            Err(AccountSubjectValidationError::Empty)
        );
        assert_eq!(
            validate_account_subject(&"a".repeat(MAX_ACCOUNT_SUBJECT_BYTES + 1)),
            Err(AccountSubjectValidationError::TooLong)
        );
        for subject in [
            "person@example.com",
            " account-a",
            "account-a ",
            "account\na",
            "account\u{202e}a",
        ] {
            assert_eq!(
                validate_account_subject(subject),
                Err(AccountSubjectValidationError::InvalidCharacter),
                "{subject:?} must not be accepted as an opaque account subject"
            );
        }
    }
}
