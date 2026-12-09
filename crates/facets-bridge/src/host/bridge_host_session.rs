use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{DeclaredClientInfo, VerifiedPeerFacts};

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeAuthorizedSession {
    pub id: String,
    pub created_at_unix_ms: u64,
    pub expires_at_unix_ms: u64,
    pub peer: VerifiedPeerFacts,
    pub client: DeclaredClientInfo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    Missing,
    Expired,
    PeerMismatch,
    ClockUnavailable,
}

pub struct SessionStore {
    ttl: Duration,
    sessions: Mutex<HashMap<String, BridgeAuthorizedSession>>,
}

impl SessionStore {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    pub fn create(
        &self,
        peer: VerifiedPeerFacts,
        client: DeclaredClientInfo,
    ) -> Result<BridgeAuthorizedSession, SessionError> {
        self.create_at(peer, client, facets_clock_entropy::positive_unix_time_ms())
    }

    fn create_at(
        &self,
        peer: VerifiedPeerFacts,
        client: DeclaredClientInfo,
        now_unix_ms: Option<u64>,
    ) -> Result<BridgeAuthorizedSession, SessionError> {
        let now = now_unix_ms.ok_or(SessionError::ClockUnavailable)?;
        let id = format!(
            "session-{}-{}",
            std::process::id(),
            NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed)
        );
        let session = BridgeAuthorizedSession {
            id: id.clone(),
            created_at_unix_ms: now,
            expires_at_unix_ms: now + self.ttl.as_millis() as u64,
            peer,
            client,
        };
        self.sessions
            .lock()
            .expect("session store should not be poisoned")
            .insert(id, session.clone());
        Ok(session)
    }

    pub fn validate(
        &self,
        id: &str,
        peer: &VerifiedPeerFacts,
    ) -> Result<BridgeAuthorizedSession, SessionError> {
        self.validate_at(id, peer, facets_clock_entropy::positive_unix_time_ms())
    }

    fn validate_at(
        &self,
        id: &str,
        peer: &VerifiedPeerFacts,
        now_unix_ms: Option<u64>,
    ) -> Result<BridgeAuthorizedSession, SessionError> {
        let now_unix_ms = now_unix_ms.ok_or(SessionError::ClockUnavailable)?;
        let mut sessions = self
            .sessions
            .lock()
            .expect("session store should not be poisoned");
        let Some(session) = sessions.get(id).cloned() else {
            return Err(SessionError::Missing);
        };
        if session.expires_at_unix_ms <= now_unix_ms {
            sessions.remove(id);
            return Err(SessionError::Expired);
        }
        if &session.peer != peer {
            return Err(SessionError::PeerMismatch);
        }
        Ok(session)
    }

    #[cfg(test)]
    fn contains_session_for_tests(&self, id: &str) -> bool {
        self.sessions
            .lock()
            .expect("session store should not be poisoned")
            .contains_key(id)
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;
    use crate::current_process_peer_facts_for_tests;

    fn client() -> DeclaredClientInfo {
        DeclaredClientInfo {
            name: "test".to_string(),
            version: None,
        }
    }

    #[test]
    fn session_validation_binds_peer_facts() {
        let store = SessionStore::new(Duration::from_secs(30));
        let peer = current_process_peer_facts_for_tests();
        let session = store
            .create(peer.clone(), client())
            .expect("a readable clock should create the session");
        assert!(store.validate(&session.id, &peer).is_ok());

        let mut other_peer = peer;
        other_peer.uid += 1;
        assert_eq!(
            store.validate(&session.id, &other_peer),
            Err(SessionError::PeerMismatch)
        );
    }

    #[test]
    fn expired_session_is_rejected() {
        let store = SessionStore::new(Duration::from_millis(1));
        let peer = current_process_peer_facts_for_tests();
        let session = store
            .create(peer.clone(), client())
            .expect("a readable clock should create the session");
        thread::sleep(Duration::from_millis(5));
        assert_eq!(
            store.validate(&session.id, &peer),
            Err(SessionError::Expired)
        );
        assert!(
            !store.contains_session_for_tests(&session.id),
            "expired sessions should be pruned on validation failure"
        );
    }

    #[test]
    fn unreadable_clock_refuses_the_session() {
        let store = SessionStore::new(Duration::from_millis(1));
        let peer = current_process_peer_facts_for_tests();
        let session = store
            .create(peer.clone(), client())
            .expect("a readable clock should create the session");
        thread::sleep(Duration::from_millis(5));
        assert_eq!(
            store.validate_at(&session.id, &peer, None),
            Err(SessionError::ClockUnavailable),
            "an unreadable clock must refuse, not accept, an expired session"
        );
        assert_eq!(
            store.create_at(peer, client(), None),
            Err(SessionError::ClockUnavailable)
        );
        assert_eq!(
            store
                .sessions
                .lock()
                .expect("session store should not be poisoned")
                .len(),
            1,
            "a refused creation must not store a session"
        );
    }
}
