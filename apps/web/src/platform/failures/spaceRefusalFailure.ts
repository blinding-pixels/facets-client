import {
  spaceRefusalReasonDispositions,
  type SpaceRefusalReasonDto,
} from "@facets/contracts";
import { unreasonedFailure, type FailureFix, type FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const spaceRefusalWords = {
  "local-store-locked": "Facets is locked. Unlock it to continue.",
  "local-store-not-open": `Facets is still opening your data on ${devicePlatform.thisDevice}.`,
  "grant-missing": `${devicePlatform.ThisDevice} doesn't have access to this Space.`,
  "grant-revoked": `Access to this Space was removed on ${devicePlatform.thisDevice}.`,
  "device-revoked": `${devicePlatform.ThisDevice} was removed from this Space.`,
  "member-revoked": "You were removed from this Space.",
  "space-publish-denied": "This role cannot publish changes.",
  "account-deleted": "This account was deleted, so changes here no longer sync.",
  "device-signed-out-of-account": "This device was removed from your account, so it no longer syncs.",
  "account-deletion-pending": "Your account is being deleted, so this change wasn't sent.",
  "space-joining": "You're joining this Space. It opens as soon as it arrives.",
  "document-arriving": "This document is still arriving.",
  "documents-not-yet-available": "This Space's documents are still arriving.",
  "document-full": "This document is full. Delete some text to add more.",
  "document-too-large": "That's too large to add to this document.",
  "document-not-found": "This document is no longer available.",
  "deleted-surface-stream": "This was deleted on another device.",
  "space-closing": "This Space is closing. No further changes are accepted.",
  "space-closed": "This Space is closed.",
  "stale-authority": "This Space just changed. Facets is catching up.",
  "operational-stream-not-enrolled": "Tasks, events and reminders are still being set up for this Space.",
  "authority-transition-in-progress": "Facets is finishing a security update for this Space.",
  "membership-transition-stale": "The Space roster changed first. Review the latest members and try again.",
  "connection-required": "This needs a connection, so it wasn't sent. Try again when you're back online.",
  "sync-service-unavailable": "Sync isn't ready yet, so this wasn't sent. Try again in a moment.",
  "account-link-required": "Link your Facets account first.",
  "account-verification-required": "Verify your email first.",
  "owner-authority-required": "Only the Space owner can do this.",
  "fresh-proof-required": `Confirm with ${devicePlatform.unlockMethod} to continue.`,
  "native-unlock-key-required": `Delete this Space from the Facets app. It needs ${devicePlatform.unlockMethod}.`,
  "invalid-role": "The requested role is not available.",
  "owner-transfer-unavailable": "Owner transfer is unavailable.",
  "member-limit-exceeded": "Account collaborator limit reached for this invite.",
  "subscription-lapsed": "Billing needs attention before you can invite.",
  "invite-role-conflict": "This person already has a live invite with a different role.",
  "invite-not-open": "That invite is no longer open.",
  "space-member-not-found": "This member is no longer part of the Space.",
  "member-return-words-mismatch": "Those words don't match. Check them with the person and try again.",
  "member-return-request-unavailable": "That return request is no longer open.",
  "display-name-required": "Enter a name.",
  "project-order-stale": "The Projects changed. Review the order and try again.",
  "active-membership-forget-denied": `You can only remove a Space from ${devicePlatform.thisDevice} after you've left it.`,
  "space-cleanup-in-progress":
    "Cleaning up this Space's cloud files. You can remove it from this device when that finishes.",
  "cli-grant-stale": "Grant the command line access again.",
  "provider-unavailable": `Facets couldn't reach ${devicePlatform.thisDevice}'s secure storage.`,
  "store-unavailable": `Facets couldn't read its data on ${devicePlatform.thisDevice}.`,
  "local-storage-full": `${devicePlatform.YourDevice} is out of space. Free some space and try again.`,
  "capture-space-required": "Create a Space before saving a task, event or reminder.",
  "capture-date-not-understood": "Facets didn't understand that date. Enter another date and try again.",
  "capture-priority-unknown": "Facets didn't recognize that priority. Choose High, Medium or Low and try again.",
  "shell-surface-unavailable": "Facets couldn't save this capture. Try again.",
  "capture-apply-outcome-unknown": "Facets couldn't confirm this capture was saved.",
  "capture-apply-response-invalid": "Facets couldn't confirm this capture was saved.",
  unavailable: "Facets couldn't do that.",
} satisfies Record<SpaceRefusalReasonDto, string>;

const spaceRefusalFixes: Partial<Record<SpaceRefusalReasonDto, FailureFix>> = {
  "membership-transition-stale": "retry",
  "connection-required": "retry",
  "sync-service-unavailable": "retry",
  "fresh-proof-required": "retry",
  "project-order-stale": "retry",
  "account-link-required": "link-account",
  "account-verification-required": "verify-email",
};

export const isSpaceRefusalReason = (reason: string | null | undefined): reason is SpaceRefusalReasonDto =>
  typeof reason === "string" && Object.hasOwn(spaceRefusalReasonDispositions, reason);

export const spaceRefusalFailure = (reason: SpaceRefusalReasonDto): FailureMeaning => ({
  words: spaceRefusalWords[reason],
  fix: spaceRefusalFixes[reason],
  disposition: spaceRefusalReasonDispositions[reason],
});

export const spaceOperationalMutationFailure = (reason: SpaceRefusalReasonDto | null): FailureMeaning =>
  reason ? spaceRefusalFailure(reason) : unreasonedFailure("Facets couldn't save this change. Try again.");
