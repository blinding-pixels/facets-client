use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AccountDeletionStep {
    Status,
    Start,
    Delete,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountDeletionRequest {
    pub facets_account_id: String,
    pub client_mutation_id: String,
    pub step: AccountDeletionStep,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AccountDeletionOutcome {
    Started,
    UploadsOutstanding,
    InOpenSpaces,
    Deleted,
    NotDeleted,
    NoAccount,
    SignedOut,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountDeletionResponse {
    pub outcome: AccountDeletionOutcome,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SoloOwnedSpace {
    pub scope_id: String,
    pub current_epoch: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SoloOwnedSpacesResponse {
    pub spaces: Vec<SoloOwnedSpace>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloseSoloOwnedSpaceRequest {
    pub notice: facets_crypto::SignedScopeClosedNotice,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloseSoloOwnedSpaceResponse {
    pub closed: bool,
}
