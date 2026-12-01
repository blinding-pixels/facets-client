const MAX_BYTES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientMutationId(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientMutationIdError {
    Empty,
    TooLong,
    ForbiddenByte,
}

impl ClientMutationId {
    pub fn parse(value: &str) -> Result<Self, ClientMutationIdError> {
        check(value).map(|()| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ClientMutationId {
    type Error = ClientMutationIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        check(&value).map(|()| Self(value))
    }
}

fn check(value: &str) -> Result<(), ClientMutationIdError> {
    if value.is_empty() {
        Err(ClientMutationIdError::Empty)
    } else if value.len() > MAX_BYTES {
        Err(ClientMutationIdError::TooLong)
    } else if value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
    {
        Ok(())
    } else {
        Err(ClientMutationIdError::ForbiddenByte)
    }
}

#[cfg(test)]
mod tests {
    use super::{ClientMutationId, ClientMutationIdError};

    #[test]
    fn the_rule_accepts_and_refuses_exactly_these_ids() {
        let longest = "a".repeat(256);
        let too_long = "a".repeat(257);
        let table = [
            ("a", None),
            ("space-create:0f8fad5b-d9cb-469f-a165-70867728950e", None),
            ("A-b_c.d:9", None),
            ("-", None),
            ("_", None),
            (".", None),
            (":", None),
            (longest.as_str(), None),
            ("", Some(ClientMutationIdError::Empty)),
            (too_long.as_str(), Some(ClientMutationIdError::TooLong)),
            ("two words", Some(ClientMutationIdError::ForbiddenByte)),
            (" padded", Some(ClientMutationIdError::ForbiddenByte)),
            ("padded ", Some(ClientMutationIdError::ForbiddenByte)),
            ("caf\u{e9}", Some(ClientMutationIdError::ForbiddenByte)),
            ("tab\there", Some(ClientMutationIdError::ForbiddenByte)),
            ("nul\0here", Some(ClientMutationIdError::ForbiddenByte)),
            ("a/b", Some(ClientMutationIdError::ForbiddenByte)),
        ];
        for (text, refusal) in table {
            let expected = refusal.map_or(Ok(text.to_owned()), Err);
            assert_eq!(
                ClientMutationId::parse(text).map(|id| id.as_str().to_owned()),
                expected
            );
            assert_eq!(
                ClientMutationId::try_from(text.to_owned()).map(|id| id.as_str().to_owned()),
                expected
            );
        }
    }
}
