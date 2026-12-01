pub fn sync_link_website_origin_allowed(origin: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(origin) else {
        return false;
    };
    if url.origin().ascii_serialization() != origin {
        return false;
    }
    match (url.scheme(), url.host_str()) {
        ("https", Some(host)) => url.port().is_none() && sync_link_https_host_allowed(host),
        #[cfg(any(debug_assertions, test, feature = "test-support"))]
        ("http", Some("127.0.0.1" | "localhost")) => url.port().is_some(),
        _ => false,
    }
}

pub fn sync_link_https_host_allowed(host: &str) -> bool {
    matches!(
        host,
        "account.getfacets.app" | "accounts.getfacets.app" | "getfacets.app" | "facets.com"
    )
}
