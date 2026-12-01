use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::{IoFailureSite, RuntimeDiagnosticErrorClass as Class};
use facets_crypto::{Zeroize, Zeroizing};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

pub(super) fn find_generic_password(
    secret_dir: &Path,
    service_name: &str,
    account_name: &str,
) -> Result<Option<Zeroizing<Vec<u8>>>, Class> {
    match fs::read(secret_path(secret_dir, service_name, account_name)) {
        Ok(blob) => dpapi(&blob, service_name, account_name, false).map(Some),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(IoFailureSite::BootstrapDpapiFileRead.class(error.kind())),
    }
}

pub(super) fn add_generic_password_if_absent(
    secret_dir: &Path,
    service_name: &str,
    account_name: &str,
    passphrase: &[u8],
) -> Result<bool, Class> {
    let blob = dpapi(passphrase, service_name, account_name, true)?;
    fs::create_dir_all(secret_dir)
        .map_err(|error| IoFailureSite::BootstrapDpapiFileDirectoryCreate.class(error.kind()))?;
    let staged = secret_dir.join(format!(".{}.dpapi-stage", std::process::id()));
    let published = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&staged)
        .and_then(|mut file| {
            file.write_all(&blob)?;
            file.sync_all()
        })
        .map_err(|error| IoFailureSite::BootstrapDpapiFileStage.class(error.kind()))
        .and_then(|()| {
            match fs::hard_link(&staged, secret_path(secret_dir, service_name, account_name)) {
                Ok(()) => Ok(true),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(false),
                Err(error) => Err(IoFailureSite::BootstrapDpapiFilePublish.class(error.kind())),
            }
        });
    let removed = match fs::remove_file(&staged) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(IoFailureSite::BootstrapDpapiFileStageRemove.class(error.kind()))
        }
        _ => Ok(()),
    };
    let published = published?;
    removed?;
    Ok(published)
}

pub(super) fn delete_generic_password(
    secret_dir: &Path,
    service_name: &str,
    account_name: &str,
) -> Result<(), Class> {
    match fs::remove_file(secret_path(secret_dir, service_name, account_name)) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(IoFailureSite::BootstrapDpapiFileDelete.class(error.kind()))
        }
        _ => Ok(()),
    }
}

fn secret_path(secret_dir: &Path, service_name: &str, account_name: &str) -> PathBuf {
    secret_dir.join(format!("{service_name}.{account_name}.dpapi"))
}

fn dpapi(
    input: &[u8],
    service_name: &str,
    account_name: &str,
    protect: bool,
) -> Result<Zeroizing<Vec<u8>>, Class> {
    let entropy = [service_name.as_bytes(), &[0], account_name.as_bytes()].concat();
    let blob = |bytes: &[u8]| {
        if bytes.len() > u32::MAX as usize {
            return Err(Class::BOOTSTRAP_DPAPI_BLOB_TOO_LARGE);
        }
        Ok(CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as u32,
            pbData: bytes.as_ptr().cast_mut(),
        })
    };
    let (input, entropy) = (blob(input)?, blob(&entropy)?);
    let mut output = CRYPT_INTEGER_BLOB::default();
    let succeeded = unsafe {
        if protect {
            CryptProtectData(
                &input,
                std::ptr::null(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    } != 0;
    if !succeeded || output.pbData.is_null() {
        return Err(if protect {
            Class::BOOTSTRAP_DPAPI_PROTECT
        } else {
            Class::BOOTSTRAP_DPAPI_UNPROTECT
        });
    }
    let bytes = unsafe { std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize) };
    let copy = Zeroizing::new(bytes.to_vec());
    bytes.zeroize();
    unsafe { LocalFree(output.pbData.cast()) };
    Ok(copy)
}
