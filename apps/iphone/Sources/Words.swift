import Foundation

enum SyncWords {
    static let updateRequired = "Update Facets to keep syncing"

    static func line(_ sync: SyncStatusDto?) -> String {
        guard let sync else { return "Offline" }
        if sync.servicePhase == .updateRequired { return updateRequired }
        if sync.state == .error || sync.servicePhase == .error { return "Not syncing" }
        if sync.pendingReconnect { return "Waiting to connect" }
        let unsent = sync.unsentWork.changes + sync.unsentWork.invites + sync.unsentWork.membershipSteps + sync.unsentWork.uploads
        if sync.state == .online || sync.servicePhase == .online {
            if sync.unsentWork.changes > 0 {
                return sync.unsentWork.changes == 1 ? "Sending 1 change" : "Sending \(sync.unsentWork.changes) changes"
            }
            return unsent > 0 ? "Syncing…" : "All changes sent"
        }
        let phase: String
        switch sync.servicePhase {
        case .disabled, .localOnly: return "Sync off"
        case .waitingForUnlock, .waitingForAccount: phase = "Offline"
        case .waitingForVerification: phase = "Verify email to sync"
        case .waitingForGrant, .waitingForRuntimeMaterial, .connecting: phase = "Connecting…"
        case .waitingForRelay, .backoff, .stopped: phase = "Waiting to connect"
        case .paused: phase = "Sync paused"
        case .error: phase = "Not syncing"
        case .online: phase = "All changes sent"
        case .updateRequired: return updateRequired
        }
        return unsent > 0 ? "\(phase) · Waiting to send" : phase
    }
}

enum UpdateWords {
    static func notice(_ sync: SyncStatusDto?, times: Times) -> String? {
        guard let sync else { return nil }
        let day = sync.updateDeadline.map { times.words(Instant.date(ms: $0.stopsSyncingAtUnixMs), .day) }
        if sync.servicePhase == .updateRequired {
            let stopped = day.map { "Your changes stopped syncing on \($0)." } ?? "Your changes stopped syncing."
            return "A new version of Facets is out. \(stopped) Update to send them. The update is free."
        }
        guard let deadline = sync.updateDeadline, let day else { return nil }
        return "A new version of Facets is out. Your changes stop syncing \(daysLeft(deadline.daysLeft)), on \(day). The update is free."
    }

    private static func daysLeft(_ days: UInt32) -> String {
        switch days {
        case 0: "today"
        case 1: "tomorrow"
        default: "in \(days) days"
        }
    }
}

enum SpaceWords {
    static func refusal(_ reason: SpaceRefusalReasonDto) -> String {
        switch reason {
        case .localStoreLocked: "Facets is locked. Unlock it to continue."
        case .localStoreNotOpen: "Facets is still opening your data on this iPhone."
        case .grantMissing: "This iPhone doesn't have access to this Space."
        case .grantRevoked: "Access to this Space was removed on this iPhone."
        case .deviceRevoked: "This iPhone was removed from this Space."
        case .memberRevoked: "You were removed from this Space."
        case .spacePublishDenied: "This role cannot publish changes."
        case .accountDeleted: "This account was deleted, so changes here no longer sync."
        case .deviceSignedOutOfAccount: "This device was removed from your account, so it no longer syncs."
        case .accountDeletionPending: "Your account is being deleted, so this change wasn't sent."
        case .spaceJoining: "You're joining this Space. It opens as soon as it arrives."
        case .documentArriving: "This document is still arriving."
        case .documentsNotYetAvailable: "This Space's documents are still arriving."
        case .documentFull: "This document is full. Delete some text to add more."
        case .documentTooLarge: "That's too large to add to this document."
        case .documentNotFound: "This document is no longer available."
        case .deletedSurfaceStream: "This was deleted on another device."
        case .spaceClosing: "This Space is closing. No further changes are accepted."
        case .spaceClosed: "This Space is closed."
        case .staleAuthority: "This Space just changed. Facets is catching up."
        case .operationalStreamNotEnrolled: "Tasks, events and reminders are still being set up for this Space."
        case .authorityTransitionInProgress: "Facets is finishing a security update for this Space."
        case .membershipTransitionStale: "The Space roster changed first. Review the latest members and try again."
        case .connectionRequired: "This needs a connection, so it wasn't sent. Try again when you're back online."
        case .syncServiceUnavailable: "Sync isn't ready yet, so this wasn't sent. Try again in a moment."
        case .accountLinkRequired: "Link your Facets account first."
        case .accountVerificationRequired: "Verify your email first."
        case .ownerAuthorityRequired: "Only the Space owner can do this."
        case .freshProofRequired: "Confirm with Face ID or your passcode to continue."
        case .nativeUnlockKeyRequired: "Delete this Space from the Facets app. It needs Face ID or your passcode."
        case .invalidRole: "The requested role is not available."
        case .ownerTransferUnavailable: "Owner transfer is unavailable."
        case .memberLimitExceeded: "Account collaborator limit reached for this invite."
        case .subscriptionLapsed: "Billing needs attention before you can invite."
        case .inviteRoleConflict: "This person already has a live invite with a different role."
        case .inviteNotOpen: "That invite is no longer open."
        case .spaceMemberNotFound: "This member is no longer part of the Space."
        case .memberReturnWordsMismatch: "Those words don't match. Check them with the person and try again."
        case .memberReturnRequestUnavailable: "That return request is no longer open."
        case .displayNameRequired: "Enter a name."
        case .projectOrderStale: "The Projects changed. Review the order and try again."
        case .activeMembershipForgetDenied: "You can only remove a Space from this iPhone after you've left it."
        case .spaceCleanupInProgress: "Cleaning up this Space's cloud files. You can remove it from this device when that finishes."
        case .cliGrantStale: "Grant the command line access again."
        case .providerUnavailable: "Facets couldn't reach this iPhone's secure storage."
        case .storeUnavailable: "Facets couldn't read its data on this iPhone."
        case .localStorageFull: "Your iPhone is out of space. Free some space and try again."
        case .captureSpaceRequired: "Create a Space before saving a task, event or reminder."
        case .captureDateNotUnderstood: "Facets didn't understand that date. Enter another date and try again."
        case .capturePriorityUnknown: "Facets didn't recognize that priority. Choose High, Medium or Low and try again."
        case .shellSurfaceUnavailable: "Facets couldn't save this capture. Try again."
        case .captureApplyOutcomeUnknown, .captureApplyResponseInvalid: "Facets couldn't confirm this capture was saved."
        case .unavailable: "Facets couldn't do that."
        }
    }

    static func waits(_ reason: SpaceRefusalReasonDto) -> Bool {
        switch reason {
        case .localStoreNotOpen, .spaceJoining, .documentArriving, .documentsNotYetAvailable, .staleAuthority,
             .operationalStreamNotEnrolled, .authorityTransitionInProgress, .spaceCleanupInProgress: true
        default: false
        }
    }
}

enum RecordWords {
    static func refusal(_ refusal: SpaceOperationalMutationRefusalDto?) -> String {
        switch refusal {
        case .fieldTooLong?: return "That's too long. Shorten the title or location."
        case .entityIdConflict?: return "This was already saved."
        case .timeHasPassed?: return "That time has already passed. Pick a later time."
        case .invalidMutation?, .entityOutOfScope?, nil: return "Facets couldn't save this. Check the details and try again."
        }
    }
}

enum CommandWords {
    static func refusal(_ command: BackendCommandDto) -> String? {
        guard command.status == .unavailable else { return nil }
        switch command.unavailableReason {
        case "platform-unlock-cancelled"?, "authorization-cancelled"?: return "Face ID was cancelled."
        case "platform-unlock-unavailable"?: return "Face ID isn't available on this iPhone."
        default: return "Facets couldn't do that right now. Try again."
        }
    }
}
