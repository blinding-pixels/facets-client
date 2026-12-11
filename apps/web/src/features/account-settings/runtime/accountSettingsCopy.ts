import type {
  AccountDeletionBlockingSpaceDto,
  AccountDeletionStatusDto,
  AccountDeletionStillBillingDto,
  DeviceRetirementReasonDto,
  AccountSettingKeyDto,
  AccountSettingsSectionDto,
  AccountWeekdayDto,
  DeleteAccountResponseDto,
} from "@facets/contracts";
import { devicePlatform } from "../../../platform/shell";

interface SettingCopy {
  label: string;
  description: string | null;
}

export const accountSettingsSectionCopy: Record<AccountSettingsSectionDto, SettingCopy> = {
  "date-and-time": {
    label: "Date and time",
    description: "How Facets reads and shows dates and times.",
  },
  "reminders-and-events": {
    label: "Reminders and events",
    description: "Used when you give a date without a time, or a start without an end.",
  },
  "times-of-day": {
    label: "Times of day",
    description: "What these words mean when you capture something like “tomorrow evening”.",
  },
  "meal-times": {
    label: "Meal times",
    description: "Used when you capture something like “lunch with Sam on Friday”.",
  },
  holidays: {
    label: "Holidays",
    description: "Used when you capture something like “the next working day”.",
  },
  sounds: {
    label: "Sounds",
    description: null,
  },
  account: {
    label: "Account",
    description: "Your Facets account and the backups kept with it.",
  },
};

export const accountSettingCopy: Record<AccountSettingKeyDto, SettingCopy> = {
  "time-zone": {
    label: "Time zone",
    description: "Captures are read, and times are shown, in this time zone.",
  },
  clock: {
    label: "Clock",
    description: "How times are shown, and how a bare hour like “at 7” is read.",
  },
  "week-start": {
    label: "Week starts on",
    description: "The first day of each week in the calendar.",
  },
  "weekend-days": {
    label: "Weekend",
    description: "Days that are not working days.",
  },
  "day-start": {
    label: "Day starts at",
    description: "If you are up past midnight, “tomorrow” keeps meaning the day after the one you are still in until this time.",
  },
  "default-notification-time": {
    label: "Reminder time",
    description: "When you are reminded about something that has a date but no time.",
  },
  "default-event-length": {
    label: "Event length",
    description: "How long an event lasts when you do not give an end.",
  },
  morning: { label: "Morning", description: null },
  afternoon: { label: "Afternoon", description: null },
  evening: { label: "Evening", description: null },
  tonight: { label: "Tonight", description: null },
  "after-work": { label: "After work", description: null },
  breakfast: { label: "Breakfast", description: null },
  brunch: { label: "Brunch", description: null },
  lunch: { label: "Lunch", description: null },
  "afternoon-tea": { label: "Afternoon tea", description: null },
  dinner: { label: "Dinner", description: null },
  drinks: { label: "Drinks", description: null },
  holidays: {
    label: "Holiday calendar",
    description: "Holidays from this calendar count as days off.",
  },
  sounds: {
    label: "Sounds",
    description: "Facets’ own quiet sounds when it unlocks, locks, saves a capture or can’t do what you asked, and for its notifications. Off uses the system sound for notifications.",
  },
  "delete-account": {
    label: "Delete account",
    description:
      `Deletes your Facets account and backups, and signs out all your devices. What’s on ${devicePlatform.thisDevice} stays readable here until you start over.`,
  },
};

export const accountDeletedCopy =
  "This account was deleted. Your data is available locally but your unsent changes are not syncing.";

export const deviceRetiredNoticeCopy: Partial<Record<DeviceRetirementReasonDto, string>> = {
  "account-deleted": accountDeletedCopy,
  "signed-out-of-account":
    "This device was removed from your account. What’s on it stays readable here, but it no longer syncs.",
};

export const startOverCopy = {
  action: `Start over on ${devicePlatform.thisDevice}`,
  title: `Start over on ${devicePlatform.thisDevice}?`,
  body: `Facets moves what’s on ${devicePlatform.thisDevice} aside and opens the welcome screen. There you can create a new account, link to ${devicePlatform.deviceOrPhone} you already use, or use a recovery phrase. Facets can’t open the moved data again. Nothing changes for anyone else.`,
  confirm: "Start over",
  cancel: "Cancel",
  starting: "Starting over…",
  failed: "Facets couldn't start over. Try again.",
} as const;

export const accountDeletionStatusCopy: Record<AccountDeletionStatusDto, string | null> = {
  "not-linked": `${devicePlatform.ThisDevice} isn’t linked to an account.`,
  available: null,
  blocked: null,
  deleting: "Deleting your account. This finishes on its own, even if you quit Facets.",
  "relay-refused": "Deleting your account. This finishes on its own, even if you quit Facets.",
  deleted: accountDeletedCopy,
};

export const accountDeletionBlockersHeadingCopy = "Before you can delete your account:";

export const accountDeletionUnnamedSpaceCopy = "Unnamed Space";

export const accountDeletionBlockingSpaceReasonCopy = (
  space: AccountDeletionBlockingSpaceDto
): string => (space.role === "owner" ? "You own this Space." : "You’re a member of this Space.");

export const accountDeletionDeleteSpaceActionCopy = "Delete Space";

export const accountDeletionAskOwnerCopy = "Ask the owner to remove you.";

export const accountDeletionUnseenSharedSpaceCopy =
  `You own a shared Space that isn’t on ${devicePlatform.thisDevice}. A member needs to let you back in before you can delete it.`;

export const accountDeletionDialogCopy = {
  title: "Delete your account?",
  lines: [
    "Your account and backups are removed from Facets’ servers.",
    "All your devices are signed out. Changes that haven’t synced yet won’t sync.",
    `Everything on ${devicePlatform.thisDevice} stays, read-only, until you start over.`,
    "This can’t be undone.",
  ],
  touchId: `Delete with ${devicePlatform.unlockMethodShort}`,
  recoveryPhrase: "Use recovery phrase instead",
  cancel: "Cancel",
  deleting: "Deleting your account…",
} as const;

const listOf = (items: readonly string[]): string =>
  items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} and ${items[items.length - 1]}`;

export const accountDeletionStillBillingLine = (
  stillBilling: AccountDeletionStillBillingDto,
): string | null => {
  const billed = [
    ...(stillBilling.personalStorage ? ["your extra storage"] : []),
    ...(stillBilling.spaceNames.length > 0
      ? [`the paid seats in ${listOf(stillBilling.spaceNames.map((name) => `“${name}”`))}`]
      : []),
  ];
  if (billed.length === 0) {
    return null;
  }
  const subject = listOf(billed);
  return `Deleting your account doesn’t cancel billing. ${subject.charAt(0).toUpperCase()}${subject.slice(1)} ${
    billed.length === 1 && stillBilling.spaceNames.length === 0 ? "keeps" : "keep"
  } billing until you cancel ${billed.length === 1 && stillBilling.spaceNames.length === 0 ? "it" : "them"}. Manage billing first to cancel.`;
};

export const accountDeletionBillingCopy = {
  manage: "Manage billing",
  opened: "Billing opened in your browser. Cancel there, then come back to delete your account.",
  failed: "Billing didn’t open. Try again.",
} as const;

export const accountDeletionRefusalCopy = (response: DeleteAccountResponseDto): string => {
  if (response.status === "denied") {
    switch (response.denialReason) {
      case "vault-key-required":
        return `Confirm with ${devicePlatform.unlockMethodShort} or your recovery phrase to delete your account. Nothing was deleted.`;
      case "spaces-remain":
        return "Some Spaces still need you. They’re listed under Delete account. Nothing was deleted.";
      case "not-linked":
        return `${devicePlatform.ThisDevice} isn’t linked to an account, so there’s nothing on Facets’ servers to delete.`;
      case null:
        break;
    }
  }
  if (
    response.unavailableReason === "local-store-locked" ||
    response.unavailableReason === "local-store-not-open"
  ) {
    return "Unlock Facets to delete your account. Nothing was deleted.";
  }
  return "Facets couldn’t start deleting your account. Nothing was deleted.";
};

export const weekdayCopy: Record<AccountWeekdayDto, { label: string; short: string }> = {
  monday: { label: "Monday", short: "Mon" },
  tuesday: { label: "Tuesday", short: "Tue" },
  wednesday: { label: "Wednesday", short: "Wed" },
  thursday: { label: "Thursday", short: "Thu" },
  friday: { label: "Friday", short: "Fri" },
  saturday: { label: "Saturday", short: "Sat" },
  sunday: { label: "Sunday", short: "Sun" },
};

export const WEEKDAYS: readonly AccountWeekdayDto[] = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];

export const accountSettingsUnavailableCopy = (reason: string | null): string =>
  reason === "local-store-locked" || reason === "local-store-not-open"
    ? "Unlock Facets to see your settings."
    : "Your settings cannot be read right now.";
