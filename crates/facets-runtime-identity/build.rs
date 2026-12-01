use std::env;

#[path = "../facets-sync/src/relay/configured_base_url.rs"]
mod configured_base_url;

const PRODUCTION_CLERK_FRONTEND_API_URL: &str =
    include_str!("../../infra/facets-prod/clerk-frontend-api-url.txt");

fn main() {
    println!("cargo:rerun-if-env-changed=FACETS_CLERK_FRONTEND_API_URL");
    println!("cargo:rerun-if-changed=../../infra/facets-prod/clerk-frontend-api-url.txt");
    let configured = env::var("FACETS_CLERK_FRONTEND_API_URL").ok();
    let profile = env::var("PROFILE").unwrap_or_default();
    let value = clerk_frontend_api_url_for_build(&profile, configured.as_deref())
        .unwrap_or_else(|message| panic!("{}", message));
    println!("cargo:rustc-env=FACETS_CLERK_FRONTEND_API_URL_BUILD={value}");
}

fn clerk_frontend_api_url_for_build(
    profile: &str,
    configured: Option<&str>,
) -> Result<String, &'static str> {
    let expected = PRODUCTION_CLERK_FRONTEND_API_URL.trim();
    if configured_base_url::validate_configured_base_url(expected, false).is_err() {
        return Err("tracked production Clerk frontend API URL must be a safe https address");
    }
    let raw = configured.unwrap_or_default();
    let development = profile != "release" || env::var_os("CARGO_FEATURE_TEST_SUPPORT").is_some();
    if !raw.trim().is_empty()
        && configured_base_url::validate_configured_base_url(raw, development).is_err()
    {
        return Err("FACETS_CLERK_FRONTEND_API_URL must be a safe configured address: https, or loopback http in development, with no credentials, query, fragment or CR/LF");
    }
    let value = raw.trim().trim_end_matches('/').to_string();
    if profile == "release" {
        if value.is_empty() {
            return Err(
                "release builds require FACETS_CLERK_FRONTEND_API_URL; use the macOS release build command",
            );
        }
        if value != expected {
            return Err(
                "release builds require FACETS_CLERK_FRONTEND_API_URL to match the tracked production issuer",
            );
        }
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracked_production_clerk_issuer_is_nonempty_https_origin() {
        let expected = PRODUCTION_CLERK_FRONTEND_API_URL.trim();
        assert!(expected.starts_with("https://"));
        assert!(!expected.contains(['\r', '\n']));
        assert!(!expected.ends_with('/'));
    }

    #[test]
    fn release_build_rejects_missing_or_wrong_clerk_issuer() {
        assert!(clerk_frontend_api_url_for_build("release", None).is_err());
        assert!(clerk_frontend_api_url_for_build(
            "release",
            Some("http://clerk.account.getfacets.app")
        )
        .is_err());
        assert!(
            clerk_frontend_api_url_for_build("release", Some("https://wrong-clerk.example"))
                .is_err()
        );
    }

    #[test]
    fn release_build_accepts_only_the_normalized_production_clerk_issuer() {
        assert_eq!(
            clerk_frontend_api_url_for_build(
                "release",
                Some("https://clerk.account.getfacets.app/")
            ),
            Ok("https://clerk.account.getfacets.app".to_string())
        );
    }

    #[test]
    fn debug_build_keeps_runtime_override_support() {
        assert_eq!(
            clerk_frontend_api_url_for_build("debug", Some("http://127.0.0.1:3000/")),
            Ok("http://127.0.0.1:3000".to_string())
        );
        assert_eq!(
            clerk_frontend_api_url_for_build("debug", None),
            Ok(String::new())
        );
    }
}
