use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Runtime};

static UPDATE_CHECK_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UpdateCheck {
    Background,
    AskedFromMenu,
    InstallNow,
}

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
        if !crate::native::supports_background_update_checks() {
            return;
        }
        use std::time::Duration;

        let app = app.clone();
        facets_sync::launch(async move {
            facets_clock_entropy::sleep(Duration::from_secs(10)).await;
            loop {
                run_update_check(app.clone(), UpdateCheck::Background).await;
                facets_clock_entropy::sleep(Duration::from_secs(6 * 60 * 60)).await;
            }
        });
    }
    #[cfg(any(debug_assertions, feature = "test-support"))]
    {
        let _ = app;
    }
}

pub(crate) fn check_for_updates<R: Runtime>(app: AppHandle<R>, check: UpdateCheck) {
    facets_sync::launch(async move {
        run_update_check(app, check).await;
    });
}

pub(crate) async fn install_update_now<R: Runtime>(app: AppHandle<R>) {
    run_update_check(app, UpdateCheck::InstallNow).await;
}

async fn run_update_check<R: Runtime>(app: AppHandle<R>, check: UpdateCheck) {
    let interactive = check != UpdateCheck::Background;
    let Some(_guard) = UpdateCheckGuard::try_acquire() else {
        return;
    };
    crate::native::run_platform_update_check(&app, interactive, check == UpdateCheck::InstallNow)
        .await;
}
