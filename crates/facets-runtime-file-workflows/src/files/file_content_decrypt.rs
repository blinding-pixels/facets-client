use std::io::Write;

use facets_crypto::FileContentKey;

use super::{
    encryption_frame_aad, file_encryption_frame_count, file_encryption_frame_layout,
    unpadded_plaintext_frame, FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES,
    FILE_ENCRYPTION_FRAME_NONCE_BYTES,
};

pub(super) enum FileFrameDecryptFailure {
    Invalid(crate::RuntimeDiagnosticErrorClass),
    Write(std::io::ErrorKind),
}

pub(super) struct FileFrameLayout {
    pub(super) frame_index: u64,
    pub(super) plaintext_size_bytes: u64,
    pub(super) record_offset_bytes: u64,
    pub(super) record_size_bytes: u64,
}

pub(super) fn file_frame_layouts(
    file_plaintext_size_bytes: u64,
) -> Result<Vec<FileFrameLayout>, crate::RuntimeDiagnosticErrorClass> {
    let frame_count = file_encryption_frame_count(file_plaintext_size_bytes)
        .ok_or(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_FILE_FRAME_LAYOUTS_INVALID_1)?;
    (0..frame_count)
        .map(|frame_index| {
            let (plaintext_size_bytes, record_offset_bytes, record_size_bytes) =
                file_encryption_frame_layout(file_plaintext_size_bytes, frame_index)
                    .ok_or(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_FILE_FRAME_LAYOUTS_INVALID_2)?;
            Ok(FileFrameLayout {
                frame_index,
                plaintext_size_bytes,
                record_offset_bytes,
                record_size_bytes,
            })
        })
        .collect()
}

pub(super) fn decrypt_file_frames_to_writer(
    content_key: &FileContentKey,
    rendition: facets_store::FileRevisionRendition,
    revision_id: &str,
    scope_id: &facets_sync::ScopeId,
    file_plaintext_size_bytes: u64,
    writer: &mut dyn Write,
    mut read_record: impl FnMut(&FileFrameLayout) -> Result<Vec<u8>, FileFrameDecryptFailure>,
) -> Result<(), FileFrameDecryptFailure> {
    let cipher = facets_crypto::FileFrameCipher::new(content_key)
        .map_err(|facets_crypto::FileFrameCryptoError| FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_1))?;
    let layouts =
        file_frame_layouts(file_plaintext_size_bytes).map_err(FileFrameDecryptFailure::Invalid)?;
    let framing_bytes =
        u64::try_from(FILE_ENCRYPTION_FRAME_NONCE_BYTES + FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES)
            .map_err(|error: std::num::TryFromIntError| { let _ = error; FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_2) })?;
    let mut written = 0_u64;
    for layout in &layouts {
        let record = read_record(layout)?;
        if record.len() as u64 != layout.record_size_bytes {
            return Err(FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_3));
        }
        let (nonce, ciphertext) = record
            .split_at_checked(FILE_ENCRYPTION_FRAME_NONCE_BYTES)
            .ok_or(FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_4))?;
        let padded_plaintext_size_bytes = layout
            .record_size_bytes
            .checked_sub(framing_bytes)
            .ok_or(FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_5))?;
        let nonce = nonce
            .try_into()
            .map_err(|error: std::array::TryFromSliceError| { let _ = error; FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_6) })?;
        let decrypted = cipher
            .decrypt(
                nonce,
                ciphertext,
                encryption_frame_aad(
                    rendition,
                    revision_id,
                    scope_id,
                    layout.frame_index,
                    file_plaintext_size_bytes,
                    layout.plaintext_size_bytes,
                    padded_plaintext_size_bytes,
                )
                .as_ref(),
            )
            .map_err(|facets_crypto::FileFrameCryptoError| FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_7))?;
        let unpadded = unpadded_plaintext_frame(
            file_plaintext_size_bytes,
            layout.plaintext_size_bytes,
            layout.frame_index + 1 == layouts.len() as u64,
            &decrypted,
        )
        .ok_or(FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_8))?;
        writer
            .write_all(unpadded)
            .map_err(|error| FileFrameDecryptFailure::Write(error.kind()))?;
        written = written
            .checked_add(unpadded.len() as u64)
            .ok_or(FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_9))?;
    }
    if written != file_plaintext_size_bytes {
        return Err(FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILE_CONTENT_DECRYPT_DECRYPT_FILE_FRAMES_TO_WRITER_INVALID_10));
    }
    Ok(())
}
