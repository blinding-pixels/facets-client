use crate::{hide_diagnostic_reason, FacetsHost, NativeBridgeError};

hide_diagnostic_reason!(
    CaptureResolveResponseDto,
    CaptureSubmitResponseDto,
    CreateProjectDocumentResponseDto,
    DataBackupCloudCreateResponseDto,
    DataBackupCloudStatusDto,
    DataBackupLocalFileResponseDto,
    DataBackupRestoreResponseDto,
    FilesMaterializeResponseDto,
    QueryProjectDocumentResponseDto
);

#[uniffi::export(async_runtime = "tokio")]
impl FacetsHost {
    pub async fn facets_feedback_send(
        &self,
        request: facets_ipc::FeedbackSendRequestDto,
    ) -> Result<facets_ipc::FeedbackSendResultDto, NativeBridgeError> {
        self.run_async("facets_feedback_send", move |host| async move {
            Ok(facets_host::facets_feedback_send(&host, request).await)
        })
        .await
    }

    pub async fn facets_backend_status(
        &self,
    ) -> Result<facets_ipc::BackendStatusDto, NativeBridgeError> {
        self.run("facets_backend_status", move |host| {
            Ok(facets_host::facets_backend_status(&host))
        })
        .await
    }

    pub async fn facets_background_status(
        &self,
    ) -> Result<facets_ipc::BackgroundStatusDto, NativeBridgeError> {
        self.run("facets_background_status", move |host| {
            Ok(facets_host::facets_background_status(&host))
        })
        .await
    }

    pub async fn facets_diagnostics_status(
        &self,
    ) -> Result<facets_ipc::DiagnosticsStatusDto, NativeBridgeError> {
        self.run("facets_diagnostics_status", move |host| {
            Ok(facets_host::facets_diagnostics_status(&host))
        })
        .await
    }

    pub async fn facets_diagnostics_prepare_problem_report(
        &self,
        request: facets_ipc::ProblemReportRequestDto,
    ) -> Result<facets_ipc::ProblemReportBundleDto, NativeBridgeError> {
        self.run("facets_diagnostics_prepare_problem_report", move |host| {
            facets_host::facets_diagnostics_prepare_problem_report(&host, request)
                .map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_account_query_status(
        &self,
    ) -> Result<facets_ipc::AccountStatusDto, NativeBridgeError> {
        self.run("facets_account_query_status", move |host| {
            Ok(facets_host::facets_account_query_status(&host))
        })
        .await
    }

    pub async fn facets_account_open_billing(
        &self,
        request: facets_ipc::OpenAccountBillingRequestDto,
    ) -> Result<facets_ipc::OpenSpaceBillingResponseDto, NativeBridgeError> {
        self.run("facets_account_open_billing", move |host| {
            Ok(facets_host::facets_account_open_billing(&host, request))
        })
        .await
    }

    pub async fn facets_account_query_settings(
        &self,
        request: facets_ipc::QueryAccountSettingsRequestDto,
    ) -> Result<facets_ipc::AccountSettingsDto, NativeBridgeError> {
        self.run("facets_account_query_settings", move |host| {
            Ok(facets_host::facets_account_query_settings(&host, request))
        })
        .await
    }

    pub async fn facets_account_query_devices(
        &self,
        request: facets_ipc::QueryAccountDevicesRequestDto,
    ) -> Result<facets_ipc::AccountDevicesDto, NativeBridgeError> {
        self.run("facets_account_query_devices", move |host| {
            Ok(facets_host::facets_account_query_devices(&host, request))
        })
        .await
    }

    pub async fn facets_account_query_storage(
        &self,
        request: facets_ipc::QueryAccountStorageRequestDto,
    ) -> Result<facets_ipc::AccountStorageDto, NativeBridgeError> {
        self.run("facets_account_query_storage", move |host| {
            Ok(facets_host::facets_account_query_storage(&host, request))
        })
        .await
    }

    pub async fn facets_account_remove_device(
        &self,
        request: facets_ipc::RemoveAccountDeviceRequestDto,
    ) -> Result<facets_ipc::AccountDeviceMutationResultDto, NativeBridgeError> {
        self.run_async("facets_account_remove_device", move |host| async move {
            Ok(facets_host::facets_account_remove_device(&host, request).await)
        })
        .await
    }

    pub async fn facets_account_add_device(
        &self,
    ) -> Result<facets_ipc::AccountDeviceMutationResultDto, NativeBridgeError> {
        self.run_async("facets_account_add_device", move |host| async move {
            Ok(facets_host::facets_account_add_device(&host).await)
        })
        .await
    }

    pub async fn facets_account_set_setting(
        &self,
        request: facets_ipc::SetAccountSettingRequestDto,
    ) -> Result<facets_ipc::SetAccountSettingResponseDto, NativeBridgeError> {
        self.run("facets_account_set_setting", move |host| {
            Ok(facets_host::facets_account_set_setting(&host, request))
        })
        .await
    }

    pub async fn facets_account_delete(
        &self,
        request: facets_ipc::DeleteAccountRequestDto,
    ) -> Result<facets_ipc::DeleteAccountResponseDto, NativeBridgeError> {
        self.run_async("facets_account_delete", move |host| async move {
            Ok(facets_host::facets_account_delete(&host, request).await)
        })
        .await
    }

    pub async fn facets_account_begin_bootstrap(
        &self,
        request: facets_ipc::SaveProfileRegistrationIntentRequestDto,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run("facets_account_begin_bootstrap", move |host| {
            Ok(facets_host::facets_account_begin_bootstrap(&host, request))
        })
        .await
    }

    pub async fn facets_account_create_unlock_key(
        &self,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run_async("facets_account_create_unlock_key", move |host| async move {
            Ok(facets_host::facets_account_create_unlock_key(&host).await)
        })
        .await
    }

    pub async fn facets_account_reveal_recovery_phrase(
        &self,
    ) -> Result<facets_ipc::RecoveryPhraseFlowResultDto, NativeBridgeError> {
        self.run_async(
            "facets_account_reveal_recovery_phrase",
            move |host| async move {
                Ok(facets_host::facets_account_reveal_recovery_phrase(&host).await)
            },
        )
        .await
    }

    pub async fn facets_account_begin_manual_verification_for_member(
        &self,
        request: facets_ipc::BeginManualVerificationForMemberRequestDto,
    ) -> Result<facets_ipc::BeginManualVerificationResponseDto, NativeBridgeError> {
        self.run_async(
            "facets_account_begin_manual_verification_for_member",
            move |host| async move {
                Ok(
                    facets_host::facets_account_begin_manual_verification_for_member(
                        &host, request,
                    )
                    .await,
                )
            },
        )
        .await
    }

    pub async fn facets_account_confirm_manual_verification(
        &self,
        request: facets_ipc::ConfirmManualVerificationRequestDto,
    ) -> Result<facets_ipc::ConfirmManualVerificationResponseDto, NativeBridgeError> {
        self.run_async(
            "facets_account_confirm_manual_verification",
            move |host| async move {
                Ok(facets_host::facets_account_confirm_manual_verification(&host, request).await)
            },
        )
        .await
    }

    pub async fn facets_account_save_profile_intent(
        &self,
        request: facets_ipc::SaveProfileRegistrationIntentRequestDto,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run("facets_account_save_profile_intent", move |host| {
            Ok(facets_host::facets_account_save_profile_intent(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_account_begin_profile_avatar_edit(
        &self,
    ) -> Result<facets_ipc::ProfileAvatarEditResultDto, NativeBridgeError> {
        self.run_async(
            "facets_account_begin_profile_avatar_edit",
            move |host| async move {
                facets_host::facets_account_begin_profile_avatar_edit(&host)
                    .await
                    .map_err(NativeBridgeError::from)
            },
        )
        .await
    }

    pub async fn facets_account_begin_profile_avatar_recrop(
        &self,
    ) -> Result<facets_ipc::ProfileAvatarEditResultDto, NativeBridgeError> {
        self.run("facets_account_begin_profile_avatar_recrop", move |host| {
            Ok(facets_host::facets_account_begin_profile_avatar_recrop(
                &host,
            ))
        })
        .await
    }

    pub async fn facets_account_commit_profile_avatar(
        &self,
        request: facets_ipc::CommitProfileAvatarRequestDto,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run("facets_account_commit_profile_avatar", move |host| {
            Ok(facets_host::facets_account_commit_profile_avatar(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_account_cancel_profile_avatar_edit(
        &self,
        request: facets_ipc::CancelProfileAvatarEditRequestDto,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run("facets_account_cancel_profile_avatar_edit", move |host| {
            Ok(facets_host::facets_account_cancel_profile_avatar_edit(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_account_update_profile_name(
        &self,
        request: facets_ipc::UpdateProfileNameRequestDto,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run("facets_account_update_profile_name", move |host| {
            Ok(facets_host::facets_account_update_profile_name(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_account_finish_first_run_step(
        &self,
        request: facets_ipc::FinishFirstRunStepRequestDto,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run("facets_account_finish_first_run_step", move |host| {
            Ok(facets_host::facets_account_finish_first_run_step(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_account_remove_profile_avatar(
        &self,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run("facets_account_remove_profile_avatar", move |host| {
            Ok(facets_host::facets_account_remove_profile_avatar(&host))
        })
        .await
    }

    pub async fn facets_backup_create_cloud(
        &self,
    ) -> Result<facets_ipc::DataBackupCloudCreateResponseDto, NativeBridgeError> {
        self.run_hidden("facets_backup_create_cloud", move |host| {
            Ok(facets_host::facets_backup_create_cloud(&host))
        })
        .await
    }

    pub async fn facets_backup_query_cloud_status(
        &self,
    ) -> Result<facets_ipc::DataBackupCloudStatusDto, NativeBridgeError> {
        self.run_hidden("facets_backup_query_cloud_status", move |host| {
            Ok(facets_host::facets_backup_query_cloud_status(&host))
        })
        .await
    }

    pub async fn facets_backup_restore_from_cloud(
        &self,
        request: facets_ipc::RestoreCloudDataBackupRequestDto,
    ) -> Result<facets_ipc::DataBackupRestoreResponseDto, NativeBridgeError> {
        self.run_hidden("facets_backup_restore_from_cloud", move |host| {
            Ok(facets_host::facets_backup_restore_from_cloud(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_backup_restore_from_native_file(
        &self,
    ) -> Result<facets_ipc::DataBackupRestoreResponseDto, NativeBridgeError> {
        self.run_async_hidden(
            "facets_backup_restore_from_native_file",
            move |host| async move {
                Ok(facets_host::facets_backup_restore_from_native_file(&host).await)
            },
        )
        .await
    }

    pub async fn facets_backup_save_to_native_file(
        &self,
    ) -> Result<facets_ipc::DataBackupLocalFileResponseDto, NativeBridgeError> {
        self.run_async_hidden("facets_backup_save_to_native_file", move |host| async move { Ok(facets_host::facets_backup_save_to_native_file(&host).await) }).await
    }

    pub async fn facets_account_open_sync_link(
        &self,
        request: facets_ipc::CreateSyncLinkChallengeRequestDto,
    ) -> Result<facets_ipc::SyncLinkChallengeResultDto, NativeBridgeError> {
        self.run("facets_account_open_sync_link", move |host| {
            Ok(facets_host::facets_account_open_sync_link(&host, request))
        })
        .await
    }

    pub async fn facets_account_poll_sync_link_outcome(
        &self,
        request: facets_ipc::PollSyncLinkOutcomeRequestDto,
    ) -> Result<facets_ipc::PollSyncLinkOutcomeResultDto, NativeBridgeError> {
        self.run("facets_account_poll_sync_link_outcome", move |host| {
            Ok(facets_host::facets_account_poll_sync_link_outcome(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_vault_unlock(
        &self,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run_async("facets_vault_unlock", move |host| async move {
            Ok(facets_host::facets_vault_unlock(&host).await)
        })
        .await
    }

    pub async fn facets_vault_recover_bootstrap(
        &self,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run_async("facets_vault_recover_bootstrap", move |host| async move {
            Ok(facets_host::facets_vault_recover_bootstrap(&host).await)
        })
        .await
    }

    pub async fn facets_vault_link_this_device(
        &self,
    ) -> Result<facets_ipc::AccountDeviceMutationResultDto, NativeBridgeError> {
        self.run_async("facets_vault_link_this_device", move |host| async move {
            Ok(facets_host::facets_vault_link_this_device(&host).await)
        })
        .await
    }

    pub async fn facets_vault_set_aside(
        &self,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run_async("facets_vault_set_aside", move |host| async move {
            Ok(facets_host::facets_vault_set_aside(&host).await)
        })
        .await
    }

    pub async fn facets_vault_start_over(
        &self,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run_async("facets_vault_start_over", move |host| async move {
            Ok(facets_host::facets_vault_start_over(&host).await)
        })
        .await
    }

    pub async fn facets_vault_move_here(
        &self,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run_async("facets_vault_move_here", move |host| async move {
            Ok(facets_host::facets_vault_move_here(&host).await)
        })
        .await
    }

    pub async fn facets_vault_lock(
        &self,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run_async("facets_vault_lock", move |host| async move {
            Ok(facets_host::facets_vault_lock(&host).await)
        })
        .await
    }

    pub async fn facets_sync_status(&self) -> Result<facets_ipc::SyncStatusDto, NativeBridgeError> {
        self.run("facets_sync_status", move |host| {
            Ok(facets_host::facets_sync_status(&host))
        })
        .await
    }

    pub async fn facets_sync_activity(
        &self,
    ) -> Result<facets_ipc::SyncActivityDto, NativeBridgeError> {
        self.run("facets_sync_activity", move |host| {
            Ok(facets_host::facets_sync_activity(&host))
        })
        .await
    }

    pub async fn facets_relay_status(
        &self,
    ) -> Result<facets_ipc::RelayReadinessDto, NativeBridgeError> {
        self.run("facets_relay_status", move |host| {
            Ok(facets_host::facets_relay_status(&host))
        })
        .await
    }

    pub async fn facets_preview_capture(
        &self,
        request: facets_ipc::CapturePreviewRequestDto,
    ) -> Result<facets_ipc::CapturePreviewResultDto, NativeBridgeError> {
        self.run("facets_preview_capture", move |host| {
            Ok(facets_host::facets_preview_capture(&host, request))
        })
        .await
    }

    pub async fn facets_warm_capture_parser(&self) -> Result<(), NativeBridgeError> {
        self.run("facets_warm_capture_parser", move |host| {
            Ok(facets_host::facets_warm_capture_parser(&host))
        })
        .await
    }

    pub async fn facets_event_end_after_start_moves(
        &self,
        request: facets_ipc::CaptureEventEndRequestDto,
    ) -> Result<facets_ipc::CaptureEventEndDto, NativeBridgeError> {
        self.run("facets_event_end_after_start_moves", move |host| {
            Ok(facets_host::facets_event_end_after_start_moves(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_submit_capture(
        &self,
        request: facets_ipc::CaptureSubmitRequestDto,
    ) -> Result<facets_ipc::CaptureSubmitResponseDto, NativeBridgeError> {
        self.run_hidden("facets_submit_capture", move |host| {
            Ok(facets_host::facets_submit_capture(&host, request))
        })
        .await
    }

    pub async fn facets_capture_apply_via_shell(
        &self,
        request: facets_ipc::CaptureSubmitRequestDto,
    ) -> Result<facets_ipc::CaptureSubmitResponseDto, NativeBridgeError> {
        self.run_hidden("facets_capture_apply_via_shell", move |host| {
            Ok(facets_host::facets_capture_apply_via_shell(&host, request))
        })
        .await
    }

    pub async fn facets_resolve_capture(
        &self,
        request: facets_ipc::CaptureResolveRequestDto,
    ) -> Result<facets_ipc::CaptureResolveResponseDto, NativeBridgeError> {
        self.run_hidden("facets_resolve_capture", move |host| {
            Ok(facets_host::facets_resolve_capture(&host, request))
        })
        .await
    }

    pub async fn facets_record_capture_space(
        &self,
        request: facets_ipc::RecordCaptureSpaceRequestDto,
    ) -> Result<facets_ipc::ShellMutationResultDto, NativeBridgeError> {
        self.run("facets_record_capture_space", move |host| {
            Ok(facets_host::facets_record_capture_space(&host, request))
        })
        .await
    }

    pub async fn facets_app_runtime_snapshot_query(
        &self,
    ) -> Result<facets_ipc::AppRuntimeSnapshotDto, NativeBridgeError> {
        self.run("facets_app_runtime_snapshot_query", move |host| {
            Ok(facets_host::facets_app_runtime_snapshot_query(&host))
        })
        .await
    }

    pub async fn facets_app_runtime_generation_query(&self) -> Result<u64, NativeBridgeError> {
        self.run("facets_app_runtime_generation_query", move |host| {
            Ok(facets_host::facets_app_runtime_generation_query(&host))
        })
        .await
    }

    pub async fn facets_shell_open_legal_page(
        &self,
        page: facets_ipc::LegalPageKindDto,
    ) -> Result<bool, NativeBridgeError> {
        self.run("facets_shell_open_legal_page", move |host| {
            Ok(facets_host::facets_shell_open_legal_page(&host, page))
        })
        .await
    }

    pub async fn facets_notification_sound_save(
        &self,
        request: facets_ipc::NotificationSoundSaveRequestDto,
    ) -> Result<facets_ipc::NotificationSoundDto, NativeBridgeError> {
        self.run("facets_notification_sound_save", move |host| {
            Ok(facets_host::facets_notification_sound_save(&host, request))
        })
        .await
    }

    pub async fn facets_shell_query_profile(
        &self,
        request: facets_ipc::QueryShellProfileRequestDto,
    ) -> Result<facets_ipc::QueryShellProfileResponseDto, NativeBridgeError> {
        self.run("facets_shell_query_profile", move |host| {
            facets_host::facets_shell_query_profile(&host, request).map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_search_query(
        &self,
        request: facets_ipc::QuerySearchRequestDto,
    ) -> Result<facets_ipc::QuerySearchResponseDto, NativeBridgeError> {
        self.run("facets_search_query", move |host| {
            facets_host::facets_search_query(&host, request).map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_shell_mark_notification_read(
        &self,
        request: facets_ipc::MarkShellNotificationReadRequestDto,
    ) -> Result<facets_ipc::ShellMutationResultDto, NativeBridgeError> {
        self.run("facets_shell_mark_notification_read", move |host| {
            Ok(facets_host::facets_shell_mark_notification_read(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_shell_dismiss_quick_thought(
        &self,
        request: facets_ipc::DismissShellQuickThoughtRequestDto,
    ) -> Result<facets_ipc::ShellMutationResultDto, NativeBridgeError> {
        self.run("facets_shell_dismiss_quick_thought", move |host| {
            Ok(facets_host::facets_shell_dismiss_quick_thought(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_spaces_query_storage(
        &self,
        request: facets_ipc::QuerySpaceStorageRequestDto,
    ) -> Result<facets_ipc::QuerySpaceStorageResponseDto, NativeBridgeError> {
        self.run("facets_spaces_query_storage", move |host| {
            facets_host::facets_spaces_query_storage(&host, request)
                .map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_documents_list_project_documents(
        &self,
        request: facets_ipc::QueryProjectDocumentsRequestDto,
    ) -> Result<facets_ipc::QueryProjectDocumentsResponseDto, NativeBridgeError> {
        self.run("facets_documents_list_project_documents", move |host| {
            Ok(facets_host::facets_documents_list_project_documents(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_documents_import_markdown_from_native_file(
        &self,
    ) -> Result<facets_ipc::ImportDocumentMarkdownResponseDto, NativeBridgeError> {
        self.run_async(
            "facets_documents_import_markdown_from_native_file",
            move |host| async move {
                Ok(facets_host::facets_documents_import_markdown_from_native_file(&host).await)
            },
        )
        .await
    }

    pub async fn facets_documents_export_to_native_file(
        &self,
        request: facets_ipc::ExportDocumentRequestDto,
    ) -> Result<facets_ipc::ExportDocumentResponseDto, NativeBridgeError> {
        self.run_async(
            "facets_documents_export_to_native_file",
            move |host| async move {
                Ok(facets_host::facets_documents_export_to_native_file(&host, request).await)
            },
        )
        .await
    }

    pub async fn facets_documents_query_file_embeds(
        &self,
        request: facets_ipc::QueryFileEmbedsRequestDto,
    ) -> Result<facets_ipc::QueryFileEmbedsResponseDto, NativeBridgeError> {
        self.run("facets_documents_query_file_embeds", move |host| {
            Ok(facets_host::facets_documents_query_file_embeds(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_documents_embed_file(
        &self,
        request: facets_ipc::EmbedFileRequestDto,
    ) -> Result<facets_ipc::EmbedFileResponseDto, NativeBridgeError> {
        self.run("facets_documents_embed_file", move |host| {
            Ok(facets_host::facets_documents_embed_file(&host, request))
        })
        .await
    }

    pub async fn facets_documents_embed_native_files(
        &self,
        request: facets_ipc::EmbedNativeFilesRequestDto,
    ) -> Result<facets_ipc::EmbedNativeFilesResponseDto, NativeBridgeError> {
        self.run("facets_documents_embed_native_files", move |host| {
            Ok(facets_host::facets_documents_embed_native_files(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_documents_create_project_document(
        &self,
        request: facets_ipc::QueryProjectDocumentsRequestDto,
    ) -> Result<facets_ipc::CreateProjectDocumentResponseDto, NativeBridgeError> {
        self.run_hidden("facets_documents_create_project_document", move |host| {
            Ok(facets_host::facets_documents_create_project_document(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_documents_get_project_document(
        &self,
        request: facets_ipc::QueryProjectDocumentRequestDto,
    ) -> Result<facets_ipc::QueryProjectDocumentResponseDto, NativeBridgeError> {
        self.run_hidden("facets_documents_get_project_document", move |host| {
            Ok(facets_host::facets_documents_get_project_document(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_documents_save_document_update(
        &self,
        request: facets_ipc::SaveDocumentUpdateRequestDto,
    ) -> Result<facets_ipc::DocumentMutationResultDto, NativeBridgeError> {
        self.run("facets_documents_save_document_update", move |host| {
            Ok(facets_host::facets_documents_save_document_update(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_documents_delete_project_document(
        &self,
        request: facets_ipc::DeleteProjectDocumentRequestDto,
    ) -> Result<facets_ipc::DocumentMutationResultDto, NativeBridgeError> {
        self.run("facets_documents_delete_project_document", move |host| {
            Ok(facets_host::facets_documents_delete_project_document(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_files_query_project_files(
        &self,
        request: facets_ipc::QueryProjectFilesRequestDto,
    ) -> Result<facets_ipc::QueryProjectFilesResponseDto, NativeBridgeError> {
        self.run("facets_files_query_project_files", move |host| {
            Ok(facets_host::facets_files_query_project_files(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_files_query_space_files(
        &self,
        request: facets_ipc::QuerySpaceFilesRequestDto,
    ) -> Result<facets_ipc::QuerySpaceFilesResponseDto, NativeBridgeError> {
        self.run("facets_files_query_space_files", move |host| {
            Ok(facets_host::facets_files_query_space_files(&host, request))
        })
        .await
    }

    pub async fn facets_files_query_tree(
        &self,
        request: facets_ipc::QueryFileTreeRequestDto,
    ) -> Result<facets_ipc::QueryFileTreeResponseDto, NativeBridgeError> {
        self.run("facets_files_query_tree", move |host| {
            Ok(facets_host::facets_files_query_tree(&host, request))
        })
        .await
    }

    pub async fn facets_files_create_folder(
        &self,
        request: facets_ipc::CreateFileFolderRequestDto,
    ) -> Result<facets_ipc::FileTreeMutationResponseDto, NativeBridgeError> {
        self.run("facets_files_create_folder", move |host| {
            Ok(facets_host::facets_files_create_folder(&host, request))
        })
        .await
    }

    pub async fn facets_files_rename_node(
        &self,
        request: facets_ipc::RenameFileNodeRequestDto,
    ) -> Result<facets_ipc::FileTreeMutationResponseDto, NativeBridgeError> {
        self.run("facets_files_rename_node", move |host| {
            Ok(facets_host::facets_files_rename_node(&host, request))
        })
        .await
    }

    pub async fn facets_files_move_node(
        &self,
        request: facets_ipc::MoveFileNodeRequestDto,
    ) -> Result<facets_ipc::FileTreeMutationResponseDto, NativeBridgeError> {
        self.run("facets_files_move_node", move |host| {
            Ok(facets_host::facets_files_move_node(&host, request))
        })
        .await
    }

    pub async fn facets_files_move_node_to_trash(
        &self,
        request: facets_ipc::MoveFileNodeToTrashRequestDto,
    ) -> Result<facets_ipc::FileTreeMutationResponseDto, NativeBridgeError> {
        self.run("facets_files_move_node_to_trash", move |host| {
            Ok(facets_host::facets_files_move_node_to_trash(&host, request))
        })
        .await
    }

    pub async fn facets_files_restore_node_from_trash(
        &self,
        request: facets_ipc::RestoreFileNodeFromTrashRequestDto,
    ) -> Result<facets_ipc::FileTreeMutationResponseDto, NativeBridgeError> {
        self.run("facets_files_restore_node_from_trash", move |host| {
            Ok(facets_host::facets_files_restore_node_from_trash(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_files_request_project_file_upload(
        &self,
        request: facets_ipc::RequestProjectFileUploadRequestDto,
    ) -> Result<facets_ipc::RequestProjectFileUploadResponseDto, NativeBridgeError> {
        self.run_async(
            "facets_files_request_project_file_upload",
            move |host| async move {
                Ok(facets_host::facets_files_request_project_file_upload(&host, request).await)
            },
        )
        .await
    }

    pub async fn facets_files_request_space_file_upload(
        &self,
        request: facets_ipc::RequestSpaceFileUploadRequestDto,
    ) -> Result<facets_ipc::RequestSpaceFileUploadResponseDto, NativeBridgeError> {
        self.run_async(
            "facets_files_request_space_file_upload",
            move |host| async move {
                Ok(facets_host::facets_files_request_space_file_upload(&host, request).await)
            },
        )
        .await
    }

    pub async fn facets_files_materialize(
        &self,
        request: facets_ipc::FilesMaterializeRequestDto,
    ) -> Result<facets_ipc::FilesMaterializeResponseDto, NativeBridgeError> {
        self.run_hidden("facets_files_materialize", move |host| {
            Ok(facets_host::facets_files_materialize(&host, request))
        })
        .await
    }

    pub async fn facets_space_operational_surfaces_load(
        &self,
        request: facets_ipc::QuerySpaceOperationalSurfacesRequestDto,
    ) -> Result<facets_ipc::QuerySpaceOperationalSurfacesResponseDto, NativeBridgeError> {
        self.run("facets_space_operational_surfaces_load", move |host| {
            Ok(facets_host::facets_space_operational_surfaces_load(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_space_operational_day_load(
        &self,
        request: facets_ipc::SpaceOperationalDayRequestDto,
    ) -> Result<facets_ipc::SpaceOperationalDaysDto, NativeBridgeError> {
        self.run("facets_space_operational_day_load", move |host| {
            Ok(facets_host::facets_space_operational_day_load(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_space_operational_surface_apply_mutation(
        &self,
        request: facets_ipc::ApplySpaceOperationalMutationRequestDto,
    ) -> Result<facets_ipc::SpaceOperationalSurfaceMutationResultDto, NativeBridgeError> {
        self.run(
            "facets_space_operational_surface_apply_mutation",
            move |host| {
                Ok(facets_host::facets_space_operational_surface_apply_mutation(&host, request))
            },
        )
        .await
    }

    pub async fn facets_files_preview_decision(
        &self,
        request: facets_ipc::FilesPreviewDecisionRequestDto,
    ) -> Result<facets_ipc::FilesPreviewDecisionResponseDto, NativeBridgeError> {
        self.run("facets_files_preview_decision", move |host| {
            Ok(facets_host::facets_files_preview_decision(&host, request))
        })
        .await
    }

    pub async fn facets_files_open_externally(
        &self,
        request: facets_ipc::FilesOpenExternallyRequestDto,
    ) -> Result<facets_ipc::FilesOpenExternallyResponseDto, NativeBridgeError> {
        self.run("facets_files_open_externally", move |host| {
            Ok(facets_host::facets_files_open_externally(&host, request))
        })
        .await
    }

    pub async fn facets_files_export(
        &self,
        request: facets_ipc::FilesExportRequestDto,
    ) -> Result<facets_ipc::FilesExportResponseDto, NativeBridgeError> {
        self.run("facets_files_export", move |host| {
            Ok(facets_host::facets_files_export(&host, request))
        })
        .await
    }

    pub async fn facets_files_associate_file_with_project(
        &self,
        request: facets_ipc::AssociateFileWithProjectRequestDto,
    ) -> Result<facets_ipc::FilesActionResultDto, NativeBridgeError> {
        self.run("facets_files_associate_file_with_project", move |host| {
            Ok(facets_host::facets_files_associate_file_with_project(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_files_remove_file_from_project(
        &self,
        request: facets_ipc::RemoveFileFromProjectRequestDto,
    ) -> Result<facets_ipc::FilesActionResultDto, NativeBridgeError> {
        self.run("facets_files_remove_file_from_project", move |host| {
            Ok(facets_host::facets_files_remove_file_from_project(
                &host, request,
            ))
        })
        .await
    }

    pub async fn facets_files_prepare_delete(
        &self,
        request: facets_ipc::PrepareDeleteRequestDto,
    ) -> Result<facets_ipc::PrepareDeleteResponseDto, NativeBridgeError> {
        self.run("facets_files_prepare_delete", move |host| {
            Ok(facets_host::facets_files_prepare_delete(&host, request))
        })
        .await
    }

    pub async fn facets_files_delete_permanently(
        &self,
        request: facets_ipc::FilesDeleteRequestDto,
    ) -> Result<facets_ipc::FilesDeleteResponseDto, NativeBridgeError> {
        self.run("facets_files_delete_permanently", move |host| {
            Ok(facets_host::facets_files_delete_permanently(&host, request))
        })
        .await
    }

    pub async fn facets_files_withdraw_upload(
        &self,
        request: facets_ipc::FilesWithdrawUploadRequestDto,
    ) -> Result<facets_ipc::FilesActionResultDto, NativeBridgeError> {
        self.run("facets_files_withdraw_upload", move |host| {
            Ok(facets_host::facets_files_withdraw_upload(&host, request))
        })
        .await
    }

    pub async fn facets_files_create_share_link(
        &self,
        request: facets_ipc::CreateFileShareLinkRequestDto,
    ) -> Result<facets_ipc::FileShareLinkUrlResponseDto, NativeBridgeError> {
        self.run_async("facets_files_create_share_link", move |host| async move {
            Ok(facets_host::facets_files_create_share_link(&host, request).await)
        })
        .await
    }

    pub async fn facets_files_share_links(
        &self,
        request: facets_ipc::FileShareLinksRequestDto,
    ) -> Result<facets_ipc::FileShareLinksResponseDto, NativeBridgeError> {
        self.run_async("facets_files_share_links", move |host| async move {
            Ok(facets_host::facets_files_share_links(&host, request).await)
        })
        .await
    }

    pub async fn facets_files_copy_share_link(
        &self,
        request: facets_ipc::FileShareLinkRequestDto,
    ) -> Result<facets_ipc::FileShareLinkUrlResponseDto, NativeBridgeError> {
        self.run("facets_files_copy_share_link", move |host| {
            Ok(facets_host::facets_files_copy_share_link(&host, request))
        })
        .await
    }

    pub async fn facets_files_revoke_share_link(
        &self,
        request: facets_ipc::FileShareLinkRequestDto,
    ) -> Result<facets_ipc::FileShareLinkRevokeResponseDto, NativeBridgeError> {
        self.run("facets_files_revoke_share_link", move |host| {
            Ok(facets_host::facets_files_revoke_share_link(&host, request))
        })
        .await
    }

    pub async fn facets_home_read_model_query(
        &self,
        request: facets_ipc::QueryHomeReadModelRequestDto,
    ) -> Result<facets_ipc::QueryHomeReadModelResponseDto, NativeBridgeError> {
        self.run("facets_home_read_model_query", move |host| {
            facets_host::facets_home_read_model_query(&host, request)
                .map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_spaces_read_model_query(
        &self,
    ) -> Result<facets_ipc::QuerySpacesReadModelResponseDto, NativeBridgeError> {
        self.run_async("facets_spaces_read_model_query", move |host| async move {
            facets_host::facets_spaces_read_model_query(&host)
                .await
                .map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_space_detail_query(
        &self,
        request: facets_ipc::QuerySpaceDetailRequestDto,
    ) -> Result<facets_ipc::SpaceDetailReadModelDto, NativeBridgeError> {
        self.run_async("facets_space_detail_query", move |host| async move {
            facets_host::facets_space_detail_query(&host, request)
                .await
                .map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_spaces_pending_invites_query(
        &self,
        request: facets_ipc::QueryPendingSpaceInvitesRequestDto,
    ) -> Result<facets_ipc::QueryPendingSpaceInvitesResponseDto, NativeBridgeError> {
        self.run("facets_spaces_pending_invites_query", move |host| {
            facets_host::facets_spaces_pending_invites_query(&host, request)
                .map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_spaces_own_member_returns_query(
        &self,
        request: facets_ipc::QueryOwnMemberReturnRequestsRequestDto,
    ) -> Result<facets_ipc::QueryOwnMemberReturnRequestsResponseDto, NativeBridgeError> {
        self.run("facets_spaces_own_member_returns_query", move |host| {
            facets_host::facets_spaces_own_member_returns_query(&host, request)
                .map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_spaces_member_returns_query(
        &self,
        request: facets_ipc::QuerySpaceMemberReturnRequestsRequestDto,
    ) -> Result<facets_ipc::QuerySpaceMemberReturnRequestsResponseDto, NativeBridgeError> {
        self.run("facets_spaces_member_returns_query", move |host| {
            facets_host::facets_spaces_member_returns_query(&host, request)
                .map_err(NativeBridgeError::from)
        })
        .await
    }

    pub async fn facets_spaces_approve_member_return(
        &self,
        request: facets_ipc::ApproveSpaceMemberReturnRequestDto,
    ) -> Result<facets_ipc::SpaceMembershipMutationResultDto, NativeBridgeError> {
        self.run_async(
            "facets_spaces_approve_member_return",
            move |host| async move {
                Ok(facets_host::facets_spaces_approve_member_return(&host, request).await)
            },
        )
        .await
    }

    pub async fn facets_spaces_accept_invite(
        &self,
        request: facets_ipc::AcceptSpaceInviteRequestDto,
    ) -> Result<facets_ipc::AcceptSpaceInviteResponseDto, NativeBridgeError> {
        self.run("facets_spaces_accept_invite", move |host| {
            Ok(facets_host::facets_spaces_accept_invite(&host, request))
        })
        .await
    }

    pub async fn facets_spaces_create_space(
        &self,
        request: facets_ipc::CreateSpaceRequestDto,
    ) -> Result<facets_ipc::CreateSpaceResponseDto, NativeBridgeError> {
        self.run("facets_spaces_create_space", move |host| {
            Ok(facets_host::facets_spaces_create_space(&host, request))
        })
        .await
    }

    pub async fn facets_spaces_create_project(
        &self,
        request: facets_ipc::CreateProjectRequestDto,
    ) -> Result<facets_ipc::CreateProjectResponseDto, NativeBridgeError> {
        self.run("facets_spaces_create_project", move |host| {
            Ok(facets_host::facets_spaces_create_project(&host, request))
        })
        .await
    }

    pub async fn facets_spaces_reorder_projects(
        &self,
        request: facets_ipc::ReorderSpaceProjectsRequestDto,
    ) -> Result<facets_ipc::SpaceProjectMutationResponseDto, NativeBridgeError> {
        self.run("facets_spaces_reorder_projects", move |host| {
            Ok(facets_host::facets_spaces_reorder_projects(&host, request))
        })
        .await
    }

    pub async fn facets_spaces_delete_project(
        &self,
        request: facets_ipc::DeleteProjectRequestDto,
    ) -> Result<facets_ipc::SpaceProjectMutationResponseDto, NativeBridgeError> {
        self.run("facets_spaces_delete_project", move |host| {
            Ok(facets_host::facets_spaces_delete_project(&host, request))
        })
        .await
    }

    pub async fn facets_spaces_delete_space(
        &self,
        request: facets_ipc::DeleteSpaceRequestDto,
    ) -> Result<facets_ipc::SpaceMembershipMutationResultDto, NativeBridgeError> {
        self.run_async("facets_spaces_delete_space", move |host| async move {
            Ok(facets_host::facets_spaces_delete_space(&host, request).await)
        })
        .await
    }

    pub async fn facets_spaces_open_space(
        &self,
        request: facets_ipc::OpenSpaceRequestDto,
    ) -> Result<facets_ipc::BackendCommandDto, NativeBridgeError> {
        self.run("facets_spaces_open_space", move |host| {
            Ok(facets_host::facets_spaces_open_space(&host, request))
        })
        .await
    }

    pub async fn facets_spaces_forget_space(
        &self,
        request: facets_ipc::ForgetSpaceRequestDto,
    ) -> Result<facets_ipc::SpaceProjectMutationResponseDto, NativeBridgeError> {
        self.run("facets_spaces_forget_space", move |host| {
            Ok(facets_host::facets_spaces_forget_space(&host, request))
        })
        .await
    }

    pub async fn facets_spaces_open_paid_billing(
        &self,
        request: facets_ipc::OpenSpaceBillingRequestDto,
    ) -> Result<facets_ipc::OpenSpaceBillingResponseDto, NativeBridgeError> {
        self.run("facets_spaces_open_paid_billing", move |host| {
            Ok(facets_host::facets_spaces_open_paid_billing(&host, request))
        })
        .await
    }

    pub async fn facets_spaces_invite_member(
        &self,
        request: facets_ipc::InviteSpaceMemberRequestDto,
    ) -> Result<facets_ipc::SpaceMembershipMutationResultDto, NativeBridgeError> {
        self.run_async("facets_spaces_invite_member", move |host| async move {
            Ok(facets_host::facets_spaces_invite_member(&host, request).await)
        })
        .await
    }

    pub async fn facets_spaces_remove_member(
        &self,
        request: facets_ipc::RemoveSpaceMemberRequestDto,
    ) -> Result<facets_ipc::SpaceMembershipMutationResultDto, NativeBridgeError> {
        self.run_async("facets_spaces_remove_member", move |host| async move {
            Ok(facets_host::facets_spaces_remove_member(&host, request).await)
        })
        .await
    }

    pub async fn facets_spaces_cancel_invite(
        &self,
        request: facets_ipc::CancelSpaceInviteRequestDto,
    ) -> Result<facets_ipc::SpaceMembershipMutationResultDto, NativeBridgeError> {
        self.run("facets_spaces_cancel_invite", move |host| {
            Ok(facets_host::facets_spaces_cancel_invite(&host, request))
        })
        .await
    }

    pub async fn facets_spaces_update_member_role(
        &self,
        request: facets_ipc::UpdateSpaceMemberRoleRequestDto,
    ) -> Result<facets_ipc::SpaceMembershipMutationResultDto, NativeBridgeError> {
        self.run_async("facets_spaces_update_member_role", move |host| async move {
            Ok(facets_host::facets_spaces_update_member_role(&host, request).await)
        })
        .await
    }

    pub async fn facets_spaces_retry_membership_action(
        &self,
        request: facets_ipc::RetryMembershipActionRequestDto,
    ) -> Result<facets_ipc::SpaceMembershipMutationResultDto, NativeBridgeError> {
        self.run_async(
            "facets_spaces_retry_membership_action",
            move |host| async move {
                Ok(facets_host::facets_spaces_retry_membership_action(&host, request).await)
            },
        )
        .await
    }
}

#[cfg(feature = "test-support")]
crate::scenario_host::scenario_commands! {
    bare: [
        facets_backend_status,
        facets_background_status,
        facets_diagnostics_status,
        facets_account_query_status,
        facets_account_add_device,
        facets_account_create_unlock_key,
        facets_account_reveal_recovery_phrase,
        facets_account_begin_profile_avatar_edit,
        facets_account_begin_profile_avatar_recrop,
        facets_account_remove_profile_avatar,
        facets_backup_create_cloud,
        facets_backup_query_cloud_status,
        facets_backup_restore_from_native_file,
        facets_backup_save_to_native_file,
        facets_vault_unlock,
        facets_vault_recover_bootstrap,
        facets_vault_link_this_device,
        facets_vault_set_aside,
        facets_vault_start_over,
        facets_vault_move_here,
        facets_vault_lock,
        facets_sync_status,
        facets_sync_activity,
        facets_relay_status,
        facets_warm_capture_parser,
        facets_app_runtime_snapshot_query,
        facets_app_runtime_generation_query,
        facets_documents_import_markdown_from_native_file,
        facets_spaces_read_model_query,
    ],
    requested: [
        facets_feedback_send,
        facets_diagnostics_prepare_problem_report,
        facets_account_open_billing,
        facets_account_query_settings,
        facets_account_query_devices,
        facets_account_query_storage,
        facets_account_remove_device,
        facets_account_set_setting,
        facets_account_delete,
        facets_account_begin_bootstrap,
        facets_account_begin_manual_verification_for_member,
        facets_account_confirm_manual_verification,
        facets_account_save_profile_intent,
        facets_account_commit_profile_avatar,
        facets_account_cancel_profile_avatar_edit,
        facets_account_update_profile_name,
        facets_account_finish_first_run_step,
        facets_backup_restore_from_cloud,
        facets_account_open_sync_link,
        facets_account_poll_sync_link_outcome,
        facets_preview_capture,
        facets_event_end_after_start_moves,
        facets_submit_capture,
        facets_capture_apply_via_shell,
        facets_resolve_capture,
        facets_record_capture_space,
        facets_shell_open_legal_page,
        facets_notification_sound_save,
        facets_shell_query_profile,
        facets_search_query,
        facets_shell_mark_notification_read,
        facets_shell_dismiss_quick_thought,
        facets_spaces_query_storage,
        facets_documents_list_project_documents,
        facets_documents_export_to_native_file,
        facets_documents_query_file_embeds,
        facets_documents_embed_file,
        facets_documents_embed_native_files,
        facets_documents_create_project_document,
        facets_documents_get_project_document,
        facets_documents_save_document_update,
        facets_documents_delete_project_document,
        facets_files_query_project_files,
        facets_files_query_space_files,
        facets_files_query_tree,
        facets_files_create_folder,
        facets_files_rename_node,
        facets_files_move_node,
        facets_files_move_node_to_trash,
        facets_files_restore_node_from_trash,
        facets_files_request_project_file_upload,
        facets_files_request_space_file_upload,
        facets_files_materialize,
        facets_space_operational_surfaces_load,
        facets_space_operational_day_load,
        facets_space_operational_surface_apply_mutation,
        facets_files_preview_decision,
        facets_files_open_externally,
        facets_files_export,
        facets_files_associate_file_with_project,
        facets_files_remove_file_from_project,
        facets_files_prepare_delete,
        facets_files_delete_permanently,
        facets_files_withdraw_upload,
        facets_files_create_share_link,
        facets_files_share_links,
        facets_files_copy_share_link,
        facets_files_revoke_share_link,
        facets_home_read_model_query,
        facets_space_detail_query,
        facets_spaces_pending_invites_query,
        facets_spaces_own_member_returns_query,
        facets_spaces_member_returns_query,
        facets_spaces_approve_member_return,
        facets_spaces_accept_invite,
        facets_spaces_create_space,
        facets_spaces_create_project,
        facets_spaces_reorder_projects,
        facets_spaces_delete_project,
        facets_spaces_delete_space,
        facets_spaces_open_space,
        facets_spaces_forget_space,
        facets_spaces_open_paid_billing,
        facets_spaces_invite_member,
        facets_spaces_remove_member,
        facets_spaces_cancel_invite,
        facets_spaces_update_member_role,
        facets_spaces_retry_membership_action,
    ],
}
