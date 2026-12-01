use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::LocalRuntimeStore;
use facets_crypto::email_claim_handle_for_address;
use facets_store::{StoreError, StoredSpaceMemberAuthorityRecord, TrustDependentOperationsRefusal};

pub use facets_runtime_foundation::runtime_foundation::member_presentation_contracts::MemberPresentation;

pub fn member_presentation(
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    member: &StoredSpaceMemberAuthorityRecord,
) -> Result<MemberPresentation, StoreError> {
    if member.account_subject == binding.account_id {
        let Some(profile) = store.load_local_account_bootstrap_record(&binding.account_id)? else {
            return Ok(MemberPresentation::default());
        };
        let email = profile.profile_email.filter(|email| {
            valid_member_presentation_email(email)
                && binding
                    .verified_email_claim_handles
                    .contains(&email_claim_handle_for_address(email))
        });
        let held = <facets_runtime_foundation::ProfileContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut *store)?;
        let (first_name, last_name) =
            held.shown_name((profile.profile_first_name, profile.profile_last_name));
        let name = member_display_name_from_profile(first_name.as_deref(), last_name.as_deref());
        let picture_jpeg = held.shown_picture(
            store
                .load_local_profile_avatar_asset(&binding.account_id)?
                .map(|asset| asset.normalized_bytes),
        )?;
        return Ok(MemberPresentation {
            name: name.map(String::from),
            email,
            picture_jpeg,
        });
    }

    match store
        .ensure_trust_dependent_operations_allowed(&binding.account_id, &member.account_subject)
    {
        Ok(()) => {}
        Err(TrustDependentOperationsRefusal::PinQuarantined) => {
            return Ok(MemberPresentation::default());
        }
        Err(TrustDependentOperationsRefusal::PinHistoryUnreadable(error)) => return Err(error),
    }
    let Some(profile) = store.load_member_profile(&member.account_subject)? else {
        let invited_email = member
            .pre_admitted_invited_email
            .clone()
            .filter(|email| valid_member_presentation_email(email));
        return Ok(MemberPresentation {
            name: invited_email,
            ..MemberPresentation::default()
        });
    };
    let Some(pin) = store.load_active_trust_pin(&binding.account_id, &member.account_subject)?
    else {
        return Ok(MemberPresentation::default());
    };
    if pin.last_accepted_authority_generation != profile.authority_generation
        || pin.account_binding_public_key != profile.account_binding_public_key
    {
        return Ok(MemberPresentation::default());
    }
    Ok(MemberPresentation {
        name: profile.display_name,
        email: Some(profile.verified_email),
        picture_jpeg: profile.picture_jpeg,
    })
}

pub fn member_display_name_from_profile(
    first_name: Option<&str>,
    last_name: Option<&str>,
) -> Option<facets_crypto::MemberDisplayName> {
    let normalized = [first_name, last_name]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace(facets_crypto::is_hidden_direction_mark, "");
    if normalized.is_empty() {
        return None;
    }
    let display_name = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    if display_name.chars().any(char::is_control) {
        return None;
    }
    let truncated = display_name.chars().take(120).collect::<String>();
    let Ok(name) = facets_crypto::MemberDisplayName::try_from(truncated) else {
        return None;
    };
    Some(name)
}

fn valid_member_presentation_email(value: &str) -> bool {
    !value.is_empty()
        && value.trim() == value
        && value.len() <= facets_store::MAX_MEMBER_VERIFIED_EMAIL_UTF8_BYTES
        && value.contains('@')
        && !value.chars().any(|character| {
            character.is_control() || facets_crypto::is_hidden_direction_mark(character)
        })
}

#[cfg(test)]
mod tests {
    use super::member_display_name_from_profile;

    #[test]
    fn the_shared_name_is_normalised_exactly_like_this() {
        let long = "a".repeat(130);
        let cut = "a".repeat(120);
        let long_wide = "\u{540d}".repeat(67);
        let control_after_the_cut = format!("{}\u{7}", "a".repeat(125));
        let table = [
            (Some("Alice"), Some("Liddell"), Some("Alice Liddell")),
            (
                Some("  Amelia  "),
                Some(" de   Silva  "),
                Some("Amelia de Silva"),
            ),
            (Some("Alice"), None, Some("Alice")),
            (None, Some("Liddell"), Some("Liddell")),
            (Some("Alice"), Some("   "), Some("Alice")),
            (
                Some("Anne\tMarie\n"),
                Some("O'Brien"),
                Some("Anne Marie O'Brien"),
            ),
            (
                Some("A\u{200F}lice"),
                Some("Liddell"),
                Some("Alice Liddell"),
            ),
            (
                Some("\u{200F} Alice"),
                Some("Liddell \u{200E}"),
                Some("Alice Liddell"),
            ),
            (
                Some("\u{202E}Alice\u{202C}"),
                Some("\u{2066}"),
                Some("Alice"),
            ),
            (
                Some("\u{61C}\u{2067}\u{2068}\u{2069}\u{202A}Alice"),
                None,
                Some("Alice"),
            ),
            (Some(long.as_str()), None, Some(cut.as_str())),
            (None, None, None),
            (Some(""), Some("  "), None),
            (Some("\u{200F}"), Some("\u{200E} \u{202E}"), None),
            (Some("Al\u{7}ice"), None, None),
            (Some(control_after_the_cut.as_str()), None, None),
            (Some(long_wide.as_str()), None, None),
        ];
        for (first_name, last_name, expected) in table {
            let name = member_display_name_from_profile(first_name, last_name);
            assert_eq!(
                name.as_ref().map(facets_crypto::MemberDisplayName::as_str),
                expected
            );
        }
    }
}
