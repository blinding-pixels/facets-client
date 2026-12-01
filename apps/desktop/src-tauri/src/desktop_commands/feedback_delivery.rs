pub(crate) use facets_ipc::FeedbackKindDto;
pub(super) use facets_ipc::{FeedbackSendRequestDto, FeedbackSendResultDto};

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_feedback_send(
    app: tauri::AppHandle,
    request: FeedbackSendRequestDto,
) -> FeedbackSendResultDto {
    facets_host::facets_feedback_send(&super::DesktopCommandHost::new(&app), request).await
}
