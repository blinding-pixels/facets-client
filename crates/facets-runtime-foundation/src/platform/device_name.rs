pub fn this_device_name() -> String {
    if cfg!(target_os = "ios") {
        return "iPhone".to_owned();
    }
    whoami::devicename()
}
