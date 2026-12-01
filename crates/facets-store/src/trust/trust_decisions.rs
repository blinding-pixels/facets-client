use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::StoreError;

const TRUST_DECISIONS_CONTENTS_VERSION: u32 = 1;
const TRUST_DECISIONS_MAX: usize = 4096;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrustDecision {
    pub account_id: String,
    pub binding_public_key_hex: String,
    pub authority_generation: u64,
    pub verified: bool,
    pub quarantined_keys: BTreeSet<String>,
}

impl std::fmt::Debug for TrustDecision {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TrustDecision")
            .field("account_id", &self.account_id)
            .field("binding_public_key_hex", &self.binding_public_key_hex)
            .field("authority_generation", &self.authority_generation)
            .field("verified", &self.verified)
            .field("quarantined_key_count", &self.quarantined_keys.len())
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrustDecisionsContents {
    pub version: u32,
    pub decisions: Vec<TrustDecision>,
}

impl Default for TrustDecisionsContents {
    fn default() -> Self {
        Self::from_decisions([])
    }
}

fn merged(known: TrustDecision, other: TrustDecision) -> TrustDecision {
    let mut quarantined_keys = known.quarantined_keys.clone();
    quarantined_keys.extend(other.quarantined_keys.iter().cloned());
    let same_key = known.binding_public_key_hex == other.binding_public_key_hex;
    let (winner, loser) = if (other.authority_generation, &other.binding_public_key_hex)
        > (known.authority_generation, &known.binding_public_key_hex)
    {
        (other, known)
    } else {
        (known, other)
    };
    TrustDecision {
        verified: winner.verified || (same_key && loser.verified),
        quarantined_keys,
        ..winner
    }
}

impl TrustDecisionsContents {
    pub fn from_decisions(decisions: impl IntoIterator<Item = TrustDecision>) -> Self {
        let mut by_account = BTreeMap::<String, TrustDecision>::new();
        for decision in decisions {
            let entry = match by_account.remove(&decision.account_id) {
                Some(known) => merged(known, decision),
                None => decision,
            };
            by_account.insert(entry.account_id.clone(), entry);
        }
        Self {
            version: TRUST_DECISIONS_CONTENTS_VERSION,
            decisions: by_account.into_values().collect(),
        }
    }

    pub fn union(&self, other: &Self) -> Self {
        Self::from_decisions(self.decisions.iter().chain(&other.decisions).cloned())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let decoded: Self = serde_json::from_slice(bytes)?;
        if decoded.version != TRUST_DECISIONS_CONTENTS_VERSION
            || decoded.decisions.len() > TRUST_DECISIONS_MAX
            || decoded
                .decisions
                .iter()
                .any(|decision| decision.account_id.trim().is_empty())
        {
            return Err(serde::de::Error::custom("invalid trust decisions"));
        }
        Ok(Self::from_decisions(decoded.decisions))
    }

    pub fn decision(&self, account_id: &str) -> Option<&TrustDecision> {
        self.decisions
            .iter()
            .find(|decision| decision.account_id == account_id)
    }
}

impl TrustDecision {
    pub fn verifies(&self, binding_public_key: &[u8]) -> bool {
        self.verified && self.binding_public_key_hex == key_hex(binding_public_key)
    }

    pub fn quarantined(&self) -> bool {
        !self.quarantined_keys.is_empty()
    }
}

pub(crate) fn key_hex(key: &[u8]) -> String {
    key.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn key_from_hex(text: &str) -> Option<Vec<u8>> {
    if text.is_empty() || text.len() % 2 != 0 {
        return None;
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| Some((hex_digit(pair[0])? << 4) | hex_digit(pair[1])?))
        .collect()
}

pub(crate) fn held_trust_decisions_in_connection(
    connection: &Connection,
) -> Result<TrustDecisionsContents, StoreError> {
    match crate::account_record_contents_sql::load_account_record_contents_from_connection(
        connection,
        facets_crypto::AccountSealedRecordKind::TrustDecisions,
    )? {
        Some(held) => TrustDecisionsContents::decode(held.as_bytes())
            .map_err(|_| StoreError::InvalidLocalAccountState),
        None => Ok(TrustDecisionsContents::default()),
    }
}

pub(crate) fn trust_decisions_from_pins_in_connection(
    connection: &Connection,
    owner_account_subject: &str,
) -> Result<TrustDecisionsContents, StoreError> {
    let mut statement = connection.prepare(
        r#"
        SELECT subject_account_id, account_binding_public_key,
               last_accepted_authority_generation, trust_source, status
        FROM trust_pin_entries
        WHERE owner_account_subject = ?1
          AND (trust_source = 'manually-verified' OR status = 'quarantined')
        ORDER BY append_sequence
        "#,
    )?;
    let rows = statement.query_map(params![owner_account_subject], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Vec<u8>>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;
    let mut decisions = Vec::new();
    for row in rows {
        let (account_id, key, generation, source, status) = row?;
        let key = key_hex(&key);
        let quarantined = status == "quarantined";
        decisions.push(TrustDecision {
            account_id,
            binding_public_key_hex: if quarantined {
                String::new()
            } else {
                key.clone()
            },
            authority_generation: if quarantined {
                0
            } else {
                u64::try_from(generation).unwrap_or(0)
            },
            verified: !quarantined && source == "manually-verified",
            quarantined_keys: if quarantined {
                BTreeSet::from([key])
            } else {
                BTreeSet::new()
            },
        });
    }
    Ok(TrustDecisionsContents::from_decisions(decisions))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decision(account: &str, key: &str, generation: u64, verified: bool) -> TrustDecision {
        TrustDecision {
            account_id: account.to_string(),
            binding_public_key_hex: key.to_string(),
            authority_generation: generation,
            verified,
            quarantined_keys: BTreeSet::new(),
        }
    }

    #[test]
    fn a_merge_gives_the_same_decisions_whichever_side_arrives_first() {
        let mut quarantine = decision("bob", "", 0, false);
        quarantine.quarantined_keys.insert("forged".to_string());
        let cases = [
            (
                decision("bob", "k1", 1, true),
                decision("bob", "k1", 2, false),
            ),
            (
                decision("bob", "k1", 1, true),
                decision("bob", "k2", 1, false),
            ),
            (decision("bob", "k1", 3, false), quarantine.clone()),
        ];
        for (left, right) in cases {
            let a = TrustDecisionsContents::from_decisions([left.clone(), right.clone()]);
            let b = TrustDecisionsContents::from_decisions([right, left]);
            assert_eq!(a, b);
            assert_eq!(a, a.union(&a));
        }
    }

    #[test]
    fn a_verification_holds_for_the_same_key_across_a_recovery_and_not_for_another_key() {
        let merged = TrustDecisionsContents::from_decisions([
            decision("bob", "6b6579", 1, true),
            decision("bob", "6b6579", 2, false),
        ]);
        let bob = merged.decision("bob").expect("bob");
        assert_eq!(bob.authority_generation, 2);
        assert!(bob.verifies(b"key"));
        assert!(!bob.verifies(b"other key"));
        let rekeyed = TrustDecisionsContents::from_decisions([
            decision("bob", "6b6579", 1, true),
            decision("bob", "6f74686572", 2, false),
        ]);
        assert!(!rekeyed.decision("bob").expect("bob").verifies(b"key"));
    }

    #[test]
    fn a_quarantine_is_never_dropped_by_a_later_or_verified_decision() {
        let mut quarantine = decision("bob", "", 0, false);
        quarantine.quarantined_keys.insert("forged".to_string());
        let merged =
            TrustDecisionsContents::from_decisions([quarantine, decision("bob", "k1", 9, true)]);
        assert!(merged.decision("bob").expect("bob").quarantined());
    }

    #[test]
    fn decoding_refuses_another_version_and_an_empty_account() {
        let good = TrustDecisionsContents::from_decisions([decision("bob", "k", 1, true)]);
        let mut other_version = good.clone();
        other_version.version = 2;
        let mut empty = good.clone();
        empty.decisions[0].account_id = " ".to_string();
        for refused in [other_version, empty] {
            assert!(
                TrustDecisionsContents::decode(&serde_json::to_vec(&refused).expect("encode"))
                    .is_err()
            );
        }
        assert_eq!(
            TrustDecisionsContents::decode(&serde_json::to_vec(&good).expect("encode"))
                .expect("decode"),
            good
        );
    }
}
