use std::env;

#[path = "src/relay/configured_base_url.rs"]
mod configured_base_url;

const DEFAULT_RELAY_BASE_URL: &str = "https://relay.getfacets.app";
const DEFAULT_OBJECT_STORE_EDGE_BASE_URL: &str = "https://files.getfacets.app";

fn main() {
    println!("cargo:rerun-if-env-changed=FACETS_RELAY_URL");
    println!("cargo:rerun-if-env-changed=FACETS_OBJECT_STORE_EDGE_BASE_URL");
    let relay = configured("FACETS_RELAY_URL").unwrap_or_else(|| DEFAULT_RELAY_BASE_URL.into());
    println!("cargo:rustc-env=FACETS_RELAY_URL_BUILD={}", relay.trim());
    let origin = configured("FACETS_OBJECT_STORE_EDGE_BASE_URL")
        .unwrap_or_else(|| DEFAULT_OBJECT_STORE_EDGE_BASE_URL.into());
    println!(
        "cargo:rustc-env=FACETS_OBJECT_STORE_EDGE_BASE_URL_BUILD={}",
        origin.trim().trim_end_matches('/')
    );
}

fn configured(setting: &str) -> Option<String> {
    let value = env::var(setting)
        .ok()
        .filter(|value| !value.trim().is_empty())?;
    let development = env::var("PROFILE").as_deref() != Ok("release")
        || env::var_os("CARGO_FEATURE_TEST_SUPPORT").is_some();
    if let Err(cause) = configured_base_url::validate_configured_base_url(&value, development) {
        panic!("{setting} invalid configured base URL: {cause:?}");
    }
    Some(value)
}
