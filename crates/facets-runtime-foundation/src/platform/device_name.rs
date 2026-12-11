static ANDROID_DEVICE_NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn set_android_device_name(name: String) {
    let trimmed = name.trim();
    if !trimmed.is_empty() {
        let _ = ANDROID_DEVICE_NAME.set(trimmed.to_owned());
    }
}

pub fn uses_android_keystore_unlock() -> bool {
    cfg!(target_os = "android")
}

pub fn this_device_name() -> String {
    if cfg!(target_os = "ios") {
        return "iPhone".to_owned();
    }
    if cfg!(target_os = "android") {
        return ANDROID_DEVICE_NAME
            .get()
            .cloned()
            .unwrap_or_else(|| "Android".to_owned());
    }
    whoami::devicename()
}
