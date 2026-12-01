use facets_crypto::{
    returning_space_device_label, sign_space_request, sign_space_subscribe, space_member_key_id,
    space_member_public_key, space_member_registration_token, LocalRootSecret,
    SpaceRequestSigningInput, SpaceSubscribeSigningInput, Zeroizing, SPACE_MEMBER_PUBLIC_KEY_BYTES,
    SPACE_MEMBER_REGISTRATION_TOKEN_BYTES,
};

pub struct SpaceMemberSignature {
    pub member_key_id: String,
    pub member_public_key: [u8; SPACE_MEMBER_PUBLIC_KEY_BYTES],
    pub signature: Vec<u8>,
}

pub struct SpaceMemberRequestToSign<'a> {
    pub space_id: &'a str,
    pub member_key_generation: u64,
    pub device_label: &'a str,
    pub method: &'a str,
    pub path_and_query: &'a str,
    pub body: &'a [u8],
}

pub struct SpaceMemberSubscriptionToSign<'a> {
    pub space_id: &'a str,
    pub member_key_generation: u64,
    pub device_label: &'a str,
    pub scope_id: &'a str,
    pub stream_id: &'a str,
}

fn current_member_key(
    local_root: &LocalRootSecret,
    space_id: &str,
    member_key_generation: u64,
) -> (String, [u8; SPACE_MEMBER_PUBLIC_KEY_BYTES]) {
    let public_key = space_member_public_key(local_root, space_id, member_key_generation);
    (space_member_key_id(&public_key), public_key)
}

pub fn sign_space_member_request(
    local_root: &LocalRootSecret,
    request: &SpaceMemberRequestToSign<'_>,
) -> SpaceMemberSignature {
    let (member_key_id, member_public_key) =
        current_member_key(local_root, request.space_id, request.member_key_generation);
    let signature = sign_space_request(
        local_root,
        request.member_key_generation,
        &SpaceRequestSigningInput {
            space_id: request.space_id,
            device_label: request.device_label,
            method: request.method,
            path_and_query: request.path_and_query,
            body: request.body,
        },
    );
    SpaceMemberSignature {
        member_key_id,
        member_public_key,
        signature: signature.to_vec(),
    }
}

pub fn sign_space_member_subscription(
    local_root: &LocalRootSecret,
    subscription: &SpaceMemberSubscriptionToSign<'_>,
) -> SpaceMemberSignature {
    let (member_key_id, member_public_key) = current_member_key(
        local_root,
        subscription.space_id,
        subscription.member_key_generation,
    );
    let signature = sign_space_subscribe(
        local_root,
        subscription.member_key_generation,
        &SpaceSubscribeSigningInput {
            space_id: subscription.space_id,
            device_label: subscription.device_label,
            scope_id: subscription.scope_id,
            stream_id: subscription.stream_id,
        },
    );
    SpaceMemberSignature {
        member_key_id,
        member_public_key,
        signature: signature.to_vec(),
    }
}

pub fn invite_member_registration_token(
    local_root: &LocalRootSecret,
    invite_envelope_id: &str,
) -> Zeroizing<[u8; SPACE_MEMBER_REGISTRATION_TOKEN_BYTES]> {
    space_member_registration_token(local_root, invite_envelope_id)
}

pub fn invited_participant_id_for_token(member_registration_token: &[u8]) -> Option<String> {
    facets_crypto::invited_space_participant_id(member_registration_token)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveredInviteMailboxCapabilityError {
    Package(facets_crypto::DeliveredInviteMaterialError),
    Capability(facets_crypto::EnvelopeCryptoError),
    Mailbox(facets_crypto::InviteAdmissionMailboxError),
}

pub fn seal_invite_admission_mailbox_welcome_for_issued_invite(
    local_root: &LocalRootSecret,
    invite_envelope_id: &str,
    recipient_invite_inbox_public_key: &[u8],
    welcome: &facets_crypto::InviteAdmissionWelcome,
) -> Result<Vec<u8>, DeliveredInviteMailboxCapabilityError> {
    let mailbox_capability =
        invite_admission_mailbox_capability_for_issued_invite(local_root, invite_envelope_id)
            .map_err(DeliveredInviteMailboxCapabilityError::Capability)?;
    facets_crypto::seal_invite_admission_mailbox_welcome(
        recipient_invite_inbox_public_key,
        &mailbox_capability,
        welcome,
    )
    .map_err(DeliveredInviteMailboxCapabilityError::Mailbox)
}

pub fn open_invite_admission_mailbox_welcome_for_delivered_package(
    local_root: &LocalRootSecret,
    delivered_envelope_package_bytes: &[u8],
    sealed_welcome: &[u8],
) -> Result<facets_crypto::InviteAdmissionWelcome, DeliveredInviteMailboxCapabilityError> {
    let mailbox_capability = invite_admission_mailbox_capability_for_delivered_package(
        delivered_envelope_package_bytes,
    )?;
    facets_crypto::open_invite_admission_mailbox_welcome(
        local_root,
        &mailbox_capability,
        sealed_welcome,
    )
    .map_err(DeliveredInviteMailboxCapabilityError::Mailbox)
}

pub fn open_seat_label_for_delivered_package(
    delivered_envelope_package_bytes: &[u8],
) -> Result<String, DeliveredInviteMailboxCapabilityError> {
    let package =
        facets_crypto::parse_delivered_invite_envelope_package(delivered_envelope_package_bytes)
            .map_err(DeliveredInviteMailboxCapabilityError::Package)?;
    facets_crypto::invited_member_open_seat_label(&package.member_registration_token).ok_or(
        DeliveredInviteMailboxCapabilityError::Capability(
            facets_crypto::EnvelopeCryptoError::InvalidPublicData,
        ),
    )
}

pub fn open_seat_label_for_issued_invite(
    local_root: &LocalRootSecret,
    invite_envelope_id: &str,
) -> Option<String> {
    facets_crypto::invited_member_open_seat_label(
        space_member_registration_token(local_root, invite_envelope_id).as_slice(),
    )
}

pub fn invite_admission_mailbox_capability_for_issued_invite(
    local_root: &LocalRootSecret,
    invite_envelope_id: &str,
) -> Result<String, facets_crypto::EnvelopeCryptoError> {
    facets_crypto::invite_admission_mailbox_capability(
        space_member_registration_token(local_root, invite_envelope_id).as_slice(),
    )
}

pub fn invite_admission_mailbox_capability_for_delivered_package(
    delivered_envelope_package_bytes: &[u8],
) -> Result<String, DeliveredInviteMailboxCapabilityError> {
    let package =
        facets_crypto::parse_delivered_invite_envelope_package(delivered_envelope_package_bytes)
            .map_err(DeliveredInviteMailboxCapabilityError::Package)?;
    facets_crypto::invite_admission_mailbox_capability(&package.member_registration_token)
        .map_err(DeliveredInviteMailboxCapabilityError::Capability)
}

pub fn returning_device_space_label(
    local_root: &LocalRootSecret,
    space_id: &str,
    device_binding_id: &str,
) -> String {
    returning_space_device_label(local_root, space_id, device_binding_id)
}
