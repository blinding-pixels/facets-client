use crate::StoreError;
use crate::{NewShellMutationLedgerEntry, ShellMutationRequest, StoredShellMutationLedgerEntry};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait ShellMutationLedgerStore: Send {
    fn load_shell_mutation_replay(
        &mut self,
        request: &ShellMutationRequest,
    ) -> Result<Option<StoredShellMutationLedgerEntry>, StoreError>;

    fn record_host_mutation_ledger_entry(
        &mut self,
        mutation: NewShellMutationLedgerEntry,
    ) -> Result<StoredShellMutationLedgerEntry, StoreError>;
}
}
