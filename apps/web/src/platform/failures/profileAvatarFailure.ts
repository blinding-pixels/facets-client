import {
  profileAvatarUnavailableReasonDispositions,
  type ProfileAvatarUnavailableReasonDto,
} from "@facets/contracts";
import { unreasonedFailure, type FailureFix, type FailureMeaning } from "./failureMeaning";
import { devicePlatform } from "../shell";

const profileAvatarWords = {
  "local-store-locked": "Unlock Facets to change your profile picture.",
  "local-store-not-open": "Your profile picture will be available when Facets finishes opening.",
  "account-binding-required": `Your profile isn't available on ${devicePlatform.thisDevice}.`,
  "avatar-file-unavailable": "This picture couldn't be read. Choose another picture.",
  "avatar-file-too-large": "This picture is too large. Choose one under 2 MB.",
  "avatar-file-invalid": "This file couldn't be used as a picture. Choose another picture.",
  "avatar-image-unsupported": "This picture couldn't be opened. Choose a JPEG or PNG image.",
  "avatar-image-required": "There isn't a saved picture to crop. Choose a picture first.",
  "avatar-edit-expired": "This picture edit ended. Choose the picture again.",
  "avatar-crop-invalid": "This crop couldn't be saved. Choose the picture again.",
  "avatar-normalization-failed": "Facets couldn't prepare this profile picture.",
  "store-unavailable": `Facets couldn't change your profile picture on ${devicePlatform.thisDevice}.`,
  "avatar-unavailable": "Your profile picture couldn't be changed.",
} satisfies Record<ProfileAvatarUnavailableReasonDto, string>;

const profileAvatarFixes: Partial<Record<ProfileAvatarUnavailableReasonDto, FailureFix>> = {
  "avatar-file-unavailable": "retry",
  "avatar-file-too-large": "retry",
  "avatar-file-invalid": "retry",
  "avatar-image-unsupported": "retry",
  "avatar-image-required": "retry",
  "avatar-edit-expired": "retry",
  "avatar-crop-invalid": "retry",
};

export const profileAvatarFailure = (reason?: ProfileAvatarUnavailableReasonDto | null): FailureMeaning =>
  reason == null ? unreasonedFailure("Couldn't change your profile picture. Try again.") : {
    words: profileAvatarWords[reason],
    fix: profileAvatarFixes[reason],
    disposition: profileAvatarUnavailableReasonDispositions[reason],
  };

const isProfileAvatarReason = (reason: string | null): reason is ProfileAvatarUnavailableReasonDto =>
  reason !== null && Object.hasOwn(profileAvatarUnavailableReasonDispositions, reason);

export const profileAvatarCommandFailure = (reason: string | null): FailureMeaning =>
  profileAvatarFailure(isProfileAvatarReason(reason) ? reason : null);

export const profileAvatarCropRequiredFailure = (): FailureMeaning =>
  unreasonedFailure("Choose a square crop before saving.");
