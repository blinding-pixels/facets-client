use hmac::Mac;

use crate::digest::Sha256Hmac;
use crate::envelope::document_epoch::{
    append_field, DocumentEpochEnvelopeError, SpaceDocumentEpochKey,
};

pub fn space_document_relay_label(
    key: &SpaceDocumentEpochKey,
    domain: &[u8],
    inputs: &[&[u8]],
) -> Result<[u8; 32], DocumentEpochEnvelopeError> {
    if domain.is_empty() {
        return Err(DocumentEpochEnvelopeError::InvalidCoordinates);
    }
    let mut message = Vec::new();
    append_field(&mut message, domain);
    for input in inputs {
        append_field(&mut message, input);
    }
    let mut mac = <Sha256Hmac as hmac::KeyInit>::new_from_slice(key.relay_label_key())
        .map_err(|hmac::digest::InvalidLength| DocumentEpochEnvelopeError::KeyDerivationFailed)?;
    mac.update(&message);
    Ok(mac.finalize().into_bytes().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(exporter_secret: &[u8]) -> SpaceDocumentEpochKey {
        SpaceDocumentEpochKey::derive_from_exporter_secret(exporter_secret, "space-a", 7)
            .expect("document epoch key should derive")
    }

    #[test]
    fn relay_label_separates_domains_input_boundaries_and_epoch_keys() {
        let shared = key(b"shared Space epoch exporter output");
        let baseline =
            space_document_relay_label(&shared, b"facets.test.label-a.v1", &[b"ab", b"c"])
                .expect("label should derive");
        let other_domain =
            space_document_relay_label(&shared, b"facets.test.label-b.v1", &[b"ab", b"c"])
                .expect("label should derive");
        let shifted_boundary =
            space_document_relay_label(&shared, b"facets.test.label-a.v1", &[b"a", b"bc"])
                .expect("label should derive");
        let other_key = space_document_relay_label(
            &key(b"different Space epoch exporter output"),
            b"facets.test.label-a.v1",
            &[b"ab", b"c"],
        )
        .expect("label should derive");
        assert_ne!(
            baseline, other_domain,
            "the same inputs under another domain must not collide"
        );
        assert_ne!(
            baseline, shifted_boundary,
            "input boundaries must be part of the label"
        );
        assert_ne!(
            baseline, other_key,
            "a label must not be reproducible under another epoch key"
        );
        assert_eq!(
            space_document_relay_label(&shared, b"", &[b"ab", b"c"]),
            Err(DocumentEpochEnvelopeError::InvalidCoordinates),
            "an empty domain would remove separation and must be refused",
        );
    }
}
