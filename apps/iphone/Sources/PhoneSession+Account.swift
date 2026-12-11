import Foundation

extension PhoneSession {
    func run(_ action: VaultAction) async {
        runningVault = action
        defer { runningVault = nil }
        let fallback = switch action {
        case .moveHere: "Facets couldn't start moving your account here. Try again."
        case .setAside: "Facets couldn't move this data aside. Try again."
        case .startOver: AccountWords.startOverFailed
        case .recover: AccountWords.recoveryFailure(nil)
        }
        let done = await read(or: fallback, refusal: { (command: BackendCommandDto) -> String? in
            switch (command.status, action) {
            case (.applied, _): nil
            case (_, .recover): AccountWords.recoveryFailure(command.unavailableReason)
            case (_, .startOver): fallback
            default: AccountWords.unavailable(command.unavailableReason)
            }
        }) {
            switch action {
            case .moveHere: try await host.facetsVaultMoveHere()
            case .setAside: try await host.facetsVaultSetAside()
            case .startOver: try await host.facetsVaultStartOver()
            case .recover: try await host.facetsVaultRecoverBootstrap()
            }
        }
        await (done.value == nil || action == .recover ? refresh() : reopen())
    }

    func cancelRecovery() async {
        await read { try await host.cancelAccountRecovery() }
    }

    func accountStatus() async -> AccountBootstrapStatusDto? {
        guard case let .full(status)? = await read({ try await host.facetsAccountQueryStatus() }).value else { return nil }
        return status
    }

    func accountSettings() async -> AccountSettingsDto? {
        await read { try await host.facetsAccountQuerySettings(request: .init(deviceTimeZone: TimeZone.current.identifier)) }.value
    }

    var timeLocale: Locale {
        let settings: AccountSettingsDto? = held(.settings)
        guard case let .clock(clock)? = settings?.settings.first(where: { $0.setting == .clock })?.value, clock != .automatic
        else { return .autoupdatingCurrent }
        var parts = Locale.Components(locale: .autoupdatingCurrent)
        parts.hourCycle = clock == .twentyFourHour ? .zeroToTwentyThree : .oneToTwelve
        return Locale(components: parts)
    }

    func setSetting(_ setting: AccountSettingKeyDto, _ value: AccountSettingValueDto?) async -> String? {
        let words = await read(or: AccountWords.setting(nil, unavailable: nil), onScreen: true, refusal: {
            $0.status == .applied || $0.status == .replayed ? nil : AccountWords.setting($0.denialReason, unavailable: $0.unavailableReason)
        }) {
            try await host.facetsAccountSetSetting(request: .init(
                setting: setting, value: value, clientMutationId: "account-setting:\(UUID().uuidString.lowercased())"))
        }.words
        if setting == .sounds { await loadSounds() }
        if setting == .timeZone || setting == .clock { await rescheduleReminders() }
        return words
    }

    func beginAvatarEdit(recrop: Bool) async -> Result<ProfileAvatarEditResultDto?, Unavailable> {
        await read(or: AccountWords.avatar(nil), onScreen: true, refusal: { $0.status == .unavailable ? AccountWords.avatar($0.unavailableReason) : nil }) {
            recrop ? try await host.facetsAccountBeginProfileAvatarRecrop() : try await host.facetsAccountBeginProfileAvatarEdit()
        }.map { $0.status == .dismissed ? nil : $0 }
    }

    func commitAvatar(sessionId: String, crop: ProfileAvatarCropDto) async -> String? {
        await read(or: AccountWords.avatar(nil), onScreen: true, refusal: AccountWords.avatar(command:)) {
            try await host.facetsAccountCommitProfileAvatar(request: .init(sessionId: sessionId, crop: crop))
        }.words
    }

    @discardableResult
    func cancelAvatarEdit(sessionId: String, onScreen: Bool = true) async -> String? {
        await read(or: AccountWords.avatar(nil), onScreen: onScreen, refusal: AccountWords.avatar(command:)) {
            try await host.facetsAccountCancelProfileAvatarEdit(request: .init(sessionId: sessionId))
        }.words
    }

    func removeAvatar() async -> String? {
        await read(or: AccountWords.avatar(nil), onScreen: true, refusal: AccountWords.avatar(command:)) {
            try await host.facetsAccountRemoveProfileAvatar()
        }.words
    }

    func syncActivity() async -> SyncActivityDto? {
        await read { try await host.facetsSyncActivity() }.value
    }

    func syncStatus() async -> SyncStatusDto? {
        await read { try await host.facetsSyncStatus() }.value
    }

    func cloudBackupStatus() async -> DataBackupCloudStatusDto? {
        await read { try await host.facetsBackupQueryCloudStatus() }.value
    }

    func backUpNow() async -> String {
        let failed = "Couldn't complete the backup. Try again."
        let backup = await read(or: failed, onScreen: true, refusal: {
            $0.status == .completed && $0.backup != nil ? nil : AccountWords.backup($0.unavailableReason, otherwise: failed)
        }) { try await host.facetsBackupCreateCloud() }
        await reread()
        return backup.words ?? "Backup complete."
    }

    func restoreCloudBackup(generation: UInt64) async -> String {
        let restored = await read(or: BackupWords.restoreFailed, onScreen: true, refusal: BackupWords.refusal) {
            try await host.facetsBackupRestoreFromCloud(request: .init(confirmedBackupGeneration: generation))
        }
        await loadToday()
        return restored.words ?? restored.value.map { BackupWords.restored($0, cloud: true) } ?? ""
    }

    func saveEncryptedCopy() async -> String {
        let failed = "Couldn't save the backup. Try again."
        let saved = await read(or: failed, onScreen: true, refusal: {
            $0.status == .unavailable ? AccountWords.backup($0.unavailableReason, otherwise: failed) : nil
        }) { try await host.facetsBackupSaveToNativeFile() }
        return saved.words ?? (saved.value?.status == .written ? "Encrypted backup saved." : "")
    }

    func restoreEncryptedCopy() async -> String {
        let restored = await read(or: BackupWords.restoreFailed, onScreen: true, refusal: BackupWords.refusal) {
            try await host.facetsBackupRestoreFromNativeFile()
        }
        await loadToday()
        return restored.words ?? restored.value.map { BackupWords.restored($0, cloud: false) } ?? ""
    }

    func openAccountBilling(_ page: AccountBillingPageDto) async -> OpenSpaceBillingResponseDto? {
        await read(or: "Billing is unavailable.") {
            try await host.facetsAccountOpenBilling(request: .init(page: page))
        }.value
    }

    func deleteAccount(confirmWith: AccountDeletionConfirmationDto) async -> String? {
        let deleted = await read(or: "Facets couldn't start deleting your account. Nothing was deleted.", onScreen: true, refusal: {
            $0.status == .applied || $0.status == .replayed ? nil : AccountWords.deletionRefusal($0)
        }) {
            try await host.facetsAccountDelete(request: .init(
                clientMutationId: "account-delete:\(UUID().uuidString.lowercased())", confirmWith: confirmWith))
        }
        await refresh()
        return deleted.words
    }

    func prepareProblemReport(title: String) async -> Result<ProblemReportBundleDto, Unavailable> {
        await read(or: "Facets couldn't prepare the problem report. Try again.") {
            try await host.facetsDiagnosticsPrepareProblemReport(request: .init(title: title))
        }
    }

    func sendFeedback(kind: FeedbackKindDto, text: String, clientMutationId: String, bundle: Data?) async -> FeedbackSendResultDto {
        let request = FeedbackSendRequestDto(kind: kind, text: text, clientMutationId: clientMutationId, problemBundle: bundle)
        return await read({ try await host.facetsFeedbackSend(request: request) }).value ?? .unavailable
    }

    func lockNow() async {
        await lock()
    }
}

enum BackupWords {
    static let restoreFailed = "Couldn't restore the backup. Try again."

    static func refusal(_ response: DataBackupRestoreResponseDto) -> String? {
        response.status == .unavailable ? AccountWords.backup(response.unavailableReason, otherwise: restoreFailed) : nil
    }

    static func restored(_ response: DataBackupRestoreResponseDto, cloud: Bool) -> String {
        switch response.status {
        case .cancelled, .unavailable: return ""
        case .restored:
            let spaces = "Restored \(response.restoredSpaceCount ?? 0) solo Spaces into fresh Spaces"
            guard cloud else { return spaces + "." }
            let skipped = response.refusedBackupGenerations.map { "#\($0.backupGeneration)" }
            return spaces + " from backup #\(response.restoredBackupGeneration ?? 0)."
                + (skipped.isEmpty ? "" : " Newer backups couldn't be read and were skipped: \(skipped.joined(separator: ", ")).")
        }
    }
}

extension PhoneSession {
    func openSyncLink() async -> SyncLinkChallengeResultDto? {
        await read { try await host.facetsAccountOpenSyncLink(request: .init(websiteBaseUrl: nil, prefillEmail: nil)) }.value
    }

    func receiveSyncLink(_ url: URL) async {
        await read(refusal: { $0 == .refused ? "Link could not be completed. Please try again from your account." : nil }) {
            try await host.facetsAccountReceiveSyncLinkCallback(url: url.absoluteString)
        }
    }

    func pollSyncLink(_ challengeId: String) async -> PollSyncLinkOutcomeResultDto? {
        await read { try await host.facetsAccountPollSyncLinkOutcome(request: .init(linkChallengeId: challengeId)) }.value
    }
}

extension PhoneSession {
    func devices() async -> AccountDevicesDto? {
        await read { try await host.facetsAccountQueryDevices(request: .init()) }.value
    }

    func accountStorage() async -> AccountStorageDto? {
        await read { try await host.facetsAccountQueryStorage(request: .init()) }.value
    }

    func removeDevice(_ deviceId: String) async -> AccountDeviceMutationResultDto? {
        await read { try await host.facetsAccountRemoveDevice(request: .init(deviceId: deviceId)) }.value
    }

    func updateName(firstName: String, lastName: String) async -> Bool {
        let result = await read { try await host.facetsAccountUpdateProfileName(request: .init(firstName: firstName, lastName: lastName)) }.value
        await loadToday()
        return result?.status == .applied
    }
}
