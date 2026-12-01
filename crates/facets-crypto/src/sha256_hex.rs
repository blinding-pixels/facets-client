const HEX_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sha256Hex(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sha256HexError {
    WrongLength,
    NotHex,
    Uppercase,
}

impl Sha256Hex {
    pub fn parse(value: &str) -> Result<Self, Sha256HexError> {
        check(value).map(|()| Self(value.to_owned()))
    }

    pub fn digest(&self) -> [u8; 32] {
        let mut digest = [0_u8; 32];
        for (byte, pair) in digest.iter_mut().zip(self.0.as_bytes().chunks_exact(2)) {
            *byte = nibble(pair[0]) << 4 | nibble(pair[1]);
        }
        digest
    }
}

fn check(value: &str) -> Result<(), Sha256HexError> {
    if value.len() != HEX_LEN {
        Err(Sha256HexError::WrongLength)
    } else if !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Err(Sha256HexError::NotHex)
    } else if value.bytes().any(|byte| byte.is_ascii_uppercase()) {
        Err(Sha256HexError::Uppercase)
    } else {
        Ok(())
    }
}

fn nibble(character: u8) -> u8 {
    match character {
        b'0'..=b'9' => character - b'0',
        _ => character - b'a' + 10,
    }
}

#[cfg(test)]
mod tests {
    use super::{Sha256Hex, Sha256HexError};

    #[test]
    fn the_rule_accepts_and_refuses_exactly_these_digests() {
        let counting: [u8; 32] = std::array::from_fn(|index| (index % 16) as u8 * 0x11);
        let counting_hex = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let zeros = "0".repeat(64);
        let highest = "f".repeat(64);
        let short = "a".repeat(63);
        let long = "a".repeat(65);
        let uppercase = "A".repeat(64);
        let mixed_case = format!("{}F", "a".repeat(63));
        let not_hex = format!("{}g", "a".repeat(63));
        let uppercase_and_not_hex = format!("{}Ag", "a".repeat(62));
        let padded = format!(" {}", "a".repeat(63));
        let prefixed = format!("0x{}", "a".repeat(62));
        let non_ascii = format!("{}\u{e9}", "a".repeat(62));
        let table = [
            (counting_hex, Ok(counting)),
            (zeros.as_str(), Ok([0x00; 32])),
            (highest.as_str(), Ok([0xff; 32])),
            ("", Err(Sha256HexError::WrongLength)),
            (short.as_str(), Err(Sha256HexError::WrongLength)),
            (long.as_str(), Err(Sha256HexError::WrongLength)),
            (uppercase.as_str(), Err(Sha256HexError::Uppercase)),
            (mixed_case.as_str(), Err(Sha256HexError::Uppercase)),
            (not_hex.as_str(), Err(Sha256HexError::NotHex)),
            (uppercase_and_not_hex.as_str(), Err(Sha256HexError::NotHex)),
            (padded.as_str(), Err(Sha256HexError::NotHex)),
            (prefixed.as_str(), Err(Sha256HexError::NotHex)),
            (non_ascii.as_str(), Err(Sha256HexError::NotHex)),
        ];
        for (text, expected) in table {
            assert_eq!(Sha256Hex::parse(text).map(|hex| hex.digest()), expected);
        }
    }
}
