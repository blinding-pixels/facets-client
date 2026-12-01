const MAX_BYTES: usize = 200;

#[derive(Clone, PartialEq, Eq)]
pub struct MemberDisplayName(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberDisplayNameError {
    Empty,
    SurroundingWhitespace,
    TooLong,
    ForbiddenCharacter,
}

impl MemberDisplayName {
    pub fn parse(value: &str) -> Result<Self, MemberDisplayNameError> {
        check(value).map(|()| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for MemberDisplayName {
    type Error = MemberDisplayNameError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        check(&value).map(|()| Self(value))
    }
}

impl From<MemberDisplayName> for String {
    fn from(name: MemberDisplayName) -> Self {
        name.0
    }
}

impl std::fmt::Debug for MemberDisplayName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("MemberDisplayName(..)")
    }
}

pub fn is_hidden_direction_mark(character: char) -> bool {
    matches!(
        character,
        '\u{061C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
    )
}

fn check(value: &str) -> Result<(), MemberDisplayNameError> {
    if value.is_empty() {
        Err(MemberDisplayNameError::Empty)
    } else if value.trim() != value {
        Err(MemberDisplayNameError::SurroundingWhitespace)
    } else if value.len() > MAX_BYTES {
        Err(MemberDisplayNameError::TooLong)
    } else if value
        .chars()
        .any(|character| character.is_control() || is_hidden_direction_mark(character))
    {
        Err(MemberDisplayNameError::ForbiddenCharacter)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{MemberDisplayName, MemberDisplayNameError};

    #[test]
    fn the_rule_accepts_and_refuses_exactly_these_names() {
        let longest = "a".repeat(200);
        let longest_wide = "\u{540d}".repeat(66);
        let too_long = "a".repeat(201);
        let too_long_wide = "\u{540d}".repeat(67);
        let mut table = vec![
            ("a".to_owned(), None),
            ("Anne-Marie O'Brien Jr.".to_owned(), None),
            ("Zo\u{eb}  B".to_owned(), None),
            ("\u{915}\u{94d}\u{200d}\u{937}".to_owned(), None),
            ("a\u{200b}b".to_owned(), None),
            ("a\u{200d}b".to_owned(), None),
            ("a\u{2065}b".to_owned(), None),
            ("a\u{206a}b".to_owned(), None),
            (longest, None),
            (longest_wide, None),
            (String::new(), Some(MemberDisplayNameError::Empty)),
            (
                " ".to_owned(),
                Some(MemberDisplayNameError::SurroundingWhitespace),
            ),
            (
                " a".to_owned(),
                Some(MemberDisplayNameError::SurroundingWhitespace),
            ),
            (
                "a ".to_owned(),
                Some(MemberDisplayNameError::SurroundingWhitespace),
            ),
            (
                "a\n".to_owned(),
                Some(MemberDisplayNameError::SurroundingWhitespace),
            ),
            (
                "a\u{3000}".to_owned(),
                Some(MemberDisplayNameError::SurroundingWhitespace),
            ),
            (too_long, Some(MemberDisplayNameError::TooLong)),
            (too_long_wide, Some(MemberDisplayNameError::TooLong)),
            (
                "a\tb".to_owned(),
                Some(MemberDisplayNameError::ForbiddenCharacter),
            ),
            (
                "a\0b".to_owned(),
                Some(MemberDisplayNameError::ForbiddenCharacter),
            ),
            (
                "a\u{7f}b".to_owned(),
                Some(MemberDisplayNameError::ForbiddenCharacter),
            ),
            (
                "a\u{85}b".to_owned(),
                Some(MemberDisplayNameError::ForbiddenCharacter),
            ),
        ];
        for mark in [
            '\u{061C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
            '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ] {
            for text in [format!("{mark}a"), format!("a{mark}b"), format!("a{mark}")] {
                table.push((text, Some(MemberDisplayNameError::ForbiddenCharacter)));
            }
        }
        for (text, refusal) in table {
            let expected = refusal.map_or(Ok(text.clone()), Err);
            assert_eq!(MemberDisplayName::parse(&text).map(String::from), expected);
            assert_eq!(
                MemberDisplayName::try_from(text).map(String::from),
                expected
            );
        }
    }
}
