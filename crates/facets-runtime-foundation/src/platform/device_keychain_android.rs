#[cfg(target_os = "android")]
use std::path::Path;
use std::sync::{Arc, OnceLock};

use crate::RuntimeDiagnosticErrorClass as Class;
use facets_crypto::Zeroizing;

pub trait AndroidKeychainBridge: Send + Sync {
    fn load(
        &self,
        service_name: &str,
        account_name: &str,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, Class>;

    fn add_if_absent(
        &self,
        service_name: &str,
        account_name: &str,
        passphrase: &[u8],
    ) -> Result<bool, Class>;

    fn delete(&self, service_name: &str, account_name: &str) -> Result<(), Class>;
}

static BRIDGE: OnceLock<Arc<dyn AndroidKeychainBridge>> = OnceLock::new();

pub fn set_android_keychain_bridge(bridge: Arc<dyn AndroidKeychainBridge>) {
    let _ = BRIDGE.set(bridge);
}

#[cfg(target_os = "android")]
pub(super) fn find_generic_password(
    _: &Path,
    service_name: &str,
    account_name: &str,
) -> Result<Option<Zeroizing<Vec<u8>>>, Class> {
    let Some(bridge) = BRIDGE.get() else {
        return Err(Class::BOOTSTRAP_KEYCHAIN_FIND_UNSUPPORTED_PLATFORM);
    };
    bridge.load(service_name, account_name)
}

#[cfg(target_os = "android")]
pub(super) fn add_generic_password_if_absent(
    _: &Path,
    service_name: &str,
    account_name: &str,
    passphrase: &[u8],
) -> Result<bool, Class> {
    let Some(bridge) = BRIDGE.get() else {
        return Err(Class::BOOTSTRAP_KEYCHAIN_ADD_UNSUPPORTED_PLATFORM);
    };
    bridge.add_if_absent(service_name, account_name, passphrase)
}

#[cfg(target_os = "android")]
pub(super) fn delete_generic_password(
    _: &Path,
    service_name: &str,
    account_name: &str,
) -> Result<(), Class> {
    let Some(bridge) = BRIDGE.get() else {
        return Err(Class::BOOTSTRAP_KEYCHAIN_DELETE_UNSUPPORTED_PLATFORM);
    };
    bridge.delete(service_name, account_name)
}
