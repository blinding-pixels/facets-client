pub(crate) async fn dispatch_json(
    command_name: &str,
    request: serde_json::Value,
    runtime: &facets_runtime::FacetsRuntime,
) -> Result<serde_json::Value, facets_bridge::PublicFailure> {
    let registry = facets_dispatch::command_registry();
    let context = facets_dispatch::RuntimeContext::tauri_for_runtime(runtime);
    let resources = facets_dispatch::HostResources {
        runtime: Some(runtime),
        ..Default::default()
    };
    project_dispatch_result(
        command_name,
        facets_dispatch::dispatch_with_resources(
            &registry,
            command_name,
            facets_dispatch::DispatchRequest::json(request),
            &context,
            &resources,
        )
        .await,
    )
}

fn project_dispatch_result(
    command_name: &str,
    result: facets_dispatch::DispatchResult,
) -> Result<serde_json::Value, facets_bridge::PublicFailure> {
    match result {
        facets_dispatch::DispatchResult::Handled(response) => Ok(response.payload),
        result => Err(facets_bridge::dispatch_public_failure(
            command_name,
            &result,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_projection_uses_the_dispatch_public_failure_without_native_text() {
        let failure = project_dispatch_result(
            "facets_test",
            facets_dispatch::DispatchResult::HandlerError(facets_dispatch::HandlerError::internal(
                "crypto=private-key-bytes",
            )),
        )
        .expect_err("handler error should be public failure");
        let public_json = serde_json::to_string(&failure).expect("failure should serialize");

        assert_eq!(
            failure.code,
            facets_bridge::PublicFailureCode::InternalError
        );
        assert!(!public_json.contains("private-key-bytes"));
        let chain = facets_bridge::resolve_failure_diagnostic(&failure.correlation_id)
            .expect("the reference should resolve natively");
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
