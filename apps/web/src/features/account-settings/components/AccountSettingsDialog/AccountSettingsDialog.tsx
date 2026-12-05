import { useId, useRef, useState } from "react";
import type {
  AccountSettingDto,
  AccountSettingKeyDto,
  AccountSettingsDto,
  AccountSettingsSectionDto,
  SetAccountSettingResponseDto,
} from "@facets/contracts";
import { accountSettingFailure } from "../../../../platform/failures";
import { LegalLink } from "../../../../ui/LegalLink";
import { ModalDialog } from "../../../../ui/ModalDialog";
import { useFailureReport } from "../../../../ui/error-slip";
import {
  accountSettingCopy,
  accountSettingsSectionCopy,
  accountSettingsUnavailableCopy,
} from "../../runtime/accountSettingsCopy";
import {
  useAccountSettings,
  useSetAccountSetting,
  type AccountSettingChange,
} from "../../runtime/useAccountSettings";
import { AccountSettingControl } from "../AccountSettingControl";
import type { AccountDeletionSpaceActions } from "../AccountDeletionControl";

interface AccountSettingsDialogProps {
  onClose: () => void;
  spaceActions: AccountDeletionSpaceActions;
}

export const AccountSettingsDialog = ({ onClose, spaceActions }: AccountSettingsDialogProps) => {
  const headingId = useId();
  const descriptionId = useId();
  const doneButtonRef = useRef<HTMLButtonElement | null>(null);
  const { data: snapshot } = useAccountSettings();

  return (
    <ModalDialog
      labelledBy={headingId}
      describedBy={descriptionId}
      initialFocusRef={doneButtonRef}
      onDismiss={onClose}
      size="wide"
      placement="top"
    >
      <header className="flex items-start justify-between gap-md">
        <div className="grid gap-2xs">
          <h2 id={headingId} className="m-0 font-serif text-heading-2 tracking-heading">
            Settings
          </h2>
          <p id={descriptionId} className="m-0 text-body-sm text-text-secondary">
            These settings belong to your account and travel with it.
          </p>
        </div>
        <button ref={doneButtonRef} type="button" className="button-primary" onClick={onClose}>
          Done
        </button>
      </header>
      {snapshot === undefined ? null : snapshot.status === "available" ? (
        <AccountSettingsSections snapshot={snapshot} spaceActions={spaceActions} />
      ) : (
        <p className="m-0 text-body-sm text-text" role="alert">
          {accountSettingsUnavailableCopy(snapshot.unavailableReason)}
        </p>
      )}
      <nav
        aria-label="Legal policies"
        className="flex flex-wrap gap-md border-t border-border-muted pt-sm text-label-sm text-text-secondary"
      >
        <LegalLink page="privacy">Privacy Policy</LegalLink>
        <LegalLink page="terms">Terms of Service</LegalLink>
        <LegalLink page="refunds">Refund Policy</LegalLink>
      </nav>
    </ModalDialog>
  );
};

const SECTION_ORDER: readonly AccountSettingsSectionDto[] = [
  "date-and-time",
  "reminders-and-events",
  "times-of-day",
  "meal-times",
  "holidays",
  "sounds",
  "account",
];

const AccountSettingsSections = ({
  snapshot,
  spaceActions,
}: {
  snapshot: AccountSettingsDto;
  spaceActions: AccountDeletionSpaceActions;
}) => {
  const mutation = useSetAccountSetting();
  const report = useFailureReport();
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [failure, setFailure] = useState<{ setting: AccountSettingKeyDto; attempt: number } | null>(null);
  const [announcement, setAnnouncement] = useState("");
  const [pending, setPending] = useState<{ change: AccountSettingChange; over: AccountSettingsDto } | null>(null);
  const shown = pending?.over === snapshot ? pending.change : null;

  const change = (next: AccountSettingChange) => {
    setPending({ change: next, over: snapshot });
    setFailure(null);
    setStatusMessage(null);
    const failed = (response?: SetAccountSettingResponseDto) => {
      setPending(null);
      setFailure((current) => ({ setting: next.setting, attempt: (current?.attempt ?? 0) + 1 }));
      setStatusMessage(report(accountSettingFailure(response)));
    };
    mutation.mutate(next, {
      onSuccess: (response) => {
        if (response.status !== "applied" && response.status !== "replayed") {
          failed(response);
          return;
        }
        setAnnouncement(
          next.value === null
            ? `${accountSettingCopy[next.setting].label} is back to its default.`
            : `${accountSettingCopy[next.setting].label} saved.`
        );
      },
      onError: () => failed(),
    });
  };

  const pendingValue = (setting: AccountSettingDto): AccountSettingDto =>
    shown?.setting === setting.setting
      ? { ...setting, value: shown.value ?? setting.defaultValue, isDefault: shown.value === null }
      : setting;

  return (
    <div className="grid max-h-[calc(100vh-var(--space-2xl)-var(--space-2xl)-var(--space-xl))] gap-lg overflow-y-auto pr-2xs">
      {statusMessage ? <p className="m-0 text-body-sm text-text-secondary" role="status">{statusMessage}</p> : null}
      {SECTION_ORDER.map((section) => {
        const settings = snapshot.settings.filter((setting) => setting.section === section);
        if (settings.length === 0) {
          return null;
        }
        const sectionHeadingId = `account-settings-section-${section}`;
        return (
          <section key={section} className="grid gap-xs" aria-labelledby={sectionHeadingId}>
            <div className="grid gap-3xs px-2xs">
              <h3 id={sectionHeadingId} className="m-0 text-title-sm text-text">
                {accountSettingsSectionCopy[section].label}
              </h3>
              <p className="m-0 text-label-sm text-text-secondary">
                {accountSettingsSectionCopy[section].description}
              </p>
            </div>
            <ul className="m-0 grid list-none rounded-panel border border-border-muted bg-surface-low p-0">
              {settings.map((setting) => (
                <AccountSettingRow
                  key={setting.setting}
                  setting={pendingValue(setting)}
                  snapshot={snapshot}
                  failedAttempt={failure?.setting === setting.setting ? failure.attempt : null}
                  onChange={change}
                  spaceActions={spaceActions}
                />
              ))}
            </ul>
          </section>
        );
      })}
      <p className="sr-only" role="status" aria-live="polite" aria-atomic="true">
        {announcement}
      </p>
    </div>
  );
};

const isSingleField = (kind: AccountSettingDto["value"]["kind"]): boolean =>
  kind !== "clock" && kind !== "weekdays" && kind !== "accountDeletion";

interface AccountSettingRowProps {
  setting: AccountSettingDto;
  snapshot: AccountSettingsDto;
  failedAttempt: number | null;
  onChange: (change: AccountSettingChange) => void;
  spaceActions: AccountDeletionSpaceActions;
}

const AccountSettingRow = ({
  setting,
  snapshot,
  failedAttempt,
  onChange,
  spaceActions,
}: AccountSettingRowProps) => {
  const labelId = useId();
  const controlId = useId();
  const descriptionId = useId();
  const copy = accountSettingCopy[setting.setting];
  const LabelElement = isSingleField(setting.value.kind) ? "label" : "span";
  const stacked = setting.value.kind === "accountDeletion";

  return (
    <li
      className={`grid gap-xs border-t border-border-muted px-sm py-sm first:border-t-0 ${
        stacked ? "" : "sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center"
      }`}
    >
      <div className="grid gap-3xs">
        <LabelElement
          id={labelId}
          htmlFor={LabelElement === "label" ? controlId : undefined}
          className="text-body-sm font-semibold text-text"
        >
          {copy.label}
        </LabelElement>
        {copy.description ? (
          <span id={descriptionId} className="text-label-sm text-text-secondary">
            {copy.description}
          </span>
        ) : null}
      </div>
      <div
        className={`flex flex-wrap items-center justify-start gap-xs ${stacked ? "" : "sm:justify-end"}`}
      >
        <AccountSettingControl
          setting={setting}
          snapshot={snapshot}
          labelId={labelId}
          controlId={controlId}
          descriptionId={copy.description ? descriptionId : undefined}
          failedAttempt={failedAttempt}
          onChange={(value) => onChange({ setting: setting.setting, value })}
          spaceActions={spaceActions}
        />
        {setting.isDefault ? null : (
          <button
            type="button"
            className="ghost-button text-label-sm"
            aria-label={`Reset ${copy.label} to its default`}
            onClick={() => onChange({ setting: setting.setting, value: null })}
          >
            Reset
          </button>
        )}
      </div>
    </li>
  );
};
