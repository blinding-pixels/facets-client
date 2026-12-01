use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::{from_i64, to_i64, StoreError, StoreNumericField};

pub const MAX_MEMBER_VERIFIED_EMAIL_UTF8_BYTES: usize = 320;
pub const MEMBER_PROFILE_REFRESH_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Clone, PartialEq, Eq)]
pub struct MemberProfile {
    pub account_subject: String,
    pub revision: u64,
    pub authority_generation: u64,
    pub account_binding_public_key: Vec<u8>,
    pub display_name: Option<String>,
    pub picture_jpeg: Option<Vec<u8>>,
    pub verified_email: String,
    pub wake_address: Option<String>,
}

impl std::fmt::Debug for MemberProfile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MemberProfile")
            .field("account_subject", &self.account_subject)
            .field("revision", &self.revision)
            .field("authority_generation", &self.authority_generation)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct MemberProfileToFetch {
    pub account_subject: String,
    pub profile_key: Vec<u8>,
}

pub(crate) fn save_member_profile_to_connection(
    connection: &mut Connection,
    profile: MemberProfile,
    fetched_at_unix_ms: u64,
) -> Result<bool, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let fetched_at = to_i64(
        fetched_at_unix_ms,
        StoreNumericField::MemberProfilesWriteFetchedAt,
    )?;
    let stored = load_member_profile_from_connection(&transaction, &profile.account_subject)?;
    let changed = stored
        .as_ref()
        .is_none_or(|stored| stored.revision < profile.revision && *stored != profile);
    if stored
        .as_ref()
        .is_none_or(|stored| stored.revision < profile.revision)
    {
        transaction.execute(
            "INSERT OR REPLACE INTO member_profiles
               (account_subject, revision, authority_generation, account_binding_public_key,
                display_name, picture_jpeg, verified_email, fetched_at_unix_ms, wake_address)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                profile.account_subject,
                to_i64(
                    profile.revision,
                    StoreNumericField::MemberProfilesWriteRevision
                )?,
                to_i64(
                    profile.authority_generation,
                    StoreNumericField::MemberProfilesWriteGeneration
                )?,
                profile.account_binding_public_key,
                profile.display_name,
                profile.picture_jpeg,
                profile.verified_email,
                fetched_at,
                profile.wake_address,
            ],
        )?;
    } else {
        transaction.execute(
            "UPDATE member_profiles SET fetched_at_unix_ms = ?2 WHERE account_subject = ?1",
            params![profile.account_subject, fetched_at],
        )?;
    }
    transaction.commit()?;
    Ok(changed)
}

pub(crate) fn load_member_profile_from_connection(
    connection: &Connection,
    account_subject: &str,
) -> Result<Option<MemberProfile>, StoreError> {
    connection
        .query_row(
            "SELECT revision, authority_generation, account_binding_public_key, display_name,
                    picture_jpeg, verified_email, wake_address
             FROM member_profiles WHERE account_subject = ?1",
            params![account_subject],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            },
        )
        .optional()?
        .map(
            |(
                revision,
                generation,
                key,
                display_name,
                picture_jpeg,
                verified_email,
                wake_address,
            )| {
                Ok(MemberProfile {
                    account_subject: account_subject.to_string(),
                    revision: from_i64(revision, StoreNumericField::MemberProfilesReadRevision)?,
                    authority_generation: from_i64(
                        generation,
                        StoreNumericField::MemberProfilesReadGeneration,
                    )?,
                    account_binding_public_key: key,
                    display_name,
                    picture_jpeg,
                    verified_email,
                    wake_address,
                })
            },
        )
        .transpose()
}

pub(crate) fn member_profiles_to_fetch_from_connection(
    connection: &Connection,
    own_account_subject: &str,
    fetched_before_unix_ms: u64,
) -> Result<Vec<MemberProfileToFetch>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT DISTINCT participant.account_subject, participant.profile_key
         FROM sync_participant_authority AS participant
         LEFT JOIN member_profiles AS profile
           ON profile.account_subject = participant.account_subject
         WHERE participant.stream_id = ?1
           AND participant.member_state = 'active'
           AND length(participant.profile_key) = ?2
           AND participant.account_subject <> ?3
           AND (profile.fetched_at_unix_ms IS NULL OR profile.fetched_at_unix_ms <= ?4)
         ORDER BY participant.account_subject",
    )?;
    let rows = statement.query_map(
        params![
            facets_sync::SPACE_AUTHORITY_STREAM_ID,
            facets_crypto::PROFILE_KEY_BYTES,
            own_account_subject,
            to_i64(
                fetched_before_unix_ms,
                StoreNumericField::MemberProfilesReadCutoff
            )?,
        ],
        |row| {
            Ok(MemberProfileToFetch {
                account_subject: row.get(0)?,
                profile_key: row.get(1)?,
            })
        },
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(crate) fn mark_space_member_profiles_due_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "UPDATE member_profiles SET fetched_at_unix_ms = 0
         WHERE account_subject IN (
           SELECT account_subject FROM sync_participant_authority WHERE scope_id = ?1)",
        params![facets_sync::ScopeId::for_space(space_id).as_str()],
    )?;
    crate::sqlite_stores::sync_step_retry_store::mark_account_checks_owed_in_connection(
        &transaction,
        &[crate::AccountCheck::MemberProfiles],
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn mark_member_profile_due_in_connection(
    connection: &Connection,
    account_subject: &str,
) -> Result<(), StoreError> {
    connection.execute(
        "UPDATE member_profiles SET fetched_at_unix_ms = 0 WHERE account_subject = ?1",
        params![account_subject],
    )?;
    crate::sqlite_stores::sync_step_retry_store::mark_account_checks_owed_in_connection(
        connection,
        &[crate::AccountCheck::MemberProfiles],
    )
}
