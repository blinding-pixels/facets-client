use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfiguredBaseUrlError {
    Parse(url::ParseError),
    Scheme,
    Username,
    Password,
    CannotBeABase,
    Query,
    Fragment,
    CrLf,
}

pub fn validate_configured_base_url(
    value: &str,
    allow_insecure_http: bool,
) -> Result<Url, ConfiguredBaseUrlError> {
    if value.contains(['\r', '\n']) {
        return Err(ConfiguredBaseUrlError::CrLf);
    }
    let parsed =
        Url::parse(value.trim().trim_end_matches('/')).map_err(ConfiguredBaseUrlError::Parse)?;
    match parsed.scheme() {
        "https" => {}
        "http" if allow_insecure_http && is_loopback_host(&parsed) => {}
        _ => return Err(ConfiguredBaseUrlError::Scheme),
    }
    if !parsed.username().is_empty() {
        return Err(ConfiguredBaseUrlError::Username);
    }
    if parsed.password().is_some() {
        return Err(ConfiguredBaseUrlError::Password);
    }
    if parsed.cannot_be_a_base() {
        return Err(ConfiguredBaseUrlError::CannotBeABase);
    }
    if parsed.query().is_some() {
        return Err(ConfiguredBaseUrlError::Query);
    }
    if parsed.fragment().is_some() {
        return Err(ConfiguredBaseUrlError::Fragment);
    }
    Ok(parsed)
}

pub fn is_loopback_host(url: &Url) -> bool {
    matches!(
        url.host_str(),
        Some("localhost" | "127.0.0.1" | "::1" | "[::1]")
    )
}
