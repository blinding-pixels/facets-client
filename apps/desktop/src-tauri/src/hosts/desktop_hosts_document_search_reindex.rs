use std::time::Duration;

use facets_runtime::FacetsRuntime;
use tauri::{AppHandle, Manager, Wry};

const DOCUMENT_SEARCH_REINDEX_IDLE_WAIT: Duration = Duration::from_secs(60);

pub(crate) fn start_document_search_reindex_worker(app: &AppHandle<Wry>) {
    let diagnostics = app.state::<FacetsRuntime>().runtime_diagnostics_recorder();
    let app = app.clone();
    let started = std::thread::Builder::new()
        .name("facets-document-search-reindex".to_string())
        .spawn(move || loop {
            let runtime = app.state::<FacetsRuntime>();
            if runtime
                .search()
                .wait_for_due_document_search_reindex(DOCUMENT_SEARCH_REINDEX_IDLE_WAIT)
            {
                let _ = runtime.search().reindex_stale_document_search_rows();
            }
        });
    if let Err(error) = started {
        diagnostics.record_runtime_local_failure(
            "desktop-search-thread-spawn",
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            facets_runtime::IoFailureSite::DesktopSearchThreadSpawn.class(error.kind()),
            false,
        );
    }
}
