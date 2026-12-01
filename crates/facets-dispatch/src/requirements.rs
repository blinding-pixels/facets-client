use serde::{Deserialize, Serialize};

use crate::DispatchCommandTransport;
use facets_runtime::LocalRuntimeState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VaultRequirement {
    Any,
    Unlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpaceGrantRequirement {
    None,
    Required,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CliGrantCapability {
    Status,
    Read,
    Documents,
    Write,
    Files,
    FilesMaterialize,
    FilesDelete,
    MembershipAdmin,
    SyncCloud,
    Admin,
}

impl CliGrantCapability {
    pub fn changes_local_data(self) -> bool {
        matches!(
            self,
            Self::Write | Self::MembershipAdmin | Self::FilesDelete
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "capabilities", rename_all = "kebab-case")]
pub enum CliGrantRequirement {
    None,
    Required(Vec<CliGrantCapability>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InteractionPolicy {
    FailOnly,
    CanPrompt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandRequirements {
    pub vault: VaultRequirement,
    pub space_grant: SpaceGrantRequirement,
    pub cli_grant: CliGrantRequirement,
    pub interaction: InteractionPolicy,
}

impl Default for CommandRequirements {
    fn default() -> Self {
        Self {
            vault: VaultRequirement::Any,
            space_grant: SpaceGrantRequirement::None,
            cli_grant: CliGrantRequirement::None,
            interaction: InteractionPolicy::FailOnly,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliSessionInfo {
    pub session_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliGrantInfo {
    pub capabilities: Vec<CliGrantCapability>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeContext {
    pub vault_locked: bool,
    pub space_grant_present: bool,
    pub cli_session: Option<CliSessionInfo>,
    pub cli_grant: Option<CliGrantInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_bridge_authority_fingerprint: Option<String>,
    pub transport: DispatchCommandTransport,
}

impl RuntimeContext {
    pub fn tauri() -> Self {
        Self {
            vault_locked: false,
            space_grant_present: true,
            cli_session: None,
            cli_grant: None,
            local_bridge_authority_fingerprint: None,
            transport: DispatchCommandTransport::Tauri,
        }
    }

    pub fn local_bridge() -> Self {
        Self {
            vault_locked: false,
            space_grant_present: false,
            cli_session: Some(CliSessionInfo {
                session_id: "session".to_string(),
            }),
            cli_grant: None,
            local_bridge_authority_fingerprint: None,
            transport: DispatchCommandTransport::LocalBridge,
        }
    }

    pub fn tauri_for_runtime(runtime: &facets_runtime::FacetsRuntime) -> Self {
        let (state, _, _) = runtime.authority().presented_authority_snapshot();
        Self {
            vault_locked: state == LocalRuntimeState::Locked,
            space_grant_present: matches!(
                state,
                LocalRuntimeState::SpaceGranted
                    | LocalRuntimeState::LocalStoreOpen
                    | LocalRuntimeState::SyncEnrolled
                    | LocalRuntimeState::RuntimeMaterialReady
                    | LocalRuntimeState::Paused
                    | LocalRuntimeState::Offline
            ),
            cli_session: None,
            cli_grant: None,
            local_bridge_authority_fingerprint: None,
            transport: DispatchCommandTransport::Tauri,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DispatchRequirementBlockedState {
    VaultLocked,
    SpaceGrantRequired,
    CliGrantRequired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DispatchRequirementDeniedReason {
    UnknownCommand,
    TransportNotAllowed,
    CliSessionRequired,
    CliGrantInsufficient,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "reason", rename_all = "kebab-case")]
pub enum DispatchRequirementEvalResult {
    Allowed,
    Blocked(DispatchRequirementBlockedState),
    Denied(DispatchRequirementDeniedReason),
}

pub fn evaluate_requirements(
    requirements: &CommandRequirements,
    transports: &[DispatchCommandTransport],
    ctx: &RuntimeContext,
) -> DispatchRequirementEvalResult {
    if !transports.contains(&ctx.transport) {
        return DispatchRequirementEvalResult::Denied(
            DispatchRequirementDeniedReason::TransportNotAllowed,
        );
    }

    if requirements.vault == VaultRequirement::Unlocked && ctx.vault_locked {
        return DispatchRequirementEvalResult::Blocked(
            DispatchRequirementBlockedState::VaultLocked,
        );
    }

    if ctx.transport == DispatchCommandTransport::LocalBridge {
        if ctx.cli_session.is_none() {
            return DispatchRequirementEvalResult::Denied(
                DispatchRequirementDeniedReason::CliSessionRequired,
            );
        }

        if let CliGrantRequirement::Required(required) = &requirements.cli_grant {
            let Some(grant) = &ctx.cli_grant else {
                return DispatchRequirementEvalResult::Blocked(
                    DispatchRequirementBlockedState::CliGrantRequired,
                );
            };
            if !required
                .iter()
                .all(|capability| grant.capabilities.contains(capability))
            {
                return DispatchRequirementEvalResult::Denied(
                    DispatchRequirementDeniedReason::CliGrantInsufficient,
                );
            }
        }
    }

    if requirements.space_grant == SpaceGrantRequirement::Required && !ctx.space_grant_present {
        return DispatchRequirementEvalResult::Blocked(
            DispatchRequirementBlockedState::SpaceGrantRequired,
        );
    }

    DispatchRequirementEvalResult::Allowed
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn command_requirements_serde_round_trip() {
        let requirements = CommandRequirements {
            vault: VaultRequirement::Unlocked,
            space_grant: SpaceGrantRequirement::Required,
            cli_grant: CliGrantRequirement::Required(vec![CliGrantCapability::Read]),
            interaction: InteractionPolicy::CanPrompt,
        };

        let value = serde_json::to_value(&requirements).unwrap();
        assert_eq!(
            value,
            json!({
                "vault": "unlocked",
                "space_grant": "required",
                "cli_grant": {
                    "kind": "required",
                    "capabilities": ["read"]
                },
                "interaction": "can-prompt"
            })
        );
        assert_eq!(
            serde_json::from_value::<CommandRequirements>(value).unwrap(),
            requirements
        );
    }

    #[test]
    fn evaluates_security_relevant_requirement_combinations() {
        let mut ctx = RuntimeContext::local_bridge();
        let transports = [
            DispatchCommandTransport::Tauri,
            DispatchCommandTransport::LocalBridge,
        ];

        let requires_unlocked = CommandRequirements {
            vault: VaultRequirement::Unlocked,
            ..CommandRequirements::default()
        };
        ctx.vault_locked = true;
        assert_eq!(
            evaluate_requirements(&requires_unlocked, &transports, &ctx),
            DispatchRequirementEvalResult::Blocked(DispatchRequirementBlockedState::VaultLocked)
        );

        ctx.vault_locked = false;
        let requires_read = CommandRequirements {
            vault: VaultRequirement::Unlocked,
            cli_grant: CliGrantRequirement::Required(vec![CliGrantCapability::Read]),
            ..CommandRequirements::default()
        };
        assert_eq!(
            evaluate_requirements(&requires_read, &transports, &ctx),
            DispatchRequirementEvalResult::Blocked(
                DispatchRequirementBlockedState::CliGrantRequired
            )
        );

        ctx.cli_grant = Some(CliGrantInfo {
            capabilities: vec![CliGrantCapability::Status],
        });
        assert_eq!(
            evaluate_requirements(&requires_read, &transports, &ctx),
            DispatchRequirementEvalResult::Denied(
                DispatchRequirementDeniedReason::CliGrantInsufficient
            )
        );

        assert_eq!(
            evaluate_requirements(&requires_read, &[DispatchCommandTransport::Tauri], &ctx),
            DispatchRequirementEvalResult::Denied(
                DispatchRequirementDeniedReason::TransportNotAllowed
            )
        );

        ctx.cli_grant = Some(CliGrantInfo {
            capabilities: vec![CliGrantCapability::Read],
        });
        assert_eq!(
            evaluate_requirements(&requires_read, &transports, &ctx),
            DispatchRequirementEvalResult::Allowed
        );
    }
}
