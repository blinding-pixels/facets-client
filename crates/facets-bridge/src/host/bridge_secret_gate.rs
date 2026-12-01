#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SecretLeakageError {
    CommandNotAllowlisted,
    SecretFieldName(facets_runtime::RuntimeDiagnosticErrorClass),
}

impl SecretLeakageError {
    pub(crate) fn diagnostic_class(&self) -> facets_runtime::RuntimeDiagnosticErrorClass {
        match self {
            Self::CommandNotAllowlisted => {
                facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_DTO_COMMAND_NOT_ALLOWLISTED
            }
            Self::SecretFieldName(cause) => *cause,
        }
    }
}

pub(crate) fn is_cli_eligible(command_name: &str) -> bool {
    facets_dispatch::command_registry()
        .get(command_name)
        .is_some_and(|entry| {
            entry
                .transports
                .contains(&facets_dispatch::DispatchCommandTransport::LocalBridge)
        })
}

pub(crate) fn check_response_dto(
    command_name: &str,
    dto: &serde_json::Value,
) -> Result<(), SecretLeakageError> {
    if !is_cli_eligible(command_name) {
        return Err(SecretLeakageError::CommandNotAllowlisted);
    }
    check_value(command_name, dto)
}

fn check_value(command_name: &str, value: &serde_json::Value) -> Result<(), SecretLeakageError> {
    match value {
        serde_json::Value::Object(object) => {
            for (key, value) in object {
                if let Some(cause) = denied_field_name(command_name, key) {
                    return Err(SecretLeakageError::SecretFieldName(cause));
                }
                check_value(command_name, value)?;
            }
        }
        serde_json::Value::Array(values) => {
            for value in values {
                check_value(command_name, value)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn denied_field_name(
    command_name: &str,
    name: &str,
) -> Option<facets_runtime::RuntimeDiagnosticErrorClass> {
    use facets_runtime::RuntimeDiagnosticErrorClass as Class;
    let normalized = name.to_ascii_lowercase();
    if file_tree_public_topology_field(command_name, &normalized) {
        return None;
    }
    [
        ("key", Class::BRIDGE_DTO_FIELD_KEY),
        ("root", Class::BRIDGE_DTO_FIELD_ROOT),
        ("localroot", Class::BRIDGE_DTO_FIELD_LOCAL_ROOT),
        (concat!("sql", "cipher"), Class::BRIDGE_DTO_FIELD_SQLCIPHER),
        ("cipherkey", Class::BRIDGE_DTO_FIELD_CIPHER_KEY),
        ("privatekey", Class::BRIDGE_DTO_FIELD_PRIVATE_KEY),
        ("seed", Class::BRIDGE_DTO_FIELD_SEED),
        ("mnemonic", Class::BRIDGE_DTO_FIELD_MNEMONIC),
        ("recoveryphrase", Class::BRIDGE_DTO_FIELD_RECOVERY_PHRASE),
        ("credential", Class::BRIDGE_DTO_FIELD_CREDENTIAL),
        ("token", Class::BRIDGE_DTO_FIELD_TOKEN),
        ("secret", Class::BRIDGE_DTO_FIELD_SECRET),
        ("passphrase", Class::BRIDGE_DTO_FIELD_PASSPHRASE),
        ("prf", Class::BRIDGE_DTO_FIELD_PRF),
    ]
    .into_iter()
    .find_map(|(denied, cause)| normalized.contains(denied).then_some(cause))
}

fn file_tree_public_topology_field(command_name: &str, normalized_field_name: &str) -> bool {
    matches!(
        command_name,
        facets_dispatch::FACETS_FILES_QUERY_TREE
            | facets_dispatch::FACETS_FILES_CREATE_FOLDER
            | facets_dispatch::FACETS_FILES_RENAME_NODE
            | facets_dispatch::FACETS_FILES_MOVE_NODE
            | facets_dispatch::FACETS_FILES_MOVE_NODE_TO_TRASH
            | facets_dispatch::FACETS_FILES_RESTORE_NODE_FROM_TRASH
    ) && matches!(
        normalized_field_name,
        "rootnodeid" | "trashnodeid" | "siblingorderkey"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn allowlisted_command_passes_safe_payload() {
        assert_eq!(
            check_response_dto(
                facets_dispatch::FACETS_BACKEND_STATUS,
                &serde_json::json!({ "state": "locked", "backend": "security-engine" })
            ),
            Ok(())
        );
    }

    #[test]
    fn non_allowlisted_command_is_rejected() {
        assert_eq!(
            check_response_dto("facets_vault_unlock", &serde_json::json!({})),
            Err(SecretLeakageError::CommandNotAllowlisted)
        );
    }

    #[test]
    fn spaces_read_model_is_allowlisted_for_cli() {
        assert_eq!(
            check_response_dto(
                facets_dispatch::FACETS_SPACES_READ_MODEL_QUERY,
                &serde_json::json!({
                    "spaces": [{ "spaceId": "space-a", "name": "Design" }],
                    "items": []
                })
            ),
            Ok(())
        );
    }

    #[test]
    fn privileged_surface_cli_classification_matches_local_bridge_allowlist() {
        let classification: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../scripts/privileged-surface-classification.json"
        ))
        .expect("privileged surface classification should parse");
        let classified_commands = classification
            .get("commands")
            .and_then(serde_json::Value::as_object)
            .expect("classification should contain command map");
        let classified_cli = classified_commands
            .iter()
            .filter(|(_, entry)| {
                entry
                    .get("secretGateRequired")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false)
            })
            .map(|(command_name, _)| command_name.clone())
            .collect::<BTreeSet<_>>();

        let registry = facets_dispatch::command_registry();
        let local_bridge_commands = registry
            .command_names()
            .iter()
            .filter(|command_name| {
                registry
                    .get(command_name)
                    .expect("listed registry command should resolve")
                    .transports
                    .contains(&facets_dispatch::DispatchCommandTransport::LocalBridge)
            })
            .map(|command_name| (*command_name).to_string())
            .collect::<BTreeSet<_>>();

        for command_name in &classified_cli {
            assert!(
                is_cli_eligible(command_name),
                "classified CLI command {command_name} must be allowlisted by the secret gate"
            );
        }
        assert_eq!(
            classified_cli, local_bridge_commands,
            "secretGateRequired classification must match the LocalBridge registry"
        );
    }
}
