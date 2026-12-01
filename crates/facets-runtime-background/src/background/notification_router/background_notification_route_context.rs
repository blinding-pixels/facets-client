#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundNotificationRoute {
    pub notification_id: String,
    pub route_path: String,
    pub space_id: Option<facets_sync::SpaceId>,
}

pub(super) const BACKGROUND_NOTIFICATION_CONTEXT_RETRY_LIMIT: usize = 4;
