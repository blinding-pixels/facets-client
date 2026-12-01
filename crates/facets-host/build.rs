use std::env;

#[path = "../facets-sync/src/relay/configured_base_url.rs"]
mod configured_base_url;

const DEFAULT_FEEDBACK_URL: &str = "https://feedback.getfacets.app";

fn main() {
    println!("cargo:rerun-if-env-changed=FACETS_FEEDBACK_URL");
    println!(
        "cargo:rustc-env=FACETS_FEEDBACK_URL_BUILD={}",
        feedback_url_for_build()
    );
}

fn feedback_url_for_build() -> String {
    let configured = env::var("FACETS_FEEDBACK_URL").ok();
    let url = configured
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(DEFAULT_FEEDBACK_URL);
    let release = env::var("PROFILE").as_deref() == Ok("release");
    if let Err(cause) = configured_base_url::validate_configured_base_url(url, !release) {
        panic!("FACETS_FEEDBACK_URL invalid configured base URL: {cause:?}");
    }
    if release && url.trim() != DEFAULT_FEEDBACK_URL {
        panic!("release builds must use {DEFAULT_FEEDBACK_URL}; unset FACETS_FEEDBACK_URL before packaging");
    }
    url.trim().to_string()
}
