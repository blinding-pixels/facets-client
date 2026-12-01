use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Deserializer, Serializer};

pub(crate) mod base64_bytes {
    use super::{Deserialize, Deserializer, Serializer, STANDARD};
    use base64::Engine as _;
    use serde::de::Error as _;

    pub(crate) fn serialize<S>(value: &[u8], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&STANDARD.encode(value))
    }

    pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        STANDARD
            .decode(encoded.as_bytes())
            .map_err(|error| D::Error::custom(error.to_string()))
    }
}

pub(crate) mod base64_byte_array {
    use super::{Deserialize, Deserializer, Serializer, STANDARD};
    use base64::Engine as _;
    use serde::de::Error as _;

    pub(crate) fn serialize<S, const N: usize>(
        value: &[u8; N],
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&STANDARD.encode(value))
    }

    pub(crate) fn deserialize<'de, D, const N: usize>(deserializer: D) -> Result<[u8; N], D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        let decoded = STANDARD
            .decode(encoded.as_bytes())
            .map_err(|error| D::Error::custom(error.to_string()))?;
        let decoded_len = decoded.len();
        decoded.try_into().map_err(|Vec { .. }| {
            D::Error::invalid_length(decoded_len, &"a fixed-length byte field")
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LengthPrefixedFieldError;

#[derive(Default)]
pub struct LengthPrefixedFieldWriter {
    bytes: Vec<u8>,
}

impl LengthPrefixedFieldWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    pub fn push_u64(&mut self, value: u64) {
        self.bytes.extend_from_slice(&value.to_be_bytes());
    }

    pub fn push_exact(&mut self, value: &[u8]) {
        self.bytes.extend_from_slice(value);
    }

    pub fn push_field(&mut self, value: &[u8]) {
        self.push_u64(value.len() as u64);
        self.push_exact(value);
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

pub struct LengthPrefixedFieldReader<'a> {
    remaining: &'a [u8],
}

impl<'a> LengthPrefixedFieldReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { remaining: bytes }
    }

    pub fn read_exact(&mut self, length: usize) -> Result<&'a [u8], LengthPrefixedFieldError> {
        let (value, rest) = self
            .remaining
            .split_at_checked(length)
            .ok_or(LengthPrefixedFieldError)?;
        self.remaining = rest;
        Ok(value)
    }

    pub fn read_u8(&mut self) -> Result<u8, LengthPrefixedFieldError> {
        Ok(self.read_exact(1)?[0])
    }

    pub fn read_u64(&mut self) -> Result<u64, LengthPrefixedFieldError> {
        Ok(u64::from_be_bytes(self.read_array()?))
    }

    pub fn read_array<const N: usize>(&mut self) -> Result<[u8; N], LengthPrefixedFieldError> {
        self.read_exact(N)?
            .try_into()
            .map_err(|std::array::TryFromSliceError { .. }| LengthPrefixedFieldError)
    }

    pub fn read_field(&mut self) -> Result<&'a [u8], LengthPrefixedFieldError> {
        let length = usize::try_from(self.read_u64()?)
            .map_err(|std::num::TryFromIntError { .. }| LengthPrefixedFieldError)?;
        self.read_exact(length)
    }

    pub fn read_text(&mut self) -> Result<String, LengthPrefixedFieldError> {
        std::str::from_utf8(self.read_field()?)
            .map(str::to_owned)
            .map_err(|std::str::Utf8Error { .. }| LengthPrefixedFieldError)
    }

    pub fn finish(self) -> Result<(), LengthPrefixedFieldError> {
        if self.remaining.is_empty() {
            Ok(())
        } else {
            Err(LengthPrefixedFieldError)
        }
    }
}
