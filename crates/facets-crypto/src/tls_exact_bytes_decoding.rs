use tls_codec::DeserializeBytes;

pub(crate) fn decode_tls_exact_bytes<T: DeserializeBytes>(
    bytes: &[u8],
) -> Result<T, tls_codec::Error> {
    std::panic::catch_unwind(|| T::tls_deserialize_exact_bytes(bytes))
        .unwrap_or(Err(tls_codec::Error::LibraryError))
}
