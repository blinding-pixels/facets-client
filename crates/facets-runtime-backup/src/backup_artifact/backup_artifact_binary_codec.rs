use super::{DataBackupArtifactError, DATA_BACKUP_ARTIFACT_CHUNK_BYTES};
use facets_crypto::{SignedVaultBackupArtifact, VaultBackupEnvelope, VaultBackupEnvelopeHeader};
use std::io::{Read, Write};

pub(super) const ARTIFACT_MAGIC: [u8; 16] = *b"FACETS-BACKUP4\0\0";
pub(super) const RECORD_KIND_INDEX: u8 = 1;
pub(super) const RECORD_KIND_IMAGE_CHUNK: u8 = 2;
pub(super) const RECORD_KIND_FILE_CHUNK: u8 = 3;
const MAX_RECORD_COUNT: u64 = 1_000_000;
const MAX_SIGNED_RECORD_BYTES: u64 = DATA_BACKUP_ARTIFACT_CHUNK_BYTES as u64 + 1024 * 1024;
const MAX_HEADER_BYTES: u64 = 64 * 1024;
const MAX_CERTIFICATE_BYTES: u64 = 64 * 1024;
const MAX_SIGNATURE_BYTES: u64 = 4 * 1024;
const MAX_RECORD_CIPHERTEXT_BYTES: u64 = match facets_crypto::vault_backup_ciphertext_len(
    DATA_BACKUP_ARTIFACT_CHUNK_BYTES + MAX_HEADER_BYTES as usize,
) {
    Some(length) => length as u64,
    None => 0,
};

pub(super) fn write_artifact_prefix(
    writer: &mut dyn Write,
    record_count: u64,
) -> Result<u64, DataBackupArtifactError> {
    if record_count == 0 || record_count > MAX_RECORD_COUNT {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    write_all(writer, &ARTIFACT_MAGIC)?;
    write_all(writer, &super::DATA_BACKUP_ARTIFACT_VERSION.to_be_bytes())?;
    write_all(writer, &record_count.to_be_bytes())?;
    Ok(26)
}

pub(super) fn read_artifact_prefix(reader: &mut dyn Read) -> Result<u64, DataBackupArtifactError> {
    let mut magic = [0_u8; 16];
    read_exact(reader, &mut magic)?;
    if magic != ARTIFACT_MAGIC {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    let version = read_u16(reader)?;
    if version != super::DATA_BACKUP_ARTIFACT_VERSION {
        return Err(DataBackupArtifactError::UnsupportedArtifactVersion);
    }
    let record_count = read_u64(reader)?;
    if record_count == 0 || record_count > MAX_RECORD_COUNT {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    Ok(record_count)
}

pub(super) fn write_signed_record(
    writer: &mut dyn Write,
    artifact: &SignedVaultBackupArtifact,
) -> Result<u64, DataBackupArtifactError> {
    let header = serde_json::to_vec(&artifact.envelope.header)
        .map_err(|error| DataBackupArtifactError::json("backup-record-header-encode", error))?;
    let body_size = checked_record_body_size(artifact, header.len())?;
    write_all(writer, &body_size.to_be_bytes())?;
    write_length_prefixed(writer, &header)?;
    write_length_prefixed(writer, &artifact.envelope.nonce)?;
    write_length_prefixed(writer, &artifact.envelope.ciphertext)?;
    write_all(writer, &artifact.device_authority_generation.to_be_bytes())?;
    write_length_prefixed(writer, &artifact.device_identity_certificate)?;
    write_length_prefixed(writer, &artifact.device_signature)?;
    body_size
        .checked_add(8)
        .ok_or(DataBackupArtifactError::InvalidArtifact)
}

pub(super) fn read_signed_record(
    reader: &mut dyn Read,
) -> Result<SignedVaultBackupArtifact, DataBackupArtifactError> {
    let body_size = read_u64(reader)?;
    if body_size == 0 || body_size > MAX_SIGNED_RECORD_BYTES {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    let mut limited = reader.take(body_size);
    let header_bytes = read_length_prefixed(&mut limited, MAX_HEADER_BYTES)?;
    let header = serde_json::from_slice::<VaultBackupEnvelopeHeader>(&header_bytes)
        .map_err(|error| DataBackupArtifactError::json("backup-record-header-decode", error))?;
    let nonce = read_length_prefixed(&mut limited, 64)?;
    let ciphertext = read_length_prefixed(&mut limited, MAX_RECORD_CIPHERTEXT_BYTES)?;
    let device_authority_generation = read_u64(&mut limited)?;
    let device_identity_certificate = read_length_prefixed(&mut limited, MAX_CERTIFICATE_BYTES)?;
    let device_signature = read_length_prefixed(&mut limited, MAX_SIGNATURE_BYTES)?;
    if limited.limit() != 0 {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    Ok(SignedVaultBackupArtifact {
        envelope: VaultBackupEnvelope {
            header,
            nonce,
            ciphertext,
        },
        device_authority_generation,
        device_identity_certificate,
        device_signature,
    })
}

pub(super) fn encode_plaintext_record<T: serde::Serialize>(
    kind: u8,
    header: &T,
    bytes: &[u8],
) -> Result<Vec<u8>, DataBackupArtifactError> {
    let header = serde_json::to_vec(header)
        .map_err(|error| DataBackupArtifactError::json("backup-plaintext-header-encode", error))?;
    let header_length = u32::try_from(header.len()).map_err(|source_error| {
        let _source_error = source_error;
        DataBackupArtifactError::NumericRange("backup-plaintext-header-length")
    })?;
    let capacity = 5_usize
        .checked_add(header.len())
        .and_then(|value| value.checked_add(bytes.len()))
        .ok_or(DataBackupArtifactError::NumericRange(
            "backup-plaintext-record-capacity",
        ))?;
    let mut encoded = Vec::with_capacity(capacity);
    encoded.push(kind);
    encoded.extend_from_slice(&header_length.to_be_bytes());
    encoded.extend_from_slice(&header);
    encoded.extend_from_slice(bytes);
    Ok(encoded)
}

pub(super) fn decode_plaintext_record<T: serde::de::DeserializeOwned>(
    plaintext: &[u8],
    expected_kind: u8,
) -> Result<(T, &[u8]), DataBackupArtifactError> {
    if plaintext.first().copied() != Some(expected_kind) {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    let length_bytes: [u8; 4] = plaintext
        .get(1..5)
        .ok_or(DataBackupArtifactError::InvalidArtifact)?
        .try_into()
        .map_err(|source_error| {
            let _source_error = source_error;
            DataBackupArtifactError::NumericRange("backup-plaintext-header-prefix")
        })?;
    let header_length = u32::from_be_bytes(length_bytes) as usize;
    let header_end = 5_usize
        .checked_add(header_length)
        .filter(|end| *end <= plaintext.len())
        .ok_or(DataBackupArtifactError::InvalidArtifact)?;
    let header_bytes = plaintext
        .get(5..header_end)
        .ok_or(DataBackupArtifactError::InvalidArtifact)?;
    let remaining = plaintext
        .get(header_end..)
        .ok_or(DataBackupArtifactError::InvalidArtifact)?;
    let header = serde_json::from_slice(header_bytes)
        .map_err(|error| DataBackupArtifactError::json("backup-plaintext-header-decode", error))?;
    Ok((header, remaining))
}

pub(super) fn ensure_eof(reader: &mut dyn Read) -> Result<(), DataBackupArtifactError> {
    let mut trailing = [0_u8; 1];
    match reader.read(&mut trailing) {
        Ok(0) => Ok(()),
        Ok(_) => Err(DataBackupArtifactError::InvalidArtifact),
        Err(error) => Err(DataBackupArtifactError::ReadFailed(error.kind())),
    }
}

fn checked_record_body_size(
    artifact: &SignedVaultBackupArtifact,
    header_length: usize,
) -> Result<u64, DataBackupArtifactError> {
    let fields = [
        header_length,
        artifact.envelope.nonce.len(),
        artifact.envelope.ciphertext.len(),
        artifact.device_identity_certificate.len(),
        artifact.device_signature.len(),
    ];
    let mut size = 8_u64;
    for field in fields {
        size = size
            .checked_add(8)
            .and_then(|value| value.checked_add(field as u64))
            .ok_or(DataBackupArtifactError::InvalidArtifact)?;
    }
    if size > MAX_SIGNED_RECORD_BYTES {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    Ok(size)
}

fn write_length_prefixed(
    writer: &mut dyn Write,
    bytes: &[u8],
) -> Result<(), DataBackupArtifactError> {
    let length = u64::try_from(bytes.len()).map_err(|source_error| {
        let _source_error = source_error;
        DataBackupArtifactError::NumericRange("backup-record-field-length")
    })?;
    write_all(writer, &length.to_be_bytes())?;
    write_all(writer, bytes)
}

fn read_length_prefixed(
    reader: &mut dyn Read,
    maximum: u64,
) -> Result<Vec<u8>, DataBackupArtifactError> {
    let length = read_u64(reader)?;
    if length > maximum {
        return Err(DataBackupArtifactError::InvalidArtifact);
    }
    let length = usize::try_from(length).map_err(|source_error| {
        let _source_error = source_error;
        DataBackupArtifactError::NumericRange("backup-record-field-allocation")
    })?;
    let mut bytes = vec![0_u8; length];
    read_exact(reader, &mut bytes)?;
    Ok(bytes)
}

fn read_u16(reader: &mut dyn Read) -> Result<u16, DataBackupArtifactError> {
    let mut bytes = [0_u8; 2];
    read_exact(reader, &mut bytes)?;
    Ok(u16::from_be_bytes(bytes))
}

fn read_u64(reader: &mut dyn Read) -> Result<u64, DataBackupArtifactError> {
    let mut bytes = [0_u8; 8];
    read_exact(reader, &mut bytes)?;
    Ok(u64::from_be_bytes(bytes))
}

fn write_all(writer: &mut dyn Write, bytes: &[u8]) -> Result<(), DataBackupArtifactError> {
    writer
        .write_all(bytes)
        .map_err(|error| DataBackupArtifactError::WriteFailed(error.kind()))
}

fn read_exact(reader: &mut dyn Read, bytes: &mut [u8]) -> Result<(), DataBackupArtifactError> {
    reader
        .read_exact(bytes)
        .map_err(|error| DataBackupArtifactError::ReadFailed(error.kind()))
}
