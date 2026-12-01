use super::IdentityAssertionVerificationError;

pub(super) fn authority_account_id_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::AuthorityAccountIdUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::AuthorityAccountIdUtf8IncompleteSequence,
    }
}

pub(super) fn verified_account_id_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::VerifiedAccountIdUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::VerifiedAccountIdUtf8IncompleteSequence,
    }
}

pub(super) fn verified_subject_id_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::VerifiedSubjectIdUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::VerifiedSubjectIdUtf8IncompleteSequence,
    }
}

pub(super) fn claim_subject_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::ClaimSubjectUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::ClaimSubjectUtf8IncompleteSequence,
    }
}

pub(super) fn claim_account_id_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::ClaimAccountIdUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::ClaimAccountIdUtf8IncompleteSequence,
    }
}

pub(super) fn canonicalization_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::CanonicalizationUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::CanonicalizationUtf8IncompleteSequence,
    }
}

pub(super) fn counter_field_format_tag_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::CounterFieldFormatTagUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::CounterFieldFormatTagUtf8IncompleteSequence,
    }
}

pub(super) fn counter_field_issuer_url_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::CounterFieldIssuerUrlUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::CounterFieldIssuerUrlUtf8IncompleteSequence,
    }
}

pub(super) fn counter_field_jwks_url_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::CounterFieldJwksUrlUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::CounterFieldJwksUrlUtf8IncompleteSequence,
    }
}

pub(super) fn counter_field_algorithm_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::CounterFieldAlgorithmUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::CounterFieldAlgorithmUtf8IncompleteSequence,
    }
}

pub(super) fn counter_field_kid_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::CounterFieldKidUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::CounterFieldKidUtf8IncompleteSequence,
    }
}

pub(super) fn counter_field_compact_token_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => IdentityAssertionVerificationError::CounterFieldCompactTokenUtf8InvalidSequence,
        None => IdentityAssertionVerificationError::CounterFieldCompactTokenUtf8IncompleteSequence,
    }
}

pub(super) fn counter_field_key_history_mode_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => {
            IdentityAssertionVerificationError::CounterFieldKeyHistoryModeUtf8InvalidSequence
        }
        None => {
            IdentityAssertionVerificationError::CounterFieldKeyHistoryModeUtf8IncompleteSequence
        }
    }
}

pub(super) fn counter_field_snapshot_digest_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => {
            IdentityAssertionVerificationError::CounterFieldSnapshotDigestUtf8InvalidSequence
        }
        None => {
            IdentityAssertionVerificationError::CounterFieldSnapshotDigestUtf8IncompleteSequence
        }
    }
}

pub(super) fn counter_field_history_entry_id_utf8_failure(
    error: std::string::FromUtf8Error,
) -> IdentityAssertionVerificationError {
    match error.utf8_error().error_len() {
        Some(_) => {
            IdentityAssertionVerificationError::CounterFieldHistoryEntryIdUtf8InvalidSequence
        }
        None => {
            IdentityAssertionVerificationError::CounterFieldHistoryEntryIdUtf8IncompleteSequence
        }
    }
}

pub(super) struct JsonFailures {
    io: IdentityAssertionVerificationError,
    syntax: IdentityAssertionVerificationError,
    data: IdentityAssertionVerificationError,
    eof: IdentityAssertionVerificationError,
}

impl JsonFailures {
    pub(super) fn failure(&self, error: &serde_json::Error) -> IdentityAssertionVerificationError {
        match error.classify() {
            serde_json::error::Category::Io => self.io,
            serde_json::error::Category::Syntax => self.syntax,
            serde_json::error::Category::Data => self.data,
            serde_json::error::Category::Eof => self.eof,
        }
    }
}

pub(super) struct Base64Failures {
    invalid_byte: IdentityAssertionVerificationError,
    invalid_length: IdentityAssertionVerificationError,
    invalid_last_symbol: IdentityAssertionVerificationError,
    invalid_padding: IdentityAssertionVerificationError,
}

impl Base64Failures {
    pub(super) fn failure(
        &self,
        error: &base64::DecodeError,
    ) -> IdentityAssertionVerificationError {
        match error {
            base64::DecodeError::InvalidByte(..) => self.invalid_byte,
            base64::DecodeError::InvalidLength(..) => self.invalid_length,
            base64::DecodeError::InvalidLastSymbol(..) => self.invalid_last_symbol,
            base64::DecodeError::InvalidPadding => self.invalid_padding,
        }
    }
}

pub(super) struct CompactClaimsFailures {
    pub(super) segments_invalid: IdentityAssertionVerificationError,
    pub(super) base64: Base64Failures,
    pub(super) json: JsonFailures,
}

pub(super) struct JwtFailures {
    invalid_token: IdentityAssertionVerificationError,
    invalid_signature: IdentityAssertionVerificationError,
    invalid_ecdsa_key: IdentityAssertionVerificationError,
    invalid_eddsa_key: IdentityAssertionVerificationError,
    invalid_rsa_key: IdentityAssertionVerificationError,
    rsa_failed_signing: IdentityAssertionVerificationError,
    signing: IdentityAssertionVerificationError,
    invalid_algorithm_name: IdentityAssertionVerificationError,
    invalid_key_format: IdentityAssertionVerificationError,
    missing_required_claim: IdentityAssertionVerificationError,
    invalid_claim_format: IdentityAssertionVerificationError,
    expired_signature: IdentityAssertionVerificationError,
    invalid_issuer: IdentityAssertionVerificationError,
    invalid_audience: IdentityAssertionVerificationError,
    invalid_subject: IdentityAssertionVerificationError,
    immature_signature: IdentityAssertionVerificationError,
    invalid_algorithm: IdentityAssertionVerificationError,
    missing_algorithm: IdentityAssertionVerificationError,
    provider: IdentityAssertionVerificationError,
    base64: Base64Failures,
    json: JsonFailures,
    utf8_invalid_sequence: IdentityAssertionVerificationError,
    utf8_incomplete_sequence: IdentityAssertionVerificationError,
    unknown_kind: IdentityAssertionVerificationError,
}

impl JwtFailures {
    pub(super) fn failure(
        &self,
        error: &jsonwebtoken::errors::Error,
    ) -> IdentityAssertionVerificationError {
        use jsonwebtoken::errors::ErrorKind;
        match error.kind() {
            ErrorKind::InvalidToken => self.invalid_token,
            ErrorKind::InvalidSignature => self.invalid_signature,
            ErrorKind::InvalidEcdsaKey => self.invalid_ecdsa_key,
            ErrorKind::InvalidEddsaKey => self.invalid_eddsa_key,
            ErrorKind::InvalidRsaKey(..) => self.invalid_rsa_key,
            ErrorKind::RsaFailedSigning => self.rsa_failed_signing,
            ErrorKind::Signing(..) => self.signing,
            ErrorKind::InvalidAlgorithmName => self.invalid_algorithm_name,
            ErrorKind::InvalidKeyFormat => self.invalid_key_format,
            ErrorKind::MissingRequiredClaim(..) => self.missing_required_claim,
            ErrorKind::InvalidClaimFormat(..) => self.invalid_claim_format,
            ErrorKind::ExpiredSignature => self.expired_signature,
            ErrorKind::InvalidIssuer => self.invalid_issuer,
            ErrorKind::InvalidAudience => self.invalid_audience,
            ErrorKind::InvalidSubject => self.invalid_subject,
            ErrorKind::ImmatureSignature => self.immature_signature,
            ErrorKind::InvalidAlgorithm => self.invalid_algorithm,
            ErrorKind::MissingAlgorithm => self.missing_algorithm,
            ErrorKind::Provider(..) => self.provider,
            ErrorKind::Base64(error) => self.base64.failure(error),
            ErrorKind::Json(error) => self.json.failure(error),
            ErrorKind::Utf8(error) => match error.utf8_error().error_len() {
                Some(_) => self.utf8_invalid_sequence,
                None => self.utf8_incomplete_sequence,
            },
            _ => self.unknown_kind,
        }
    }
}

impl IdentityAssertionVerificationError {
    pub(super) const VERIFY_COUNTER_HEADER_FAILURES: JwtFailures = JwtFailures {
        invalid_token: Self::VerifyCounterHeaderInvalidToken,
        invalid_signature: Self::VerifyCounterHeaderInvalidSignature,
        invalid_ecdsa_key: Self::VerifyCounterHeaderInvalidEcdsaKey,
        invalid_eddsa_key: Self::VerifyCounterHeaderInvalidEddsaKey,
        invalid_rsa_key: Self::VerifyCounterHeaderInvalidRsaKey,
        rsa_failed_signing: Self::VerifyCounterHeaderRsaFailedSigning,
        signing: Self::VerifyCounterHeaderSigning,
        invalid_algorithm_name: Self::VerifyCounterHeaderInvalidAlgorithmName,
        invalid_key_format: Self::VerifyCounterHeaderInvalidKeyFormat,
        missing_required_claim: Self::VerifyCounterHeaderMissingRequiredClaim,
        invalid_claim_format: Self::VerifyCounterHeaderInvalidClaimFormat,
        expired_signature: Self::VerifyCounterHeaderExpiredSignature,
        invalid_issuer: Self::VerifyCounterHeaderInvalidIssuer,
        invalid_audience: Self::VerifyCounterHeaderInvalidAudience,
        invalid_subject: Self::VerifyCounterHeaderInvalidSubject,
        immature_signature: Self::VerifyCounterHeaderImmatureSignature,
        invalid_algorithm: Self::VerifyCounterHeaderInvalidAlgorithm,
        missing_algorithm: Self::VerifyCounterHeaderMissingAlgorithm,
        provider: Self::VerifyCounterHeaderProvider,
        base64: Base64Failures {
            invalid_byte: Self::VerifyCounterHeaderBase64InvalidByte,
            invalid_length: Self::VerifyCounterHeaderBase64InvalidLength,
            invalid_last_symbol: Self::VerifyCounterHeaderBase64InvalidLastSymbol,
            invalid_padding: Self::VerifyCounterHeaderBase64InvalidPadding,
        },
        json: JsonFailures {
            io: Self::VerifyCounterHeaderJsonIo,
            syntax: Self::VerifyCounterHeaderJsonSyntax,
            data: Self::VerifyCounterHeaderJsonData,
            eof: Self::VerifyCounterHeaderJsonEof,
        },
        utf8_invalid_sequence: Self::VerifyCounterHeaderUtf8InvalidSequence,
        utf8_incomplete_sequence: Self::VerifyCounterHeaderUtf8IncompleteSequence,
        unknown_kind: Self::VerifyCounterHeaderUnknownKind,
    };

    pub(super) const VERIFY_COUNTER_DECODING_KEY_FAILURES: JwtFailures = JwtFailures {
        invalid_token: Self::VerifyCounterDecodingKeyInvalidToken,
        invalid_signature: Self::VerifyCounterDecodingKeyInvalidSignature,
        invalid_ecdsa_key: Self::VerifyCounterDecodingKeyInvalidEcdsaKey,
        invalid_eddsa_key: Self::VerifyCounterDecodingKeyInvalidEddsaKey,
        invalid_rsa_key: Self::VerifyCounterDecodingKeyInvalidRsaKey,
        rsa_failed_signing: Self::VerifyCounterDecodingKeyRsaFailedSigning,
        signing: Self::VerifyCounterDecodingKeySigning,
        invalid_algorithm_name: Self::VerifyCounterDecodingKeyInvalidAlgorithmName,
        invalid_key_format: Self::VerifyCounterDecodingKeyInvalidKeyFormat,
        missing_required_claim: Self::VerifyCounterDecodingKeyMissingRequiredClaim,
        invalid_claim_format: Self::VerifyCounterDecodingKeyInvalidClaimFormat,
        expired_signature: Self::VerifyCounterDecodingKeyExpiredSignature,
        invalid_issuer: Self::VerifyCounterDecodingKeyInvalidIssuer,
        invalid_audience: Self::VerifyCounterDecodingKeyInvalidAudience,
        invalid_subject: Self::VerifyCounterDecodingKeyInvalidSubject,
        immature_signature: Self::VerifyCounterDecodingKeyImmatureSignature,
        invalid_algorithm: Self::VerifyCounterDecodingKeyInvalidAlgorithm,
        missing_algorithm: Self::VerifyCounterDecodingKeyMissingAlgorithm,
        provider: Self::VerifyCounterDecodingKeyProvider,
        base64: Base64Failures {
            invalid_byte: Self::VerifyCounterDecodingKeyBase64InvalidByte,
            invalid_length: Self::VerifyCounterDecodingKeyBase64InvalidLength,
            invalid_last_symbol: Self::VerifyCounterDecodingKeyBase64InvalidLastSymbol,
            invalid_padding: Self::VerifyCounterDecodingKeyBase64InvalidPadding,
        },
        json: JsonFailures {
            io: Self::VerifyCounterDecodingKeyJsonIo,
            syntax: Self::VerifyCounterDecodingKeyJsonSyntax,
            data: Self::VerifyCounterDecodingKeyJsonData,
            eof: Self::VerifyCounterDecodingKeyJsonEof,
        },
        utf8_invalid_sequence: Self::VerifyCounterDecodingKeyUtf8InvalidSequence,
        utf8_incomplete_sequence: Self::VerifyCounterDecodingKeyUtf8IncompleteSequence,
        unknown_kind: Self::VerifyCounterDecodingKeyUnknownKind,
    };

    pub(super) const COUNTER_FIELD_HEADER_FAILURES: JwtFailures = JwtFailures {
        invalid_token: Self::CounterFieldHeaderInvalidToken,
        invalid_signature: Self::CounterFieldHeaderInvalidSignature,
        invalid_ecdsa_key: Self::CounterFieldHeaderInvalidEcdsaKey,
        invalid_eddsa_key: Self::CounterFieldHeaderInvalidEddsaKey,
        invalid_rsa_key: Self::CounterFieldHeaderInvalidRsaKey,
        rsa_failed_signing: Self::CounterFieldHeaderRsaFailedSigning,
        signing: Self::CounterFieldHeaderSigning,
        invalid_algorithm_name: Self::CounterFieldHeaderInvalidAlgorithmName,
        invalid_key_format: Self::CounterFieldHeaderInvalidKeyFormat,
        missing_required_claim: Self::CounterFieldHeaderMissingRequiredClaim,
        invalid_claim_format: Self::CounterFieldHeaderInvalidClaimFormat,
        expired_signature: Self::CounterFieldHeaderExpiredSignature,
        invalid_issuer: Self::CounterFieldHeaderInvalidIssuer,
        invalid_audience: Self::CounterFieldHeaderInvalidAudience,
        invalid_subject: Self::CounterFieldHeaderInvalidSubject,
        immature_signature: Self::CounterFieldHeaderImmatureSignature,
        invalid_algorithm: Self::CounterFieldHeaderInvalidAlgorithm,
        missing_algorithm: Self::CounterFieldHeaderMissingAlgorithm,
        provider: Self::CounterFieldHeaderProvider,
        base64: Base64Failures {
            invalid_byte: Self::CounterFieldHeaderBase64InvalidByte,
            invalid_length: Self::CounterFieldHeaderBase64InvalidLength,
            invalid_last_symbol: Self::CounterFieldHeaderBase64InvalidLastSymbol,
            invalid_padding: Self::CounterFieldHeaderBase64InvalidPadding,
        },
        json: JsonFailures {
            io: Self::CounterFieldHeaderJsonIo,
            syntax: Self::CounterFieldHeaderJsonSyntax,
            data: Self::CounterFieldHeaderJsonData,
            eof: Self::CounterFieldHeaderJsonEof,
        },
        utf8_invalid_sequence: Self::CounterFieldHeaderUtf8InvalidSequence,
        utf8_incomplete_sequence: Self::CounterFieldHeaderUtf8IncompleteSequence,
        unknown_kind: Self::CounterFieldHeaderUnknownKind,
    };

    pub(super) const VERIFY_COUNTER_TOKEN_FAILURES: JwtFailures = JwtFailures {
        invalid_token: Self::VerifyCounterTokenInvalidToken,
        invalid_signature: Self::VerifyCounterTokenInvalidSignature,
        invalid_ecdsa_key: Self::VerifyCounterTokenInvalidEcdsaKey,
        invalid_eddsa_key: Self::VerifyCounterTokenInvalidEddsaKey,
        invalid_rsa_key: Self::VerifyCounterTokenInvalidRsaKey,
        rsa_failed_signing: Self::VerifyCounterTokenRsaFailedSigning,
        signing: Self::VerifyCounterTokenSigning,
        invalid_algorithm_name: Self::VerifyCounterTokenInvalidAlgorithmName,
        invalid_key_format: Self::VerifyCounterTokenInvalidKeyFormat,
        missing_required_claim: Self::VerifyCounterTokenMissingRequiredClaim,
        invalid_claim_format: Self::VerifyCounterTokenInvalidClaimFormat,
        expired_signature: Self::VerifyCounterTokenExpiredSignature,
        invalid_issuer: Self::VerifyCounterTokenInvalidIssuer,
        invalid_audience: Self::VerifyCounterTokenInvalidAudience,
        invalid_subject: Self::VerifyCounterTokenInvalidSubject,
        immature_signature: Self::VerifyCounterTokenImmatureSignature,
        invalid_algorithm: Self::VerifyCounterTokenInvalidAlgorithm,
        missing_algorithm: Self::VerifyCounterTokenMissingAlgorithm,
        provider: Self::VerifyCounterTokenProvider,
        base64: Base64Failures {
            invalid_byte: Self::VerifyCounterTokenBase64InvalidByte,
            invalid_length: Self::VerifyCounterTokenBase64InvalidLength,
            invalid_last_symbol: Self::VerifyCounterTokenBase64InvalidLastSymbol,
            invalid_padding: Self::VerifyCounterTokenBase64InvalidPadding,
        },
        json: JsonFailures {
            io: Self::VerifyCounterTokenJsonIo,
            syntax: Self::VerifyCounterTokenJsonSyntax,
            data: Self::VerifyCounterTokenJsonData,
            eof: Self::VerifyCounterTokenJsonEof,
        },
        utf8_invalid_sequence: Self::VerifyCounterTokenUtf8InvalidSequence,
        utf8_incomplete_sequence: Self::VerifyCounterTokenUtf8IncompleteSequence,
        unknown_kind: Self::VerifyCounterTokenUnknownKind,
    };

    pub(super) const VERIFY_COUNTER_JWK_JSON_FAILURES: JsonFailures = JsonFailures {
        io: Self::VerifyCounterJwkJsonIo,
        syntax: Self::VerifyCounterJwkJsonSyntax,
        data: Self::VerifyCounterJwkJsonData,
        eof: Self::VerifyCounterJwkJsonEof,
    };

    pub(super) const COMPACT_CLAIMS_FAILURES: CompactClaimsFailures = CompactClaimsFailures {
        segments_invalid: Self::CompactClaimsSegmentsInvalid,
        base64: Base64Failures {
            invalid_byte: Self::CompactClaimsBase64InvalidByte,
            invalid_length: Self::CompactClaimsBase64InvalidLength,
            invalid_last_symbol: Self::CompactClaimsBase64InvalidLastSymbol,
            invalid_padding: Self::CompactClaimsBase64InvalidPadding,
        },
        json: JsonFailures {
            io: Self::CompactClaimsJsonIo,
            syntax: Self::CompactClaimsJsonSyntax,
            data: Self::CompactClaimsJsonData,
            eof: Self::CompactClaimsJsonEof,
        },
    };

    pub(super) const REGISTERED_CLAIMS_FAILURES: CompactClaimsFailures = CompactClaimsFailures {
        segments_invalid: Self::RegisteredClaimsSegmentsInvalid,
        base64: Base64Failures {
            invalid_byte: Self::RegisteredClaimsBase64InvalidByte,
            invalid_length: Self::RegisteredClaimsBase64InvalidLength,
            invalid_last_symbol: Self::RegisteredClaimsBase64InvalidLastSymbol,
            invalid_padding: Self::RegisteredClaimsBase64InvalidPadding,
        },
        json: JsonFailures {
            io: Self::RegisteredClaimsJsonIo,
            syntax: Self::RegisteredClaimsJsonSyntax,
            data: Self::RegisteredClaimsJsonData,
            eof: Self::RegisteredClaimsJsonEof,
        },
    };

    pub fn public_error(self) -> Self {
        match self {
            Self::UnsupportedSchemaVersion => Self::UnsupportedSchemaVersion,
            Self::UnsupportedCanonicalization => Self::UnsupportedCanonicalization,
            Self::MalformedEncoding
            | Self::IssueAssertionSerialize(_)
            | Self::AuthorityAssertionDeserialize(_)
            | Self::DigestAssertionDeserialize(_)
            | Self::DigestAssertionSerialize(_)
            | Self::AttachAssertionDeserialize(_)
            | Self::AttachAssertionSerialize(_)
            | Self::VerifyAssertionDeserialize(_)
            | Self::IntegrityInputSerialize(_)
            | Self::PayloadSerialize(_)
            | Self::AuthorityAccountIdUtf8InvalidSequence
            | Self::AuthorityAccountIdUtf8IncompleteSequence
            | Self::VerifiedAccountIdUtf8InvalidSequence
            | Self::VerifiedAccountIdUtf8IncompleteSequence
            | Self::VerifiedSubjectIdUtf8InvalidSequence
            | Self::VerifiedSubjectIdUtf8IncompleteSequence
            | Self::ClaimSubjectUtf8InvalidSequence
            | Self::ClaimSubjectUtf8IncompleteSequence
            | Self::ClaimAccountIdUtf8InvalidSequence
            | Self::ClaimAccountIdUtf8IncompleteSequence
            | Self::CanonicalizationUtf8InvalidSequence
            | Self::CanonicalizationUtf8IncompleteSequence
            | Self::CounterFieldFormatTagUtf8InvalidSequence
            | Self::CounterFieldFormatTagUtf8IncompleteSequence
            | Self::CounterFieldIssuerUrlUtf8InvalidSequence
            | Self::CounterFieldIssuerUrlUtf8IncompleteSequence
            | Self::CounterFieldJwksUrlUtf8InvalidSequence
            | Self::CounterFieldJwksUrlUtf8IncompleteSequence
            | Self::CounterFieldAlgorithmUtf8InvalidSequence
            | Self::CounterFieldAlgorithmUtf8IncompleteSequence
            | Self::CounterFieldKidUtf8InvalidSequence
            | Self::CounterFieldKidUtf8IncompleteSequence
            | Self::CounterFieldCompactTokenUtf8InvalidSequence
            | Self::CounterFieldCompactTokenUtf8IncompleteSequence
            | Self::CounterFieldKeyHistoryModeUtf8InvalidSequence
            | Self::CounterFieldKeyHistoryModeUtf8IncompleteSequence
            | Self::CounterFieldSnapshotDigestUtf8InvalidSequence
            | Self::CounterFieldSnapshotDigestUtf8IncompleteSequence
            | Self::CounterFieldHistoryEntryIdUtf8InvalidSequence
            | Self::CounterFieldHistoryEntryIdUtf8IncompleteSequence
            | Self::IssueRequestInvalid
            | Self::AuthorityGenerationInvalid
            | Self::PayloadFieldsInvalid
            | Self::VersionPrefixTruncated => Self::MalformedEncoding,
            Self::SelfSignatureInvalid
            | Self::SelfSignatureVerification(..)
            | Self::IntegritySignatureVerification(..) => Self::SelfSignatureInvalid,
            Self::CountersignatureMissing => Self::CountersignatureMissing,
            Self::JwsVerificationFailed
            | Self::VerifyCounterHeaderInvalidToken
            | Self::VerifyCounterHeaderInvalidSignature
            | Self::VerifyCounterHeaderInvalidEcdsaKey
            | Self::VerifyCounterHeaderInvalidEddsaKey
            | Self::VerifyCounterHeaderInvalidRsaKey
            | Self::VerifyCounterHeaderRsaFailedSigning
            | Self::VerifyCounterHeaderSigning
            | Self::VerifyCounterHeaderInvalidAlgorithmName
            | Self::VerifyCounterHeaderInvalidKeyFormat
            | Self::VerifyCounterHeaderMissingRequiredClaim
            | Self::VerifyCounterHeaderInvalidClaimFormat
            | Self::VerifyCounterHeaderExpiredSignature
            | Self::VerifyCounterHeaderInvalidIssuer
            | Self::VerifyCounterHeaderInvalidAudience
            | Self::VerifyCounterHeaderInvalidSubject
            | Self::VerifyCounterHeaderImmatureSignature
            | Self::VerifyCounterHeaderInvalidAlgorithm
            | Self::VerifyCounterHeaderMissingAlgorithm
            | Self::VerifyCounterHeaderProvider
            | Self::VerifyCounterHeaderBase64InvalidByte
            | Self::VerifyCounterHeaderBase64InvalidLength
            | Self::VerifyCounterHeaderBase64InvalidLastSymbol
            | Self::VerifyCounterHeaderBase64InvalidPadding
            | Self::VerifyCounterHeaderJsonIo
            | Self::VerifyCounterHeaderJsonSyntax
            | Self::VerifyCounterHeaderJsonData
            | Self::VerifyCounterHeaderJsonEof
            | Self::VerifyCounterHeaderUtf8InvalidSequence
            | Self::VerifyCounterHeaderUtf8IncompleteSequence
            | Self::VerifyCounterHeaderUnknownKind
            | Self::VerifyCounterDecodingKeyInvalidToken
            | Self::VerifyCounterDecodingKeyInvalidSignature
            | Self::VerifyCounterDecodingKeyInvalidEcdsaKey
            | Self::VerifyCounterDecodingKeyInvalidEddsaKey
            | Self::VerifyCounterDecodingKeyInvalidRsaKey
            | Self::VerifyCounterDecodingKeyRsaFailedSigning
            | Self::VerifyCounterDecodingKeySigning
            | Self::VerifyCounterDecodingKeyInvalidAlgorithmName
            | Self::VerifyCounterDecodingKeyInvalidKeyFormat
            | Self::VerifyCounterDecodingKeyMissingRequiredClaim
            | Self::VerifyCounterDecodingKeyInvalidClaimFormat
            | Self::VerifyCounterDecodingKeyExpiredSignature
            | Self::VerifyCounterDecodingKeyInvalidIssuer
            | Self::VerifyCounterDecodingKeyInvalidAudience
            | Self::VerifyCounterDecodingKeyInvalidSubject
            | Self::VerifyCounterDecodingKeyImmatureSignature
            | Self::VerifyCounterDecodingKeyInvalidAlgorithm
            | Self::VerifyCounterDecodingKeyMissingAlgorithm
            | Self::VerifyCounterDecodingKeyProvider
            | Self::VerifyCounterDecodingKeyBase64InvalidByte
            | Self::VerifyCounterDecodingKeyBase64InvalidLength
            | Self::VerifyCounterDecodingKeyBase64InvalidLastSymbol
            | Self::VerifyCounterDecodingKeyBase64InvalidPadding
            | Self::VerifyCounterDecodingKeyJsonIo
            | Self::VerifyCounterDecodingKeyJsonSyntax
            | Self::VerifyCounterDecodingKeyJsonData
            | Self::VerifyCounterDecodingKeyJsonEof
            | Self::VerifyCounterDecodingKeyUtf8InvalidSequence
            | Self::VerifyCounterDecodingKeyUtf8IncompleteSequence
            | Self::VerifyCounterDecodingKeyUnknownKind
            | Self::CounterFieldHeaderInvalidToken
            | Self::CounterFieldHeaderInvalidSignature
            | Self::CounterFieldHeaderInvalidEcdsaKey
            | Self::CounterFieldHeaderInvalidEddsaKey
            | Self::CounterFieldHeaderInvalidRsaKey
            | Self::CounterFieldHeaderRsaFailedSigning
            | Self::CounterFieldHeaderSigning
            | Self::CounterFieldHeaderInvalidAlgorithmName
            | Self::CounterFieldHeaderInvalidKeyFormat
            | Self::CounterFieldHeaderMissingRequiredClaim
            | Self::CounterFieldHeaderInvalidClaimFormat
            | Self::CounterFieldHeaderExpiredSignature
            | Self::CounterFieldHeaderInvalidIssuer
            | Self::CounterFieldHeaderInvalidAudience
            | Self::CounterFieldHeaderInvalidSubject
            | Self::CounterFieldHeaderImmatureSignature
            | Self::CounterFieldHeaderInvalidAlgorithm
            | Self::CounterFieldHeaderMissingAlgorithm
            | Self::CounterFieldHeaderProvider
            | Self::CounterFieldHeaderBase64InvalidByte
            | Self::CounterFieldHeaderBase64InvalidLength
            | Self::CounterFieldHeaderBase64InvalidLastSymbol
            | Self::CounterFieldHeaderBase64InvalidPadding
            | Self::CounterFieldHeaderJsonIo
            | Self::CounterFieldHeaderJsonSyntax
            | Self::CounterFieldHeaderJsonData
            | Self::CounterFieldHeaderJsonEof
            | Self::CounterFieldHeaderUtf8InvalidSequence
            | Self::CounterFieldHeaderUtf8IncompleteSequence
            | Self::CounterFieldHeaderUnknownKind
            | Self::VerifyCounterTokenInvalidToken
            | Self::VerifyCounterTokenInvalidSignature
            | Self::VerifyCounterTokenInvalidEcdsaKey
            | Self::VerifyCounterTokenInvalidEddsaKey
            | Self::VerifyCounterTokenInvalidRsaKey
            | Self::VerifyCounterTokenRsaFailedSigning
            | Self::VerifyCounterTokenSigning
            | Self::VerifyCounterTokenInvalidAlgorithmName
            | Self::VerifyCounterTokenInvalidKeyFormat
            | Self::VerifyCounterTokenInvalidClaimFormat
            | Self::VerifyCounterTokenInvalidIssuer
            | Self::VerifyCounterTokenInvalidAudience
            | Self::VerifyCounterTokenInvalidSubject
            | Self::VerifyCounterTokenImmatureSignature
            | Self::VerifyCounterTokenInvalidAlgorithm
            | Self::VerifyCounterTokenMissingAlgorithm
            | Self::VerifyCounterTokenProvider
            | Self::VerifyCounterTokenBase64InvalidByte
            | Self::VerifyCounterTokenBase64InvalidLength
            | Self::VerifyCounterTokenBase64InvalidLastSymbol
            | Self::VerifyCounterTokenBase64InvalidPadding
            | Self::VerifyCounterTokenJsonIo
            | Self::VerifyCounterTokenJsonSyntax
            | Self::VerifyCounterTokenJsonData
            | Self::VerifyCounterTokenJsonEof
            | Self::VerifyCounterTokenUtf8InvalidSequence
            | Self::VerifyCounterTokenUtf8IncompleteSequence
            | Self::VerifyCounterTokenUnknownKind
            | Self::VerifyCounterJwkJsonIo
            | Self::VerifyCounterJwkJsonSyntax
            | Self::VerifyCounterJwkJsonData
            | Self::VerifyCounterJwkJsonEof
            | Self::CompactClaimsJsonIo
            | Self::CompactClaimsJsonSyntax
            | Self::CompactClaimsJsonData
            | Self::CompactClaimsJsonEof
            | Self::RegisteredClaimsJsonIo
            | Self::RegisteredClaimsJsonSyntax
            | Self::RegisteredClaimsJsonData
            | Self::RegisteredClaimsJsonEof
            | Self::CompactClaimsBase64InvalidByte
            | Self::CompactClaimsBase64InvalidLength
            | Self::CompactClaimsBase64InvalidLastSymbol
            | Self::CompactClaimsBase64InvalidPadding
            | Self::RegisteredClaimsBase64InvalidByte
            | Self::RegisteredClaimsBase64InvalidLength
            | Self::RegisteredClaimsBase64InvalidLastSymbol
            | Self::RegisteredClaimsBase64InvalidPadding
            | Self::VerifyCounterHeaderKidMismatch
            | Self::VerifyCounterHeaderAlgorithmMismatch
            | Self::CounterSigningKeyUnavailable
            | Self::CounterAlgorithmUnsupported
            | Self::CompactClaimsSegmentsInvalid
            | Self::RegisteredClaimsSegmentsInvalid
            | Self::CounterIssuerInvalid
            | Self::CounterFieldKidMissing
            | Self::CounterFieldAlgorithmUnsupported
            | Self::CounterFieldIssuedAtInvalid
            | Self::VerifyCounterTokenMissingRequiredClaim
            | Self::VerifyCounterTokenExpiredSignature => Self::JwsVerificationFailed,
            Self::KeyHistoryUnavailable => Self::KeyHistoryUnavailable,
            Self::JwksSnapshotSha256Mismatch => Self::JwksSnapshotSha256Mismatch,
            Self::JwtAudienceOrSchemaInvalid => Self::JwtAudienceOrSchemaInvalid,
            Self::JwtDigestMismatch => Self::JwtDigestMismatch,
            Self::JwtSubjectMismatch => Self::JwtSubjectMismatch,
            Self::JwtBodyClaimMismatch | Self::JwtEmailMissing => Self::JwtBodyClaimMismatch,
            Self::VerifiedEmailUnavailable => Self::VerifiedEmailUnavailable,
            Self::CounterJwtUnauthorizedParty => Self::CounterJwtUnauthorizedParty,
            Self::StaleGeneration => Self::StaleGeneration,
        }
    }
}
