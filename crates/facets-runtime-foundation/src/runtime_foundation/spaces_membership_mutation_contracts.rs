#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseSpaceRequest {
    pub space_id: facets_sync::SpaceId,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveSpaceMemberRequest {
    pub space_id: facets_sync::SpaceId,
    pub member_id: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateSpaceMemberRoleRequest {
    pub space_id: facets_sync::SpaceId,
    pub member_id: String,
    pub role: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryMembershipActionRequest {
    pub space_id: facets_sync::SpaceId,
    pub action_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceMembershipMutationOutcome {
    Applied,
    Pending,
    Replayed,
}
