#[path = "failure/dispatch_public_failure.rs"]
pub(crate) mod dispatch_public_failure;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, OnceLock};

use rand_core::{OsRng, TryRngCore};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ProtocolStatus;

pub const PUBLIC_FAILURE_VERSION: u8 = 1;
const MAX_DIAGNOSTIC_CHAINS: usize = 256;
const MAX_DIAGNOSTIC_BYTES: usize = 64 * 1024;
const MAX_DIAGNOSTIC_CHAIN_BYTES: usize = 8 * 1024;
const MAX_DIAGNOSTIC_ENTRY_BYTES: usize = 160;
const REDACTED_DIAGNOSTIC: &str = "redacted";
const CORRELATION_PREFIX: &str = "fct-failure-v1-";
const CORRELATION_HEX_BYTES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum PublicFailureCode {
    InvalidRequest,
    AccessDenied,
    HostUnavailable,
    SessionInvalid,
    ProtocolVersionUnsupported,
    PeerUnverified,
    PayloadTooLarge,
    InternalError,
    Locked,
    NotReady,
}

impl PublicFailureCode {
    const WIRE_VALUES: &'static [&'static str] = &[
        "invalid-request",
        "access-denied",
        "host-unavailable",
        "session-invalid",
        "protocol-version-unsupported",
        "peer-unverified",
        "payload-too-large",
        "internal-error",
        "locked",
        "not-ready",
    ];

    pub const ALL: [Self; 10] = [
        Self::InvalidRequest,
        Self::AccessDenied,
        Self::HostUnavailable,
        Self::SessionInvalid,
        Self::ProtocolVersionUnsupported,
        Self::PeerUnverified,
        Self::PayloadTooLarge,
        Self::InternalError,
        Self::Locked,
        Self::NotReady,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid-request",
            Self::AccessDenied => "access-denied",
            Self::HostUnavailable => "host-unavailable",
            Self::SessionInvalid => "session-invalid",
            Self::ProtocolVersionUnsupported => "protocol-version-unsupported",
            Self::PeerUnverified => "peer-unverified",
            Self::PayloadTooLarge => "payload-too-large",
            Self::InternalError => "internal-error",
            Self::Locked => "locked",
            Self::NotReady => "not-ready",
        }
    }

    fn from_wire_value(value: &str) -> Option<Self> {
        match value {
            "invalid-request" => Some(Self::InvalidRequest),
            "access-denied" => Some(Self::AccessDenied),
            "host-unavailable" => Some(Self::HostUnavailable),
            "session-invalid" => Some(Self::SessionInvalid),
            "protocol-version-unsupported" => Some(Self::ProtocolVersionUnsupported),
            "peer-unverified" => Some(Self::PeerUnverified),
            "payload-too-large" => Some(Self::PayloadTooLarge),
            "internal-error" => Some(Self::InternalError),
            "locked" => Some(Self::Locked),
            "not-ready" => Some(Self::NotReady),
            _ => None,
        }
    }

    pub fn protocol_status(self) -> ProtocolStatus {
        match self {
            Self::InvalidRequest | Self::ProtocolVersionUnsupported | Self::PayloadTooLarge => {
                ProtocolStatus::InvalidRequest
            }
            Self::AccessDenied | Self::PeerUnverified => ProtocolStatus::Denied,
            Self::HostUnavailable | Self::NotReady => ProtocolStatus::Unavailable,
            Self::Locked => ProtocolStatus::Blocked,
            Self::SessionInvalid => ProtocolStatus::SessionExpired,
            Self::InternalError => ProtocolStatus::InternalError,
        }
    }
}

impl std::fmt::Display for PublicFailureCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Serialize for PublicFailureCode {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for PublicFailureCode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::from_wire_value(&value)
            .ok_or_else(|| serde::de::Error::unknown_variant(&value, Self::WIRE_VALUES))
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PublicFailure {
    pub version: u8,
    #[cfg_attr(feature = "specta-types", specta(type = String))]
    pub code: PublicFailureCode,
    pub correlation_id: String,
}

impl PublicFailure {
    pub fn protocol_status(&self) -> ProtocolStatus {
        self.code.protocol_status()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeDiagnosticChain {
    pub correlation_id: String,
    pub code: PublicFailureCode,
    pub entries: Vec<String>,
}

#[derive(Default)]
struct DiagnosticState {
    chains: BTreeMap<String, NativeDiagnosticChain>,
    insertion_order: VecDeque<String>,
    retained_bytes: usize,
}

#[derive(Default)]
pub struct FailureDiagnostics {
    state: Mutex<DiagnosticState>,
}

impl FailureDiagnostics {
    pub fn record(
        &self,
        code: PublicFailureCode,
        entries: impl IntoIterator<Item = String>,
    ) -> PublicFailure {
        let mut retained_entry_bytes: usize = 0;
        let entries = entries
            .into_iter()
            .map(|entry| sanitize_native_diagnostic_entry(&entry))
            .take_while(|entry| {
                let next_bytes = retained_entry_bytes.saturating_add(entry.len());
                if next_bytes > MAX_DIAGNOSTIC_CHAIN_BYTES {
                    return false;
                }
                retained_entry_bytes = next_bytes;
                true
            })
            .collect::<Vec<_>>();
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let correlation_id = loop {
            let correlation_id = generate_correlation_id();
            if !state.chains.contains_key(&correlation_id) {
                break correlation_id;
            }
        };
        let chain = NativeDiagnosticChain {
            correlation_id: correlation_id.clone(),
            code,
            entries,
        };
        let chain_bytes = diagnostic_chain_bytes(&chain);
        while state.chains.len() >= MAX_DIAGNOSTIC_CHAINS
            || state.retained_bytes.saturating_add(chain_bytes) > MAX_DIAGNOSTIC_BYTES
        {
            let Some(oldest_correlation_id) = state.insertion_order.pop_front() else {
                break;
            };
            if let Some(removed) = state.chains.remove(&oldest_correlation_id) {
                state.retained_bytes = state
                    .retained_bytes
                    .saturating_sub(diagnostic_chain_bytes(&removed));
            }
        }
        state.retained_bytes = state.retained_bytes.saturating_add(chain_bytes);
        state.insertion_order.push_back(correlation_id.clone());
        state.chains.insert(correlation_id.clone(), chain);
        PublicFailure {
            version: PUBLIC_FAILURE_VERSION,
            code,
            correlation_id,
        }
    }

    pub fn resolve(&self, correlation_id: &str) -> Option<NativeDiagnosticChain> {
        if !is_valid_correlation_id(correlation_id) {
            return None;
        }
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .chains
            .get(correlation_id)
            .cloned()
    }
}

pub fn failure_with_diagnostic(
    code: PublicFailureCode,
    entries: impl IntoIterator<Item = String>,
) -> PublicFailure {
    global_failure_diagnostics().record(code, entries)
}

pub fn resolve_failure_diagnostic(correlation_id: &str) -> Option<NativeDiagnosticChain> {
    global_failure_diagnostics().resolve(correlation_id)
}

pub fn is_valid_correlation_id(correlation_id: &str) -> bool {
    let Some(hex) = correlation_id.strip_prefix(CORRELATION_PREFIX) else {
        return false;
    };
    hex.len() == CORRELATION_HEX_BYTES * 2
        && hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub fn sanitize_native_diagnostic_entry(entry: &str) -> String {
    let normalized = entry.trim().replace('_', "-").to_ascii_lowercase();
    if normalized.is_empty()
        || normalized.len() > MAX_DIAGNOSTIC_ENTRY_BYTES
        || contains_sensitive_term(&normalized)
        || !normalized.chars().all(is_safe_diagnostic_char)
    {
        return REDACTED_DIAGNOSTIC.to_string();
    }
    normalized
}

fn generate_correlation_id() -> String {
    let mut bytes = [0_u8; CORRELATION_HEX_BYTES];
    OsRng
        .try_fill_bytes(&mut bytes)
        .expect("operating-system randomness is required for public failure correlations");
    let mut correlation_id = String::with_capacity(CORRELATION_PREFIX.len() + bytes.len() * 2);
    correlation_id.push_str(CORRELATION_PREFIX);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(correlation_id, "{byte:02x}");
    }
    correlation_id
}

fn diagnostic_chain_bytes(chain: &NativeDiagnosticChain) -> usize {
    chain.correlation_id.len() + chain.entries.iter().map(String::len).sum::<usize>()
}

fn contains_sensitive_term(value: &str) -> bool {
    const SENSITIVE_TERMS: &[&str] = &[
        "authorization",
        "bearer",
        "credential",
        "database-url",
        "file://",
        "http://",
        "https://",
        "key",
        "localstorage",
        "passkey",
        "password",
        "private",
        "recovery-phrase",
        "secret",
        "token",
        "y-doc",
        "ydoc",
    ];
    SENSITIVE_TERMS.iter().any(|term| value.contains(term))
}

fn is_safe_diagnostic_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.' | ':')
}

fn global_failure_diagnostics() -> &'static FailureDiagnostics {
    static DIAGNOSTICS: OnceLock<FailureDiagnostics> = OnceLock::new();
    DIAGNOSTICS.get_or_init(FailureDiagnostics::default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_failure_is_opaque_versioned_and_resolves_to_a_safe_native_chain() {
        let diagnostics = FailureDiagnostics::default();
        let failure = diagnostics.record(
            PublicFailureCode::InternalError,
            [
                "dispatch:command-a".to_string(),
                "provider=https://private.example token=secret".to_string(),
            ],
        );

        assert_eq!(failure.version, PUBLIC_FAILURE_VERSION);
        assert!(is_valid_correlation_id(&failure.correlation_id));
        let chain = diagnostics
            .resolve(&failure.correlation_id)
            .expect("public correlation should resolve natively");
        assert_eq!(
            chain.entries,
            vec!["dispatch:command-a", REDACTED_DIAGNOSTIC]
        );
        let public_json = serde_json::to_string(&failure).expect("public failure should serialize");
        assert!(!public_json.contains("private.example"));
        assert!(!public_json.contains("secret"));
    }

    #[test]
    fn protocol_status_is_derived_from_the_closed_code() {
        assert_eq!(
            PublicFailureCode::AccessDenied.protocol_status(),
            ProtocolStatus::Denied
        );
    }

    #[test]
    fn every_declared_code_has_only_the_version_code_and_correlation_public_shape() {
        let diagnostics = FailureDiagnostics::default();
        for code in PublicFailureCode::ALL {
            let failure = diagnostics.record(code, ["native-only".to_string()]);
            let value = serde_json::to_value(failure).expect("public failure should serialize");
            let wire_code = value
                .get("code")
                .and_then(serde_json::Value::as_str)
                .expect("public failure code should serialize as a string");
            assert_eq!(wire_code, code.as_str());
            assert_eq!(wire_code, code.to_string());
            assert_eq!(
                value
                    .as_object()
                    .expect("failure should be an object")
                    .len(),
                3
            );
            assert!(value.get("version").is_some());
            assert!(value.get("code").is_some());
            assert!(value.get("correlationId").is_some());
            assert!(value.get("retryable").is_none());
        }
    }

    #[test]
    fn diagnostics_are_bounded_by_count_and_bytes_and_reject_invalid_references() {
        let diagnostics = FailureDiagnostics::default();
        assert!(diagnostics
            .resolve("fct-failure-v1-00000000000000000000000000000000")
            .is_none());
        assert!(!is_valid_correlation_id(
            "fct-failure-v1-ABCDEF0123456789abcdef0123456789"
        ));
        let failure = diagnostics.record(PublicFailureCode::InternalError, ["x".repeat(4096)]);
        let chain = diagnostics
            .resolve(&failure.correlation_id)
            .expect("new chain should remain readable");
        assert_eq!(chain.entries, vec![REDACTED_DIAGNOSTIC]);

        let first = diagnostics.record(PublicFailureCode::InternalError, ["first".to_string()]);
        let mut last = first.clone();
        for index in 0..MAX_DIAGNOSTIC_CHAINS {
            last = diagnostics.record(
                PublicFailureCode::InternalError,
                [format!("entry-{index:03}")],
            );
        }
        assert!(diagnostics.resolve(&first.correlation_id).is_none());
        assert!(diagnostics.resolve(&last.correlation_id).is_some());

        let large_entries = (0..220)
            .map(|index| format!("entry-{index:03}-{}", "a".repeat(140)))
            .collect::<Vec<_>>();
        let byte_limited_first =
            diagnostics.record(PublicFailureCode::InternalError, large_entries.clone());
        let mut byte_limited_last = byte_limited_first.clone();
        for _ in 0..MAX_DIAGNOSTIC_BYTES / MAX_DIAGNOSTIC_CHAIN_BYTES + 1 {
            byte_limited_last =
                diagnostics.record(PublicFailureCode::InternalError, large_entries.clone());
        }
        assert!(diagnostics
            .resolve(&byte_limited_last.correlation_id)
            .is_some());
        assert!(diagnostics
            .resolve(&byte_limited_first.correlation_id)
            .is_none());

        let oversized_chain = diagnostics.record(
            PublicFailureCode::InternalError,
            (0..1_000).map(|index| format!("entry-{index:04}-{}", "a".repeat(140))),
        );
        let oversized_chain = diagnostics
            .resolve(&oversized_chain.correlation_id)
            .expect("a chain larger than the per-chain byte limit should be truncated safely");
        assert!(
            diagnostic_chain_bytes(&oversized_chain)
                <= MAX_DIAGNOSTIC_CHAIN_BYTES
                    + CORRELATION_PREFIX.len()
                    + CORRELATION_HEX_BYTES * 2
        );
    }
}
