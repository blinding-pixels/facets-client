use facets_runtime::{FacetsRuntime, RuntimeDiagnosticStage as Stage};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::{Error, UpdaterExt};

static UPDATE_CHECK_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

struct UpdateCheckGuard;

impl UpdateCheckGuard {
    fn try_acquire() -> Option<Self> {
        if UPDATE_CHECK_IN_FLIGHT.swap(true, Ordering::Acquire) {
            return None;
        }
        Some(Self)
    }
}

impl Drop for UpdateCheckGuard {
    fn drop(&mut self) {
        UPDATE_CHECK_IN_FLIGHT.store(false, Ordering::Release);
    }
}

pub(crate) fn start_background_update_checks<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(all(not(debug_assertions), not(feature = "test-support")))]
    {
        use std::time::Duration;

        let app = app.clone();
        facets_sync::launch(async move {
            facets_clock_entropy::sleep(Duration::from_secs(10)).await;
            loop {
                run_update_check(app.clone(), false).await;
                facets_clock_entropy::sleep(Duration::from_secs(6 * 60 * 60)).await;
            }
        });
    }
    #[cfg(any(debug_assertions, feature = "test-support"))]
    {
        let _ = app;
    }
}

pub(crate) fn check_for_updates<R: Runtime>(app: AppHandle<R>, interactive: bool) {
    facets_sync::launch(async move {
        run_update_check(app, interactive).await;
    });
}

async fn run_update_check<R: Runtime>(app: AppHandle<R>, interactive: bool) {
    let Some(_guard) = UpdateCheckGuard::try_acquire() else {
        return;
    };
    let updater = match app.updater() {
        Ok(updater) => updater,
        Err(error) => {
            record_updater_failure(&app, Stage::DESKTOP_UPDATER_SETUP, &error);
            if interactive {
                crate::native::notify_update_error(
                    "Automatic updates aren't available in this build.",
                )
                .await;
            }
            return;
        }
    };
    match updater.check().await {
        Ok(Some(update)) => {
            let install = crate::native::confirm_install_update(
                &update.current_version,
                &update.version,
                update.body.as_deref(),
            )
            .await;
            if !install {
                return;
            }
            match update.download_and_install(|_, _| {}, || {}).await {
                Ok(()) => app.restart(),
                Err(error) => {
                    record_updater_failure(&app, Stage::DESKTOP_UPDATER_INSTALL, &error);
                    crate::native::notify_update_error(
                        "Facets couldn't download or verify the update. Try again in a moment.",
                    )
                    .await;
                }
            }
        }
        Ok(None) => {
            if interactive {
                crate::native::notify_up_to_date(env!("CARGO_PKG_VERSION")).await;
            }
        }
        Err(error) => {
            record_updater_failure(&app, Stage::DESKTOP_UPDATER_CHECK, &error);
            if interactive {
                crate::native::notify_update_error(
                    "Facets couldn't check for updates right now. Check your internet connection and try again.",
                )
                .await;
            }
        }
    }
}

fn record_updater_failure<R: Runtime>(app: &AppHandle<R>, stage: Stage, error: &Error) {
    app.state::<FacetsRuntime>()
        .runtime_diagnostics_recorder()
        .record_runtime_local_failure(
            "desktop-updater",
            stage,
            crate::native::updater_error_cause(error),
            false,
        );
}
