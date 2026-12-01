import { formatDisplayDateTime } from "../../../../domains/date-time";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import type {
  DataBackupCloudStatusDto,
  DataBackupRestoreResponseDto,
} from "@facets/contracts";
import { dataBackupFailure, unreasonedFailure } from "../../../../platform/failures";
import { useFailureReport, type FailureFixActions } from "../../../../ui/error-slip";
import type { FacetsBackupAdapter } from "../../../../platform/backup";
import { BusyButton } from "../../../../ui/BusyButton";
import { accountQueryKeys } from "../../runtime/queryKeys";

interface DataBackupSettingsProps {
  adapter: FacetsBackupAdapter;
  cloudEnabled: boolean;
  onLinkAccount?: () => void;
}

export const DataBackupSettings = ({
  adapter,
  cloudEnabled,
  onLinkAccount,
}: DataBackupSettingsProps) => {
  const report = useFailureReport();
  const backupActionsRef = useRef<{
    createCloudBackup: () => Promise<void>;
    saveLocalBackup: () => Promise<void>;
    restoreLocalBackup: () => Promise<void>;
    restoreCloudBackup: (generation: number) => Promise<void>;
    onLinkAccount: (() => void) | undefined;
  } | null>(null);
  const accountFixes: FailureFixActions = onLinkAccount ? {
    "link-account": { label: "Link account", run: () => backupActionsRef.current?.onLinkAccount?.() },
    "verify-email": { label: "Verify email", run: () => backupActionsRef.current?.onLinkAccount?.() },
  } : {};
  const statusId = useId();
  const stored = useQuery({
    queryKey: accountQueryKeys.backup,
    queryFn: () => adapter.queryCloudStatus(),
    enabled: cloudEnabled,
  });
  const status = !cloudEnabled ? null : stored.isError ? unavailableStatus() : stored.data ?? null;
  const loading = cloudEnabled && stored.isPending;
  const [pending, setPending] = useState<
    "cloud" | "local" | "restore-cloud" | "restore-local" | null
  >(null);
  const [message, setMessage] = useState("");
  const [armedCloudRestore, setArmedCloudRestore] = useState<
    { backupGeneration: number; artifactCreatedAtUnixMs: number | null } | null
  >(null);
  const restoreTriggerRef = useRef<HTMLButtonElement>(null);
  const confirmRestoreRef = useRef<HTMLButtonElement>(null);
  const returnRestoreFocusRef = useRef(false);

  useEffect(() => {
    if (armedCloudRestore !== null) {
      returnRestoreFocusRef.current = true;
      confirmRestoreRef.current?.focus();
    } else if (pending === null && returnRestoreFocusRef.current) {
      returnRestoreFocusRef.current = false;
      restoreTriggerRef.current?.focus();
    }
  }, [armedCloudRestore, pending]);

  const createCloudBackup = async () => {
    if (pending || !cloudEnabled) {
      return;
    }
    setPending("cloud");
    setMessage("Creating and uploading an encrypted backup.");
    try {
      const result = await adapter.createCloud();
      if (result.status === "completed" && result.backup) {
        setMessage("Backup complete.");
      } else {
        setMessage(report(
          result.unavailableReason ? dataBackupFailure(result.unavailableReason) : unreasonedFailure("Couldn't complete the backup. Try again."),
          { ...accountFixes, retry: { label: "Try again", run: () => { void backupActionsRef.current?.createCloudBackup(); } } },
        ) ?? "");
      }
    } catch {
      setMessage(report(unreasonedFailure("Couldn't complete the backup. Try again."),
        { ...accountFixes, retry: { label: "Try again", run: () => { void backupActionsRef.current?.createCloudBackup(); } } }) ?? "");
    } finally {
      setPending(null);
    }
  };

  const saveLocalBackup = async () => {
    if (pending) {
      return;
    }
    setPending("local");
    setMessage("Choose where to save the encrypted backup, then enter your 12 recovery words.");
    try {
      const result = await adapter.saveToNativeFile();
      if (result.status === "written") {
        setMessage("Encrypted backup saved.");
      } else if (result.status === "cancelled") {
        setMessage("");
      } else {
        setMessage(report(
          result.unavailableReason ? dataBackupFailure(result.unavailableReason) : unreasonedFailure("Couldn't save the backup. Try again."),
          { ...accountFixes, retry: { label: "Try again", run: () => { void backupActionsRef.current?.saveLocalBackup(); } } },
        ) ?? "");
      }
    } catch {
      setMessage(report(unreasonedFailure("Couldn't save the backup. Try again."),
        { ...accountFixes, retry: { label: "Try again", run: () => { void backupActionsRef.current?.saveLocalBackup(); } } }) ?? "");
    } finally {
      setPending(null);
    }
  };

  const restoreLocalBackup = async () => {
    if (pending) {
      return;
    }
    setPending("restore-local");
    setMessage("Choose an encrypted Facets backup, then enter your 12 recovery words.");
    try {
      const result = await adapter.restoreFromNativeFile();
      if (result.status === "restored") {
        setMessage(
          `Restored ${result.restoredSpaceCount ?? 0} solo Spaces into fresh Spaces.`,
        );
      } else if (result.status === "cancelled") {
        setMessage("");
      } else {
        setMessage(report(
          result.unavailableReason ? dataBackupFailure(result.unavailableReason) : unreasonedFailure("Couldn't restore the backup. Try again."),
          { ...accountFixes, retry: { label: "Try again", run: () => { void backupActionsRef.current?.restoreLocalBackup(); } } },
        ) ?? "");
      }
    } catch {
      setMessage(report(unreasonedFailure("Couldn't restore the backup. Try again."),
        { ...accountFixes, retry: { label: "Try again", run: () => { void backupActionsRef.current?.restoreLocalBackup(); } } }) ?? "");
    } finally {
      setPending(null);
    }
  };

  const armCloudRestore = () => {
    if (
      pending
      || !cloudEnabled
      || status?.state !== "current"
      || status.backupGeneration === null
    ) {
      return;
    }
    setArmedCloudRestore({
      backupGeneration: status.backupGeneration,
      artifactCreatedAtUnixMs: status.artifactCreatedAtUnixMs,
    });
    setMessage("");
  };

  const restoreCloudBackup = async (confirmedBackupGeneration: number) => {
    if (pending || !cloudEnabled) {
      return;
    }
    setArmedCloudRestore(null);
    setPending("restore-cloud");
    setMessage("Downloading and verifying the backup you confirmed.");
    try {
      const result = await adapter.restoreFromCloud(confirmedBackupGeneration);
      if (result.status === "restored") {
        setMessage(restoredCloudMessage(result));
      } else {
        setMessage(report(
          result.unavailableReason ? dataBackupFailure(result.unavailableReason) : unreasonedFailure("Couldn't restore the backup. Try again."),
          { ...accountFixes, retry: { label: "Try again", run: () => { void backupActionsRef.current?.restoreCloudBackup(confirmedBackupGeneration); } } },
        ) ?? "");
      }
    } catch {
      setMessage(report(unreasonedFailure("Couldn't restore the backup. Try again."),
        { ...accountFixes, retry: { label: "Try again", run: () => { void backupActionsRef.current?.restoreCloudBackup(confirmedBackupGeneration); } } }) ?? "");
    } finally {
      setPending(null);
    }
  };

  useLayoutEffect(() => {
    backupActionsRef.current = {
      createCloudBackup,
      saveLocalBackup,
      restoreLocalBackup,
      restoreCloudBackup,
      onLinkAccount,
    };
  });

  return (
    <section
      className="grid gap-sm border-t border-border-muted pt-sm"
      aria-labelledby="data-backup-settings-heading"
      aria-busy={loading || pending !== null}
    >
      <div className="grid gap-2xs">
        <h3 id="data-backup-settings-heading" className="m-0 text-title-sm">
          Backup
        </h3>
        <p className="m-0 text-label-sm text-text-secondary">
          {statusCopy(status, cloudEnabled, loading)}
        </p>
      </div>

      {status?.checkedAtUnixMs ? (
        <dl className="grid gap-2xs text-label-sm">
          {status.state === "current" ? (
            <>
              <BackupFact
                label="Last backed up"
                value={formatBackupTimestamp(status.lastBackedUpAtUnixMs)}
              />
              <BackupFact
                label="Backup date"
                value={formatBackupTimestamp(status.artifactCreatedAtUnixMs)}
              />
              <BackupFact
                label="Backup generation"
                value={formatBackupGeneration(status.backupGeneration)}
              />
              <BackupFact
                label="Encrypted size"
                value={formatBackupSize(status.artifactSizeBytes)}
              />
            </>
          ) : null}
          <BackupFact label="Checked" value={formatBackupTimestamp(status.checkedAtUnixMs)} />
        </dl>
      ) : null}

      <div className="flex flex-wrap gap-xs">
        <BusyButton
          type="button"
          className="button-secondary"
          disabled={!cloudEnabled}
          busy={pending !== null}
          aria-describedby={statusId}
          onClick={() => void createCloudBackup()}
        >
          {pending === "cloud" ? "Backing up…" : "Back up now"}
        </BusyButton>
        <BusyButton
          type="button"
          className="button-secondary"
          busy={pending !== null}
          aria-describedby={statusId}
          onClick={() => void saveLocalBackup()}
        >
          {pending === "local" ? "Saving…" : "Save encrypted copy…"}
        </BusyButton>
        <BusyButton
          type="button"
          className="button-secondary"
          busy={pending !== null}
          aria-describedby={statusId}
          onClick={() => void restoreLocalBackup()}
        >
          {pending === "restore-local" ? "Restoring…" : "Restore encrypted copy…"}
        </BusyButton>
        <BusyButton
          type="button"
          className="button-secondary"
          disabled={
            !cloudEnabled
            || status?.state !== "current"
            || armedCloudRestore !== null
          }
          busy={pending !== null}
          aria-describedby={statusId}
          ref={restoreTriggerRef}
          onClick={armCloudRestore}
        >
          {pending === "restore-cloud" ? "Restoring…" : "Restore cloud backup…"}
        </BusyButton>
      </div>

      {armedCloudRestore ? (
        <div className="grid gap-2xs" role="group" aria-label="Confirm cloud restore">
          <p className="m-0 text-label-sm">
            {`Restore backup ${formatBackupGeneration(armedCloudRestore.backupGeneration)} from ${
              formatBackupTimestamp(armedCloudRestore.artifactCreatedAtUnixMs)
            }? Existing Spaces are not deleted.`}
          </p>
          <div className="flex flex-wrap gap-xs">
            <button
              type="button"
              className="button-secondary"
              ref={confirmRestoreRef}
              onClick={() => void restoreCloudBackup(armedCloudRestore.backupGeneration)}
            >
              Restore this backup
            </button>
            <button
              type="button"
              className="button-secondary"
              onClick={() => setArmedCloudRestore(null)}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : null}

      <p className="m-0 text-label-sm text-text-secondary">
        Local copies require your 12 recovery words to save or restore. Restoring creates fresh solo
        Spaces, Projects, and documents without deleting existing Spaces.
      </p>

      <details className="text-label-sm">
        <summary>What this backup includes</summary>
        <div className="grid gap-xs pt-xs">
          <CategoryList
            label="Included"
            values={[
              "Solo Spaces and Projects",
              "Documents and operational data",
              "File contents",
            ]}
          />
          <CategoryList
            label="Not included"
            values={[
              "Shared Spaces",
              "Device credentials and Space membership authority",
              "Replaceable local caches",
            ]}
          />
        </div>
      </details>

      <p
        id={statusId}
        className={`m-0 text-label-sm text-text-secondary ${message ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >
        {message}
      </p>
    </section>
  );
};

const BackupFact = ({ label, value }: { label: string; value: string }) => (
  <div className="cluster justify-between gap-sm">
    <dt className="text-text-secondary">{label}</dt>
    <dd className="m-0 text-right">{value}</dd>
  </div>
);

const CategoryList = ({ label, values }: { label: string; values: string[] }) => (
  <div>
    <strong>{label}</strong>
    <ul className="m-0 pl-md">
      {values.map((value) => <li key={value}>{value}</li>)}
    </ul>
  </div>
);

const statusCopy = (
  status: DataBackupCloudStatusDto | null,
  cloudEnabled: boolean,
  loading: boolean,
): string => {
  if (!cloudEnabled) {
    return "Turn on sync to save an encrypted backup to the cloud.";
  }
  if (loading) {
    return "Checking your last completed backup.";
  }
  if (status?.state === "not-checked-yet") {
    return "Facets checks for backups once it reaches the internet.";
  }
  if (!status || status.state === "never-backed-up") {
    return "No completed cloud backup yet.";
  }
  if (status.state === "unavailable") {
    return "Backup details aren't available right now.";
  }
  return `Last backed up on ${formatBackupTimestamp(status.lastBackedUpAtUnixMs)}.`;
};

const formatBackupTimestamp = (unixMs: number | null): string => {
  if (unixMs === null || unixMs <= 0) {
    return "Unavailable";
  }
  return formatDisplayDateTime(new Date(unixMs), {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "numeric",
    minute: "2-digit",
    second: "2-digit",
  });
};

const formatBackupGeneration = (generation: number | null): string => {
  if (generation === null || generation <= 0) {
    return "Unavailable";
  }
  return `#${generation}`;
};

const restoredCloudMessage = (result: DataBackupRestoreResponseDto): string => {
  const restored = `Restored ${result.restoredSpaceCount ?? 0} solo Spaces into fresh Spaces from backup ${
    formatBackupGeneration(result.restoredBackupGeneration)
  }.`;
  if (result.refusedBackupGenerations.length === 0) {
    return restored;
  }
  const refused = result.refusedBackupGenerations
    .map((entry) => formatBackupGeneration(entry.backupGeneration))
    .join(", ");
  return `${restored} Newer backups couldn't be read and were skipped: ${refused}.`;
};

const formatBackupSize = (bytes: number | null): string => {
  if (bytes === null || bytes <= 0) {
    return "Unavailable";
  }
  return new Intl.NumberFormat(undefined, {
    style: "unit",
    unit: bytes >= 1024 * 1024 ? "megabyte" : "kilobyte",
    unitDisplay: "short",
    maximumFractionDigits: 1,
  }).format(bytes / (bytes >= 1024 * 1024 ? 1024 * 1024 : 1024));
};

const unavailableStatus = (): DataBackupCloudStatusDto => ({
  state: "unavailable",
  backupGeneration: null,
  artifactSizeBytes: null,
  artifactCreatedAtUnixMs: null,
  lastBackedUpAtUnixMs: null,
  checkedAtUnixMs: null,
  unavailableStage: "status-query",
  unavailableReason: null,
});
