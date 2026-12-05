use bip39::{Language, Mnemonic};
use rand_core::{OsRng, RngCore};
use zeroize::Zeroizing;

use facets_zeroizing_buffer::FixedCapacityZeroizingBuffer;

const RECOVERY_ENTROPY_LEN: usize = 32;
const BIP39_WORD_SLOT_BYTES: usize = 9;
pub const RECOVERY_PHRASE_WORD_COUNT: usize = 24;

#[derive(PartialEq, Eq)]
pub struct RecoveryPhraseWords {
    words: Vec<Zeroizing<String>>,
}

impl RecoveryPhraseWords {
    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn word_at(&self, index: usize) -> Option<&str> {
        self.words.get(index).map(|word| word.as_str())
    }

    pub fn into_zeroizing_plain_words(self) -> Vec<Zeroizing<String>> {
        self.words
    }

    pub fn from_ordered_words<I, W>(words: I) -> Result<Self, super::VaultProviderFailure>
    where
        I: IntoIterator<Item = W>,
        W: AsRef<str>,
    {
        let phrase = normalized_phrase_from_words(words).ok_or_else(|| {
            recovery_phrase_failure(
                crate::VaultProviderDiagnosticClass::RecoveryPhraseNormalizationFailed,
            )
        })?;
        let mnemonic = parse_bip39_phrase(phrase.as_str())?;
        Self::from_mnemonic(mnemonic).ok_or_else(|| {
            recovery_phrase_failure(
                crate::VaultProviderDiagnosticClass::RecoveryPhraseRenderingFailed,
            )
        })
    }

    pub(crate) fn to_zeroizing_phrase(&self) -> Zeroizing<String> {
        Zeroizing::new(
            self.words
                .iter()
                .map(|word| word.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        )
    }

    fn from_mnemonic(mnemonic: Mnemonic) -> Option<Self> {
        let phrase = render_recovery_mnemonic(&mnemonic)?;
        Some(Self {
            words: phrase
                .split(' ')
                .map(|word| Zeroizing::new(word.to_string()))
                .collect(),
        })
    }
}

pub fn generate_recovery_phrase() -> RecoveryPhraseWords {
    let mut entropy = Zeroizing::new([0_u8; RECOVERY_ENTROPY_LEN]);
    OsRng.fill_bytes(&mut *entropy);
    let mnemonic = Mnemonic::from_entropy_in(Language::English, entropy.as_ref())
        .expect("256-bit recovery entropy should form a BIP-39 mnemonic");
    RecoveryPhraseWords::from_mnemonic(mnemonic)
        .expect("256-bit recovery entropy should render a valid BIP-39 phrase")
}

fn render_recovery_mnemonic(mnemonic: &Mnemonic) -> Option<Zeroizing<String>> {
    let mut rendered = FixedCapacityZeroizingBuffer::with_fixed_capacity(
        mnemonic.word_count() * BIP39_WORD_SLOT_BYTES,
    );
    for (index, word) in mnemonic.words().enumerate() {
        if index > 0 {
            rendered.append_str(" ")?;
        }
        rendered.append_str(word)?;
    }
    rendered.into_zeroizing_string()
}

pub(crate) fn normalize_recovery_phrase(phrase: &str) -> Zeroizing<String> {
    normalized_phrase_from_words(phrase.split_whitespace())
        .unwrap_or_else(|| Zeroizing::new(String::new()))
}

fn normalized_phrase_from_words<I, W>(words: I) -> Option<Zeroizing<String>>
where
    I: IntoIterator<Item = W>,
    W: AsRef<str>,
{
    let mut normalized = FixedCapacityZeroizingBuffer::with_fixed_capacity(
        RECOVERY_PHRASE_WORD_COUNT * BIP39_WORD_SLOT_BYTES,
    );
    let mut is_empty = true;
    for word in words {
        let word = Zeroizing::new(word.as_ref().trim().to_ascii_lowercase());
        if word.is_empty() {
            return None;
        }
        if !is_empty {
            normalized.append_str(" ")?;
        }
        normalized.append_str(word.as_str())?;
        is_empty = false;
    }
    if is_empty {
        return None;
    }
    normalized.into_zeroizing_string()
}

pub(crate) fn parse_bip39_phrase(phrase: &str) -> Result<Mnemonic, super::VaultProviderFailure> {
    let normalized = normalize_recovery_phrase(phrase);
    if normalized.split(' ').count() != RECOVERY_PHRASE_WORD_COUNT {
        return Err(recovery_phrase_failure(
            crate::VaultProviderDiagnosticClass::RecoveryPhraseBadWordCount,
        ));
    }
    Mnemonic::parse_in_normalized(Language::English, normalized.as_str()).map_err(|error| {
        recovery_phrase_failure(match error {
            bip39::Error::BadWordCount(_) => {
                crate::VaultProviderDiagnosticClass::RecoveryPhraseBadWordCount
            }
            bip39::Error::UnknownWord(_) => {
                crate::VaultProviderDiagnosticClass::RecoveryPhraseUnknownWord
            }
            bip39::Error::BadEntropyBitCount(_) => {
                crate::VaultProviderDiagnosticClass::RecoveryPhraseBadEntropyBitCount
            }
            bip39::Error::InvalidChecksum => {
                crate::VaultProviderDiagnosticClass::RecoveryPhraseInvalidChecksum
            }
            bip39::Error::AmbiguousLanguages(_) => {
                crate::VaultProviderDiagnosticClass::RecoveryPhraseAmbiguousLanguages
            }
        })
    })
}

fn recovery_phrase_failure(
    diagnostic: crate::VaultProviderDiagnosticClass,
) -> super::VaultProviderFailure {
    super::VaultProviderFailure::new(super::VaultDenialCategory::ProviderUnavailable, diagnostic)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_PHRASE: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
    const INVALID_CHECKSUM_PHRASE: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
    const TWELVE_WORD_PHRASE: &str =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    #[test]
    fn generated_recovery_phrase_is_valid_bip39_and_rejects_bad_checksum() {
        let generated = generate_recovery_phrase();
        let phrase = generated.to_zeroizing_phrase();

        assert_eq!(phrase.split(' ').count(), RECOVERY_PHRASE_WORD_COUNT);
        assert!(parse_bip39_phrase(&phrase).is_ok());
        assert!(
            generate_recovery_phrase() != generated,
            "each generation draws fresh entropy"
        );

        let mut tampered_words = phrase.split(' ').map(str::to_string).collect::<Vec<_>>();
        let original_last_word = tampered_words[23].clone();
        let replacement = Language::English
            .word_list()
            .iter()
            .copied()
            .find(|candidate| {
                if *candidate == original_last_word {
                    return false;
                }
                tampered_words[23] = (*candidate).to_string();
                parse_bip39_phrase(&tampered_words.join(" ")).is_err()
            })
            .expect("at least one alternate BIP-39 word should invalidate the checksum");
        tampered_words[23] = replacement.to_string();

        assert!(RecoveryPhraseWords::from_ordered_words(tampered_words.iter()).is_err());
    }

    #[test]
    fn recovery_phrase_normalization_is_zeroizing_on_success_and_rejection() {
        fn require_zeroize_on_drop<T: zeroize::ZeroizeOnDrop>() {}
        fn require_zeroizing_string(_: &Zeroizing<String>) {}
        fn require_zeroizing_words(_: &[Zeroizing<String>]) {}

        require_zeroize_on_drop::<Mnemonic>();
        let normalized: Zeroizing<String> = normalize_recovery_phrase("  ABANDON   ability  ");
        assert_eq!(normalized.as_str(), "abandon ability");
        assert!(normalized_phrase_from_words(["abandon", "   "]).is_none());
        assert_eq!(
            normalized_phrase_from_words(["abstract"; RECOVERY_PHRASE_WORD_COUNT])
                .expect("the longest phrase fits")
                .len(),
            RECOVERY_PHRASE_WORD_COUNT * BIP39_WORD_SLOT_BYTES - 1
        );
        assert!(
            normalized_phrase_from_words(["abstract"; RECOVERY_PHRASE_WORD_COUNT + 1]).is_none(),
            "an input past the longest phrase is refused rather than grown into"
        );

        let parsed = parse_bip39_phrase(VALID_PHRASE).expect("known BIP-39 phrase should parse");
        let rendered = render_recovery_mnemonic(&parsed).expect("a parsed phrase renders");
        require_zeroizing_string(&rendered);
        assert_eq!(rendered.as_str(), VALID_PHRASE);
        assert!(parse_bip39_phrase(INVALID_CHECKSUM_PHRASE).is_err());
        assert!(
            parse_bip39_phrase(TWELVE_WORD_PHRASE).is_err(),
            "a valid twelve-word BIP-39 phrase is refused: only 24-word phrases exist"
        );

        let ordered = RecoveryPhraseWords::from_ordered_words(VALID_PHRASE.split(' '))
            .expect("known ordered BIP-39 words should build");
        require_zeroizing_words(&ordered.words);
        require_zeroizing_words(&generate_recovery_phrase().words);
        assert!(
            RecoveryPhraseWords::from_ordered_words(INVALID_CHECKSUM_PHRASE.split(' ')).is_err()
        );
    }
}
