use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const ACCOUNT_INVITES_CONTENTS_VERSION: u32 = 1;
const ACCOUNT_INVITES_MAX: usize = 256;
pub const ACCOUNT_INVITE_EXPIRED_RETENTION_MS: u64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountInviteEntry {
    pub invite_id: String,
    pub space_id: String,
    pub role: facets_sync::SpaceRole,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub inviter_participant_id: String,
    pub inviter_device_id: String,
    pub inviter_device_binding_id: String,
    pub recipient_claim_handle: String,
    pub inviter_display_name: Option<String>,
    pub expires_at_unix_ms: u64,
    pub envelope_base64: String,
    pub state: AccountInviteState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccountInviteState {
    Open,
    PreAdmitted,
    Accepted,
    Ended,
}

pub fn invite_relay_envelope_upload_id(invite_id: &str) -> String {
    format!("invite-relay-package:envelope:{invite_id}")
}

impl AccountInviteEntry {
    pub fn sibling_invite(
        &self,
        account_subject: &str,
    ) -> Result<
        (
            facets_store::NewInviteAuthorityRecord,
            facets_store::NewInviteRelayPackageUpload,
        ),
        facets_store::InviteAdmissionError,
    > {
        let package_bytes = self
            .envelope_bytes()
            .map_err(facets_store::InviteAdmissionError::InviteInvalidDeliveredInviteMaterial)?;
        let space_id = facets_sync::SpaceId::from(self.space_id.as_str());
        let mut record = facets_store::NewInviteAuthorityRecord {
            invite_id: self.invite_id.clone(),
            space_id: space_id.clone(),
            role: self.role,
            accepted_epoch: self.accepted_epoch,
            authority_event_id: self.authority_event_id.clone(),
            canonical_payload_hash: String::new(),
            invite_state: facets_store::InviteState::Pending,
            inviter_binding: facets_store::InviterAuthorityBinding {
                space_id,
                participant_id: self.inviter_participant_id.clone(),
                device_id: self.inviter_device_id.clone(),
                device_binding_id: self.inviter_device_binding_id.clone(),
                account_subject: account_subject.to_string(),
                accepted_epoch: self.accepted_epoch,
            },
            actor_binding: facets_store::AuthorityActorBinding {
                participant_id: self.inviter_participant_id.clone(),
                device_id: self.inviter_device_id.clone(),
                device_binding_id: self.inviter_device_binding_id.clone(),
                account_subject: account_subject.to_string(),
            },
            delegation_authority_event_id: None,
            expected_joiner_bootstrap_control_event_id: None,
            intended_recipient_binding: facets_store::IntendedRecipientBinding {
                account_subject: None,
                claim_handle: Some(self.recipient_claim_handle.clone()),
            },
            expires_at_unix_ms: self.expires_at_unix_ms,
            claimed_at_unix_ms: None,
            claimed_by_participant_id: None,
            claimed_by_device_id: None,
            claimed_by_device_binding_id: None,
            claimed_by_device_signing_public_key: None,
            key_package_bytes: None,
            claimant_identity_assertion_bytes: None,
        };
        record.canonical_payload_hash =
            facets_store::invite_record_canonical_payload_hash(&record)?;
        let envelope = facets_store::NewInviteRelayPackageUpload {
            upload_id: invite_relay_envelope_upload_id(&self.invite_id),
            package_kind: facets_store::InviteRelayPackageUploadKind::Envelope,
            invite_id: self.invite_id.clone(),
            recipient_claim_handle: Some(self.recipient_claim_handle.clone()),
            inviter_display_name: self.inviter_display_name.clone(),
            package_bytes,
        };
        Ok((record, envelope))
    }

    pub fn invitee_participant_id<H>(
        &self,
        host: &H,
    ) -> Result<Option<String>, facets_crypto::DeliveredInviteMaterialError>
    where
        H: crate::runtime_capabilities::RuntimeInvitedParticipantDerivation + ?Sized,
    {
        let package =
            facets_crypto::parse_delivered_invite_envelope_package(&self.envelope_bytes()?)?;
        Ok((package.envelope_id == self.invite_id)
            .then(|| host.invited_participant_id(&package.member_registration_token))
            .flatten())
    }

    fn envelope_bytes(&self) -> Result<Vec<u8>, facets_crypto::DeliveredInviteMaterialError> {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD
            .decode(&self.envelope_base64)
            .map_err(|_| facets_crypto::DeliveredInviteMaterialError::MalformedEncoding)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountInvitesContents {
    pub version: u32,
    pub invites: Vec<AccountInviteEntry>,
}

impl Default for AccountInvitesContents {
    fn default() -> Self {
        Self::from_entries([])
    }
}

impl AccountInvitesContents {
    pub fn from_entries(entries: impl IntoIterator<Item = AccountInviteEntry>) -> Self {
        let mut by_id = BTreeMap::<String, AccountInviteEntry>::new();
        for entry in entries {
            match by_id.get_mut(&entry.invite_id) {
                Some(known) => known.state = known.state.max(entry.state),
                None => {
                    by_id.insert(entry.invite_id.clone(), entry);
                }
            }
        }
        Self {
            version: ACCOUNT_INVITES_CONTENTS_VERSION,
            invites: by_id.into_values().collect(),
        }
    }

    pub fn awaiting_pre_admitted_acceptance<S, H>(
        &self,
        store: &mut S,
        space_id: Option<&facets_sync::SpaceId>,
        host: &H,
    ) -> Result<
        Vec<(
            &AccountInviteEntry,
            facets_store::StoredSpaceMemberAuthorityRecord,
        )>,
        facets_store::StoreError,
    >
    where
        S: facets_store::SpaceCapabilityStore + ?Sized,
        H: crate::runtime_capabilities::RuntimeInvitedParticipantDerivation + ?Sized,
    {
        let mut awaiting = Vec::new();
        for entry in self.invites.iter().filter(|entry| {
            matches!(
                entry.state,
                AccountInviteState::PreAdmitted | AccountInviteState::Ended
            )
        }) {
            let entry_space_id = facets_sync::SpaceId::from(entry.space_id.as_str());
            if space_id.is_some_and(|space_id| *space_id != entry_space_id) {
                continue;
            }
            let Some(participant_id) = entry.invitee_participant_id(host).map_err(
                facets_store::StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial,
            )?
            else {
                continue;
            };
            if let Some(seat) = store
                .load_space_member_authority_record(&entry_space_id, &participant_id)?
                .filter(|seat| seat.awaits_acceptance())
            {
                awaiting.push((entry, seat));
            }
        }
        Ok(awaiting)
    }

    pub fn open_in_space<S, H>(
        &self,
        store: &mut S,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
        host: &H,
    ) -> Result<Vec<&AccountInviteEntry>, facets_store::StoreError>
    where
        S: facets_store::SpaceCapabilityStore + ?Sized,
        H: crate::runtime_capabilities::RuntimeInvitedParticipantDerivation + ?Sized,
    {
        let mut open = self
            .awaiting_pre_admitted_acceptance(store, Some(space_id), host)?
            .into_iter()
            .map(|(entry, _)| entry)
            .filter(|entry| entry.state == AccountInviteState::PreAdmitted)
            .collect::<Vec<_>>();
        open.extend(self.invites.iter().filter(|entry| {
            entry.state == AccountInviteState::Open
                && entry.space_id == space_id.as_str()
                && entry.expires_at_unix_ms > now_unix_ms
        }));
        Ok(open)
    }

    pub fn union_at(&self, other: &Self, now_unix_ms: u64) -> Self {
        let kept_after = now_unix_ms.saturating_sub(ACCOUNT_INVITE_EXPIRED_RETENTION_MS);
        let mut merged = Self::from_entries(
            self.invites
                .iter()
                .chain(&other.invites)
                .filter(|entry| entry.expires_at_unix_ms > kept_after)
                .cloned(),
        );
        if merged.invites.len() > ACCOUNT_INVITES_MAX {
            let mut by_keep_order = merged.invites.clone();
            by_keep_order.sort_by_key(|entry| {
                (
                    entry.state != AccountInviteState::Ended,
                    entry.expires_at_unix_ms,
                )
            });
            let dropped = by_keep_order
                .iter()
                .take(by_keep_order.len() - ACCOUNT_INVITES_MAX)
                .map(|entry| entry.invite_id.clone())
                .collect::<std::collections::BTreeSet<_>>();
            merged
                .invites
                .retain(|entry| !dropped.contains(&entry.invite_id));
        }
        merged
    }
}

impl super::account_sealed_record_contract::AccountRecordContents for AccountInvitesContents {
    const KIND: facets_crypto::AccountSealedRecordKind =
        facets_crypto::AccountSealedRecordKind::Invites;

    fn union(&self, other: &Self) -> Self {
        self.union_at(
            other,
            facets_clock_entropy::positive_unix_time_ms().unwrap_or(0),
        )
    }

    fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let decoded: Self = serde_json::from_slice(bytes)?;
        if decoded.version != ACCOUNT_INVITES_CONTENTS_VERSION
            || decoded.invites.len() > ACCOUNT_INVITES_MAX
            || decoded
                .invites
                .iter()
                .any(|entry| entry.invite_id.trim().is_empty() || entry.space_id.trim().is_empty())
        {
            return Err(serde::de::Error::custom("invalid account invites"));
        }
        Ok(Self::from_entries(decoded.invites))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime_foundation::account_sealed_record_contract::AccountRecordContents;

    fn entry(invite_id: &str, expires_at_unix_ms: u64, ended: bool) -> AccountInviteEntry {
        AccountInviteEntry {
            invite_id: invite_id.to_string(),
            space_id: "space-1".to_string(),
            role: facets_sync::SpaceRole::Member,
            accepted_epoch: 2,
            authority_event_id: "event-1".to_string(),
            inviter_participant_id: "participant-alice".to_string(),
            inviter_device_id: "spacedevice-mac".to_string(),
            inviter_device_binding_id: "device-mac".to_string(),
            recipient_claim_handle: "email:bob@example.invalid".to_string(),
            inviter_display_name: None,
            expires_at_unix_ms,
            envelope_base64: "ZW52ZWxvcGU".to_string(),
            state: if ended {
                AccountInviteState::Ended
            } else {
                AccountInviteState::Open
            },
        }
    }

    #[test]
    fn a_merge_is_order_free_and_an_ended_invite_stays_ended() {
        let now = 10 * ACCOUNT_INVITE_EXPIRED_RETENTION_MS;
        let open = AccountInvitesContents::from_entries([entry("invite-1", now + 1, false)]);
        let ended = AccountInvitesContents::from_entries([entry("invite-1", now + 1, true)]);
        assert_eq!(open.union_at(&ended, now), ended.union_at(&open, now));
        assert_eq!(
            open.union_at(&ended, now).invites[0].state,
            AccountInviteState::Ended
        );
        assert_eq!(open.union_at(&open, now), open);
    }

    #[test]
    fn a_merge_never_keeps_more_invites_than_a_record_can_hold_and_drops_ended_ones_first() {
        let now = 10 * ACCOUNT_INVITE_EXPIRED_RETENTION_MS;
        let open =
            (0..ACCOUNT_INVITES_MAX).map(|index| entry(&format!("open-{index}"), now + 1, false));
        let ended = entry("ended", now + 2, true);
        let merged = AccountInvitesContents::from_entries(open)
            .union_at(&AccountInvitesContents::from_entries([ended]), now);
        assert_eq!(merged.invites.len(), ACCOUNT_INVITES_MAX);
        assert!(merged
            .invites
            .iter()
            .all(|invite| invite.invite_id != "ended"));
        assert!(AccountInvitesContents::decode(&merged.encode().expect("encode")).is_ok());
    }

    #[test]
    fn an_invite_expired_past_the_retention_window_drops_out_and_a_recent_one_stays() {
        let now = 10 * ACCOUNT_INVITE_EXPIRED_RETENTION_MS;
        let contents = AccountInvitesContents::from_entries([
            entry(
                "long-gone",
                now - ACCOUNT_INVITE_EXPIRED_RETENTION_MS - 1,
                true,
            ),
            entry("just-expired", now - 1, true),
        ]);
        let merged = contents.union_at(&AccountInvitesContents::default(), now);
        assert_eq!(
            merged
                .invites
                .iter()
                .map(|invite| invite.invite_id.as_str())
                .collect::<Vec<_>>(),
            vec!["just-expired"]
        );
    }

    fn carrying(invite_id: &str, envelope_id: &str) -> (AccountInviteEntry, String) {
        let root = facets_crypto::LocalRootSecret::from_bytes(vec![7; 32]).expect("root");
        let token = facets_crypto::space_member_registration_token(&root, envelope_id);
        let package = facets_crypto::encode_delivered_invite_envelope_package(
            &facets_crypto::DeliveredInviteEnvelopePackage {
                signed_invite_envelope_bytes: vec![1; 8],
                envelope_id: envelope_id.to_string(),
                recipient_claim_handle: "email:bob@example.invalid".to_string(),
                claim_secret_preimage: vec![2; 32],
                member_registration_token: token.to_vec(),
                expires_at_unix_ms: 5,
                lifecycle_state: facets_crypto::InviteEnvelopeLifecycleState::Pending,
                consumed_at_unix_ms: None,
                revoked_at_unix_ms: None,
                inviter_wake_address: None,
            },
        )
        .expect("envelope package");
        let mut carried = entry(invite_id, 5, false);
        carried.envelope_base64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, package);
        (
            carried,
            facets_crypto::invited_space_participant_id(token.as_ref()).expect("participant"),
        )
    }

    struct CryptoDerivation;

    impl crate::runtime_capabilities::RuntimeInvitedParticipantDerivation for CryptoDerivation {
        fn invited_participant_id(&self, member_registration_token: &[u8]) -> Option<String> {
            facets_crypto::invited_space_participant_id(member_registration_token)
        }
    }

    #[test]
    fn an_entry_names_the_seat_its_envelope_admitted_and_no_other() {
        let (carried, admitted) = carrying("invite-1", "invite-1");
        assert_eq!(
            carried.invitee_participant_id(&CryptoDerivation),
            Ok(Some(admitted))
        );
        let (moved, _) = carrying("invite-2", "invite-1");
        assert_eq!(
            moved.invitee_participant_id(&CryptoDerivation),
            Ok(None),
            "an envelope carried under another invite names no seat"
        );
        assert_eq!(
            entry("invite-1", 5, false).invitee_participant_id(&CryptoDerivation),
            Err(facets_crypto::DeliveredInviteMaterialError::MalformedEncoding)
        );
    }

    #[test]
    fn decoding_refuses_another_version_and_an_empty_invite_id() {
        let good = AccountInvitesContents::from_entries([entry("invite-1", 5, false)]);
        let mut other_version = good.clone();
        other_version.version = 2;
        let mut empty = good.clone();
        empty.invites[0].invite_id = " ".to_string();
        for refused in [other_version, empty] {
            assert!(AccountInvitesContents::decode(&refused.encode().expect("encode")).is_err());
        }
        assert_eq!(
            AccountInvitesContents::decode(&good.encode().expect("encode")).expect("decode"),
            good
        );
    }
}
