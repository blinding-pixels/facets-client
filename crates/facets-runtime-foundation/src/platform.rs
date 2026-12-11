#[path = "platform/device_keychain.rs"]
mod device_keychain;
#[path = "platform/device_name.rs"]
mod device_name;
#[path = "platform/download_quarantine_xattr.rs"]
pub mod download_quarantine_xattr;
#[path = "platform/external_open.rs"]
mod external_open;
#[path = "platform/private_file_permissions.rs"]
mod private_file_permissions;
#[path = "platform/state_root.rs"]
mod state_root;

pub use device_keychain::{
    add_device_keychain_secret_if_absent, delete_device_keychain_secret,
    load_device_keychain_secret, set_android_keychain_bridge, AndroidKeychainBridge,
};
pub use device_name::{set_android_device_name, this_device_name, uses_android_keystore_unlock};
pub use download_quarantine_xattr::*;
pub use external_open::{export_folder_name, open_path_in_host, set_external_file_opener};
pub use private_file_permissions::{
    append_private_file, create_private_directory, create_private_file, ensure_private_directory,
    sync_directory,
};
pub use state_root::{
    platform_notification_sound_dir, platform_runtime_state_root, set_android_state_root,
};
