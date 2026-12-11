use bip39::Language;
use facets_runtime::RuntimeRecoveryPhraseNativeDisplay;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};
use tauri::Manager;
use zeroize::Zeroizing;

const HELPER_FAILURE_REASON: &str = "native-recovery-window-unavailable";
use facets_runtime::RECOVERY_PHRASE_WORD_COUNT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeRecoveryCeremonyKind {
    RevealPending,
    Reveal { display_session_id: u64 },
    RestorePhraseEntry,
    BackupSavePhraseEntry,
    BackupRestorePhraseEntry,
    AccountDeletionPhraseEntry,
}

use facets_host::RecoveryPhraseEntryPurpose as NativeRecoveryPhraseEntryPurpose;

impl NativeRecoveryCeremonyKind {
    fn for_phrase_entry(purpose: NativeRecoveryPhraseEntryPurpose) -> Self {
        match purpose {
            NativeRecoveryPhraseEntryPurpose::AccountRecovery => Self::RestorePhraseEntry,
            NativeRecoveryPhraseEntryPurpose::BackupSave => Self::BackupSavePhraseEntry,
            NativeRecoveryPhraseEntryPurpose::BackupRestore => Self::BackupRestorePhraseEntry,
            NativeRecoveryPhraseEntryPurpose::AccountDeletion => Self::AccountDeletionPhraseEntry,
        }
    }

    fn phrase_entry_purpose(self) -> Option<NativeRecoveryPhraseEntryPurpose> {
        match self {
            Self::RestorePhraseEntry => Some(NativeRecoveryPhraseEntryPurpose::AccountRecovery),
            Self::BackupSavePhraseEntry => Some(NativeRecoveryPhraseEntryPurpose::BackupSave),
            Self::BackupRestorePhraseEntry => Some(NativeRecoveryPhraseEntryPurpose::BackupRestore),
            Self::AccountDeletionPhraseEntry => {
                Some(NativeRecoveryPhraseEntryPurpose::AccountDeletion)
            }
            Self::RevealPending | Self::Reveal { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeRecoveryCeremonyLifecycleEvent {
    MainWindowClosed,
    VaultLocked,
    Quit,
    AuthorityLost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeRecoveryCeremonyTransition {
    Continue,
    Cancel { ceremony_id: u64 },
    AlreadyCancelling,
    Inactive,
}

#[derive(Clone)]
struct ActiveNativeRecoveryCeremony {
    ceremony_id: u64,
    kind: NativeRecoveryCeremonyKind,
    shared: Arc<NativeRecoveryCeremonyShared>,
}

impl std::fmt::Debug for ActiveNativeRecoveryCeremony {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ActiveNativeRecoveryCeremony")
            .field("ceremony_id", &self.ceremony_id)
            .field("kind", &self.kind)
            .field("cancel_requested", &self.shared.is_cancelled())
            .finish()
    }
}

impl PartialEq for ActiveNativeRecoveryCeremony {
    fn eq(&self, other: &Self) -> bool {
        self.ceremony_id == other.ceremony_id
            && self.kind == other.kind
            && self.shared.is_cancelled() == other.shared.is_cancelled()
    }
}

impl Eq for ActiveNativeRecoveryCeremony {}

#[derive(Default)]
struct NativeRecoveryCeremonyShared {
    state: Mutex<NativeRecoveryCeremonySharedState>,
}

#[derive(Default)]
struct NativeRecoveryCeremonySharedState {
    cancel_requested: bool,
    words: Option<Vec<(usize, Zeroizing<String>)>>,
}

impl NativeRecoveryCeremonyShared {
    fn is_cancelled(&self) -> bool {
        match self.state.lock() {
            Ok(state) => state.cancel_requested,
            Err(poisoned) => {
                let mut state = poisoned.into_inner();
                state.cancel_requested = true;
                state.words.take();
                true
            }
        }
    }

    fn is_authorized(&self) -> bool {
        match self.state.lock() {
            Ok(state) => !state.cancel_requested,
            Err(poisoned) => {
                let mut state = poisoned.into_inner();
                state.cancel_requested = true;
                state.words.take();
                false
            }
        }
    }

    fn cancel(&self) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if state.cancel_requested {
            return false;
        }
        state.cancel_requested = true;
        state.words.take();
        true
    }

    fn bind_words(&self, words: Vec<(usize, Zeroizing<String>)>) -> Result<(), &'static str> {
        let mut state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => {
                let mut state = poisoned.into_inner();
                state.cancel_requested = true;
                state.words.take();
                return Err("native-recovery-window-authority-lost");
            }
        };
        if state.cancel_requested || state.words.is_some() {
            return Err("native-recovery-window-authority-lost");
        }
        state.words = Some(words);
        Ok(())
    }

    fn with_authorized<R>(&self, operation: impl FnOnce() -> R) -> Result<R, &'static str> {
        let state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => {
                let mut state = poisoned.into_inner();
                state.cancel_requested = true;
                state.words.take();
                return Err("native-recovery-window-authority-lost");
            }
        };
        if state.cancel_requested {
            return Err("native-recovery-window-authority-lost");
        }
        Ok(operation())
    }

    fn with_authorized_words<R>(
        &self,
        operation: impl FnOnce(&[(usize, Zeroizing<String>)]) -> R,
    ) -> Result<R, &'static str> {
        let state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => {
                let mut state = poisoned.into_inner();
                state.cancel_requested = true;
                state.words.take();
                return Err("native-recovery-window-authority-lost");
            }
        };
        if state.cancel_requested {
            return Err("native-recovery-window-authority-lost");
        }
        let words = state
            .words
            .as_deref()
            .ok_or("native-recovery-window-authority-lost")?;
        Ok(operation(words))
    }

    #[cfg(test)]
    fn has_material_for_test(&self) -> bool {
        match self.state.lock() {
            Ok(state) => state.words.is_some(),
            Err(poisoned) => poisoned.into_inner().words.is_some(),
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct NativeRecoveryCeremonyHost {
    diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
    next_ceremony_id: Arc<AtomicU64>,
    active: Arc<Mutex<Option<ActiveNativeRecoveryCeremony>>>,
}

enum NativeRecoveryLifecycleObservationError {
    Unavailable,
}

impl NativeRecoveryLifecycleObservationError {
    fn reason(&self) -> &'static str {
        match self {
            Self::Unavailable => "native-recovery-window-unavailable",
        }
    }
}

impl NativeRecoveryCeremonyHost {
    pub(crate) fn new(diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>) -> Self {
        Self {
            diagnostics,
            next_ceremony_id: Arc::default(),
            active: Arc::default(),
        }
    }

    fn begin_lease(
        &self,
        kind: NativeRecoveryCeremonyKind,
    ) -> Result<NativeRecoveryCeremonyLease, &'static str> {
        self.begin_lease_with_observer(kind, platform::begin_lifecycle_observation)
    }

    fn begin_lease_with_observer(
        &self,
        kind: NativeRecoveryCeremonyKind,
        begin_observation: impl FnOnce(
            u64,
            &Arc<NativeRecoveryCeremonyShared>,
        ) -> Result<(), NativeRecoveryLifecycleObservationError>,
    ) -> Result<NativeRecoveryCeremonyLease, &'static str> {
        let (ceremony_id, shared) = {
            let mut active = match self.active.lock() {
                Ok(active) => active,
                Err(poisoned) => {
                    if let Some(active) = poisoned.into_inner().as_ref() {
                        active.shared.cancel();
                    }
                    return Err("native-recovery-window-unavailable");
                }
            };
            if active.is_some() {
                return Err("native-recovery-window-unavailable");
            }
            let previous_ceremony_id = self
                .next_ceremony_id
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |current| {
                    current.checked_add(1)
                })
                .map_err(|exhausted_ceremony_id| {
                    let _ = exhausted_ceremony_id;
                    self.diagnostics.record_runtime_local_failure(
                        "native-account-ceremony",
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_CEREMONY_COUNTER_EXHAUSTED,
                        false,
                    );
                    "native-recovery-window-unavailable"
                })?;
            let ceremony_id = previous_ceremony_id + 1;
            let shared = Arc::new(NativeRecoveryCeremonyShared::default());
            *active = Some(ActiveNativeRecoveryCeremony {
                ceremony_id,
                kind,
                shared: Arc::clone(&shared),
            });
            (ceremony_id, shared)
        };

        if let Err(error) = begin_observation(ceremony_id, &shared) {
            platform::end_lifecycle_observation(ceremony_id);
            self.clear(ceremony_id);
            return Err(error.reason());
        }
        let authorized = match self.active.lock() {
            Ok(active) => active.as_ref().is_some_and(|active| {
                active.ceremony_id == ceremony_id
                    && active.kind == kind
                    && Arc::ptr_eq(&active.shared, &shared)
                    && active.shared.is_authorized()
            }),
            Err(poisoned) => {
                if let Some(active) = poisoned.into_inner().as_ref() {
                    active.shared.cancel();
                }
                false
            }
        };
        if !authorized {
            platform::end_lifecycle_observation(ceremony_id);
            self.clear(ceremony_id);
            return Err("native-recovery-window-authority-lost");
        }
        Ok(NativeRecoveryCeremonyLease {
            host: self.clone(),
            ceremony_id,
            kind,
            shared,
        })
    }

    fn begin_reveal_preparation_lease(&self) -> Result<NativeRecoveryCeremonyLease, &'static str> {
        self.begin_lease(NativeRecoveryCeremonyKind::RevealPending)
    }

    fn bind_reveal_lease(
        &self,
        mut lease: NativeRecoveryCeremonyLease,
        display_session_id: u64,
        authority_is_active: impl FnOnce(u64) -> bool,
    ) -> Result<NativeRecoveryCeremonyLease, &'static str> {
        if !authority_is_active(display_session_id) {
            return Err("native-recovery-window-authority-lost");
        }
        let mut active = match self.active.lock() {
            Ok(active) => active,
            Err(poisoned) => {
                if let Some(active) = poisoned.into_inner().as_ref() {
                    active.shared.cancel();
                }
                return Err("native-recovery-window-authority-lost");
            }
        };
        let Some(active) = active.as_mut() else {
            return Err("native-recovery-window-authority-lost");
        };
        if active.ceremony_id != lease.ceremony_id
            || active.kind != NativeRecoveryCeremonyKind::RevealPending
            || lease.kind != NativeRecoveryCeremonyKind::RevealPending
            || !Arc::ptr_eq(&active.shared, &lease.shared)
            || !active.shared.is_authorized()
        {
            return Err("native-recovery-window-authority-lost");
        }
        let kind = NativeRecoveryCeremonyKind::Reveal { display_session_id };
        active.kind = kind;
        lease.kind = kind;
        Ok(lease)
    }

    fn clear(&self, ceremony_id: u64) -> bool {
        let mut active = self
            .active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let owns_active = active
            .as_ref()
            .is_some_and(|active| active.ceremony_id == ceremony_id);
        if owns_active {
            if let Some(current) = active.as_ref() {
                current.shared.cancel();
            }
            *active = None;
        }
        owns_active
    }

    fn ceremony_is_authorized(&self, ceremony_id: u64) -> bool {
        match self.active.lock() {
            Ok(active) => active.as_ref().is_some_and(|active| {
                active.ceremony_id == ceremony_id && active.shared.is_authorized()
            }),
            Err(poisoned) => {
                if let Some(active) = poisoned.into_inner().as_ref() {
                    active.shared.cancel();
                }
                false
            }
        }
    }

    fn handle_lifecycle_event(
        &self,
        event: NativeRecoveryCeremonyLifecycleEvent,
    ) -> NativeRecoveryCeremonyTransition {
        let (mut active, authority_is_poisoned) = match self.active.lock() {
            Ok(active) => (active, false),
            Err(poisoned) => (poisoned.into_inner(), true),
        };
        let Some(active) = active.as_mut() else {
            return NativeRecoveryCeremonyTransition::Inactive;
        };
        if event == NativeRecoveryCeremonyLifecycleEvent::MainWindowClosed && !authority_is_poisoned
        {
            return NativeRecoveryCeremonyTransition::Continue;
        }
        if !active.shared.cancel() {
            return NativeRecoveryCeremonyTransition::AlreadyCancelling;
        }
        NativeRecoveryCeremonyTransition::Cancel {
            ceremony_id: active.ceremony_id,
        }
    }

    fn reveal_authority(
        &self,
    ) -> Result<Option<(u64, u64)>, facets_runtime::RuntimeDiagnosticErrorClass> {
        let active = match self.active.lock() {
            Ok(active) => active,
            Err(poisoned) => {
                if let Some(active) = poisoned.into_inner().as_ref() {
                    active.shared.cancel();
                }
                return Err(
                    facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_AUTHORITY_POISONED,
                );
            }
        };
        Ok(match active.as_ref() {
            Some(ActiveNativeRecoveryCeremony {
                ceremony_id,
                kind: NativeRecoveryCeremonyKind::Reveal { display_session_id },
                shared,
            }) if shared.is_authorized() => Some((*ceremony_id, *display_session_id)),
            _ => None,
        })
    }

    #[cfg(test)]
    fn snapshot_for_test(&self) -> Option<ActiveNativeRecoveryCeremony> {
        self.active
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

struct NativeRecoveryCeremonyLease {
    host: NativeRecoveryCeremonyHost,
    ceremony_id: u64,
    kind: NativeRecoveryCeremonyKind,
    shared: Arc<NativeRecoveryCeremonyShared>,
}

impl NativeRecoveryCeremonyLease {
    fn ceremony_id(&self) -> u64 {
        self.ceremony_id
    }

    fn ensure_authorized(&self) -> Result<(), &'static str> {
        if self.host.ceremony_is_authorized(self.ceremony_id) {
            Ok(())
        } else {
            Err("native-recovery-window-authority-lost")
        }
    }

    fn bind_confirmed_words(
        &self,
        words: Vec<(usize, Zeroizing<String>)>,
    ) -> Result<NativeRecoveryPhraseWords, &'static str> {
        self.ensure_authorized()?;
        self.shared.bind_words(words)?;
        Ok(NativeRecoveryPhraseWords {
            host: self.host.clone(),
            ceremony_id: self.ceremony_id,
            shared: Arc::clone(&self.shared),
        })
    }

    fn with_authorized<R>(&self, operation: impl FnOnce() -> R) -> Result<R, &'static str> {
        self.ensure_authorized()?;
        self.shared.with_authorized(operation)
    }
}

impl Drop for NativeRecoveryCeremonyLease {
    fn drop(&mut self) {
        platform::end_lifecycle_observation(self.ceremony_id);
        self.host.clear(self.ceremony_id);
    }
}

#[derive(Clone)]
struct NativeRecoveryPhraseWords {
    host: NativeRecoveryCeremonyHost,
    ceremony_id: u64,
    shared: Arc<NativeRecoveryCeremonyShared>,
}

impl NativeRecoveryPhraseWords {
    fn ensure_authorized(&self) -> Result<(), &'static str> {
        if self.host.ceremony_is_authorized(self.ceremony_id) {
            Ok(())
        } else {
            Err("native-recovery-window-authority-lost")
        }
    }

    fn with_authorized_words<R>(
        &self,
        operation: impl FnOnce(&[(usize, Zeroizing<String>)]) -> R,
    ) -> Result<R, &'static str> {
        self.ensure_authorized()?;
        self.shared.with_authorized_words(operation)
    }

    #[cfg(test)]
    fn has_material_for_test(&self) -> bool {
        self.shared.has_material_for_test()
    }
}

impl facets_host::EnteredRecoveryPhrase for NativeRecoveryPhraseWords {
    fn with_words(
        &self,
        use_words: &mut dyn FnMut(&[(usize, Zeroizing<String>)]),
    ) -> Result<(), &'static str> {
        self.with_authorized_words(use_words)
    }
}

struct NativeRecoveryPhraseEntry {
    _ceremony: NativeRecoveryCeremonyLease,
    words: NativeRecoveryPhraseWords,
}

impl facets_host::EnteredRecoveryPhrase for NativeRecoveryPhraseEntry {
    fn with_words(
        &self,
        use_words: &mut dyn FnMut(&[(usize, Zeroizing<String>)]),
    ) -> Result<(), &'static str> {
        self.words.with_authorized_words(use_words)
    }
}

pub(crate) async fn enter_native_recovery_phrase(
    app: &tauri::AppHandle<tauri::Wry>,
    purpose: NativeRecoveryPhraseEntryPurpose,
) -> facets_host::RecoveryPhraseEntry {
    let ceremony = app
        .state::<NativeRecoveryCeremonyHost>()
        .begin_lease(NativeRecoveryCeremonyKind::for_phrase_entry(purpose))?;
    let worker_app = app.clone();
    let (ceremony, outcome) = match facets_sync::run_blocking(move || {
        run_native_recovery_phrase_restore_flow(&worker_app, ceremony)
    })
    .await
    {
        Ok(entered) => entered?,
        Err(error) if purpose == NativeRecoveryPhraseEntryPurpose::AccountRecovery => {
            crate::desktop_commands::DesktopCommandError::record_join_failure(
                &app.state::<facets_runtime::FacetsRuntime>(),
                facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_RESTORE_WORKER,
                &error,
            );
            return Err("native-recovery-phrase-unavailable");
        }
        Err(error) => {
            return Err(
                crate::desktop_commands::DesktopCommandError::from_join_error(&error)
                    .native_recovery_phrase_diagnostic_reason(),
            )
        }
    };
    match outcome {
        NativeRecoveryPhraseRestoreOutcome::Confirmed { words } => {
            Ok(Some(Box::new(NativeRecoveryPhraseEntry {
                _ceremony: ceremony,
                words,
            })))
        }
        NativeRecoveryPhraseRestoreOutcome::Dismissed => Ok(None),
        NativeRecoveryPhraseRestoreOutcome::Failed(reason) => Err(reason),
    }
}

pub(crate) struct NativeRecoveryPhraseWindow {
    app: tauri::AppHandle<tauri::Wry>,
    ceremony: Option<NativeRecoveryCeremonyLease>,
}

impl NativeRecoveryPhraseWindow {
    pub(crate) fn new(app: &tauri::AppHandle<tauri::Wry>) -> Self {
        Self {
            app: app.clone(),
            ceremony: None,
        }
    }
}

impl facets_host::RecoveryPhraseScreen for NativeRecoveryPhraseWindow {
    fn claim(&mut self) -> Result<(), &'static str> {
        self.ceremony = Some(
            self.app
                .state::<NativeRecoveryCeremonyHost>()
                .begin_reveal_preparation_lease()?,
        );
        Ok(())
    }

    fn while_claimed<R>(&self, work: impl FnOnce() -> R) -> Result<R, &'static str> {
        self.ceremony
            .as_ref()
            .ok_or("native-recovery-window-authority-lost")?
            .with_authorized(work)
    }

    fn show(
        &mut self,
        display: RuntimeRecoveryPhraseNativeDisplay,
    ) -> facets_host::RecoveryPhraseEntry {
        let ceremony = self
            .ceremony
            .take()
            .ok_or("native-recovery-window-authority-lost")?;
        let shown = display.display_session_id;
        let ceremony = bind_native_recovery_phrase_flow(&self.app, ceremony, shown)?;
        let (ceremony, outcome) = run_native_recovery_phrase_flow(&self.app, ceremony, display)?;
        self.ceremony = Some(ceremony);
        match outcome {
            NativeRecoveryPhraseFlowOutcome::Confirmed {
                display_session_id,
                words,
            } if display_session_id == shown => Ok(Some(Box::new(words))),
            NativeRecoveryPhraseFlowOutcome::Confirmed { .. } => {
                Err("native-recovery-window-authority-lost")
            }
            NativeRecoveryPhraseFlowOutcome::Dismissed => Ok(None),
            NativeRecoveryPhraseFlowOutcome::Failed(reason) => Err(reason),
        }
    }
}

pub(crate) fn handle_lifecycle_event(
    app: &tauri::AppHandle<tauri::Wry>,
    event: NativeRecoveryCeremonyLifecycleEvent,
) {
    if matches!(
        event,
        NativeRecoveryCeremonyLifecycleEvent::VaultLocked
            | NativeRecoveryCeremonyLifecycleEvent::Quit
    ) {
        super::cancel_native_manual_verification_windows();
        super::cancel_native_device_link_windows();
    }
    let host = app.state::<NativeRecoveryCeremonyHost>();
    if let NativeRecoveryCeremonyTransition::Cancel { ceremony_id } =
        host.handle_lifecycle_event(event)
    {
        let cancellation_event = if event == NativeRecoveryCeremonyLifecycleEvent::MainWindowClosed
        {
            NativeRecoveryCeremonyLifecycleEvent::AuthorityLost
        } else {
            event
        };
        platform::cancel(ceremony_id, cancellation_event);
    }
}

pub(crate) fn reconcile_runtime_authority(
    app: &tauri::AppHandle<tauri::Wry>,
    runtime: &facets_runtime::FacetsRuntime,
) {
    if !runtime.background().host_authority_live() {
        super::cancel_native_manual_verification_windows();
    }
    let host = app.state::<NativeRecoveryCeremonyHost>();
    let display_session_id = match host.reveal_authority() {
        Ok(Some((_ceremony_id, display_session_id))) => display_session_id,
        Ok(None) => return,
        Err(error_class) => {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "native-account-ceremony",
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    error_class,
                    false,
                );
            handle_lifecycle_event(app, NativeRecoveryCeremonyLifecycleEvent::AuthorityLost);
            return;
        }
    };
    if !runtime
        .account()
        .recovery_phrase_display_session_is_active(display_session_id)
    {
        if let NativeRecoveryCeremonyTransition::Cancel { ceremony_id } =
            host.handle_lifecycle_event(NativeRecoveryCeremonyLifecycleEvent::AuthorityLost)
        {
            platform::cancel(
                ceremony_id,
                NativeRecoveryCeremonyLifecycleEvent::AuthorityLost,
            );
        }
    }
}

pub(crate) struct NativeRecoveryPhraseConfirmedWord(Zeroizing<String>);

impl NativeRecoveryPhraseConfirmedWord {
    fn new(word: Zeroizing<String>) -> Self {
        Self(word)
    }
}

impl AsRef<str> for NativeRecoveryPhraseConfirmedWord {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

pub(crate) struct NativeRecoveryPhraseRestoreWord(Zeroizing<String>);

impl NativeRecoveryPhraseRestoreWord {
    fn new(word: Zeroizing<String>) -> Self {
        Self(word)
    }
}

impl AsRef<str> for NativeRecoveryPhraseRestoreWord {
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

enum NativeRecoveryPhraseFlowOutcome {
    Confirmed {
        display_session_id: u64,
        words: NativeRecoveryPhraseWords,
    },
    Dismissed,
    Failed(&'static str),
}

enum NativeRecoveryPhraseRestoreOutcome {
    Confirmed { words: NativeRecoveryPhraseWords },
    Dismissed,
    Failed(&'static str),
}

enum UnboundNativeRecoveryPhraseFlowOutcome {
    Confirmed {
        display_session_id: u64,
        words: Vec<(usize, NativeRecoveryPhraseConfirmedWord)>,
    },
    Dismissed,
    Failed(&'static str),
}

enum UnboundNativeRecoveryPhraseRestoreOutcome {
    Confirmed {
        words: Vec<(usize, NativeRecoveryPhraseRestoreWord)>,
    },
    Dismissed,
    Failed(&'static str),
}

fn bind_native_recovery_phrase_flow(
    app: &tauri::AppHandle<tauri::Wry>,
    lease: NativeRecoveryCeremonyLease,
    display_session_id: u64,
) -> Result<NativeRecoveryCeremonyLease, &'static str> {
    let host = app.state::<NativeRecoveryCeremonyHost>();
    let runtime = app.state::<facets_runtime::FacetsRuntime>();
    host.bind_reveal_lease(lease, display_session_id, |display_session_id| {
        runtime
            .account()
            .recovery_phrase_display_session_is_active(display_session_id)
    })
}

fn run_native_recovery_phrase_flow(
    app: &tauri::AppHandle<tauri::Wry>,
    lease: NativeRecoveryCeremonyLease,
    display: RuntimeRecoveryPhraseNativeDisplay,
) -> Result<(NativeRecoveryCeremonyLease, NativeRecoveryPhraseFlowOutcome), &'static str> {
    if lease.kind
        != (NativeRecoveryCeremonyKind::Reveal {
            display_session_id: display.display_session_id,
        })
    {
        return Err("native-recovery-window-authority-lost");
    }
    lease.ensure_authorized()?;
    crate::diagnostics::record_native_account_ceremony_transition(
        app,
        facets_runtime::RuntimeDiagnosticStage::WINDOW_CALL_ENTERED,
        "started",
    );
    let outcome = platform::run(app, lease.ceremony_id(), display, &lease.host.diagnostics);
    crate::diagnostics::record_native_account_ceremony_transition(
        app,
        facets_runtime::RuntimeDiagnosticStage::WINDOW_CALL_RETURNED,
        "completed",
    );
    lease.ensure_authorized()?;
    let outcome = match outcome {
        UnboundNativeRecoveryPhraseFlowOutcome::Confirmed {
            display_session_id,
            words,
        } => NativeRecoveryPhraseFlowOutcome::Confirmed {
            display_session_id,
            words: lease.bind_confirmed_words(
                words
                    .into_iter()
                    .map(|(position, word)| (position, word.0))
                    .collect(),
            )?,
        },
        UnboundNativeRecoveryPhraseFlowOutcome::Dismissed => {
            NativeRecoveryPhraseFlowOutcome::Dismissed
        }
        UnboundNativeRecoveryPhraseFlowOutcome::Failed(reason) => {
            NativeRecoveryPhraseFlowOutcome::Failed(reason)
        }
    };
    Ok((lease, outcome))
}

fn run_native_recovery_phrase_restore_flow(
    app: &tauri::AppHandle<tauri::Wry>,
    lease: NativeRecoveryCeremonyLease,
) -> Result<
    (
        NativeRecoveryCeremonyLease,
        NativeRecoveryPhraseRestoreOutcome,
    ),
    &'static str,
> {
    let purpose = lease
        .kind
        .phrase_entry_purpose()
        .ok_or("native-recovery-window-authority-lost")?;
    lease.ensure_authorized()?;
    let outcome = platform::run_restore(app, lease.ceremony_id(), purpose, &lease.host.diagnostics);
    lease.ensure_authorized()?;
    let outcome = match outcome {
        UnboundNativeRecoveryPhraseRestoreOutcome::Confirmed { words } => {
            NativeRecoveryPhraseRestoreOutcome::Confirmed {
                words: lease.bind_confirmed_words(
                    words
                        .into_iter()
                        .map(|(position, word)| (position, word.0))
                        .collect(),
                )?,
            }
        }
        UnboundNativeRecoveryPhraseRestoreOutcome::Dismissed => {
            NativeRecoveryPhraseRestoreOutcome::Dismissed
        }
        UnboundNativeRecoveryPhraseRestoreOutcome::Failed(reason) => {
            NativeRecoveryPhraseRestoreOutcome::Failed(reason)
        }
    };
    Ok((lease, outcome))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryPhraseHelperRequest<'a> {
    ceremony_id: u64,
    words: Vec<&'a str>,
    challenge_slots: Vec<RecoveryPhraseChallengeSlotPayload>,
    valid_words: &'a [&'static str],
    replaces_earlier_phrase: bool,
}

impl std::fmt::Debug for RecoveryPhraseHelperRequest<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RecoveryPhraseHelperRequest")
            .field("words", &"redacted")
            .field("challenge_slots", &self.challenge_slots)
            .field("valid_words", &self.valid_words.len())
            .field("replaces_earlier_phrase", &self.replaces_earlier_phrase)
            .finish()
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryPhraseChallengeSlotPayload {
    position: usize,
    expected_word_length: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryPhraseHelperResponse {
    status: String,
    confirmed_words: Option<Vec<RecoveryPhraseConfirmedWordPayload>>,
    error_code: Option<String>,
}

impl std::fmt::Debug for RecoveryPhraseHelperResponse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RecoveryPhraseHelperResponse")
            .field("status", &self.status)
            .field(
                "confirmed_words",
                &self.confirmed_words.as_ref().map(|words| words.len()),
            )
            .field("error_code", &self.error_code)
            .finish()
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryPhraseConfirmedWordPayload {
    position: usize,
    word: Zeroizing<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryPhraseRestoreHelperRequest<'a> {
    ceremony_id: u64,
    purpose: NativeRecoveryPhraseEntryPurpose,
    word_count: usize,
    valid_words: &'a [&'static str],
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod platform {
    use std::ffi::{c_void, CStr, CString};
    use std::os::raw::c_char;
    use std::ptr::NonNull;
    use std::sync::Arc;

    #[cfg(target_os = "windows")]
    use crate::native::windows::recovery_phrase_window::{
        facets_native_recovery_phrase_begin_lifecycle_observation,
        facets_native_recovery_phrase_cancel,
        facets_native_recovery_phrase_end_lifecycle_observation,
        facets_native_recovery_phrase_free_string, facets_native_recovery_phrase_restore,
        facets_native_recovery_phrase_show,
    };

    use bip39::Language;
    use facets_runtime::RuntimeRecoveryPhraseNativeDisplay;
    use zeroize::Zeroize;

    use super::{
        response_to_outcome, NativeRecoveryCeremonyShared, NativeRecoveryLifecycleObservationError,
        NativeRecoveryPhraseEntryPurpose, RecoveryPhraseChallengeSlotPayload,
        RecoveryPhraseHelperRequest, RecoveryPhraseHelperResponse,
        RecoveryPhraseRestoreHelperRequest, HELPER_FAILURE_REASON, RECOVERY_PHRASE_WORD_COUNT,
    };

    pub(super) fn begin_lifecycle_observation(
        ceremony_id: u64,
        shared: &Arc<NativeRecoveryCeremonyShared>,
    ) -> Result<(), NativeRecoveryLifecycleObservationError> {
        #[cfg(test)]
        {
            let _ = (ceremony_id, shared);
            return Ok(());
        }

        #[cfg(not(test))]
        {
            let installed = unsafe {
                facets_native_recovery_phrase_begin_lifecycle_observation(
                    ceremony_id,
                    Arc::as_ptr(shared).cast::<c_void>(),
                    Some(native_recovery_lifecycle_callback),
                )
            };
            if installed == 1 {
                Ok(())
            } else {
                Err(NativeRecoveryLifecycleObservationError::Unavailable)
            }
        }
    }

    pub(super) fn end_lifecycle_observation(ceremony_id: u64) {
        #[cfg(not(test))]
        unsafe {
            facets_native_recovery_phrase_end_lifecycle_observation(ceremony_id);
        }
        #[cfg(test)]
        let _ = ceremony_id;
    }

    extern "C" fn native_recovery_lifecycle_callback(
        context: *const c_void,
        _ceremony_id: u64,
        _reason_code: u32,
    ) {
        if context.is_null() {
            return;
        }
        let _ = std::panic::catch_unwind(|| {
            let shared = unsafe { &*context.cast::<NativeRecoveryCeremonyShared>() };
            shared.cancel();
        });
    }

    #[cfg(test)]
    pub(super) fn simulate_lifecycle_callback(shared: &Arc<NativeRecoveryCeremonyShared>) {
        native_recovery_lifecycle_callback(Arc::as_ptr(shared).cast::<c_void>(), 1, 2);
    }

    pub(super) fn run(
        _app: &tauri::AppHandle<tauri::Wry>,
        ceremony_id: u64,
        display: RuntimeRecoveryPhraseNativeDisplay,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::UnboundNativeRecoveryPhraseFlowOutcome {
        let display_session_id = display.display_session_id;
        let replaces_earlier_phrase = display.replaces_earlier_phrase;
        let phrase_words = display.words.into_zeroizing_plain_words();
        let request = RecoveryPhraseHelperRequest {
            ceremony_id,
            words: phrase_words.iter().map(|word| word.as_str()).collect(),
            challenge_slots: display
                .challenge_slots
                .iter()
                .map(|slot| RecoveryPhraseChallengeSlotPayload {
                    position: slot.position,
                    expected_word_length: slot.expected_word_length,
                })
                .collect(),
            valid_words: Language::English.word_list(),
            replaces_earlier_phrase,
        };
        run_helper_flow(display_session_id, &request, diagnostics)
    }

    pub(super) fn run_restore(
        _app: &tauri::AppHandle<tauri::Wry>,
        ceremony_id: u64,
        purpose: NativeRecoveryPhraseEntryPurpose,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::UnboundNativeRecoveryPhraseRestoreOutcome {
        let request = RecoveryPhraseRestoreHelperRequest {
            ceremony_id,
            purpose,
            word_count: RECOVERY_PHRASE_WORD_COUNT,
            valid_words: Language::English.word_list(),
        };
        run_restore_helper_flow(&request, diagnostics)
    }

    fn run_helper_flow(
        display_session_id: u64,
        request: &RecoveryPhraseHelperRequest<'_>,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::UnboundNativeRecoveryPhraseFlowOutcome {
        let request_bytes = match facets_zeroizing_buffer::FixedCapacityZeroizingBuffer::written_by(
            |writer| {
                serde_json::to_writer(writer, request).map_err(|error| {
                    diagnostics.record_runtime_local_cause(
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_REVEAL_REQUEST_SERIALIZATION,
                        crate::desktop_commands::DesktopCommandError::json_error_cause(&error),
                        false,
                    );
                    std::io::Error::from(error)
                })
            },
        ) {
            Ok(bytes) => bytes,
            Err(error) => {
                diagnostics.record_runtime_local_cause(
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_REVEAL_REQUEST_SERIALIZATION,
                        facets_runtime::IoFailureSite::DesktopTauriIo.class(error.kind()),
                        false,
                    );
                return super::UnboundNativeRecoveryPhraseFlowOutcome::Failed(
                    HELPER_FAILURE_REASON,
                );
            }
        };
        let helper_output = run_helper_command(request_bytes.as_bytes());
        drop(request_bytes);

        let mut helper_output = match helper_output {
            Ok(output) => output,
            Err(failure) => {
                return super::UnboundNativeRecoveryPhraseFlowOutcome::Failed(
                    failure.public_reason(),
                )
            }
        };
        let outcome = parse_helper_output(display_session_id, &helper_output, diagnostics);
        helper_output.zeroize();
        outcome
    }

    fn run_restore_helper_flow(
        request: &RecoveryPhraseRestoreHelperRequest<'_>,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::UnboundNativeRecoveryPhraseRestoreOutcome {
        let request_bytes = match facets_zeroizing_buffer::FixedCapacityZeroizingBuffer::written_by(
            |writer| {
                serde_json::to_writer(writer, request).map_err(|error| {
                    diagnostics.record_runtime_local_cause(
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_RESTORE_REQUEST_SERIALIZATION,
                        crate::desktop_commands::DesktopCommandError::json_error_cause(&error),
                        false,
                    );
                    std::io::Error::from(error)
                })
            },
        ) {
            Ok(bytes) => bytes,
            Err(error) => {
                diagnostics.record_runtime_local_cause(
                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_RESTORE_REQUEST_SERIALIZATION,
                        facets_runtime::IoFailureSite::DesktopTauriIo.class(error.kind()),
                        false,
                    );
                return super::UnboundNativeRecoveryPhraseRestoreOutcome::Failed(
                    HELPER_FAILURE_REASON,
                );
            }
        };
        let helper_output = run_restore_helper_command(request_bytes.as_bytes());
        drop(request_bytes);

        let mut helper_output = match helper_output {
            Ok(output) => output,
            Err(failure) => {
                return super::UnboundNativeRecoveryPhraseRestoreOutcome::Failed(
                    failure.public_reason(),
                )
            }
        };
        let outcome = parse_restore_helper_output(&helper_output, diagnostics);
        helper_output.zeroize();
        outcome
    }

    struct RecoveryPhraseHelperOutput {
        status_success: bool,
        stdout: Vec<u8>,
    }

    impl RecoveryPhraseHelperOutput {
        fn zeroize(&mut self) {
            self.stdout.zeroize();
        }
    }

    enum HelperProcessFailure {
        InvalidRequest,
        WindowUnavailable,
    }

    impl HelperProcessFailure {
        fn invalid_request(_error: std::ffi::NulError) -> Self {
            Self::InvalidRequest
        }

        fn public_reason(&self) -> &'static str {
            match self {
                Self::InvalidRequest => "native-recovery-helper-request-invalid",
                Self::WindowUnavailable => HELPER_FAILURE_REASON,
            }
        }
    }

    fn run_helper_command(
        request_bytes: &[u8],
    ) -> Result<RecoveryPhraseHelperOutput, HelperProcessFailure> {
        run_native_helper(request_bytes, NativeRecoveryPhraseResponsePtr::show)
    }

    fn run_restore_helper_command(
        request_bytes: &[u8],
    ) -> Result<RecoveryPhraseHelperOutput, HelperProcessFailure> {
        run_native_helper(request_bytes, NativeRecoveryPhraseResponsePtr::restore)
    }

    fn run_native_helper(
        request_bytes: &[u8],
        call: fn(&CString) -> Result<NativeRecoveryPhraseResponsePtr, HelperProcessFailure>,
    ) -> Result<RecoveryPhraseHelperOutput, HelperProcessFailure> {
        let request = CString::new(request_bytes).map_err(HelperProcessFailure::invalid_request)?;
        let response = call(&request);
        let mut request = request.into_bytes_with_nul();
        request.zeroize();
        let response = response?;
        let stdout = response.to_bytes();
        Ok(RecoveryPhraseHelperOutput {
            status_success: true,
            stdout,
        })
    }

    struct NativeRecoveryPhraseResponsePtr {
        raw: NonNull<c_char>,
    }

    impl NativeRecoveryPhraseResponsePtr {
        fn show(request: &CString) -> Result<Self, HelperProcessFailure> {
            let raw = unsafe {
                facets_native_recovery_phrase_show(
                    request.as_ptr(),
                    native_account_ceremony_stage_callback(),
                )
            };
            let raw = NonNull::new(raw).ok_or(HelperProcessFailure::WindowUnavailable)?;
            Ok(Self { raw })
        }

        fn restore(request: &CString) -> Result<Self, HelperProcessFailure> {
            let raw = unsafe { facets_native_recovery_phrase_restore(request.as_ptr()) };
            let raw = NonNull::new(raw).ok_or(HelperProcessFailure::WindowUnavailable)?;
            Ok(Self { raw })
        }

        fn to_bytes(&self) -> Vec<u8> {
            unsafe { CStr::from_ptr(self.raw.as_ptr()).to_bytes().to_vec() }
        }
    }

    impl Drop for NativeRecoveryPhraseResponsePtr {
        fn drop(&mut self) {
            unsafe {
                let len = CStr::from_ptr(self.raw.as_ptr()).to_bytes().len();
                std::slice::from_raw_parts_mut(self.raw.as_ptr().cast::<u8>(), len + 1).zeroize();
                facets_native_recovery_phrase_free_string(self.raw.as_ptr());
            };
        }
    }

    #[cfg(target_os = "macos")]
    unsafe extern "C" {
        #[cfg(not(test))]
        fn facets_native_recovery_phrase_begin_lifecycle_observation(
            ceremony_id: u64,
            context: *const c_void,
            callback: Option<extern "C" fn(*const c_void, u64, u32)>,
        ) -> u8;
        #[cfg(not(test))]
        fn facets_native_recovery_phrase_end_lifecycle_observation(ceremony_id: u64);
        fn facets_native_recovery_phrase_show(
            request_json: *const c_char,
            diagnostic_callback: Option<extern "C" fn(u32)>,
        ) -> *mut c_char;
        fn facets_native_recovery_phrase_restore(request_json: *const c_char) -> *mut c_char;
        fn facets_native_recovery_phrase_cancel(ceremony_id: u64, reason_code: u32);
        fn facets_native_recovery_phrase_free_string(response_json: *mut c_char);
    }

    pub(super) fn cancel(ceremony_id: u64, event: super::NativeRecoveryCeremonyLifecycleEvent) {
        let reason_code = match event {
            super::NativeRecoveryCeremonyLifecycleEvent::MainWindowClosed => return,
            super::NativeRecoveryCeremonyLifecycleEvent::VaultLocked => 1,
            super::NativeRecoveryCeremonyLifecycleEvent::Quit => 3,
            super::NativeRecoveryCeremonyLifecycleEvent::AuthorityLost => 4,
        };
        unsafe { facets_native_recovery_phrase_cancel(ceremony_id, reason_code) };
    }

    fn native_account_ceremony_stage_callback() -> Option<extern "C" fn(u32)> {
        Some(record_native_account_ceremony_stage)
    }

    extern "C" fn record_native_account_ceremony_stage(stage_code: u32) {
        let stage = match stage_code {
            1 => facets_runtime::RuntimeDiagnosticStage::BRIDGE_INPUT_READY,
            2 => facets_runtime::RuntimeDiagnosticStage::MAIN_DISPATCH_ENTERED,
            3 => facets_runtime::RuntimeDiagnosticStage::WINDOW_CONTROLLER_READY,
            4 => facets_runtime::RuntimeDiagnosticStage::WINDOW_SHOW_ENTERED,
            5 => facets_runtime::RuntimeDiagnosticStage::WINDOW_SHOW_RETURNED,
            _ => return,
        };
        let _ = std::panic::catch_unwind(|| {
            crate::diagnostics::record_native_account_ceremony_transition_prepared(
                stage,
                "completed",
            );
        });
    }

    fn parse_helper_output(
        display_session_id: u64,
        output: &RecoveryPhraseHelperOutput,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::UnboundNativeRecoveryPhraseFlowOutcome {
        let response = match serde_json::from_slice::<RecoveryPhraseHelperResponse>(&output.stdout)
        {
            Ok(response) => response,
            Err(error) => {
                diagnostics.record_runtime_local_cause(
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_REVEAL_RESPONSE_JSON,
                    crate::desktop_commands::DesktopCommandError::json_error_cause(&error),
                    false,
                );
                return super::UnboundNativeRecoveryPhraseFlowOutcome::Failed(
                    HELPER_FAILURE_REASON,
                );
            }
        };
        if !output.status_success && response.status != "failed" {
            return super::UnboundNativeRecoveryPhraseFlowOutcome::Failed(HELPER_FAILURE_REASON);
        }
        response_to_outcome(display_session_id, response)
    }

    fn parse_restore_helper_output(
        output: &RecoveryPhraseHelperOutput,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::UnboundNativeRecoveryPhraseRestoreOutcome {
        let response = match serde_json::from_slice::<RecoveryPhraseHelperResponse>(&output.stdout)
        {
            Ok(response) => response,
            Err(error) => {
                diagnostics.record_runtime_local_cause(
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_RECOVERY_RESTORE_RESPONSE_JSON,
                    crate::desktop_commands::DesktopCommandError::json_error_cause(&error),
                    false,
                );
                return super::UnboundNativeRecoveryPhraseRestoreOutcome::Failed(
                    HELPER_FAILURE_REASON,
                );
            }
        };
        if !output.status_success && response.status != "failed" {
            return super::UnboundNativeRecoveryPhraseRestoreOutcome::Failed(HELPER_FAILURE_REASON);
        }
        super::response_to_restore_outcome(response)
    }

    #[cfg(all(test, target_os = "macos"))]
    mod tests {
        use std::path::{Path, PathBuf};
        use std::process::Command;

        fn compile_native_recovery_phrase_swift(test_source: &str, binary: &Path) {
            let helper = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../native/macos/recovery-phrase-helper");
            let sources: Vec<PathBuf> = [
                "Sources/FacetsRecoveryPhraseHelper/FacetsRecoveryCeremonyAuthority.swift",
                "Sources/FacetsRecoveryPhraseHelper/FacetsRecoveryPhraseWindow.swift",
                "Sources/FacetsRecoveryPhraseHelper/FacetsRecoveryPhraseCaptureProtection.swift",
                test_source,
            ]
            .iter()
            .map(|source| helper.join(source))
            .collect();
            let mut command = Command::new("swiftc");
            command.arg("-parse-as-library").args(&sources);
            for framework in [
                "AppKit",
                "AVFoundation",
                "CoreMedia",
                "CoreText",
                "CoreVideo",
                "PDFKit",
                "ScreenCaptureKit",
                "UniformTypeIdentifiers",
            ] {
                command.args(["-framework", framework]);
            }
            let compile = command
                .arg("-o")
                .arg(binary)
                .output()
                .expect("swiftc should run for native recovery phrase Swift tests");
            assert!(
                compile.status.success(),
                "native recovery phrase Swift tests should compile:\n{}",
                String::from_utf8_lossy(&compile.stderr)
            );
        }

        #[test]
        fn native_recovery_phrase_appkit_behavior_suite_passes() {
            let output_dir =
                tempfile::tempdir().expect("native recovery phrase test directory should exist");
            let test_binary = output_dir.path().join("FacetsRecoveryPhraseWindowTests");
            compile_native_recovery_phrase_swift(
                "Tests/FacetsRecoveryPhraseWindowTests.swift",
                &test_binary,
            );

            let run = Command::new(&test_binary)
                .output()
                .expect("native recovery phrase behavior tests should run");
            assert!(
                run.status.success(),
                "native recovery phrase behavior tests should pass:\n{}",
                String::from_utf8_lossy(&run.stderr)
            );
        }

        #[test]
        #[ignore = "shows the recovery window with key focus; needs Screen Recording and Accessibility permission"]
        fn native_recovery_phrase_window_hides_words_from_capture_and_exposes_them_to_accessibility(
        ) {
            let output_dir =
                tempfile::tempdir().expect("native recovery phrase probe directory should exist");
            let probe_binary = output_dir.path().join("FacetsRecoveryPhraseCaptureProbe");
            compile_native_recovery_phrase_swift(
                "Tests/FacetsRecoveryPhraseCaptureProbe.swift",
                &probe_binary,
            );

            let run = Command::new(&probe_binary)
                .output()
                .expect("native recovery phrase capture probe should run");
            assert!(
                run.status.success(),
                "recovery words must stay out of captures and inside the accessibility tree:\n{}\n{}",
                String::from_utf8_lossy(&run.stdout),
                String::from_utf8_lossy(&run.stderr)
            );
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use std::sync::Arc;

    use facets_runtime::RuntimeRecoveryPhraseNativeDisplay;

    use super::NativeRecoveryLifecycleObservationError;

    pub(super) fn begin_lifecycle_observation(
        _ceremony_id: u64,
        _shared: &Arc<super::NativeRecoveryCeremonyShared>,
    ) -> Result<(), NativeRecoveryLifecycleObservationError> {
        Ok(())
    }

    pub(super) fn end_lifecycle_observation(_ceremony_id: u64) {}

    #[cfg(test)]
    pub(super) fn simulate_lifecycle_callback(shared: &Arc<super::NativeRecoveryCeremonyShared>) {
        shared.cancel();
    }

    pub(super) fn run(
        _app: &tauri::AppHandle<tauri::Wry>,
        _ceremony_id: u64,
        _display: RuntimeRecoveryPhraseNativeDisplay,
        _diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::UnboundNativeRecoveryPhraseFlowOutcome {
        super::UnboundNativeRecoveryPhraseFlowOutcome::Failed("native-recovery-window-unsupported")
    }

    pub(super) fn run_restore(
        _app: &tauri::AppHandle<tauri::Wry>,
        _ceremony_id: u64,
        _purpose: super::NativeRecoveryPhraseEntryPurpose,
        _diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    ) -> super::UnboundNativeRecoveryPhraseRestoreOutcome {
        super::UnboundNativeRecoveryPhraseRestoreOutcome::Failed(
            "native-recovery-window-unsupported",
        )
    }

    pub(super) fn cancel(_ceremony_id: u64, _event: super::NativeRecoveryCeremonyLifecycleEvent) {}
}

fn response_to_outcome(
    display_session_id: u64,
    response: RecoveryPhraseHelperResponse,
) -> UnboundNativeRecoveryPhraseFlowOutcome {
    match response.status.as_str() {
        "confirmed" => match response
            .confirmed_words
            .filter(|words| confirmed_words_are_complete(words))
        {
            Some(words) => UnboundNativeRecoveryPhraseFlowOutcome::Confirmed {
                display_session_id,
                words: words
                    .into_iter()
                    .map(|word| {
                        (
                            word.position,
                            NativeRecoveryPhraseConfirmedWord::new(word.word),
                        )
                    })
                    .collect(),
            },
            None => UnboundNativeRecoveryPhraseFlowOutcome::Failed(
                "invalid-native-recovery-window-output",
            ),
        },
        "dismissed" => UnboundNativeRecoveryPhraseFlowOutcome::Dismissed,
        "failed" => UnboundNativeRecoveryPhraseFlowOutcome::Failed(error_code_reason(
            response.error_code.as_deref(),
        )),
        _ => {
            UnboundNativeRecoveryPhraseFlowOutcome::Failed("invalid-native-recovery-window-output")
        }
    }
}

fn response_to_restore_outcome(
    response: RecoveryPhraseHelperResponse,
) -> UnboundNativeRecoveryPhraseRestoreOutcome {
    match response.status.as_str() {
        "confirmed" => match response
            .confirmed_words
            .filter(|words| confirmed_words_are_complete(words))
        {
            Some(words) => UnboundNativeRecoveryPhraseRestoreOutcome::Confirmed {
                words: words
                    .into_iter()
                    .map(|word| {
                        (
                            word.position,
                            NativeRecoveryPhraseRestoreWord::new(word.word),
                        )
                    })
                    .collect(),
            },
            None => UnboundNativeRecoveryPhraseRestoreOutcome::Failed(
                "invalid-native-recovery-window-output",
            ),
        },
        "dismissed" => UnboundNativeRecoveryPhraseRestoreOutcome::Dismissed,
        "failed" => UnboundNativeRecoveryPhraseRestoreOutcome::Failed(error_code_reason(
            response.error_code.as_deref(),
        )),
        _ => UnboundNativeRecoveryPhraseRestoreOutcome::Failed(
            "invalid-native-recovery-window-output",
        ),
    }
}

fn confirmed_words_are_complete(words: &[RecoveryPhraseConfirmedWordPayload]) -> bool {
    words.len() == RECOVERY_PHRASE_WORD_COUNT
        && words.iter().enumerate().all(|(index, word)| {
            word.position == index + 1
                && Language::English
                    .word_list()
                    .binary_search(&word.word.as_str())
                    .is_ok()
        })
}

fn error_code_reason(error_code: Option<&str>) -> &'static str {
    match error_code {
        Some("invalid-native-recovery-window-input") => "invalid-native-recovery-window-input",
        Some("invalid-native-recovery-window-output") => "invalid-native-recovery-window-output",
        Some("native-recovery-window-timeout") => "native-recovery-window-timeout",
        Some("native-recovery-window-focus-denied") => "native-recovery-window-focus-denied",
        Some("native-recovery-window-vault-locked") => "native-recovery-window-vault-locked",
        Some("native-recovery-window-logged-out") => "native-recovery-window-logged-out",
        Some("native-recovery-window-quit") => "native-recovery-window-quit",
        Some("native-recovery-window-authority-lost") => "native-recovery-window-authority-lost",
        Some("native-recovery-window-output-failed") => "invalid-native-recovery-window-output",
        _ => HELPER_FAILURE_REASON,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete_confirmed_word_payloads() -> Vec<RecoveryPhraseConfirmedWordPayload> {
        (1..=RECOVERY_PHRASE_WORD_COUNT)
            .map(|position| RecoveryPhraseConfirmedWordPayload {
                position,
                word: Zeroizing::new("abandon".to_string()),
            })
            .collect()
    }

    #[test]
    fn helper_request_debug_redacts_recovery_phrase_words() {
        let request = RecoveryPhraseHelperRequest {
            ceremony_id: 1,
            words: vec!["actual-secret-word"],
            challenge_slots: vec![RecoveryPhraseChallengeSlotPayload {
                position: 1,
                expected_word_length: 18,
            }],
            valid_words: Language::English.word_list(),
            replaces_earlier_phrase: false,
        };

        let debug = format!("{request:?}");

        assert!(debug.contains("redacted"));
        assert!(!debug.contains("actual-secret-word"));
    }

    #[test]
    fn helper_requests_match_the_swift_ceremony_identifier_contract() {
        let requests = [
            (
                "reveal",
                serde_json::to_value(RecoveryPhraseHelperRequest {
                    ceremony_id: 41,
                    words: vec![],
                    challenge_slots: vec![],
                    valid_words: &[],
                    replaces_earlier_phrase: true,
                })
                .expect("reveal request should serialize"),
            ),
            (
                "restore",
                serde_json::to_value(RecoveryPhraseRestoreHelperRequest {
                    ceremony_id: 41,
                    purpose: NativeRecoveryPhraseEntryPurpose::AccountRecovery,
                    word_count: RECOVERY_PHRASE_WORD_COUNT,
                    valid_words: &[],
                })
                .expect("restore request should serialize"),
            ),
        ];

        assert_eq!(
            requests[0].1.get("replacesEarlierPhrase"),
            Some(&serde_json::json!(true)),
            "the reveal request must carry the Swift decoder's replacesEarlierPhrase key"
        );
        for (name, request) in requests {
            assert_eq!(
                request.get("ceremonyId"),
                Some(&serde_json::json!(41)),
                "{name} request must use the Swift decoder's ceremonyId key"
            );
            assert!(
                request.get("ceremonyID").is_none(),
                "{name} request must not emit the mis-cased ceremonyID key"
            );
        }

        for (purpose, expected) in [
            (
                NativeRecoveryPhraseEntryPurpose::AccountRecovery,
                "account-recovery",
            ),
            (NativeRecoveryPhraseEntryPurpose::BackupSave, "backup-save"),
            (
                NativeRecoveryPhraseEntryPurpose::BackupRestore,
                "backup-restore",
            ),
            (
                NativeRecoveryPhraseEntryPurpose::AccountDeletion,
                "account-deletion",
            ),
        ] {
            let request = serde_json::to_value(RecoveryPhraseRestoreHelperRequest {
                ceremony_id: 41,
                purpose,
                word_count: RECOVERY_PHRASE_WORD_COUNT,
                valid_words: &[],
            })
            .expect("phrase entry request should serialize");
            assert_eq!(request.get("purpose"), Some(&serde_json::json!(expected)));
        }
    }

    #[test]
    fn native_phrase_entry_purposes_bind_to_distinct_ceremony_kinds() {
        for purpose in [
            NativeRecoveryPhraseEntryPurpose::AccountRecovery,
            NativeRecoveryPhraseEntryPurpose::BackupSave,
            NativeRecoveryPhraseEntryPurpose::BackupRestore,
            NativeRecoveryPhraseEntryPurpose::AccountDeletion,
        ] {
            let kind = NativeRecoveryCeremonyKind::for_phrase_entry(purpose);
            assert_eq!(kind.phrase_entry_purpose(), Some(purpose));
        }
        assert_eq!(
            NativeRecoveryCeremonyKind::RevealPending.phrase_entry_purpose(),
            None
        );
        assert_eq!(
            (NativeRecoveryCeremonyKind::Reveal {
                display_session_id: 1,
            })
            .phrase_entry_purpose(),
            None
        );
    }

    #[test]
    fn helper_response_debug_redacts_confirmed_words() {
        let response = RecoveryPhraseHelperResponse {
            status: "confirmed".to_string(),
            confirmed_words: Some(vec![RecoveryPhraseConfirmedWordPayload {
                position: 1,
                word: Zeroizing::new("actual-secret-word".to_string()),
            }]),
            error_code: None,
        };

        let debug = format!("{response:?}");

        assert!(debug.contains("confirmed_words"));
        assert!(!debug.contains("actual-secret-word"));
    }

    #[test]
    fn helper_response_confirmed_maps_to_runtime_words() {
        let outcome = response_to_outcome(
            7,
            RecoveryPhraseHelperResponse {
                status: "confirmed".to_string(),
                confirmed_words: Some(complete_confirmed_word_payloads()),
                error_code: None,
            },
        );

        match outcome {
            UnboundNativeRecoveryPhraseFlowOutcome::Confirmed {
                display_session_id,
                words,
            } => {
                assert_eq!(display_session_id, 7);
                assert_eq!(words.len(), RECOVERY_PHRASE_WORD_COUNT);
                assert_eq!(words[0].0, 1);
                assert_eq!(words[0].1.as_ref(), "abandon");
                assert_eq!(
                    words[RECOVERY_PHRASE_WORD_COUNT - 1].0,
                    RECOVERY_PHRASE_WORD_COUNT
                );
            }
            _ => panic!("expected confirmed outcome"),
        }
    }

    #[test]
    fn helper_restore_response_confirmed_maps_to_zeroizing_words() {
        let outcome = response_to_restore_outcome(RecoveryPhraseHelperResponse {
            status: "confirmed".to_string(),
            confirmed_words: Some(complete_confirmed_word_payloads()),
            error_code: None,
        });

        match outcome {
            UnboundNativeRecoveryPhraseRestoreOutcome::Confirmed { words } => {
                assert_eq!(words.len(), RECOVERY_PHRASE_WORD_COUNT);
                assert_eq!(words[0].0, 1);
                assert_eq!(words[0].1.as_ref(), "abandon");
                assert_eq!(
                    words[RECOVERY_PHRASE_WORD_COUNT - 1].0,
                    RECOVERY_PHRASE_WORD_COUNT
                );
            }
            _ => panic!("expected confirmed restore outcome"),
        }
    }

    #[test]
    fn helper_response_rejects_partial_or_invalid_word_submissions() {
        let partial = response_to_restore_outcome(RecoveryPhraseHelperResponse {
            status: "confirmed".to_string(),
            confirmed_words: Some(complete_confirmed_word_payloads()[..11].to_vec()),
            error_code: None,
        });
        assert!(matches!(
            partial,
            UnboundNativeRecoveryPhraseRestoreOutcome::Failed(
                "invalid-native-recovery-window-output"
            )
        ));

        let mut invalid = complete_confirmed_word_payloads();
        invalid[6].word = Zeroizing::new("not-a-bip39-word".to_string());
        let invalid = response_to_restore_outcome(RecoveryPhraseHelperResponse {
            status: "confirmed".to_string(),
            confirmed_words: Some(invalid),
            error_code: None,
        });
        assert!(matches!(
            invalid,
            UnboundNativeRecoveryPhraseRestoreOutcome::Failed(
                "invalid-native-recovery-window-output"
            )
        ));
    }

    #[test]
    fn helper_response_words_are_zeroizing_before_any_validation_branch() {
        fn type_id_of<T: 'static>(_: &T) -> std::any::TypeId {
            std::any::TypeId::of::<T>()
        }

        let response = RecoveryPhraseHelperResponse {
            status: "dismissed".to_string(),
            confirmed_words: Some(vec![RecoveryPhraseConfirmedWordPayload {
                position: 1,
                word: Zeroizing::new("abandon".to_string()),
            }]),
            error_code: None,
        };

        assert_eq!(
            type_id_of(&response.confirmed_words.as_ref().unwrap()[0].word),
            std::any::TypeId::of::<Zeroizing<String>>(),
            "helper response words need a zeroizing owner before status validation"
        );
        assert!(matches!(
            response_to_restore_outcome(response),
            UnboundNativeRecoveryPhraseRestoreOutcome::Dismissed
        ));
    }

    #[test]
    fn native_recovery_ceremony_host_lifecycle_matrix_is_fail_closed_and_idempotent() {
        for (event, should_authorize) in [
            (NativeRecoveryCeremonyLifecycleEvent::MainWindowClosed, true),
            (NativeRecoveryCeremonyLifecycleEvent::Quit, false),
        ] {
            let host = NativeRecoveryCeremonyHost::default();
            let worker_host = host.clone();
            let (observer_entered_tx, observer_entered_rx) = std::sync::mpsc::channel();
            let (release_observer_tx, release_observer_rx) = std::sync::mpsc::channel();
            let begin_worker = std::thread::spawn(move || {
                worker_host.begin_lease_with_observer(
                    NativeRecoveryCeremonyKind::RestorePhraseEntry,
                    move |_, _| {
                        observer_entered_tx
                            .send(())
                            .expect("the startup race must reach observer installation");
                        release_observer_rx
                            .recv()
                            .expect("the startup race must release observer installation");
                        Ok(())
                    },
                )
            });
            observer_entered_rx
                .recv_timeout(std::time::Duration::from_secs(1))
                .expect("the startup race must enter observer installation");

            let lifecycle_host = host.clone();
            let (transition_tx, transition_rx) = std::sync::mpsc::channel();
            let lifecycle_worker = std::thread::spawn(move || {
                let transition = lifecycle_host.handle_lifecycle_event(event);
                transition_tx
                    .send(transition)
                    .expect("the startup race must report its lifecycle transition");
            });
            let transition_before_observer_release =
                transition_rx.recv_timeout(std::time::Duration::from_secs(1));
            release_observer_tx
                .send(())
                .expect("the startup race must release its observer");
            let begin_result = begin_worker
                .join()
                .expect("lease startup worker must not panic");
            lifecycle_worker
                .join()
                .expect("lifecycle worker must not panic");
            let transition = transition_before_observer_release.expect(
                "observer installation must not hold the host mutex needed by main-thread lifecycle events",
            );

            if should_authorize {
                assert_eq!(transition, NativeRecoveryCeremonyTransition::Continue);
                let lease = begin_result
                    .expect("main-window close must preserve the startup ceremony lease");
                assert!(lease.ensure_authorized().is_ok());
                drop(lease);
            } else {
                assert!(matches!(
                    transition,
                    NativeRecoveryCeremonyTransition::Cancel { .. }
                ));
                assert_eq!(
                    begin_result.err(),
                    Some("native-recovery-window-authority-lost")
                );
                assert_eq!(host.snapshot_for_test(), None);
            }
        }

        let observer_failure_host = NativeRecoveryCeremonyHost::default();
        let observer_failure = observer_failure_host
            .begin_lease_with_observer(NativeRecoveryCeremonyKind::RestorePhraseEntry, |_, _| {
                Err(NativeRecoveryLifecycleObservationError::Unavailable)
            })
            .err()
            .expect("failed observer installation must deny the ceremony");
        assert_eq!(observer_failure, "native-recovery-window-unavailable");
        assert_eq!(observer_failure_host.snapshot_for_test(), None);
        drop(
            observer_failure_host
                .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
                .expect("failed observer installation must not strand the host"),
        );

        let pre_material_host = NativeRecoveryCeremonyHost::default();
        let pre_material_lease = pre_material_host
            .begin_reveal_preparation_lease()
            .expect("lifecycle observation must begin before reveal plaintext exists");
        platform::simulate_lifecycle_callback(&pre_material_lease.shared);
        let pre_material_creation_count = std::sync::atomic::AtomicUsize::new(0);
        assert!(pre_material_lease
            .with_authorized(|| {
                pre_material_creation_count.fetch_add(1, Ordering::SeqCst);
            })
            .is_err());
        assert_eq!(
            pre_material_creation_count.load(Ordering::SeqCst),
            0,
            "a terminal event before reveal creation must prevent plaintext production"
        );
        assert!(pre_material_host
            .bind_reveal_lease(pre_material_lease, 31, |_| true)
            .is_err());
        assert_eq!(
            pre_material_host.snapshot_for_test(),
            None,
            "a terminal event during reveal creation must retire the lease before presentation"
        );

        let stale_reveal_host = NativeRecoveryCeremonyHost::default();
        let stale_reveal_lease = stale_reveal_host
            .begin_reveal_preparation_lease()
            .expect("the stale authority proof needs a pending reveal lease");
        let stale_reveal_error = stale_reveal_host
            .bind_reveal_lease(stale_reveal_lease, 37, |_| false)
            .err()
            .expect("lost runtime display authority must deny host registration");
        assert_eq!(stale_reveal_error, "native-recovery-window-authority-lost");
        assert_eq!(
            stale_reveal_host.snapshot_for_test(),
            None,
            "a denied pre-registration reveal must leave no active host ceremony"
        );
        let post_denial_lease = stale_reveal_host
            .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
            .expect("authority denial must not strand the host");
        assert_eq!(
            post_denial_lease.ceremony_id(),
            2,
            "a denied host-minted identifier must never be reused"
        );
        drop(post_denial_lease);

        let happy_path = NativeRecoveryCeremonyHost::default();
        let happy_lease = happy_path
            .begin_lease(NativeRecoveryCeremonyKind::Reveal {
                display_session_id: 41,
            })
            .expect("one host-authorized ceremony should begin");
        let happy_words = happy_lease
            .bind_confirmed_words(vec![(1, Zeroizing::new("abandon".to_string()))])
            .expect("authorized native words should bind to their ceremony lease");
        let happy_before_close = happy_path.snapshot_for_test();
        assert_eq!(
            happy_path
                .handle_lifecycle_event(NativeRecoveryCeremonyLifecycleEvent::MainWindowClosed),
            NativeRecoveryCeremonyTransition::Continue
        );
        assert_eq!(happy_path.snapshot_for_test(), happy_before_close);
        assert!(happy_lease.ensure_authorized().is_ok());
        assert_eq!(
            happy_words
                .with_authorized_words(|words| words[0].1.as_str().to_string())
                .as_deref(),
            Ok("abandon"),
            "main-window close must preserve the one authorized word owner"
        );
        drop(happy_lease);
        assert_eq!(happy_path.snapshot_for_test(), None);

        let racing_host = NativeRecoveryCeremonyHost::default();
        let racing_lease = racing_host
            .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
            .expect("the race proof needs an authorized ceremony");
        let racing_words = racing_lease
            .bind_confirmed_words(vec![(1, Zeroizing::new("abandon".to_string()))])
            .expect("the race proof needs live ceremony words");
        let racing_words_for_mutation = racing_words.clone();
        let racing_mutations = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let racing_mutations_for_worker = std::sync::Arc::clone(&racing_mutations);
        let (mutation_entered_tx, mutation_entered_rx) = std::sync::mpsc::channel();
        let (release_mutation_tx, release_mutation_rx) = std::sync::mpsc::channel();
        let mutation_worker = std::thread::spawn(move || {
            racing_words_for_mutation.with_authorized_words(|_| {
                mutation_entered_tx
                    .send(())
                    .expect("the race proof must observe the authorized boundary");
                release_mutation_rx
                    .recv()
                    .expect("the race proof must release the authorized mutation");
                racing_mutations_for_worker.fetch_add(1, Ordering::SeqCst);
            })
        });
        mutation_entered_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .expect("the authorized mutation must enter its production fence");
        let racing_host_for_cancel = racing_host.clone();
        let (cancel_started_tx, cancel_started_rx) = std::sync::mpsc::channel();
        let (cancelled_tx, cancelled_rx) = std::sync::mpsc::channel();
        let cancellation_worker = std::thread::spawn(move || {
            cancel_started_tx
                .send(())
                .expect("the race proof must observe cancellation start");
            let transition = racing_host_for_cancel
                .handle_lifecycle_event(NativeRecoveryCeremonyLifecycleEvent::VaultLocked);
            cancelled_tx
                .send(transition)
                .expect("the race proof must observe cancellation completion");
        });
        cancel_started_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .expect("terminal cancellation must start");
        assert!(
            matches!(
                cancelled_rx.recv_timeout(std::time::Duration::from_millis(100)),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            ),
            "cancellation and an already-authorized mutation must have one linear order"
        );
        release_mutation_tx
            .send(())
            .expect("the authorized mutation must be released");
        assert!(mutation_worker
            .join()
            .expect("the authorized mutation worker must not panic")
            .is_ok());
        assert!(matches!(
            cancelled_rx
                .recv_timeout(std::time::Duration::from_secs(1))
                .expect("terminal cancellation must finish after the prior mutation"),
            NativeRecoveryCeremonyTransition::Cancel { .. }
        ));
        cancellation_worker
            .join()
            .expect("the cancellation worker must not panic");
        assert_eq!(racing_mutations.load(Ordering::SeqCst), 1);
        assert!(racing_words
            .with_authorized_words(|_| racing_mutations.fetch_add(1, Ordering::SeqCst))
            .is_err());
        assert_eq!(
            racing_mutations.load(Ordering::SeqCst),
            1,
            "no mutation may start after cancellation wins the authority fence"
        );
        assert!(!racing_words.has_material_for_test());
        drop(racing_lease);

        let observed_host = NativeRecoveryCeremonyHost::default();
        let observed_lease = observed_host
            .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
            .expect("the native lifecycle callback proof needs an authorized ceremony");
        let observed_words = observed_lease
            .bind_confirmed_words(vec![(1, Zeroizing::new("abandon".to_string()))])
            .expect("the native lifecycle callback proof needs live words");
        platform::simulate_lifecycle_callback(&observed_lease.shared);
        assert!(observed_lease.ensure_authorized().is_err());
        assert!(
            !observed_words.has_material_for_test(),
            "the post-native macOS observer callback must wipe Rust-held ceremony words"
        );
        drop(observed_lease);

        let panicking_host = NativeRecoveryCeremonyHost::default();
        let panicking_lease = panicking_host
            .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
            .expect("the panic proof needs an authorized ceremony");
        let panicking_words = panicking_lease
            .bind_confirmed_words(vec![(1, Zeroizing::new("abandon".to_string()))])
            .expect("the panic proof needs live ceremony words");
        let panic_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = panicking_words.with_authorized_words(|_| panic!("adversarial consumer"));
        }));
        assert!(panic_result.is_err());
        assert!(panicking_lease.ensure_authorized().is_err());
        assert!(
            !panicking_words.has_material_for_test(),
            "a poisoned consumer fence must recover the owner and wipe its words"
        );
        drop(panicking_lease);

        for event in [
            NativeRecoveryCeremonyLifecycleEvent::VaultLocked,
            NativeRecoveryCeremonyLifecycleEvent::Quit,
            NativeRecoveryCeremonyLifecycleEvent::AuthorityLost,
        ] {
            let host = NativeRecoveryCeremonyHost::default();
            let lease = host
                .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
                .expect("one host-authorized ceremony should begin");
            let words = lease
                .bind_confirmed_words(vec![(1, Zeroizing::new("abandon".to_string()))])
                .expect("cancel proof needs live secret-bearing ceremony words");
            let mutation_count = std::sync::atomic::AtomicUsize::new(0);
            let ceremony_id = lease.ceremony_id();
            assert_eq!(
                host.handle_lifecycle_event(event),
                NativeRecoveryCeremonyTransition::Cancel { ceremony_id }
            );
            let cancelled = host
                .snapshot_for_test()
                .expect("cancelled ceremony stays fenced until its native callback returns");
            assert!(cancelled.shared.is_cancelled());
            assert!(host
                .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
                .is_err());
            assert_eq!(
                host.handle_lifecycle_event(event),
                NativeRecoveryCeremonyTransition::AlreadyCancelling
            );
            assert!(
                lease.ensure_authorized().is_err(),
                "pre-worker and post-native consumers must both reject a cancelled lease"
            );
            assert!(
                !words.has_material_for_test(),
                "terminal lifecycle cancellation must immediately drop the zeroizing word owner"
            );
            assert!(
                words
                    .with_authorized_words(|_| {
                        mutation_count.fetch_add(1, Ordering::SeqCst);
                    })
                    .is_err(),
                "a cancelled post-native consumer must not recover the phrase"
            );
            assert!(
                lease
                    .with_authorized(|| {
                        mutation_count.fetch_add(1, Ordering::SeqCst);
                    })
                    .is_err(),
                "a cancelled lease must fence downstream mutations that no longer need the phrase"
            );
            assert_eq!(
                mutation_count.load(Ordering::SeqCst),
                0,
                "cancellation before the production mutation fence must leave state unchanged"
            );
            assert!(!host.clear(ceremony_id.saturating_add(1)));
            assert_eq!(
                host.snapshot_for_test(),
                Some(cancelled),
                "stale completion must not clear current authority"
            );
            drop(lease);
            assert_eq!(host.snapshot_for_test(), None);
        }

        let poisoned_empty_host = std::sync::Arc::new(NativeRecoveryCeremonyHost::default());
        let poison_host = std::sync::Arc::clone(&poisoned_empty_host);
        let _ = std::thread::spawn(move || {
            let _active = poison_host
                .active
                .lock()
                .expect("fresh ceremony authority mutex should lock");
            panic!("poison ceremony authority before allocation");
        })
        .join();
        assert!(
            poisoned_empty_host
                .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
                .is_err(),
            "poisoned host authority must never mint a new ceremony"
        );

        let poisoned_retry_host = std::sync::Arc::new(NativeRecoveryCeremonyHost::default());
        let poisoned_retry_lease = poisoned_retry_host
            .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
            .expect("poisoned retry proof requires a live ceremony");
        let poisoned_retry_words = poisoned_retry_lease
            .bind_confirmed_words(vec![(1, Zeroizing::new("abandon".to_string()))])
            .expect("poisoned retry proof requires live words");
        let poison_host = std::sync::Arc::clone(&poisoned_retry_host);
        let _ = std::thread::spawn(move || {
            let _active = poison_host
                .active
                .lock()
                .expect("fresh retry ceremony authority mutex should lock");
            panic!("poison live authority before retry");
        })
        .join();
        assert!(poisoned_retry_host
            .begin_lease(NativeRecoveryCeremonyKind::RestorePhraseEntry)
            .is_err());
        assert!(
            !poisoned_retry_words.has_material_for_test(),
            "detecting poisoned host authority during retry must wipe the active words"
        );
        drop(poisoned_retry_lease);

        let poisoned_active_host = std::sync::Arc::new(NativeRecoveryCeremonyHost::default());
        let poisoned_lease = poisoned_active_host
            .begin_lease(NativeRecoveryCeremonyKind::Reveal {
                display_session_id: 73,
            })
            .expect("active poison proof requires a live reveal ceremony");
        let poisoned_words = poisoned_lease
            .bind_confirmed_words(vec![(1, Zeroizing::new("abandon".to_string()))])
            .expect("active poison proof requires live ceremony words");
        let poisoned_ceremony_id = poisoned_lease.ceremony_id();
        let poison_host = std::sync::Arc::clone(&poisoned_active_host);
        let _ = std::thread::spawn(move || {
            let _active = poison_host
                .active
                .lock()
                .expect("fresh active ceremony authority mutex should lock");
            panic!("poison live ceremony authority");
        })
        .join();
        let poisoned_mutation_count = std::sync::atomic::AtomicUsize::new(0);
        assert!(
            poisoned_words
                .with_authorized_words(|_| {
                    poisoned_mutation_count.fetch_add(1, Ordering::SeqCst);
                })
                .is_err(),
            "opaque word handles must reject poisoned host authority before mutation"
        );
        assert_eq!(
            poisoned_mutation_count.load(Ordering::SeqCst),
            0,
            "poisoned host authority must leave durable state unchanged"
        );
        assert!(
            !poisoned_words.has_material_for_test(),
            "detecting poisoned host authority must wipe its shared word owner"
        );
        assert!(
            poisoned_active_host.reveal_authority().is_err(),
            "poisoned reveal state must not be trusted as live authority"
        );
        assert_eq!(
            poisoned_active_host
                .handle_lifecycle_event(NativeRecoveryCeremonyLifecycleEvent::MainWindowClosed),
            NativeRecoveryCeremonyTransition::AlreadyCancelling,
            "poisoned authority must override main-window continuation after driving cleanup"
        );
        assert!(poisoned_active_host.clear(poisoned_ceremony_id));
        drop(poisoned_lease);
    }
}
