use facets_host::{DeviceLinkCodeEntry, EnteredRecoveryPhrase, RecoveryPhraseEntry};
use facets_runtime::{
    RuntimeDiagnosticErrorClass as Class, RuntimeRecoveryPhraseNativeDisplay, Zeroizing,
};
use std::sync::Arc;

#[uniffi::export(with_foreign)]
pub trait NativeRecoveryPhraseScreen: Send + Sync {
    fn show(&self, request_json: String) -> u64;

    fn enter(&self, request_json: String) -> u64;

    fn release(&self, response: u64);
}

#[derive(uniffi::Enum)]
pub enum NativeDeviceLinkAnswer {
    Entered { code: String },
    Closed,
    Unavailable,
}

#[uniffi::export(with_foreign)]
pub trait NativeDeviceLinkScreen: Send + Sync {
    fn read_code(&self, expires_at_unix_ms: u64) -> NativeDeviceLinkAnswer;

    fn show_code(&self, code_text: String, expires_at_unix_ms: u64) -> NativeDeviceLinkAnswer;

    fn close_code(&self);
}

#[derive(uniffi::Record)]
pub struct NativeWordComparison {
    pub peer_display_name: String,
    pub words: Vec<String>,
    pub checksum_word: String,
    pub expires_at_unix_ms: u64,
}

#[uniffi::export(with_foreign)]
pub trait NativeVerificationWordsScreen: Send + Sync {
    fn compare(&self, request: NativeWordComparison) -> bool;
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ShowRequest<'a> {
    words: Vec<&'a str>,
    challenge_slots: Vec<ChallengeSlot>,
    replaces_earlier_phrase: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ChallengeSlot {
    position: usize,
    expected_word_length: usize,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EnterRequest {
    purpose: facets_host::RecoveryPhraseEntryPurpose,
    word_count: usize,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer<'a> {
    status: &'a str,
    #[serde(default, borrow)]
    words: Vec<AnsweredWord<'a>>,
}

#[derive(serde::Deserialize)]
struct AnsweredWord<'a> {
    position: usize,
    word: &'a str,
}

struct WordsOnScreen(Vec<(usize, Zeroizing<String>)>);

impl EnteredRecoveryPhrase for WordsOnScreen {
    fn with_words(
        &self,
        use_words: &mut dyn FnMut(&[(usize, Zeroizing<String>)]),
    ) -> Result<(), &'static str> {
        use_words(&self.0);
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) struct ForeignRecoveryPhraseScreen {
    screen: Arc<dyn NativeRecoveryPhraseScreen>,
    diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
}

impl ForeignRecoveryPhraseScreen {
    pub(crate) fn new(
        screen: Arc<dyn NativeRecoveryPhraseScreen>,
        diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
    ) -> Self {
        Self {
            screen,
            diagnostics,
        }
    }

    fn request(
        &self,
        context: Class,
        request: &impl serde::Serialize,
    ) -> Result<String, &'static str> {
        serde_json::to_string(request).map_err(|error| self.json_failure(context, &error))
    }

    fn json_failure(&self, context: Class, error: &serde_json::Error) -> &'static str {
        self.diagnostics.record_runtime_local_cause(
            facets_runtime::RuntimeDiagnosticStage::ACCOUNT_AUTH,
            context,
            facets_runtime::JsonFailureSite::NativeRecoveryPhraseScreenJson.class(error.classify()),
            false,
        );
        Class::NATIVE_RECOVERY_PHRASE_UNAVAILABLE.as_str()
    }

    fn answer(&self, response: u64, done: &str) -> RecoveryPhraseEntry {
        let unavailable = Class::NATIVE_RECOVERY_PHRASE_UNAVAILABLE.as_str();
        let raw = usize::try_from(response)
            .map(std::ptr::with_exposed_provenance_mut::<std::ffi::c_char>)
            .or(Err(unavailable))?;
        let bytes = unsafe {
            facets_host::take_platform_unlock_response(raw, |raw| {
                self.screen.release(raw.expose_provenance() as u64)
            })
        }
        .ok_or(unavailable)?;
        let answer: Answer = serde_json::from_slice(&bytes).map_err(|error| {
            self.json_failure(Class::NATIVE_RECOVERY_REVEAL_RESPONSE_JSON, &error)
        })?;
        match answer.status {
            "dismissed" => Ok(None),
            status if status == done => Ok(Some(Box::new(WordsOnScreen(
                answer
                    .words
                    .iter()
                    .map(|answered| (answered.position, Zeroizing::new(answered.word.to_owned())))
                    .collect(),
            )))),
            _ => Err(unavailable),
        }
    }

    pub(crate) fn enter(
        &self,
        purpose: facets_host::RecoveryPhraseEntryPurpose,
    ) -> RecoveryPhraseEntry {
        let request = self.request(
            Class::NATIVE_RECOVERY_REVEAL_REQUEST_SERIALIZATION,
            &EnterRequest {
                purpose,
                word_count: facets_runtime::RECOVERY_PHRASE_WORD_COUNT,
            },
        )?;
        self.answer(self.screen.enter(request), "entered")
    }
}

impl facets_host::RecoveryPhraseScreen for ForeignRecoveryPhraseScreen {
    fn claim(&mut self) -> Result<(), &'static str> {
        Ok(())
    }

    fn while_claimed<R>(&self, work: impl FnOnce() -> R) -> Result<R, &'static str> {
        Ok(work())
    }

    fn show(&mut self, display: RuntimeRecoveryPhraseNativeDisplay) -> RecoveryPhraseEntry {
        let words = display.words.into_zeroizing_plain_words();
        let request = self.request(
            Class::NATIVE_RECOVERY_REVEAL_REQUEST_SERIALIZATION,
            &ShowRequest {
                words: words.iter().map(|word| word.as_str()).collect(),
                challenge_slots: display
                    .challenge_slots
                    .iter()
                    .map(|slot| ChallengeSlot {
                        position: slot.position,
                        expected_word_length: slot.expected_word_length,
                    })
                    .collect(),
                replaces_earlier_phrase: display.replaces_earlier_phrase,
            },
        )?;
        drop(words);
        self.answer(self.screen.show(request), "confirmed")
    }
}

pub(crate) struct ForeignDeviceLinkScreen(pub(crate) Arc<dyn NativeDeviceLinkScreen>);

impl ForeignDeviceLinkScreen {
    fn entry(answer: NativeDeviceLinkAnswer) -> DeviceLinkCodeEntry {
        match answer {
            NativeDeviceLinkAnswer::Entered { code } => {
                DeviceLinkCodeEntry::Entered(Zeroizing::new(code))
            }
            NativeDeviceLinkAnswer::Closed => DeviceLinkCodeEntry::Closed,
            NativeDeviceLinkAnswer::Unavailable => {
                DeviceLinkCodeEntry::Failed("native-device-link-unavailable")
            }
        }
    }
}

impl facets_host::DeviceLinkScreen for ForeignDeviceLinkScreen {
    fn read_code(&self, expires_at_unix_ms: u64) -> DeviceLinkCodeEntry {
        Self::entry(self.0.read_code(expires_at_unix_ms))
    }

    fn show_code(&self, code_text: &str, expires_at_unix_ms: u64) -> DeviceLinkCodeEntry {
        Self::entry(self.0.show_code(code_text.to_owned(), expires_at_unix_ms))
    }

    fn close_code(&self) {
        self.0.close_code();
    }
}
