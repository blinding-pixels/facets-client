use crate::*;
use facets_runtime_invites::account_invite_obligations::*;

impl FacetsRuntime {
    pub(crate) fn run_account_invite_obligations(&self) -> AccountInviteObligationsReport {
        self.invites().run_account_invite_obligations()
    }
}
