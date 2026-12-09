use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionState {
    Pending,
    Completed,
    Declined,
    Expired,
    Cancelled,
    Unavailable,
}

impl InteractionState {
    pub fn is_terminal(self) -> bool {
        !matches!(self, Self::Pending)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Completed => "completed",
            Self::Declined => "declined",
            Self::Expired => "expired",
            Self::Cancelled => "cancelled",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionKind {
    Unlock,
    Grant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeInteractionRecord {
    pub id: String,
    pub kind: InteractionKind,
    pub state: InteractionState,
    pub created_at: Instant,
    pub expires_at: Instant,
    pub bound_to_session: String,
    pub underlying_action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InteractionError {
    Missing,
    Terminal,
    InvalidTransition,
}

#[derive(Default)]
pub struct InteractionStore {
    interactions: Mutex<HashMap<String, BridgeInteractionRecord>>,
}

impl InteractionStore {
    pub fn get(&self, id: &str) -> Option<BridgeInteractionRecord> {
        self.interactions
            .lock()
            .expect("interaction store should not be poisoned")
            .get(id)
            .cloned()
    }

    pub fn create_or_get_pending_for_action(
        &self,
        id: String,
        kind: InteractionKind,
        timeout: Duration,
        session_id: String,
        underlying_action: String,
    ) -> (BridgeInteractionRecord, bool) {
        let mut interactions = self
            .interactions
            .lock()
            .expect("interaction store should not be poisoned");
        if let Some(interaction) = interactions
            .values()
            .find(|interaction| {
                interaction.underlying_action == underlying_action
                    && interaction.bound_to_session == session_id
                    && interaction.state == InteractionState::Pending
            })
            .cloned()
        {
            return (interaction, false);
        }

        let first_for_action = !interactions.values().any(|interaction| {
            interaction.underlying_action == underlying_action
                && interaction.state == InteractionState::Pending
        });
        let created_at = facets_clock_entropy::monotonic_now();
        let interaction = BridgeInteractionRecord {
            id: id.clone(),
            kind,
            state: InteractionState::Pending,
            created_at,
            expires_at: created_at + timeout,
            bound_to_session: session_id,
            underlying_action,
        };
        interactions.insert(id, interaction.clone());
        (interaction, first_for_action)
    }

    pub fn transition(
        &self,
        id: &str,
        next: InteractionState,
    ) -> Result<BridgeInteractionRecord, InteractionError> {
        if next == InteractionState::Pending {
            return Err(InteractionError::InvalidTransition);
        }
        let mut interactions = self
            .interactions
            .lock()
            .expect("interaction store should not be poisoned");
        let interaction = interactions.get_mut(id).ok_or(InteractionError::Missing)?;
        if interaction.state.is_terminal() {
            return Err(InteractionError::Terminal);
        }
        interaction.state = next;
        Ok(interaction.clone())
    }

    pub fn transition_action(&self, action: &str, next: InteractionState) -> usize {
        let mut count = 0;
        for interaction in self
            .interactions
            .lock()
            .expect("interaction store should not be poisoned")
            .values_mut()
        {
            if interaction.underlying_action == action && !interaction.state.is_terminal() {
                interaction.state = next;
                count += 1;
            }
        }
        count
    }

    pub fn expire_due(&self) -> usize {
        let now = facets_clock_entropy::monotonic_now();
        let mut count = 0;
        for interaction in self
            .interactions
            .lock()
            .expect("interaction store should not be poisoned")
            .values_mut()
        {
            if interaction.state == InteractionState::Pending && interaction.expires_at <= now {
                interaction.state = InteractionState::Expired;
                count += 1;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_and_invalid_transitions_are_enforced() {
        let store = InteractionStore::default();
        store.create_or_get_pending_for_action(
            "interaction-a".to_string(),
            InteractionKind::Unlock,
            Duration::from_secs(30),
            "session-a".to_string(),
            "unlock-a".to_string(),
        );
        assert_eq!(
            store
                .transition("interaction-a", InteractionState::Completed)
                .unwrap()
                .state,
            InteractionState::Completed
        );
        assert_eq!(
            store.transition("interaction-a", InteractionState::Declined),
            Err(InteractionError::Terminal)
        );
        assert_eq!(
            store.transition("interaction-a", InteractionState::Pending),
            Err(InteractionError::InvalidTransition)
        );
    }

    #[test]
    fn coalesced_action_transitions_all_pending_interactions() {
        let store = InteractionStore::default();
        for id in ["interaction-a", "interaction-b"] {
            store.create_or_get_pending_for_action(
                id.to_string(),
                InteractionKind::Grant,
                Duration::from_secs(30),
                format!("session-{id}"),
                "grant-a".to_string(),
            );
        }
        assert_eq!(
            store.transition_action("grant-a", InteractionState::Declined),
            2
        );
    }

    #[test]
    fn create_or_get_pending_for_action_reports_only_first_prompt_owner() {
        let store = InteractionStore::default();
        let (_, first) = store.create_or_get_pending_for_action(
            "interaction-a".to_string(),
            InteractionKind::Unlock,
            Duration::from_secs(30),
            "session-a".to_string(),
            "unlock".to_string(),
        );
        let (_, second) = store.create_or_get_pending_for_action(
            "interaction-b".to_string(),
            InteractionKind::Unlock,
            Duration::from_secs(30),
            "session-b".to_string(),
            "unlock".to_string(),
        );
        assert!(first);
        assert!(!second);
        for id in ["interaction-a", "interaction-b"] {
            assert_eq!(
                store.get(id).map(|interaction| interaction.state),
                Some(InteractionState::Pending)
            );
        }
    }

    #[test]
    fn expiry_marks_due_pending_interactions() {
        let store = InteractionStore::default();
        let (interaction, _) = store.create_or_get_pending_for_action(
            "interaction-a".to_string(),
            InteractionKind::Unlock,
            Duration::from_millis(0),
            "session-a".to_string(),
            "unlock-a".to_string(),
        );
        assert!(interaction.expires_at >= interaction.created_at);
        assert_eq!(store.expire_due(), 1);
    }
}
