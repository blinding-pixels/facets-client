use crate::{InviteState, StoreError};
use rusqlite::{params, Connection, OptionalExtension};

pub(crate) enum InviteStateTransition<'a> {
    Supersede { include_pre_admitted: bool },
    SettlePreAdmittedAsClaimed,
    Expire,
    RevokePending,
    Cancel,
    RevokeWithWithdrawal { withdrawal_bytes: &'a [u8] },
    SpaceClosedBeforeJoin,
    SentToOldDevice,
}

const SUPERSEDABLE: &str = "(invite_state = 'pending'
     OR (invite_state = 'denied' AND admission_rejection_bytes IS NULL)
     OR (invite_state = 'claimed' AND membership_active_observed_at_unix_ms IS NULL))";

const SUPERSEDABLE_WITH_PRE_ADMITTED: &str = "(invite_state = 'pending'
     OR (invite_state = 'denied' AND admission_rejection_bytes IS NULL)
     OR (invite_state = 'claimed' AND membership_active_observed_at_unix_ms IS NULL)
     OR (invite_state = 'pre-admitted' AND membership_active_observed_at_unix_ms IS NULL))";

pub(crate) fn cancellable_invite_sql(invite: &str) -> String {
    format!(
        "({invite}.invite_state = 'pending'
          OR ({invite}.invite_state = 'pre-admitted' AND {seat}))",
        seat = crate::spaces::invite_holds_unaccepted_pre_admitted_seat_sql(invite)
    )
}

impl InviteStateTransition<'_> {
    fn target(&self) -> InviteState {
        match self {
            Self::Supersede { .. } => InviteState::Superseded,
            Self::SettlePreAdmittedAsClaimed => InviteState::Claimed,
            Self::Expire => InviteState::Expired,
            Self::RevokePending | Self::Cancel | Self::RevokeWithWithdrawal { .. } => {
                InviteState::Revoked
            }
            Self::SpaceClosedBeforeJoin => InviteState::SpaceClosed,
            Self::SentToOldDevice => InviteState::SentToOldDevice,
        }
    }

    pub(crate) fn source_condition(&self) -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed(match self {
            Self::Supersede {
                include_pre_admitted: false,
            } => SUPERSEDABLE,
            Self::Supersede {
                include_pre_admitted: true,
            } => SUPERSEDABLE_WITH_PRE_ADMITTED,
            Self::SettlePreAdmittedAsClaimed => "invite_state = 'pre-admitted'",
            Self::Expire => "invite_state IN ('pending', 'pre-admitted')",
            Self::RevokePending => "invite_state = 'pending'",
            Self::Cancel => {
                return std::borrow::Cow::Owned(cancellable_invite_sql("invite_authority"));
            }
            Self::RevokeWithWithdrawal { .. } => "1 = 1",
            Self::SpaceClosedBeforeJoin => {
                "invite_state IN ('claimed', 'pre-admitted') AND membership_active_observed_at_unix_ms IS NULL"
            }
            Self::SentToOldDevice => "invite_state = 'pending'",
        })
    }

    fn previous_state(&self) -> Option<InviteState> {
        match self {
            Self::SettlePreAdmittedAsClaimed => Some(InviteState::PreAdmitted),
            _ => None,
        }
    }

    fn rejection_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::RevokeWithWithdrawal { withdrawal_bytes } => Some(withdrawal_bytes),
            _ => None,
        }
    }
}

pub(crate) fn apply_invite_state_transition_in_connection(
    connection: &Connection,
    invite_id: &str,
    transition: InviteStateTransition<'_>,
    now: i64,
) -> Result<Option<facets_sync::SpaceId>, StoreError> {
    let target = transition.target();
    let previous = transition.previous_state();
    let changed = connection
        .query_row(
            &format!(
                "UPDATE invite_authority
                    SET invite_state = ?2,
                        updated_at_unix_ms = ?3,
                        admission_rejection_bytes = COALESCE(?4, admission_rejection_bytes)
                  WHERE invite_id = ?1
                    AND {}
                  RETURNING space_id",
                transition.source_condition()
            ),
            params![
                invite_id,
                target.as_str(),
                now,
                transition.rejection_bytes()
            ],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let Some(space_id) = changed.map(|space_id| facets_sync::SpaceId::from(space_id.as_str()))
    else {
        return Ok(None);
    };
    align_invite_admission_attention_in_connection(connection, invite_id, target, previous)?;
    if !matches!(target, InviteState::Claimed | InviteState::PreAdmitted) {
        connection.execute(
            "UPDATE invite_authority
                SET admission_attention_unix_ms = ?2
              WHERE space_id = ?1
                AND admission_wait_kind = 'data'
                AND admission_wait_reason IS NOT NULL
                AND admission_attention_unix_ms IS NULL
                AND invite_state IN ('claimed', 'pre-admitted', 'pending')",
            params![space_id.as_str(), now],
        )?;
    }
    Ok(Some(space_id))
}

pub(crate) fn align_invite_admission_attention_in_connection(
    connection: &Connection,
    invite_id: &str,
    state: InviteState,
    previous: Option<InviteState>,
) -> Result<(), StoreError> {
    let awaits_admission =
        |state: InviteState| matches!(state, InviteState::Claimed | InviteState::PreAdmitted);
    if !awaits_admission(state) {
        connection.execute(
            "UPDATE invite_authority
                SET admission_attention_unix_ms = NULL, admission_wait_kind = NULL,
                    admission_wait_reason = NULL, admission_attempt_count = 0
              WHERE invite_id = ?1",
            params![invite_id],
        )?;
    } else if !previous.is_some_and(awaits_admission) {
        connection.execute(
            "UPDATE invite_authority
                SET admission_attention_unix_ms = updated_at_unix_ms,
                    admission_wait_kind = NULL,
                    admission_attempt_count = 0
              WHERE invite_id = ?1",
            params![invite_id],
        )?;
    }
    if previous != Some(state) {
        crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
            connection,
            facets_crypto::AccountSealedRecordKind::Invites,
        )?;
    }
    Ok(())
}
