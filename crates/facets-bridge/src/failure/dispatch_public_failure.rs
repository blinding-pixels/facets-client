use crate::{failure_with_diagnostic, HostResult, PublicFailure, PublicFailureCode};

pub fn dispatch_public_failure(
    command: &str,
    result: &facets_dispatch::DispatchResult,
) -> PublicFailure {
    let (code, diagnostic) = match result
        .failure_class()
        .expect("only a handled dispatch result has no public failure")
    {
        facets_dispatch::DispatchFailureClass::AccessDenied => {
            (PublicFailureCode::AccessDenied, "dispatch-access-denied")
        }
        facets_dispatch::DispatchFailureClass::InvalidRequest => (
            PublicFailureCode::InvalidRequest,
            "dispatch-request-invalid",
        ),
        facets_dispatch::DispatchFailureClass::HostUnavailable => (
            PublicFailureCode::HostUnavailable,
            "dispatch-host-unavailable",
        ),
        facets_dispatch::DispatchFailureClass::InternalError => {
            (PublicFailureCode::InternalError, "dispatch-internal-error")
        }
        facets_dispatch::DispatchFailureClass::Locked => {
            (PublicFailureCode::Locked, "dispatch-blocked-vault-locked")
        }
        facets_dispatch::DispatchFailureClass::NotReady => (
            PublicFailureCode::NotReady,
            "dispatch-blocked-space-grant-required",
        ),
    };
    let registered = facets_dispatch::command_registry();
    let command = registered
        .get(command)
        .map_or("dispatch-unknown-command", |entry| entry.name);
    let mut entries = vec![
        "dispatch-command".to_string(),
        command.to_string(),
        diagnostic.to_string(),
    ];
    if let Some(native_diagnostic) = result.native_diagnostic() {
        entries.push(native_diagnostic.to_string());
    }
    if let Some(cause) = result.native_cause() {
        entries.push(cause.as_str().to_string());
    }
    failure_with_diagnostic(code, entries)
}

pub(crate) fn host_result_for_dispatch(
    command: &str,
    result: facets_dispatch::DispatchResult,
) -> HostResult {
    HostResult::public_failure(dispatch_public_failure(command, &result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_dispatch_projection_retains_safe_native_diagnostics_only_in_the_chain() {
        let result = facets_dispatch::DispatchResult::HandlerError(
            facets_dispatch::HandlerError::unavailable("spaces-read-model-unavailable"),
        );
        let failure = dispatch_public_failure("facets_test", &result);
        let public_json = serde_json::to_string(&failure).expect("failure should serialize");

        assert_eq!(failure.code, PublicFailureCode::HostUnavailable);
        assert!(!public_json.contains("spaces-read-model-unavailable"));
        let chain = crate::resolve_failure_diagnostic(&failure.correlation_id)
            .expect("bridge reference should resolve natively");
        assert_eq!(
            chain.entries,
            vec![
                "dispatch-command",
                "dispatch-unknown-command",
                "dispatch-host-unavailable",
                "spaces-read-model-unavailable"
            ]
        );
    }

    #[test]
    fn bridge_dispatch_projection_redacts_hostile_native_diagnostics() {
        let result =
            facets_dispatch::DispatchResult::HandlerError(facets_dispatch::HandlerError::internal(
                "provider=https://private.example key=private-key token=secret",
            ));
        let failure = dispatch_public_failure("facets_test", &result);
        let public_json = serde_json::to_string(&failure).expect("failure should serialize");

        assert_eq!(failure.code, PublicFailureCode::InternalError);
        assert!(!public_json.contains("private.example"));
        assert!(!public_json.contains("token=secret"));
        let chain = crate::resolve_failure_diagnostic(&failure.correlation_id)
            .expect("bridge reference should resolve natively");
        assert_eq!(
            chain.entries,
            vec![
                "dispatch-command",
                "dispatch-unknown-command",
                "dispatch-internal-error",
                "redacted"
            ]
        );
    }
}
