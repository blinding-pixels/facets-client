use crate::{NewShellMutationLedgerEntry, QuickThought, StoreError};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait QuickThoughtsStore: Send {
    fn list_quick_thoughts(&mut self) -> Result<Vec<QuickThought>, StoreError>;

    fn capture_quick_thought_with_shell_mutation(
        &mut self,
        thought: QuickThought,
        mutation: NewShellMutationLedgerEntry,
    ) -> Result<(), StoreError>;

    fn dismiss_quick_thought_with_shell_mutation(
        &mut self,
        thought_id: &str,
        dismissed_at: &str,
        mutation: NewShellMutationLedgerEntry,
    ) -> Result<(), StoreError>;

    fn merge_quick_thoughts(&mut self, thoughts: Vec<QuickThought>) -> Result<u64, StoreError>;
}
}
