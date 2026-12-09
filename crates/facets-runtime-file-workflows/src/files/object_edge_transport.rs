use facets_crypto::FileObjectUploadHasher;
use facets_runtime_foundation::{HttpFailure, HttpFailureSite};
use facets_sync::relay::transport::object_broker::{
    ObjectDownloadEdgeCapabilityResponse, UploadEdgeCapabilityResponse,
};
use facets_sync::BlockingRelayHttp as Client;
use reqwest::blocking::Body;
use std::{
    fs::File, io, io::Cursor, io::Read, io::Seek, io::SeekFrom, io::Write, sync::Arc, sync::Mutex,
    time::Duration,
};

const EDGE_UPLOAD_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const EDGE_SOURCE_READ_BYTES: u64 = 8 * 1024 * 1024;
pub(crate) const B2_SHA1_TRAILER_BYTES: u64 = 40;

pub use facets_runtime_foundation::runtime_foundation::files_contracts::{
    ObjectEdgeByteSource, ObjectEdgeSourceError,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObjectEdgeUrlError {
    CandidateParse(crate::RuntimeDiagnosticErrorClass),
    OriginParse(crate::RuntimeDiagnosticErrorClass),
    Scheme(crate::RuntimeDiagnosticErrorClass),
    OriginMismatch(crate::RuntimeDiagnosticErrorClass),
    Credentials(crate::RuntimeDiagnosticErrorClass),
    BaseShape(crate::RuntimeDiagnosticErrorClass),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ObjectEdgeUploadError {
    InvalidBinding(crate::RuntimeDiagnosticErrorClass),
    ProviderConfiguration(ObjectEdgeUrlError),
    Source(ObjectEdgeSourceError),
    Transport(crate::RuntimeDiagnosticErrorClass),
    Rejected(u16, crate::RuntimeDiagnosticErrorClass),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ObjectEdgeDownloadError {
    InvalidBinding(crate::RuntimeDiagnosticErrorClass),
    NumericRange(crate::RuntimeDiagnosticErrorClass),
    ProviderConfiguration(ObjectEdgeUrlError),
    Transport(crate::RuntimeDiagnosticErrorClass),
    Io {
        diagnostic: crate::RuntimeDiagnosticErrorClass,
    },
    Rejected(u16, crate::RuntimeDiagnosticErrorClass),
    IntegrityMismatch(crate::RuntimeDiagnosticErrorClass),
}

impl ObjectEdgeUploadError {
    pub(crate) fn rejected_status(&self) -> Option<u16> {
        if let Self::Rejected(status, _) = self {
            Some(*status)
        } else {
            None
        }
    }
}

impl ObjectEdgeDownloadError {
    pub(crate) fn rejected_status(&self) -> Option<u16> {
        if let Self::Rejected(status, _) = self {
            Some(*status)
        } else {
            None
        }
    }
}

pub struct FileObjectEdgeByteSource {
    file: Mutex<File>,
    size_bytes: u64,
}

impl FileObjectEdgeByteSource {
    pub fn new(file: File, size_bytes: u64) -> Self {
        Self {
            file: Mutex::new(file),
            size_bytes,
        }
    }
}

impl ObjectEdgeByteSource for FileObjectEdgeByteSource {
    fn size_bytes(&self) -> u64 {
        self.size_bytes
    }

    fn read_range(
        &self,
        offset_bytes: u64,
        length_bytes: u64,
    ) -> Result<Vec<u8>, ObjectEdgeSourceError> {
        let end = offset_bytes
            .checked_add(length_bytes)
            .ok_or(ObjectEdgeSourceError::InvalidRange(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_FILE_OBJECT_EDGE_BYTE_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_INVALID_RANGE_1))?;
        if end > self.size_bytes {
            return Err(ObjectEdgeSourceError::InvalidRange(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_FILE_OBJECT_EDGE_BYTE_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_INVALID_RANGE_2));
        }
        let length = usize::try_from(length_bytes).map_err(|source_error| {
            let _source_error = source_error;
            ObjectEdgeSourceError::NumericRange(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_FILE_OBJECT_EDGE_BYTE_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_NUMERIC_RANGE_1)
        })?;
        let mut bytes = vec![0_u8; length];
        let mut file = self.file.lock().map_err(|source_error| {
            let _source_error = source_error;
            ObjectEdgeSourceError::LockUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_FILE_OBJECT_EDGE_BYTE_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_LOCK_UNAVAILABLE_1)
        })?;
        file.seek(SeekFrom::Start(offset_bytes))
            .map_err(|error| ObjectEdgeSourceError::Io {
                diagnostic: crate::IoFailureSite::FilesEdgeObjectEdgeSourceSeek.class(error.kind()),
            })?;
        file.read_exact(&mut bytes)
            .map_err(|error| ObjectEdgeSourceError::Io {
                diagnostic: crate::IoFailureSite::FilesEdgeObjectEdgeSourceRead.class(error.kind()),
            })?;
        Ok(bytes)
    }
}

pub type ObjectEdgeTransferObserver = Arc<dyn Fn(u64) -> bool + Send + Sync>;

pub(crate) struct ObjectEdgeUploadBinding<'a> {
    pub(crate) resource_id: &'a str,
    pub(crate) upload_session_id: &'a str,
    pub(crate) part_number: u16,
    pub(crate) source_offset_bytes: u64,
    pub(crate) stored_size_bytes: u64,
}

#[derive(Clone, Copy)]
pub(crate) struct ObjectEdgeDownloadBinding<'a> {
    pub(crate) resource_id: &'a str,
    pub(crate) object_size_bytes: u64,
    pub(crate) range_start_bytes: u64,
    pub(crate) range_length_bytes: u64,
    pub(crate) max_length_bytes: u64,
    pub(crate) expected_ciphertext_sha256: Option<&'a str>,
    pub(crate) timeout: Duration,
}

pub(crate) fn upload_bound_bytes_through_edge(
    client: &Client,
    edge_origin: &str,
    allow_insecure_http: bool,
    binding: ObjectEdgeUploadBinding<'_>,
    capability: &UploadEdgeCapabilityResponse,
    source: Arc<dyn ObjectEdgeByteSource>,
    transfer_observer: Option<ObjectEdgeTransferObserver>,
) -> Result<(), ObjectEdgeUploadError> {
    validate_edge_upload_binding(&binding, capability, source.size_bytes())?;
    let edge_url = resolve_edge_url(edge_origin, &capability.edge_url, allow_insecure_http)
        .map_err(ObjectEdgeUploadError::ProviderConfiguration)?;
    let source_failure = Arc::new(Mutex::new(None));
    let reader = Sha1TrailerReader::new(
        source,
        binding.source_offset_bytes,
        binding.stored_size_bytes,
        Arc::clone(&source_failure),
        transfer_observer,
    )?;
    let response = client
        .exchange(
            client
                .post(edge_url)
                .timeout(EDGE_UPLOAD_TIMEOUT)
                .bearer_auth(&capability.edge_grant)
                .header(reqwest::header::CONTENT_LENGTH, capability.wire_size_bytes)
                .body(Body::new(reader)),
        )
        .map_err(|error| match source_failure.lock() {
            Ok(mut failure) => failure
                .take()
                .map(ObjectEdgeUploadError::Source)
                .unwrap_or_else(|| ObjectEdgeUploadError::Transport(HttpFailureSite::FilesEdgeUploadSend.class(HttpFailure::from(&error)))),
            Err(source_error) => {
                let _source_error = source_error;
                ObjectEdgeUploadError::Source(ObjectEdgeSourceError::LockUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_UPLOAD_BOUND_BYTES_THROUGH_EDGE_LOCK_UNAVAILABLE_1))
            }
        })?;
    if response.status().as_u16() != 204 {
        return Err(ObjectEdgeUploadError::Rejected(response.status().as_u16(),crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_UPLOAD_BOUND_BYTES_THROUGH_EDGE_REJECTED_1));
    }
    Ok(())
}

pub(crate) fn download_bound_range_through_edge(
    client: &Client,
    edge_origin: &str,
    allow_insecure_http: bool,
    binding: ObjectEdgeDownloadBinding<'_>,
    capability: &ObjectDownloadEdgeCapabilityResponse,
) -> Result<Vec<u8>, ObjectEdgeDownloadError> {
    let capacity = usize::try_from(binding.range_length_bytes).map_err(|source_error| {
        let _source_error = source_error;
        ObjectEdgeDownloadError::NumericRange(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_THROUGH_EDGE_NUMERIC_RANGE_1)
    })?;
    let mut bytes = Vec::with_capacity(capacity);
    download_bound_range_to_writer_through_edge(
        client,
        edge_origin,
        allow_insecure_http,
        binding,
        capability,
        &mut bytes,
    )?;
    Ok(bytes)
}

pub(crate) fn download_bound_range_to_writer_through_edge(
    client: &Client,
    edge_origin: &str,
    allow_insecure_http: bool,
    binding: ObjectEdgeDownloadBinding<'_>,
    capability: &ObjectDownloadEdgeCapabilityResponse,
    writer: &mut dyn Write,
) -> Result<(), ObjectEdgeDownloadError> {
    validate_edge_download_binding(&binding, capability)?;
    let edge_url = resolve_edge_url(edge_origin, &capability.edge_url, allow_insecure_http)
        .map_err(ObjectEdgeDownloadError::ProviderConfiguration)?;
    let range_end = binding
        .range_start_bytes
        .checked_add(binding.range_length_bytes)
        .and_then(|end| end.checked_sub(1))
        .ok_or(ObjectEdgeDownloadError::InvalidBinding(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INVALID_BINDING_1))?;
    let mut response = client
        .exchange(
            client
                .get(edge_url)
                .timeout(binding.timeout)
                .bearer_auth(&capability.edge_grant)
                .header(
                    reqwest::header::RANGE,
                    format!("bytes={}-{}", binding.range_start_bytes, range_end),
                ),
        )
        .map_err(|error| {
            ObjectEdgeDownloadError::Transport(
                HttpFailureSite::FilesEdgeDownloadSend.class(HttpFailure::from(&error)),
            )
        })?;
    if !response.status().is_success() {
        return Err(ObjectEdgeDownloadError::Rejected(response.status().as_u16(),crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_REJECTED_1));
    }
    let mut remaining = binding.range_length_bytes;
    let mut observed = 0_u64;
    let mut hasher = facets_crypto::FileContentHasher::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    while remaining > 0 {
        let read_limit =
            usize::try_from(remaining.min(buffer.len() as u64)).map_err(|source_error| {
                let _source_error = source_error;
                ObjectEdgeDownloadError::NumericRange(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_NUMERIC_RANGE_1)
            })?;
        let read_buffer = buffer
            .get_mut(..read_limit)
            .ok_or(ObjectEdgeDownloadError::InvalidBinding(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INVALID_BINDING_2))?;
        let read = response
            .read(read_buffer)
            .map_err(|error| ObjectEdgeDownloadError::Io {
                diagnostic: crate::IoFailureSite::FilesEdgeObjectEdgeResponseRead
                    .class(error.kind()),
            })?;
        if read == 0 {
            return Err(ObjectEdgeDownloadError::IntegrityMismatch(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INTEGRITY_MISMATCH_1));
        }
        let bytes = buffer
            .get(..read)
            .ok_or(ObjectEdgeDownloadError::InvalidBinding(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INVALID_BINDING_3))?;
        writer
            .write_all(bytes)
            .map_err(|error| ObjectEdgeDownloadError::Io {
                diagnostic: crate::IoFailureSite::FilesEdgeObjectEdgeDestinationWrite
                    .class(error.kind()),
            })?;
        hasher.update(bytes);
        observed = observed
            .checked_add(read as u64)
            .ok_or(ObjectEdgeDownloadError::InvalidBinding(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INVALID_BINDING_4))?;
        remaining -= read as u64;
    }
    let mut extra = [0_u8; 1];
    let diagnostic = if response
        .read(&mut extra)
        .map_err(|error| ObjectEdgeDownloadError::Io {
            diagnostic: crate::IoFailureSite::FilesEdgeObjectEdgeResponseTrailingRead
                .class(error.kind()),
        })?
        != 0
    {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INTEGRITY_MISMATCH_2_CHECK_1_PREDICATE)
    } else if observed != binding.range_length_bytes {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INTEGRITY_MISMATCH_2_CHECK_2_RANGE_LENGTH_BYTES)
    } else if binding
        .expected_ciphertext_sha256
        .is_some_and(|expected| hasher.finalize_hex() != expected)
    {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_DOWNLOAD_BOUND_RANGE_TO_WRITER_THROUGH_EDGE_INTEGRITY_MISMATCH_2_CHECK_3_EXPECTED_CIPHERTEXT_SHA256)
    } else {
        None
    };
    if let Some(diagnostic) = diagnostic {
        return Err(ObjectEdgeDownloadError::IntegrityMismatch(diagnostic));
    }
    Ok(())
}

fn validate_edge_upload_binding(
    binding: &ObjectEdgeUploadBinding<'_>,
    capability: &UploadEdgeCapabilityResponse,
    source_size_bytes: u64,
) -> Result<(), ObjectEdgeUploadError> {
    let source_end = binding
        .source_offset_bytes
        .checked_add(binding.stored_size_bytes)
        .ok_or(ObjectEdgeUploadError::InvalidBinding(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_1))?;
    let diagnostic = if binding.resource_id.is_empty() { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_1_RESOURCE_ID) } else if binding.upload_session_id.is_empty() { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_2_UPLOAD_SESSION_ID) } else if binding.part_number == 0 { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_3_PART_NUMBER) } else if binding.stored_size_bytes == 0 { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_4_STORED_SIZE_BYTES) } else if source_end > source_size_bytes { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_5_PREDICATE) } else if capability.resource_id != binding.resource_id { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_6_RESOURCE_ID) } else if capability.upload_session_id != binding.upload_session_id { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_7_UPLOAD_SESSION_ID) } else if capability.part_number != binding.part_number { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_8_PART_NUMBER) } else if capability.stored_size_bytes != binding.stored_size_bytes { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_9_STORED_SIZE_BYTES) } else if capability.wire_size_bytes
            != binding
                .stored_size_bytes
                .checked_add(B2_SHA1_TRAILER_BYTES)
                .ok_or(ObjectEdgeUploadError::InvalidBinding(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_2))? { Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_UPLOAD_BINDING_INVALID_BINDING_3_CHECK_10_WIRE_SIZE_BYTES) } else { None };
    if let Some(diagnostic) = diagnostic {
        return Err(ObjectEdgeUploadError::InvalidBinding(diagnostic));
    }
    Ok(())
}

fn validate_edge_download_binding(
    binding: &ObjectEdgeDownloadBinding<'_>,
    capability: &ObjectDownloadEdgeCapabilityResponse,
) -> Result<(), ObjectEdgeDownloadError> {
    let range_end = binding
        .range_start_bytes
        .checked_add(binding.range_length_bytes)
        .ok_or(ObjectEdgeDownloadError::InvalidBinding(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_1))?;
    let diagnostic = if binding.resource_id.is_empty() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_1_RESOURCE_ID)
    } else if binding.object_size_bytes == 0 {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_2_OBJECT_SIZE_BYTES)
    } else if binding.range_length_bytes == 0 {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_3_RANGE_LENGTH_BYTES)
    } else if binding.range_length_bytes > binding.max_length_bytes {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_4_RANGE_LENGTH_BYTES)
    } else if range_end > binding.object_size_bytes {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_5_OBJECT_SIZE_BYTES)
    } else if capability.resource_id != binding.resource_id {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_6_RESOURCE_ID)
    } else if capability.lease_id.is_empty() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_7_LEASE_ID)
    } else if capability.edge_grant.is_empty() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_8_EDGE_GRANT)
    } else if capability.object_size_bytes != binding.object_size_bytes {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_9_OBJECT_SIZE_BYTES)
    } else if capability.range_start_bytes != binding.range_start_bytes {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_10_RANGE_START_BYTES)
    } else if capability.range_length_bytes != binding.range_length_bytes {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_11_RANGE_LENGTH_BYTES)
    } else if capability.expected_ciphertext_sha256.as_deref() != binding.expected_ciphertext_sha256
    {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_12_EXPECTED_CIPHERTEXT_SHA256)
    } else if binding.expected_ciphertext_sha256.is_some()
        && (binding.range_start_bytes != 0
            || binding.range_length_bytes != binding.object_size_bytes)
    {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_VALIDATE_EDGE_DOWNLOAD_BINDING_INVALID_BINDING_2_CHECK_13_EXPECTED_CIPHERTEXT_SHA256)
    } else {
        None
    };
    if let Some(diagnostic) = diagnostic {
        return Err(ObjectEdgeDownloadError::InvalidBinding(diagnostic));
    }
    Ok(())
}

struct Sha1TrailerReader {
    source: Arc<dyn ObjectEdgeByteSource>,
    source_failure: Arc<Mutex<Option<ObjectEdgeSourceError>>>,
    transfer_observer: Option<ObjectEdgeTransferObserver>,
    next_offset_bytes: u64,
    end_offset_bytes: u64,
    pending_bytes: Cursor<Vec<u8>>,
    hasher: Option<FileObjectUploadHasher>,
    trailer: Cursor<Vec<u8>>,
}

impl Sha1TrailerReader {
    fn new(
        source: Arc<dyn ObjectEdgeByteSource>,
        offset_bytes: u64,
        length_bytes: u64,
        source_failure: Arc<Mutex<Option<ObjectEdgeSourceError>>>,
        transfer_observer: Option<ObjectEdgeTransferObserver>,
    ) -> Result<Self, ObjectEdgeUploadError> {
        let end_offset_bytes = offset_bytes
            .checked_add(length_bytes)
            .ok_or(ObjectEdgeUploadError::InvalidBinding(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_SHA1TRAILER_READER_NEW_SHA1_TRAILER_READER_INVALID_BINDING_1))?;
        let diagnostic = if length_bytes == 0 {
            Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_SHA1TRAILER_READER_NEW_SHA1_TRAILER_READER_INVALID_BINDING_2_CHECK_1_PREDICATE)
        } else if end_offset_bytes > source.size_bytes() {
            Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_SHA1TRAILER_READER_NEW_SHA1_TRAILER_READER_INVALID_BINDING_2_CHECK_2_PREDICATE)
        } else {
            None
        };
        if let Some(diagnostic) = diagnostic {
            return Err(ObjectEdgeUploadError::InvalidBinding(diagnostic));
        }
        Ok(Self {
            source,
            source_failure,
            transfer_observer,
            next_offset_bytes: offset_bytes,
            end_offset_bytes,
            pending_bytes: Cursor::new(Vec::new()),
            hasher: Some(FileObjectUploadHasher::new()),
            trailer: Cursor::new(Vec::new()),
        })
    }

    fn refill(&mut self) -> io::Result<bool> {
        if self.next_offset_bytes == self.end_offset_bytes {
            return Ok(false);
        }
        let length = (self.end_offset_bytes - self.next_offset_bytes).min(EDGE_SOURCE_READ_BYTES);
        let bytes = match self.source.read_range(self.next_offset_bytes, length) {
            Ok(bytes) => bytes,
            Err(error) => {
                let mut failure = self
                    .source_failure
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                *failure = Some(error);
                return Err(io::Error::other("object-edge-source-unavailable"));
            }
        };
        if bytes.len() as u64 != length {
            let mut failure = self
                .source_failure
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *failure = Some(ObjectEdgeSourceError::InvalidRange(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_SHA1TRAILER_READER_SHA1_TRAILER_READER_REFILL_INVALID_RANGE_1));
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "object-edge-source-short-range",
            ));
        }
        self.next_offset_bytes += length;
        self.pending_bytes = Cursor::new(bytes);
        Ok(true)
    }

    fn prepare_trailer(&mut self) -> io::Result<()> {
        if self.trailer.get_ref().is_empty() {
            let digest = self
                .hasher
                .take()
                .ok_or_else(|| io::Error::other("object-edge-trailer-state-invalid"))?
                .finalize_hex();
            self.trailer = Cursor::new(digest.into_bytes());
        }
        Ok(())
    }
}

impl Read for Sha1TrailerReader {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        loop {
            let read = self.pending_bytes.read(output)?;
            if read > 0 {
                let hasher = self
                    .hasher
                    .as_mut()
                    .ok_or_else(|| io::Error::other("object-edge-hasher-state-invalid"))?;
                let bytes = output
                    .get(..read)
                    .ok_or_else(|| io::Error::other("object-edge-output-range-invalid"))?;
                hasher.update(bytes);
                if let Some(observer) = &self.transfer_observer {
                    if !observer(read as u64) {
                        *self
                            .source_failure
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) =
                            Some(ObjectEdgeSourceError::TransferStopped);
                        return Err(io::Error::other("object-edge-transfer-stopped"));
                    }
                }
                return Ok(read);
            }
            if self.refill()? {
                continue;
            }
            self.prepare_trailer()?;
            return self.trailer.read(output);
        }
    }
}

pub(crate) struct ProviderCleanupResponse {
    pub(crate) outcome: facets_store::ProviderCleanupOutcome,
    pub(crate) retry_after_ms: Option<u64>,
    pub(crate) diagnostic: crate::RuntimeDiagnosticErrorClass,
    pub(crate) retry_after_diagnostic: Option<crate::RuntimeDiagnosticErrorClass>,
}

pub(crate) fn cleanup_through_edge(
    client: &Client,
    edge_origin: &str,
    allow_insecure_http: bool,
    edge_url: &str,
    request: &facets_store::SignedProviderCleanupRequest,
) -> ProviderCleanupResponse {
    use facets_store::ProviderCleanupOutcome as Outcome;
    let failure = |outcome, diagnostic, retry_after_diagnostic| ProviderCleanupResponse {
        outcome,
        retry_after_ms: None,
        diagnostic,
        retry_after_diagnostic,
    };
    let url = match resolve_edge_url(edge_origin, edge_url, allow_insecure_http) {
        Ok(url) => url,
        Err(error) => {
            return failure(
                Outcome::ProviderConfiguration,
                error.diagnostic_class(),
                None,
            )
        }
    };
    let Ok(parsed) = reqwest::Url::parse(&url) else {
        return failure(
            Outcome::ProviderConfiguration,
            crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_REQUEST_URL_PARSE,
            None,
        );
    };
    let diagnostic = if parsed.path() != "/b2/cleanup" {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_PATH)
    } else if parsed.query().is_some() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_QUERY)
    } else if parsed.fragment().is_some() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_FRAGMENT)
    } else if !parsed.username().is_empty() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_USERNAME)
    } else if parsed.password().is_some() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_REQUEST_URL_BINDING_PASSWORD)
    } else {
        None
    };
    if let Some(diagnostic) = diagnostic {
        return failure(Outcome::ProviderConfiguration, diagnostic, None);
    }
    let mut response = match client.exchange(
        client
            .post(url)
            .timeout(Duration::from_secs(30))
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(request.as_bytes().to_vec()),
    ) {
        Ok(response) => response,
        Err(error) => {
            return failure(
                Outcome::ProviderUnavailable,
                HttpFailureSite::FilesCleanupEdgeRequestSend.class((&error).into()),
                None,
            )
        }
    };
    let status = response.status().as_u16();
    let mut retry_after_diagnostic = None;
    let retry_after_ms = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| match value.to_str() {
            Ok(value) => Some(value),
            Err(error) => { let _ = error; retry_after_diagnostic = Some(crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_RETRY_AFTER_HEADER_ENCODING); None }
        })
        .and_then(|value| match value.parse::<u64>() {
            Ok(seconds) => Some(seconds),
            Err(error) => { retry_after_diagnostic = Some(crate::RuntimeDiagnosticErrorClass::files_edge_cleanup_retry_after_integer_diagnostic_class(error.kind())); None }
        })
        .map(|seconds| seconds.saturating_mul(1000));
    let mut bytes = Vec::new();
    let response_read_failure = response
        .by_ref()
        .take(1025)
        .read_to_end(&mut bytes)
        .map_err(|error| crate::IoFailureSite::FilesCleanupEdgeResponseRead.class(error.kind()))
        .err();
    let diagnostic = if let Some(diagnostic) = response_read_failure {
        Some(diagnostic)
    } else if bytes.len() > 1024 {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_CLEANUP_EDGE_RESPONSE_BODY_LIMIT)
    } else {
        None
    };
    if let Some(diagnostic) = diagnostic {
        return failure(
            Outcome::ProviderUnavailable,
            diagnostic,
            retry_after_diagnostic,
        );
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ProviderCleanupEdgeResponseBody {
        outcome: Outcome,
    }
    let body = match serde_json::from_slice::<ProviderCleanupEdgeResponseBody>(&bytes) {
        Ok(body) => body,
        Err(error) => {
            return failure(
                Outcome::ProviderUnavailable,
                crate::JsonFailureSite::FilesCleanupEdgeResponseJson.class(error.classify()),
                retry_after_diagnostic,
            )
        }
    };
    let expected_status = match body.outcome {
        Outcome::Complete => 200,
        Outcome::InProgress => 202,
        Outcome::RateLimited => 429,
        Outcome::ProviderUnavailable | Outcome::ProviderConfiguration => 503,
        Outcome::AuthorityDenied => 403,
        Outcome::InvalidRequest => 400,
        Outcome::RetentionBlocked => 409,
    };
    if status != expected_status {
        return failure(
            Outcome::ProviderConfiguration,
            facets_runtime_foundation::ProviderCleanupFailureSite::FilesCleanupEdgeStatusMismatch
                .class(body.outcome),
            retry_after_diagnostic,
        );
    }
    ProviderCleanupResponse {
        outcome: body.outcome,
        retry_after_ms,
        diagnostic: facets_runtime_foundation::ProviderCleanupFailureSite::FilesCleanupEdgeOutcome
            .class(body.outcome),
        retry_after_diagnostic,
    }
}

pub(crate) fn resolve_edge_url(
    edge_origin: &str,
    edge_url: &str,
    allow_insecure_http: bool,
) -> Result<String, ObjectEdgeUrlError> {
    let candidate = if edge_url.starts_with('/') {
        format!("{}{}", edge_origin.trim_end_matches('/'), edge_url)
    } else {
        edge_url.to_string()
    };
    let parsed = reqwest::Url::parse(&candidate).map_err(|source_error| {
        let _source_error = source_error;
        ObjectEdgeUrlError::CandidateParse(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_CANDIDATE_PARSE_1)
    })?;
    let configured = reqwest::Url::parse(edge_origin).map_err(|source_error| {
        let _source_error = source_error;
        ObjectEdgeUrlError::OriginParse(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_ORIGIN_PARSE_1)
    })?;
    let valid_scheme = parsed.scheme() == "https"
        || (parsed.scheme() == "http"
            && allow_insecure_http
            && facets_sync::is_loopback_host(&parsed));
    if !valid_scheme {
        return Err(ObjectEdgeUrlError::Scheme(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_SCHEME_1));
    }
    if parsed.origin() != configured.origin() {
        return Err(ObjectEdgeUrlError::OriginMismatch(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_ORIGIN_MISMATCH_1));
    }
    let diagnostic = if !parsed.username().is_empty() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_CREDENTIALS_1_CHECK_1_USERNAME)
    } else if parsed.password().is_some() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_RESOLVE_EDGE_URL_CREDENTIALS_1_CHECK_2_PASSWORD)
    } else {
        None
    };
    if let Some(diagnostic) = diagnostic {
        return Err(ObjectEdgeUrlError::Credentials(diagnostic));
    }
    Ok(candidate)
}

pub(crate) fn normalize_edge_origin(
    value: &str,
    allow_insecure_http: bool,
) -> Result<String, ObjectEdgeUrlError> {
    let parsed = facets_sync::validate_configured_base_url(value, allow_insecure_http).map_err(|error| {
        use facets_sync::ConfiguredBaseUrlError;
        match error {
            ConfiguredBaseUrlError::Parse(_) => ObjectEdgeUrlError::OriginParse(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_ORIGIN_PARSE_1),
            ConfiguredBaseUrlError::Scheme => ObjectEdgeUrlError::Scheme(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_SCHEME_1),
            ConfiguredBaseUrlError::Username => ObjectEdgeUrlError::Credentials(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_CREDENTIALS_1_CHECK_1_USERNAME),
            ConfiguredBaseUrlError::Password => ObjectEdgeUrlError::Credentials(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_CREDENTIALS_1_CHECK_2_PASSWORD),
            ConfiguredBaseUrlError::CannotBeABase | ConfiguredBaseUrlError::CrLf => ObjectEdgeUrlError::BaseShape(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_BASE_SHAPE_1_CHECK_1_CANNOT_BE_A_BASE),
            ConfiguredBaseUrlError::Query => ObjectEdgeUrlError::BaseShape(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_BASE_SHAPE_1_CHECK_2_QUERY),
            ConfiguredBaseUrlError::Fragment => ObjectEdgeUrlError::BaseShape(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_BASE_SHAPE_1_CHECK_3_FRAGMENT),
        }
    })?;
    if parsed.path() != "/" {
        return Err(ObjectEdgeUrlError::BaseShape(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_EDGE_TRANSPORT_NORMALIZE_EDGE_ORIGIN_BASE_SHAPE_1_CHECK_4_PATH));
    }
    Ok(value.trim().trim_end_matches('/').to_string())
}

impl ObjectEdgeUrlError {
    pub(crate) fn files_broker_edge_origin_diagnostic_class(
        self,
    ) -> crate::RuntimeDiagnosticErrorClass {
        self.diagnostic_class()
    }
}

impl ObjectEdgeUrlError {
    pub(crate) fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::CandidateParse(diagnostic) => *diagnostic,
            Self::OriginParse(diagnostic) => *diagnostic,
            Self::Scheme(diagnostic) => *diagnostic,
            Self::OriginMismatch(diagnostic) => *diagnostic,
            Self::Credentials(diagnostic) => *diagnostic,
            Self::BaseShape(diagnostic) => *diagnostic,
        }
    }
}
impl ObjectEdgeUploadError {
    pub(crate) fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::InvalidBinding(diagnostic)
            | Self::Transport(diagnostic)
            | Self::Rejected(_, diagnostic) => *diagnostic,
            Self::ProviderConfiguration(error) => error.diagnostic_class(),
            Self::Source(error) => error.diagnostic_class(),
        }
    }
}
impl ObjectEdgeDownloadError {
    pub(crate) fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::InvalidBinding(diagnostic)
            | Self::NumericRange(diagnostic)
            | Self::IntegrityMismatch(diagnostic)
            | Self::Transport(diagnostic)
            | Self::Rejected(_, diagnostic)
            | Self::Io { diagnostic } => *diagnostic,
            Self::ProviderConfiguration(error) => error.diagnostic_class(),
        }
    }
}
