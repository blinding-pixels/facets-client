use std::path::Path;

use crate::RuntimeDiagnosticErrorClass as Class;
use facets_crypto::Zeroizing;

#[cfg(target_os = "windows")]
#[path = "device_keychain_dpapi.rs"]
mod dpapi;
#[cfg(target_os = "windows")]
use dpapi::{add_generic_password_if_absent, delete_generic_password, find_generic_password};
#[path = "device_keychain_android.rs"]
mod android;
#[cfg(target_os = "android")]
use android::{add_generic_password_if_absent, delete_generic_password, find_generic_password};
pub use android::{set_android_keychain_bridge, AndroidKeychainBridge};

pub fn load_device_keychain_secret(
    secret_dir: &Path,
    service_name: &str,
    account_name: &str,
) -> Result<Option<Zeroizing<Vec<u8>>>, Class> {
    validate_keychain_item_names(
        service_name,
        account_name,
        [
            Class::BOOTSTRAP_KEYCHAIN_LOAD_SERVICE_NAME_PREFIX_INVALID,
            Class::BOOTSTRAP_KEYCHAIN_LOAD_SERVICE_NAME_CHARACTERS_INVALID,
            Class::BOOTSTRAP_KEYCHAIN_LOAD_ACCOUNT_NAME_PREFIX_INVALID,
            Class::BOOTSTRAP_KEYCHAIN_LOAD_ACCOUNT_NAME_CHARACTERS_INVALID,
        ],
    )
    .and_then(|()| find_generic_password(secret_dir, service_name, account_name))
}

pub fn add_device_keychain_secret_if_absent(
    secret_dir: &Path,
    service_name: &str,
    account_name: &str,
    passphrase: Zeroizing<Vec<u8>>,
) -> Result<Option<Zeroizing<Vec<u8>>>, Class> {
    validate_keychain_item_names(
        service_name,
        account_name,
        [
            Class::BOOTSTRAP_KEYCHAIN_ADD_SERVICE_NAME_PREFIX_INVALID,
            Class::BOOTSTRAP_KEYCHAIN_ADD_SERVICE_NAME_CHARACTERS_INVALID,
            Class::BOOTSTRAP_KEYCHAIN_ADD_ACCOUNT_NAME_PREFIX_INVALID,
            Class::BOOTSTRAP_KEYCHAIN_ADD_ACCOUNT_NAME_CHARACTERS_INVALID,
        ],
    )
    .and_then(|()| {
        add_generic_password_if_absent(secret_dir, service_name, account_name, &passphrase)
    })
    .map(|added| added.then_some(passphrase))
}

pub fn delete_device_keychain_secret(
    secret_dir: &Path,
    service_name: &str,
    account_name: &str,
) -> Result<(), Class> {
    validate_keychain_item_names(
        service_name,
        account_name,
        [
            Class::BOOTSTRAP_KEYCHAIN_DELETE_SERVICE_NAME_PREFIX_INVALID,
            Class::BOOTSTRAP_KEYCHAIN_DELETE_SERVICE_NAME_CHARACTERS_INVALID,
            Class::BOOTSTRAP_KEYCHAIN_DELETE_ACCOUNT_NAME_PREFIX_INVALID,
            Class::BOOTSTRAP_KEYCHAIN_DELETE_ACCOUNT_NAME_CHARACTERS_INVALID,
        ],
    )
    .and_then(|()| delete_generic_password(secret_dir, service_name, account_name))
}

fn validate_keychain_item_names(
    service_name: &str,
    account_name: &str,
    [service_prefix, service_characters, account_prefix, account_characters]: [Class; 4],
) -> Result<(), Class> {
    validate_keychain_service_name(service_name, service_prefix, service_characters)?;
    validate_keychain_service_name(account_name, account_prefix, account_characters)
}

fn validate_keychain_service_name(
    service_name: &str,
    prefix_invalid: Class,
    characters_invalid: Class,
) -> Result<(), Class> {
    if service_name.is_empty() || service_name.starts_with('-') {
        return Err(prefix_invalid);
    }
    if !service_name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return Err(characters_invalid);
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
const ERR_SEC_DUPLICATE_ITEM: i32 = -25299;
#[cfg(any(target_os = "macos", target_os = "ios"))]
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

#[cfg(any(target_os = "macos", target_os = "ios"))]
fn keychain_password_options(
    service_name: &str,
    account_name: &str,
) -> security_framework::passwords::PasswordOptions {
    let mut options = security_framework::passwords::PasswordOptions::new_generic_password(
        service_name,
        account_name,
    );
    options.use_protected_keychain();
    options.set_access_synchronized(Some(false));
    options
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
fn find_generic_password(
    _: &Path,
    service_name: &str,
    account_name: &str,
) -> Result<Option<Zeroizing<Vec<u8>>>, Class> {
    match security_framework::passwords::generic_password(keychain_password_options(
        service_name,
        account_name,
    )) {
        Ok(secret) => Ok(Some(Zeroizing::new(secret))),
        Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
        Err(error) => Err(crate::KeychainFailureSite::BootstrapKeychainFind.class(error.code())),
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
fn add_generic_password_if_absent(
    _: &Path,
    service_name: &str,
    account_name: &str,
    passphrase: &[u8],
) -> Result<bool, Class> {
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::boolean::CFBoolean;
    use core_foundation::data::CFData;
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::string::CFString;
    use security_framework::access_control::{ProtectionMode, SecAccessControl};
    use security_framework_sys::item::{
        kSecAttrAccessControl, kSecAttrAccount, kSecAttrService, kSecAttrSynchronizable, kSecClass,
        kSecClassGenericPassword, kSecUseDataProtectionKeychain, kSecValueData,
    };
    use security_framework_sys::keychain_item::SecItemAdd;

    #[cfg(target_os = "ios")]
    let protection = ProtectionMode::AccessibleAfterFirstUnlockThisDeviceOnly;
    #[cfg(not(target_os = "ios"))]
    let protection = ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly;
    let this_device_only =
        SecAccessControl::create_with_protection(Some(protection), 0).map_err(|error| {
            crate::KeychainFailureSite::BootstrapKeychainAccessControl.class(error.code())
        })?;
    let secret = std::sync::Arc::new(Zeroizing::new(passphrase.to_vec()));
    let key = |constant| unsafe { CFString::wrap_under_get_rule(constant) };
    let attributes: Vec<(CFString, CFType)> = vec![
        (
            key(unsafe { kSecClass }),
            key(unsafe { kSecClassGenericPassword }).into_CFType(),
        ),
        (
            key(unsafe { kSecAttrService }),
            CFString::new(service_name).into_CFType(),
        ),
        (
            key(unsafe { kSecAttrAccount }),
            CFString::new(account_name).into_CFType(),
        ),
        (
            key(unsafe { kSecValueData }),
            CFData::from_arc(secret).into_CFType(),
        ),
        (
            key(unsafe { kSecUseDataProtectionKeychain }),
            CFBoolean::true_value().into_CFType(),
        ),
        (
            key(unsafe { kSecAttrAccessControl }),
            this_device_only.into_CFType(),
        ),
        (
            key(unsafe { kSecAttrSynchronizable }),
            CFBoolean::false_value().into_CFType(),
        ),
    ];
    let query = CFDictionary::from_CFType_pairs(&attributes);
    match unsafe { SecItemAdd(query.as_concrete_TypeRef(), std::ptr::null_mut()) } {
        0 => Ok(true),
        ERR_SEC_DUPLICATE_ITEM => Ok(false),
        status => Err(crate::KeychainFailureSite::BootstrapKeychainAdd.class(status)),
    }
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
fn delete_generic_password(_: &Path, service_name: &str, account_name: &str) -> Result<(), Class> {
    match security_framework::passwords::delete_generic_password_options(keychain_password_options(
        service_name,
        account_name,
    )) {
        Ok(()) => Ok(()),
        Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(()),
        Err(error) => Err(crate::KeychainFailureSite::BootstrapKeychainDelete.class(error.code())),
    }
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "windows",
    target_os = "android"
)))]
fn find_generic_password(_: &Path, _: &str, _: &str) -> Result<Option<Zeroizing<Vec<u8>>>, Class> {
    Err(Class::BOOTSTRAP_KEYCHAIN_FIND_UNSUPPORTED_PLATFORM)
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "windows",
    target_os = "android"
)))]
fn add_generic_password_if_absent(_: &Path, _: &str, _: &str, _: &[u8]) -> Result<bool, Class> {
    Err(Class::BOOTSTRAP_KEYCHAIN_ADD_UNSUPPORTED_PLATFORM)
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "windows",
    target_os = "android"
)))]
fn delete_generic_password(_: &Path, _: &str, _: &str) -> Result<(), Class> {
    Err(Class::BOOTSTRAP_KEYCHAIN_DELETE_UNSUPPORTED_PLATFORM)
}
