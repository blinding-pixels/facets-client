import Foundation

enum AccountWords {
    static func unavailable(_ reason: String?) -> String {
        switch reason {
        case "local-account-bootstrap-exists"?: return "Facets already has a local data setup in progress. Finish it or reset the local data before starting a new one."
        case "local-store-keychain-secret-missing"?: return "Facets found your data on this iPhone, but this iPhone doesn't have the key that opens it. This usually means it was moved here from another device."
        case "local-store-keychain-secret-mismatch"?: return "Facets found your data on this iPhone, but this iPhone's keychain holds the key for different Facets data. This usually means it was moved here from another device."
        case "local-store-pair-inconsistent"?: return "Part of the Facets data on this iPhone is missing, so Facets can't open the rest. This usually means only part of it was copied here."
        case "local-vault-openable"?: return "Facets can open your data now."
        case "local-store-open-failed"?: return "Facets could not open the existing local data with the current keychain secret."
        case "local-store-device-locked"?: return "Unlock your iPhone to open Facets."
        case "local-store-keychain-unavailable"?: return "Facets could not access the keychain secret for the local data."
        case "provider-unavailable"?: return "Your data isn't available right now. Try again."
        case "secure-enclave-unavailable"?: return "This iPhone can't protect the key that opens your data, so Facets won't open here."
        case "platform-unlock-unavailable"?: return "Unlocking on this iPhone isn't available right now. Try again."
        case "platform-unlock-config-error"?, "platform-unlock-threading-invalid"?, "platform-unlock-response-invalid"?,
             "platform-unlock-staging-unavailable"?, "platform-unlock-failed"?: return "Facets couldn't use this iPhone's unlock key. Try again."
        case "platform-unlock-cancelled"?, "platform-unlock-authorization-failed"?: return "Face ID wasn't confirmed. Try again."
        case "platform-unlock-timeout"?: return "The unlock prompt timed out. Try again."
        case "platform-unlock-key-creation-failed"?, "platform-unlock-key-required"?: return "Facets couldn't set up unlocking on this iPhone. Try again."
        case "platform-unlock-key-not-found"?, "unlock-key-binding-mismatch"?, "platform-unlock-proof-mismatch"?:
            return "This iPhone's unlock key doesn't match your data. Use your recovery phrase to open it here."
        case "fresh-proof-required"?: return "Confirm with Face ID to continue."
        default: return "Account action is unavailable."
        }
    }

    static func unlockFailure(_ reason: String?) -> String {
        let reason = (reason ?? "").lowercased()
        let table: [([String], String)] = [
            (["account-mismatch"], "This iPhone's unlock key belongs to a different Facets account. The existing local data was not changed."),
            (["device-mismatch"], "This local data is bound to another device. Use recovery on this device before unlocking."),
            (["portable-recovery-required"], "This copied data needs recovery before it can unlock on this device."),
            (["secure-enclave-unavailable"], "This iPhone can't protect the key that opens your data, so Facets won't open here."),
            (["platform-unlock-key-not-found", "wrap-decryption-failed"], "This iPhone doesn't hold the unlock key for this data. Use your recovery phrase to open it here."),
            (["timeout"], "The unlock prompt timed out. Try again."),
            (["platform-unlock-cancelled", "authorization-failed"], "Face ID wasn't confirmed. Try again."),
            (["platform-unlock-unavailable"], "Unlocking on this iPhone isn't available right now. Try again."),
            (["provider-unavailable"], "Unlocking is unavailable right now. Try again."),
            (["main-store-missing"], "This device's local data is missing. Facets did not create a replacement store."),
        ]
        return table.first { $0.0.contains { reason.contains($0) } }?.1 ?? "Facets could not unlock your local data. Try again."
    }

    static func stillSyncing(_ work: UnsentWorkCountsDto) -> String? {
        work.changes + work.invites + work.membershipSteps + work.uploads > 0 ? "Facets finishes syncing in the background." : nil
    }

    static let startOver = "Facets moves what’s on this iPhone aside and opens the welcome screen. There you can create a new account, link to a phone or Mac you already use, or use a recovery phrase. Facets can’t open the moved data again. Nothing changes for anyone else."
    static let startOverFailed = "Facets couldn't start over. Try again."

    static func retired(_ reason: DeviceRetirementReasonDto?) -> String? {
        switch reason {
        case .accountDeleted?: return "This account was deleted. Your data is available locally but your unsent changes are not syncing."
        case .signedOutOfAccount?: return "This device was removed from your account. What’s on it stays readable here, but it no longer syncs."
        default: return nil
        }
    }

    static func setting(_ denied: AccountSettingDeniedReasonDto?, unavailable: SpaceRefusalReasonDto?) -> String {
        switch denied {
        case .valueKindMismatch?: return "That value does not fit this setting."
        case .timeZoneUnknown?: return "Facets does not know that time zone. Choose one from the list."
        case .timeOfDayInvalid?: return "That time couldn't be saved. Enter a time like 07:30."
        case .weekdaysRepeated?: return "Those days couldn't be saved. Choose each day once and leave at least one working day."
        case .minutesOutOfRange?: return "That length couldn't be saved. Choose a length between the limits shown."
        case .holidayRegionUnknown?: return "Facets does not have holidays for that place. Choose one from the list."
        case nil: return unavailable.map(SpaceWords.refusal) ?? "Couldn't confirm this setting was saved. Try again."
        }
    }

    static func avatar(_ reason: ProfileAvatarUnavailableReasonDto?) -> String {
        switch reason {
        case .localStoreLocked?: return "Unlock Facets to change your profile picture."
        case .localStoreNotOpen?: return "Your profile picture will be available when Facets finishes opening."
        case .accountBindingRequired?: return "Your profile isn't available on this iPhone."
        case .fileUnavailable?: return "This picture couldn't be read. Choose another picture."
        case .fileTooLarge?: return "This picture is too large. Choose one under 2 MB."
        case .fileInvalid?: return "This file couldn't be used as a picture. Choose another picture."
        case .imageUnsupported?: return "This picture couldn't be opened. Choose a JPEG or PNG image."
        case .imageRequired?: return "There isn't a saved picture to crop. Choose a picture first."
        case .editExpired?: return "This picture edit ended. Choose the picture again."
        case .cropInvalid?: return "This crop couldn't be saved. Choose the picture again."
        case .normalizationFailed?: return "Facets couldn't prepare this profile picture."
        case .storeUnavailable?: return "Facets couldn't change your profile picture on this iPhone."
        case .unavailable?: return "Your profile picture couldn't be changed."
        case nil: return "Couldn't change your profile picture. Try again."
        }
    }

    static func backup(_ reason: DataBackupUnavailableReasonDto?, otherwise: String) -> String {
        switch reason {
        case .unlockRequired?: return "The backup couldn't continue. Unlock Facets and try again."
        case .opening?: return "Facets is still opening your data on this iPhone."
        case .connectionRequired?: return "Couldn't reach your cloud backups. Check your connection and try again."
        case .recoveryWordsRequired?: return "The recovery words didn't match. Check your 24 words and try again."
        case .chooseAnotherFile?: return "This backup couldn't be read. Choose another backup file."
        case .chooseSaveLocation?: return "The backup couldn't be saved there. Choose another place to save it."
        case .freeSpaceRequired?: return "There isn't enough room for the backup. Free some space and try again."
        case .accountLinkRequired?: return "The backup couldn't continue. Link your Facets account and try again."
        case .accountVerificationRequired?: return "The backup couldn't continue. Verify your email and try again."
        case .accountUnavailable?: return "Backups aren't available for this account right now."
        case .backupUnavailable?: return "There isn't a readable cloud backup to restore."
        case .tryAgain?: return "Your files changed while the backup was being made. Try again."
        case .unavailable?: return "The backup couldn't be completed."
        case nil: return otherwise
        }
    }

    static func deletionStatus(_ status: AccountDeletionStatusDto) -> String? {
        switch status {
        case .notLinked: return "This iPhone isn't linked to an account."
        case .available, .blocked: return nil
        case .deleting, .relayRefused: return "Deleting your account. This finishes on its own, even if you close Facets."
        case .deleted: return retired(.accountDeleted)
        }
    }

    static func stillBilling(_ billing: AccountDeletionStillBillingDto) -> String? {
        let seats = billing.spaceNames.map { "“\($0)”" }.formatted(.list(type: .and))
        let billed = (billing.personalStorage ? ["your extra storage"] : []) + (billing.spaceNames.isEmpty ? [] : ["the paid seats in \(seats)"])
        guard !billed.isEmpty else { return nil }
        let subject = billed.formatted(.list(type: .and))
        let one = billed.count == 1 && billing.spaceNames.isEmpty
        return "Deleting your account doesn’t cancel billing. \(subject.prefix(1).uppercased())\(subject.dropFirst()) \(one ? "keeps" : "keep") billing until you cancel \(one ? "it" : "them"). Manage billing first to cancel."
    }

    static func deletionRefusal(_ response: DeleteAccountResponseDto) -> String {
        switch response.denialReason {
        case .vaultKeyRequired?: return "Confirm with Face ID or your recovery phrase to delete your account. Nothing was deleted."
        case .spacesRemain?: return "Some Spaces still need you. They're listed under Delete account. Nothing was deleted."
        case .notLinked?: return "This iPhone isn't linked to an account, so there's nothing on Facets' servers to delete."
        case nil:
            if response.unavailableReason == .localStoreLocked || response.unavailableReason == .localStoreNotOpen {
                return "Unlock Facets to delete your account. Nothing was deleted."
            }
            return "Facets couldn't start deleting your account. Nothing was deleted."
        }
    }

    static func syncLink(_ reason: SyncLinkUnavailableReasonDto?) -> String {
        switch reason {
        case .urlUntrusted?: return "Facets couldn't safely open this account link."
        case .externalBrowserUnavailable?: return "Facets couldn't open the sign-in page. Try again."
        case .serviceUnavailable?: return "Couldn't reach the account service. Check your connection and try again."
        case .acknowledgementInvalid?, .invalid?: return "The account link wasn't accepted."
        case .stale?: return "Linking stopped because your account changed."
        case .expired?: return "The account link expired. Start a new link."
        case .challengeMissing?: return "The account link is no longer available. Start a new link."
        case .conflict?: return "That account can't be linked to this iPhone."
        case .subjectMismatch?: return "That account doesn't match this link."
        case .localUnlockRequired?, .localStoreLocked?: return "Unlock Facets to link your account."
        case .localStoreNotOpen?: return "Your account will be available when Facets finishes opening."
        case .localOnboardingRequired?: return "Finish setting up Facets before linking your account."
        case .accountAuthorityRequired?: return "This iPhone can't link that account."
        case nil: return "Couldn't link your account."
        }
    }

    static func recoveryFailure(_ reason: String?) -> String {
        let groups: [(Set<String>, String)] = [
            (["recovery-phrase-mismatch", "recovery-proof-invalid", "recovery-phrase-incomplete"], "The Recovery Phrase you entered does not match."),
            (["recovery-phrase-rate-limited"], "Recovery is temporarily rate limited. Try again later."),
            (["fresh-recovery-proof-required", "platform-unlock-required", "account-link-required", "platform-unlock-key-required", "portable-recovery-required"],
             "Link your account to finish opening Facets on this iPhone."),
            (["main-store-missing"], "Facets can't find your data on this iPhone. Restore from a backup or set up Facets again."),
            (["store-unavailable", "existing-local-vault"], "Your data isn't available right now. Try again."),
            (["native-recovery-phrase-unavailable", "native-recovery-window-unavailable", "native-recovery-window-unsupported",
              "native-recovery-window-timeout", "invalid-native-recovery-window-input", "invalid-native-recovery-window-output"],
             "Recovery didn't finish. Try recovery again."),
            (["platform-unlock-authorization-failed", "platform-unlock-cancelled", "platform-unlock-config-error", "platform-unlock-failed",
              "platform-unlock-key-creation-failed", "platform-unlock-response-invalid", "platform-unlock-threading-invalid",
              "platform-unlock-timeout", "platform-unlock-unavailable", "platform-unlock-unsupported-os", "secure-enclave-unavailable",
              "fresh-proof-required"], "Face ID wasn't confirmed. Try recovery again."),
            (["invalid-vault-authority", "recovery-phrase-unavailable", "recovery-root-wrap-required", "vault-backup-required",
              "recovery-provider-seed-unavailable", "device-binding-mismatch", "account-binding-mismatch", "vault-binding-mismatch",
              "provider-portability-mismatch", "provider-kind-mismatch"],
             "Facets found a problem with this iPhone's recovery details. Unlock Facets, then try recovery again."),
            (["recovery-phrase-restore-dismissed"], "Recovery was dismissed. No changes were made."),
        ]
        return groups.first { reason.map($0.0.contains) ?? false }?.1 ?? "Recovery isn't available right now. Try recovery again."
    }

    static func avatar(command: BackendCommandDto) -> String? {
        guard command.status != .applied else { return nil }
        let reasons: [String: ProfileAvatarUnavailableReasonDto] = [
            "local-store-locked": .localStoreLocked, "local-unlock-required": .localStoreLocked, "locked": .localStoreLocked,
            "local-store-not-open": .localStoreNotOpen, "account-binding-required": .accountBindingRequired,
            "avatar-file-unavailable": .fileUnavailable, "avatar-file-too-large": .fileTooLarge, "avatar-file-invalid": .fileInvalid,
            "avatar-image-unsupported": .imageUnsupported, "avatar-image-required": .imageRequired, "avatar-edit-expired": .editExpired,
            "avatar-crop-invalid": .cropInvalid, "avatar-normalization-failed": .normalizationFailed,
            "store-unavailable": .storeUnavailable, "avatar-unavailable": .unavailable,
        ]
        return avatar(command.unavailableReason.flatMap { reasons[$0] })
    }
}

extension SyncWords {
    static func item(_ item: SyncActivityItemDto) -> String {
        switch item {
        case let .changes(count): return count == 1 ? "Sending 1 change" : "Sending \(count) changes"
        case let .invite(email): return email.map { "Invite to \($0)" } ?? "Sending an invite response"
        case let .inviteAwaitingRecipient(email): return "Invite to \(email) · waiting for them to join"
        case let .membershipSteps(count): return count == 1 ? "Updating Space members" : "Updating Space members (\(count) steps)"
        case let .upload(name, percent): return percent.map { "Uploading \(name), \($0)%" } ?? "Uploading \(name)"
        case let .spaceSend(recipient, percent): return "Sending this Space to \(recipient ?? "a new member"), \(percent)%"
        case let .spaceSendRefused(recipient):
            return "Couldn't send this Space to \(recipient ?? "a new member"): it's larger than the relay accepts"
        }
    }

    static func background(_ reason: BackgroundUnavailableReasonDto?) -> String {
        switch reason {
        case .locked?: return "Facets is locked. Unlock it to continue."
        case .accountBindingUnavailable?: return "This iPhone's account isn't available right now."
        case .grantRevoked?: return "This iPhone no longer has access to this Space."
        default: return "Activity isn't available right now."
        }
    }

    static func stops(_ sync: SyncStatusDto?, spaces: [SpacesReadModelSpaceDto]) -> [String] {
        spaces.compactMap { space in
            switch sync?.waits.first(where: { $0.spaceId == space.spaceId && $0.historyStop != nil })?.historyStop {
            case .relayHistoryBehind?:
                return "\(space.name): Not syncing. Your changes are saved on this device and will sync when the server is repaired."
            case .relayHistoryForked?:
                return "Syncing for \(space.name) is paused. The server's membership record disagrees with this device's. Your work is safe here; Facets support needs to repair the server."
            case nil:
                return nil
            }
        }
    }
}
