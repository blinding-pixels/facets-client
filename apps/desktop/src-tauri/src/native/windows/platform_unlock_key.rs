use std::ffi::{c_char, CStr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::json;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Security::Credentials::{
    KeyCredential, KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialOperationResult,
    KeyCredentialStatus,
};
use windows::Security::Cryptography::Core::CryptographicPublicKeyBlobType;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptDestroyKey, BCryptImportKeyPair,
    BCryptOpenAlgorithmProvider, BCryptVerifySignature, NCryptCreatePersistedKey, NCryptDeleteKey,
    NCryptDeriveKey, NCryptEnumKeys, NCryptExportKey, NCryptFinalizeKey, NCryptFreeBuffer,
    NCryptFreeObject, NCryptImportKey, NCryptKeyName, NCryptOpenKey, NCryptOpenStorageProvider,
    NCryptSecretAgreement, NCryptSetProperty, BCRYPT_ALG_HANDLE, BCRYPT_ECCPUBLIC_BLOB,
    BCRYPT_ECDH_P256_ALGORITHM, BCRYPT_ECDH_PUBLIC_P256_MAGIC, BCRYPT_KDF_RAW_SECRET,
    BCRYPT_KEY_HANDLE, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS, BCRYPT_PAD_PKCS1,
    BCRYPT_PKCS1_PADDING_INFO, BCRYPT_RSAPUBLIC_BLOB, BCRYPT_RSA_ALGORITHM,
    BCRYPT_SHA256_ALGORITHM, CERT_KEY_SPEC, MS_PLATFORM_CRYPTO_PROVIDER, NCRYPT_FLAGS,
    NCRYPT_HANDLE, NCRYPT_KEY_HANDLE, NCRYPT_PIN_PROPERTY, NCRYPT_PROV_HANDLE,
    NCRYPT_SECRET_HANDLE, NCRYPT_SILENT_FLAG,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, SetForegroundWindow, ASFW_ANY,
};
use windows_future::{AsyncOperationCompletedHandler, IAsyncOperation};
use zeroize::Zeroizing;

const PROMPT_TIMEOUT_SECONDS: u64 = 120;
const KEY_NAME_PREFIX: &str = "Facets unlock key ";
const GESTURE_MESSAGE: &[u8] = b"Facets platform unlock key v1\0";
const NTE_BAD_KEYSET: i32 = 0x8009_0016_u32 as i32;
const NTE_NO_MORE_ITEMS: i32 = 0x8009_002A_u32 as i32;

static CANCELLED_BEFORE: AtomicU64 = AtomicU64::new(0);
static IN_FLIGHT: Mutex<Option<(u64, IAsyncOperation<KeyCredentialOperationResult>)>> =
    Mutex::new(None);

struct Failure {
    stage: &'static str,
    domain: &'static str,
    code: i32,
}

impl Failure {
    fn new(stage: &'static str, domain: &'static str, code: i32) -> Self {
        Self {
            stage,
            domain,
            code,
        }
    }

    fn windows(stage: &'static str, error: windows::core::Error) -> Self {
        Self::new(stage, "windows-hresult", error.code().0)
    }

    fn lock_cancelled() -> Self {
        Self::new("authorization-error", "facets.platform-unlock-key", 3)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateRequest {
    key_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgreeRequest {
    key_id: String,
    #[serde(alias = "challengeBase64")]
    peer_public_key_base64: String,
}

pub(crate) unsafe fn facets_platform_unlock_key_create(
    request_json: *const c_char,
    cancel_epoch: u64,
) -> *mut c_char {
    unsafe {
        respond(request_json, |request: CreateRequest| {
            let public_key = create(&request.key_id, cancel_epoch)?;
            Ok(payload(&[
                ("keyId", json_string(&request.key_id)),
                ("publicKeyBase64", json_string(&STANDARD.encode(public_key))),
            ]))
        })
    }
}

pub(crate) unsafe fn facets_platform_unlock_key_unwrap(
    request_json: *const c_char,
    cancel_epoch: u64,
) -> *mut c_char {
    unsafe {
        answer(
            request_json,
            cancel_epoch,
            "peerPublicKeyBase64",
            "sharedSecretBase64",
        )
    }
}

pub(crate) unsafe fn facets_platform_unlock_key_sign_challenge(
    request_json: *const c_char,
    cancel_epoch: u64,
) -> *mut c_char {
    unsafe {
        answer(
            request_json,
            cancel_epoch,
            "challengeBase64",
            "signatureBase64",
        )
    }
}

unsafe fn answer(
    request_json: *const c_char,
    cancel_epoch: u64,
    peer_field: &'static str,
    secret_field: &'static str,
) -> *mut c_char {
    unsafe {
        respond(request_json, |request: AgreeRequest| {
            let secret = agree(
                &request.key_id,
                &request.peer_public_key_base64,
                cancel_epoch,
            )?;
            let encoded = Zeroizing::new(STANDARD.encode(secret.as_slice()));
            Ok(payload(&[
                ("keyId", json_string(&request.key_id)),
                (peer_field, json_string(&request.peer_public_key_base64)),
                (
                    secret_field,
                    Zeroizing::new(format!("\"{}\"", encoded.as_str())),
                ),
            ]))
        })
    }
}

fn json_string(value: &str) -> Zeroizing<String> {
    Zeroizing::new(serde_json::Value::from(value).to_string())
}

fn payload(fields: &[(&str, Zeroizing<String>)]) -> Zeroizing<String> {
    let mut text = Zeroizing::new(String::from("{"));
    for (index, (name, value)) in fields.iter().enumerate() {
        if index > 0 {
            text.push(',');
        }
        text.push_str(&format!("\"{name}\":"));
        text.push_str(value);
    }
    text.push('}');
    text
}

pub(crate) unsafe fn facets_platform_unlock_key_cancel_before(cancel_epoch: u64) {
    CANCELLED_BEFORE.fetch_max(cancel_epoch, Ordering::SeqCst);
    if let Some((epoch, operation)) = IN_FLIGHT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
    {
        if *epoch < cancel_epoch {
            drop(operation.Cancel());
        }
    }
}

pub(crate) unsafe fn facets_platform_unlock_key_discard_all() -> *mut c_char {
    encode(discard_all().map(|()| Zeroizing::new(String::from("{\"discarded\":true}"))))
}

pub(crate) unsafe fn facets_platform_unlock_key_free_string(response_json: *mut c_char) {
    unsafe { crate::native::windows::native_response_free(response_json) }
}

unsafe fn respond<Request: for<'a> Deserialize<'a>>(
    request_json: *const c_char,
    operation: impl FnOnce(Request) -> Result<Zeroizing<String>, Failure>,
) -> *mut c_char {
    if request_json.is_null() {
        return encode(Err(Failure::new(
            "config-error",
            "platform-unlock-config",
            1,
        )));
    }
    let bytes = unsafe { CStr::from_ptr(request_json) }.to_bytes();
    encode(
        serde_json::from_slice::<Request>(bytes)
            .map_err(|error| {
                drop(error);
                Failure::new("config-error", "platform-unlock-config", 2)
            })
            .and_then(operation),
    )
}

fn encode(outcome: Result<Zeroizing<String>, Failure>) -> *mut c_char {
    let response = match outcome {
        Ok(payload) => Zeroizing::new(format!(
            "{{\"status\":\"ok\",\"payload\":{},\"error\":null}}",
            payload.as_str()
        )),
        Err(failure) => Zeroizing::new(
            json!({
                "status": "error",
                "payload": null,
                "error": {
                    "stage": failure.stage,
                    "domain": failure.domain,
                    "code": failure.code,
                    "description": "Windows platform unlock failed",
                },
            })
            .to_string(),
        ),
    };
    crate::native::windows::native_response_alloc(response.as_bytes())
}

fn check_not_cancelled(cancel_epoch: u64) -> Result<(), Failure> {
    if CANCELLED_BEFORE.load(Ordering::SeqCst) > cancel_epoch {
        return Err(Failure::lock_cancelled());
    }
    Ok(())
}

fn gesture_name(key_id: &str) -> HSTRING {
    HSTRING::from(format!("app.facets.unlock.{key_id}"))
}

fn tpm_key_name(key_id: &str) -> HSTRING {
    HSTRING::from(format!("{KEY_NAME_PREFIX}{key_id}"))
}

fn credential_status(status: KeyCredentialStatus) -> Result<(), Failure> {
    match status {
        KeyCredentialStatus::Success => Ok(()),
        KeyCredentialStatus::UserCanceled => Err(Failure::new(
            "authorization-cancelled",
            "windows-key-credential",
            status.0,
        )),
        KeyCredentialStatus::NotFound => Err(Failure::new(
            "key-not-found",
            "windows-key-credential",
            status.0,
        )),
        _ => Err(Failure::new(
            "authorization-error",
            "windows-key-credential",
            status.0,
        )),
    }
}

fn hello_pin(key_id: &str, create: bool, cancel_epoch: u64) -> Result<Zeroizing<Vec<u8>>, Failure> {
    check_not_cancelled(cancel_epoch)?;
    let supported = KeyCredentialManager::IsSupportedAsync()
        .map_err(|error| Failure::windows("secure-enclave-unavailable", error))
        .and_then(|operation| wait(&operation, "secure-enclave-unavailable"))?;
    if !supported {
        return Err(Failure::new(
            "secure-enclave-unavailable",
            "windows-key-credential",
            1,
        ));
    }
    let name = gesture_name(key_id);
    let stage = if create {
        "key-creation-failed"
    } else {
        "authorization-error"
    };
    let retrieval = if create {
        KeyCredentialManager::RequestCreateAsync(&name, KeyCredentialCreationOption::FailIfExists)
    } else {
        KeyCredentialManager::OpenAsync(&name)
    }
    .map_err(|error| Failure::windows(stage, error))
    .and_then(|operation| wait(&operation, stage))?;
    credential_status(
        retrieval
            .Status()
            .map_err(|error| Failure::windows(stage, error))?,
    )?;
    let credential = retrieval
        .Credential()
        .map_err(|error| Failure::windows(stage, error))?;
    let signature = sign(&credential, key_id, cancel_epoch)?;
    if create {
        if let Err(failure) = verify_deterministic(&credential, key_id, &signature) {
            drop(KeyCredentialManager::DeleteAsync(&name).and_then(|operation| operation.get()));
            return Err(failure);
        }
    }
    let pin = STANDARD.encode(signature.as_slice());
    Ok(Zeroizing::new(
        pin.encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect(),
    ))
}

fn wait<T: windows::core::RuntimeType + 'static>(
    operation: &IAsyncOperation<T>,
    stage: &'static str,
) -> Result<T, Failure> {
    let (completed, finished) = std::sync::mpsc::channel();
    operation
        .SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
            let _ = completed.send(());
            Ok(())
        }))
        .map_err(|error| Failure::windows(stage, error))?;
    let started = facets_clock_entropy::monotonic_now();
    let deadline = started + Duration::from_secs(PROMPT_TIMEOUT_SECONDS);
    let focus_deadline = started + Duration::from_secs(3);
    let mut prompt_raised = false;
    let completed_in_time = loop {
        let now = facets_clock_entropy::monotonic_now();
        if now >= deadline {
            break false;
        }
        let slice_deadline = if prompt_raised || now >= focus_deadline {
            deadline
        } else {
            (now + Duration::from_millis(100)).min(deadline)
        };
        match facets_clock_entropy::recv_until(&finished, slice_deadline) {
            Ok(()) => break true,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break false,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if facets_clock_entropy::monotonic_now() >= deadline {
                    break false;
                }
                prompt_raised = prompt_raised || raise_credential_prompt();
            }
        }
    };
    if !completed_in_time {
        drop(operation.Cancel());
        return Err(Failure::new(
            "authorization-error",
            "facets.platform-unlock-key",
            1,
        ));
    }
    operation
        .GetResults()
        .map_err(|error| Failure::windows(stage, error))
}

fn raise_credential_prompt() -> bool {
    match unsafe { FindWindowW(w!("Credential Dialog Xaml Host"), PCWSTR::null()) } {
        Ok(prompt) => unsafe { SetForegroundWindow(prompt) }.as_bool(),
        Err(error) => {
            drop(error);
            false
        }
    }
}

fn gesture_message(key_id: &str) -> Vec<u8> {
    [GESTURE_MESSAGE, key_id.as_bytes()].concat()
}

fn sign(
    credential: &KeyCredential,
    key_id: &str,
    cancel_epoch: u64,
) -> Result<Zeroizing<Vec<u8>>, Failure> {
    let message = CryptographicBuffer::CreateFromByteArray(&gesture_message(key_id))
        .map_err(|error| Failure::windows("authorization-error", error))?;
    drop(unsafe { AllowSetForegroundWindow(ASFW_ANY) });
    let operation = credential
        .RequestSignAsync(&message)
        .map_err(|error| Failure::windows("authorization-error", error))?;
    *IN_FLIGHT.lock().unwrap_or_else(PoisonError::into_inner) =
        Some((cancel_epoch, operation.clone()));
    check_not_cancelled(cancel_epoch).inspect_err(|_| drop(operation.Cancel()))?;
    let waited = wait(&operation, "authorization-error");
    *IN_FLIGHT.lock().unwrap_or_else(PoisonError::into_inner) = None;
    check_not_cancelled(cancel_epoch)?;
    let outcome = waited?;

    credential_status(
        outcome
            .Status()
            .map_err(|error| Failure::windows("authorization-error", error))?,
    )?;
    let buffer = outcome
        .Result()
        .map_err(|error| Failure::windows("authorization-error", error))?;
    let mut bytes = windows::core::Array::<u8>::new();
    CryptographicBuffer::CopyToByteArray(&buffer, &mut bytes)
        .map_err(|error| Failure::windows("authorization-error", error))?;
    Ok(Zeroizing::new(bytes.to_vec()))
}

struct BCryptAlgHandle(BCRYPT_ALG_HANDLE);

impl Drop for BCryptAlgHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            let _ = unsafe { BCryptCloseAlgorithmProvider(self.0, 0) };
        }
    }
}

struct BCryptKeyHandle(BCRYPT_KEY_HANDLE);

impl Drop for BCryptKeyHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            let _ = unsafe { BCryptDestroyKey(self.0) };
        }
    }
}

fn verify_deterministic(
    credential: &KeyCredential,
    key_id: &str,
    signature: &[u8],
) -> Result<(), Failure> {
    let public_key = credential
        .RetrievePublicKeyWithBlobType(CryptographicPublicKeyBlobType::BCryptPublicKey)
        .map_err(|error| Failure::windows("key-creation-failed", error))?;
    let mut public_key_bytes = windows::core::Array::<u8>::new();
    CryptographicBuffer::CopyToByteArray(&public_key, &mut public_key_bytes)
        .map_err(|error| Failure::windows("key-creation-failed", error))?;

    let mut alg = BCRYPT_ALG_HANDLE::default();
    let status = unsafe {
        BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_RSA_ALGORITHM,
            PCWSTR::null(),
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        )
    };
    if status.is_err() {
        return Err(Failure::new(
            "key-creation-failed",
            "windows-hello-signature",
            status.0,
        ));
    }
    let _alg_guard = BCryptAlgHandle(alg);

    let mut key = BCRYPT_KEY_HANDLE::default();
    let status = unsafe {
        BCryptImportKeyPair(
            alg,
            None,
            BCRYPT_RSAPUBLIC_BLOB,
            &mut key,
            public_key_bytes.as_slice(),
            0,
        )
    };
    if status.is_err() {
        return Err(Failure::new(
            "key-creation-failed",
            "windows-hello-signature",
            status.0,
        ));
    }
    let _key_guard = BCryptKeyHandle(key);

    let digest = facets_runtime::windows_hello_gesture_message_sha256(&gesture_message(key_id));
    let padding = BCRYPT_PKCS1_PADDING_INFO {
        pszAlgId: BCRYPT_SHA256_ALGORITHM,
    };
    let status = unsafe {
        BCryptVerifySignature(
            key,
            Some(std::ptr::from_ref(&padding).cast()),
            &digest,
            signature,
            BCRYPT_PAD_PKCS1,
        )
    };
    if status.is_err() {
        return Err(Failure::new(
            "key-creation-failed",
            "windows-hello-signature",
            status.0,
        ));
    }
    Ok(())
}

struct Handle(NCRYPT_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if self.0 .0 != 0 {
            drop(unsafe { NCryptFreeObject(self.0) });
        }
    }
}

fn provider() -> Result<(Handle, NCRYPT_PROV_HANDLE), Failure> {
    let mut provider = NCRYPT_PROV_HANDLE::default();
    unsafe { NCryptOpenStorageProvider(&mut provider, MS_PLATFORM_CRYPTO_PROVIDER, 0) }
        .map_err(|error| Failure::windows("secure-enclave-unavailable", error))?;
    Ok((Handle(NCRYPT_HANDLE(provider.0)), provider))
}

fn create(key_id: &str, cancel_epoch: u64) -> Result<Vec<u8>, Failure> {
    if key_id.is_empty() {
        return Err(Failure::new("key-id-empty", "platform-unlock-config", 3));
    }
    let (_provider_handle, provider) = provider()?;
    let pin = hello_pin(key_id, true, cancel_epoch)?;
    let mut key = NCRYPT_KEY_HANDLE::default();
    let created = (|| unsafe {
        NCryptCreatePersistedKey(
            provider,
            &mut key,
            BCRYPT_ECDH_P256_ALGORITHM,
            &tpm_key_name(key_id),
            CERT_KEY_SPEC(0),
            NCRYPT_FLAGS(0),
        )?;
        let _key_handle = Handle(NCRYPT_HANDLE(key.0));
        NCryptSetProperty(
            NCRYPT_HANDLE(key.0),
            NCRYPT_PIN_PROPERTY,
            pin.as_slice(),
            NCRYPT_FLAGS(0),
        )?;
        NCryptFinalizeKey(key, NCRYPT_FLAGS(0))?;
        let mut length = 0u32;
        NCryptExportKey(
            key,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            None,
            None,
            &mut length,
            NCRYPT_FLAGS(0),
        )?;
        let mut blob = vec![0u8; length as usize];
        NCryptExportKey(
            key,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            None,
            Some(blob.as_mut_slice()),
            &mut length,
            NCRYPT_FLAGS(0),
        )?;
        blob.truncate(length as usize);
        Ok::<_, windows::core::Error>(blob)
    })();
    let blob = created.map_err(|error| {
        drop(
            KeyCredentialManager::DeleteAsync(&gesture_name(key_id))
                .and_then(|operation| operation.get()),
        );
        Failure::windows("key-creation-failed", error)
    })?;
    if blob.len() != 72 {
        return Err(Failure::new(
            "public-key-copy-failed",
            "platform-unlock-config",
            4,
        ));
    }
    Ok([&[4u8][..], &blob[8..72]].concat())
}

fn agree(
    key_id: &str,
    peer_base64: &str,
    cancel_epoch: u64,
) -> Result<Zeroizing<Vec<u8>>, Failure> {
    let peer = STANDARD.decode(peer_base64).map_err(|error| {
        drop(error);
        Failure::new("peer-key-encoding-invalid", "platform-unlock-config", 6)
    })?;
    if peer.len() != 65 || peer[0] != 4 {
        return Err(Failure::new(
            "peer-key-length-invalid",
            "platform-unlock-config",
            6,
        ));
    }
    let (_provider_handle, provider) = provider()?;
    let mut key = NCRYPT_KEY_HANDLE::default();
    unsafe {
        NCryptOpenKey(
            provider,
            &mut key,
            &tpm_key_name(key_id),
            CERT_KEY_SPEC(0),
            NCRYPT_SILENT_FLAG,
        )
    }
    .map_err(|error| match error.code().0 {
        NTE_BAD_KEYSET => Failure::windows("key-not-found", error),
        _ => Failure::windows("key-agreement-failed", error),
    })?;
    let key_handle = Handle(NCRYPT_HANDLE(key.0));
    let pin = hello_pin(key_id, false, cancel_epoch)?;
    let mut peer_blob = BCRYPT_ECDH_PUBLIC_P256_MAGIC.to_le_bytes().to_vec();
    peer_blob.extend(32u32.to_le_bytes());
    peer_blob.extend(&peer[1..]);
    let mut peer_key = NCRYPT_KEY_HANDLE::default();
    unsafe {
        NCryptImportKey(
            provider,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            None,
            &mut peer_key,
            &peer_blob,
            NCRYPT_FLAGS(0),
        )
    }
    .map_err(|error| Failure::windows("peer-key-import-failed", error))?;
    let _peer_handle = Handle(NCRYPT_HANDLE(peer_key.0));
    let secret = (|| unsafe {
        NCryptSetProperty(
            key_handle.0,
            NCRYPT_PIN_PROPERTY,
            pin.as_slice(),
            NCRYPT_FLAGS(0),
        )?;
        let mut agreed = NCRYPT_SECRET_HANDLE::default();
        NCryptSecretAgreement(key, peer_key, &mut agreed, NCRYPT_FLAGS(0))?;
        let _agreed_handle = Handle(NCRYPT_HANDLE(agreed.0));
        let mut length = 0u32;
        NCryptDeriveKey(agreed, BCRYPT_KDF_RAW_SECRET, None, None, &mut length, 0)?;
        let mut secret = Zeroizing::new(vec![0u8; length as usize]);
        NCryptDeriveKey(
            agreed,
            BCRYPT_KDF_RAW_SECRET,
            None,
            Some(secret.as_mut_slice()),
            &mut length,
            0,
        )?;
        Ok::<_, windows::core::Error>(secret)
    })();
    check_not_cancelled(cancel_epoch)?;
    let mut secret = secret.map_err(|error| Failure::windows("key-agreement-failed", error))?;
    secret.reverse();
    Ok(secret)
}

fn discard_all() -> Result<(), Failure> {
    let (_provider_handle, provider) = provider()?;
    let mut names = Vec::new();
    let mut state = std::ptr::null_mut();
    loop {
        let mut entry: *mut NCryptKeyName = std::ptr::null_mut();
        match unsafe {
            NCryptEnumKeys(
                provider,
                PCWSTR::null(),
                &mut entry,
                &mut state,
                NCRYPT_SILENT_FLAG,
            )
        } {
            Ok(()) => {
                let name = unsafe { (*entry).pszName.to_string() }.unwrap_or_default();
                drop(unsafe { NCryptFreeBuffer(entry.cast()) });
                if let Some(key_id) = name.strip_prefix(KEY_NAME_PREFIX) {
                    names.push(key_id.to_string());
                }
            }
            Err(error) if error.code().0 == NTE_NO_MORE_ITEMS => break,
            Err(error) => return Err(Failure::windows("key-discard-failed", error)),
        }
    }
    if !state.is_null() {
        drop(unsafe { NCryptFreeBuffer(state) });
    }
    for key_id in names {
        let mut key = NCRYPT_KEY_HANDLE::default();
        unsafe {
            NCryptOpenKey(
                provider,
                &mut key,
                &tpm_key_name(&key_id),
                CERT_KEY_SPEC(0),
                NCRYPT_SILENT_FLAG,
            )
            .and_then(|()| NCryptDeleteKey(key, 0))
        }
        .map_err(|error| Failure::windows("key-discard-failed", error))?;
        drop(
            KeyCredentialManager::DeleteAsync(&gesture_name(&key_id))
                .and_then(|operation| operation.get()),
        );
    }
    Ok(())
}
