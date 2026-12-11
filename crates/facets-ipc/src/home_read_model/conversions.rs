use facets_store::AccountNotification;
use serde::Deserialize;

use crate::OpaqueStoreErrorDto;

use super::dto::*;

impl TryFrom<AccountNotification> for HomeReadModelNotificationDto {
    type Error = OpaqueStoreErrorDto;

    fn try_from(row: AccountNotification) -> Result<Self, Self::Error> {
        let summary: HomeReadModelNotificationSummaryDto = from_json_string(&row.summary_json)?;
        let target = notification_target(row.space_id.as_ref(), summary.route_path.as_deref());
        Ok(Self {
            notification_id: row.notification_id,
            space_id: row.space_id,
            reason: HomeReadModelNotificationReasonDto::ALL
                .into_iter()
                .find(|reason| {
                    reason.as_str() == row.reason
                })
                .ok_or_else(|| {
                    crate::errors::opaque_store_host_fault(
                        facets_runtime::RuntimeDiagnosticErrorClass::INVALID_READ_MODEL_JSON,
                    )
                })?,
            entity_kind: row.entity_kind,
            entity_id: row.entity_id,
            summary,
            target,
            notification_scope: match row.notification_scope.as_str() {
                "local" => HomeReadModelNotificationScopeDto::Local,
                "network" => HomeReadModelNotificationScopeDto::Network,
                _ => {
                    return Err(crate::errors::opaque_store_host_fault(facets_runtime::RuntimeDiagnosticErrorClass::INVALID_READ_MODEL_NOTIFICATION_SCOPE))
                }
            },
            read_at: row.read_at,
            created_at: row.created_at,
        })
    }
}

pub(crate) fn query_home_read_model_response(
    home: facets_runtime::HomeRead,
) -> Result<QueryHomeReadModelResponseDto, OpaqueStoreErrorDto> {
    Ok(QueryHomeReadModelResponseDto {
        notifications: home
            .notifications
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<Vec<_>, _>>()?,
        quick_thoughts: home
            .quick_thoughts
            .into_iter()
            .map(|thought| QuickThoughtDto {
                thought_id: thought.thought_id,
                text: thought.text,
                created_at: thought.created_at,
            })
            .collect(),
    })
}

pub(crate) fn notification_target(
    space_id: Option<&facets_sync::SpaceId>,
    route_path: Option<&str>,
) -> Option<HomeReadModelNotificationTargetDto> {
    let (path, query) = route_path
        .map(|path| path.split_once('?').unwrap_or((path, "")))
        .unzip();
    let query_value = |key: &str| {
        query?.split('&').find_map(|pair| {
            let (name, value) = pair.split_once('=')?;
            (name == key && !value.is_empty()).then(|| value.to_string())
        })
    };
    let route = path.and_then(|path| path.strip_prefix("/spaces/"));
    let mut segments = route.into_iter().flat_map(|route| route.split('/'));
    let routed_space_id = segments.next().filter(|segment| !segment.is_empty());
    let source_project_id = match (segments.next(), segments.next()) {
        (Some("projects"), Some(project)) if !project.is_empty() => Some(project.to_string()),
        _ => None,
    };
    let space_id = space_id
        .cloned()
        .or_else(|| routed_space_id.map(facets_sync::SpaceId::from))?;
    Some(HomeReadModelNotificationTargetDto {
        space_id,
        source_project_id,
        surface: query_value("surface"),
        item_id: query_value("itemId"),
    })
}

fn from_json_string<T: for<'de> Deserialize<'de>>(value: &str) -> Result<T, OpaqueStoreErrorDto> {
    serde_json::from_str(value).map_err(|_| {
        crate::errors::opaque_store_host_fault(
            facets_runtime::RuntimeDiagnosticErrorClass::INVALID_READ_MODEL_JSON,
        )
    })
}
