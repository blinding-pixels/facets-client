import { useId, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import type {
  AccountDeviceDto,
  AccountDeviceMutationResultDto,
  AccountDeviceRefusalDto,
} from "@facets/contracts";
import type { FacetsAccountAdapter } from "../../../../platform/account";
import { BusyButton } from "../../../../ui/BusyButton";
import { accountQueryKeys } from "../../runtime/queryKeys";

interface AccountDevicesSectionProps {
  accountAdapter: FacetsAccountAdapter;
}

const refusalText: Record<AccountDeviceRefusalDto, string> = {
  "device-limit-reached": "You use Facets on five devices. Remove one to add another.",
  "code-invalid": "That code isn't a Facets link code. Start again for a new code.",
  "code-expired": "The code expired before your new device used it. Start again for a new code.",
  "code-used": "That code was already used. Start again for a new code.",
  cancelled: "Adding a device was cancelled. Nothing changed.",
  "other-account": "That device is signed in to a different Facets account.",
  "message-refused": "The new device's answer couldn't be read. Start again for a new code.",
  locked: "Unlock Facets first, then try again.",
  "connection-required": "Adding or removing a device needs the internet. Try again when you're online.",
  "not-one-of-your-devices": "That device isn't on your account any more.",
  "this-device": "To stop using Facets on this device, remove it from another of your devices.",
  "removal-pending":
    "The device is being removed. It finishes on its own when Facets reaches the internet.",
  unavailable: "That didn't finish. Try again.",
};

const deviceLabels = (devices: AccountDeviceDto[]) => {
  const nameOf = (device: AccountDeviceDto) => device.name || "Unnamed device";
  const stable = [...devices].sort((left, right) => left.deviceId.localeCompare(right.deviceId));
  return new Map(
    devices.map((device) => {
      const name = nameOf(device);
      const same = stable.filter((other) => nameOf(other) === name);
      const position = same.findIndex((other) => other.deviceId === device.deviceId) + 1;
      return [device.deviceId, same.length > 1 ? `${name} (${position})` : name];
    }),
  );
};

const FREE_DEVICES = 1;

export const AccountDevicesSection = ({ accountAdapter }: AccountDevicesSectionProps) => {
  const headingId = useId();
  const [busy, setBusy] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const listed = useQuery({
    queryKey: accountQueryKeys.devices,
    queryFn: () => accountAdapter.queryDevices(),
  });
  const devices = listed.data?.available ? listed.data.devices : null;
  const devicesAllowed = listed.data?.available ? listed.data.devicesAllowed : 0;
  const overDeviceLimit = listed.data?.available === true && listed.data.overDeviceLimit;
  const run = async (
    key: string,
    action: () => Promise<AccountDeviceMutationResultDto>,
    done: string,
  ) => {
    setBusy(key);
    setMessage(null);
    try {
      const result = await action();
      setMessage(
        result.status === "applied" ? done : refusalText[result.refusal ?? "unavailable"],
      );
    } finally {
      setBusy(null);
    }
  };

  const addDevice = () =>
    run(
      "add",
      () => accountAdapter.addDevice(),
      "Your new device has what it needs and is finishing setup. It shows here when it's ready, and your Spaces arrive on it by themselves.",
    );

  const removeDevice = async (device: AccountDeviceDto) => {
    await run(
      device.deviceId,
      () => accountAdapter.removeDevice({ deviceId: device.deviceId }),
      `${deviceLabel(device)} was removed from your account.`,
    );
    setConfirming(null);
  };

  if (devices === null) {
    return listed.data ? (
      <section className="grid gap-xs" aria-labelledby={headingId}>
        <h3
          id={headingId}
          className="m-0 text-label-sm font-bold uppercase tracking-wide text-text-secondary"
        >
          Devices
        </h3>
        <p className="m-0 text-label-sm text-text-secondary">
          Your devices can't be shown on this device right now.
        </p>
      </section>
    ) : null;
  }

  const labels = deviceLabels(devices);
  const deviceLabel = (device: AccountDeviceDto) => labels.get(device.deviceId) ?? device.name;
  const atLimit = devicesAllowed > 0 && devices.length >= devicesAllowed;
  const canUnlock = (atLimit || overDeviceLimit) && devicesAllowed === FREE_DEVICES;
  const unlockDevices = async () => {
    setBusy("unlock");
    setMessage(null);
    try {
      const opened = await accountAdapter.openBilling({ page: "device-linking" });
      setMessage(
        opened.status === "opened"
          ? "Finish the purchase in your browser. Come back here and add your device once it's done."
          : refusalText.unavailable,
      );
    } finally {
      setBusy(null);
    }
  };

  return (
    <section className="grid gap-xs" aria-labelledby={headingId}>
      <h3
        id={headingId}
        className="m-0 text-label-sm font-bold uppercase tracking-wide text-text-secondary"
      >
        Devices
      </h3>
      {devices.length <= 1 ? (
        <p className="m-0 text-label-sm text-text-secondary">
          Add another device to use your account there too.
        </p>
      ) : null}
      <ul className="m-0 grid list-none gap-2xs p-0">
        {devices.map((device) => (
          <li
            key={device.deviceId}
            className="flex items-center justify-between gap-xs text-label-sm"
          >
            <span className="grid gap-3xs">
              <span>
                {deviceLabel(device)}
                {device.thisDevice ? (
                  <span className="text-text-secondary"> (this device)</span>
                ) : null}
              </span>
              {device.handingOver && !device.thisDevice ? (
                <span className="text-text-secondary">
                  Hasn&apos;t finished handing over. It may have edits it never sent. Open
                  Facets on it while it&apos;s connected to the internet and it finishes by
                  itself.
                </span>
              ) : null}
            </span>
            {!device.thisDevice && confirming === device.deviceId ? (
              <span className="flex flex-wrap items-center gap-2xs">
                <span className="text-text-secondary">
                  {device.handingOver
                    ? `Finish without ${deviceLabel(device)}? Anything it hasn't sent will be lost.`
                    : `Remove ${deviceLabel(device)}? It is signed out and loses your Spaces.`}
                </span>
                <BusyButton
                  type="button"
                  busy={busy === device.deviceId}
                  disabled={busy !== null}
                  className="rounded-control border border-border-muted px-xs py-2xs text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
                  onClick={() => void removeDevice(device)}
                >
                  {busy === device.deviceId ? "Removing…" : "Remove"}
                </BusyButton>
                <button
                  type="button"
                  disabled={busy !== null}
                  className="rounded-control border border-border-muted px-xs py-2xs text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
                  onClick={() => setConfirming(null)}
                >
                  Keep it
                </button>
              </span>
            ) : null}
            {!device.thisDevice && confirming !== device.deviceId ? (
              <button
                type="button"
                disabled={busy !== null}
                className="rounded-control border border-border-muted px-xs py-2xs text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
                aria-label={
                  device.handingOver
                    ? `Finish without ${deviceLabel(device)}`
                    : `Remove ${deviceLabel(device)}`
                }
                onClick={() => setConfirming(device.deviceId)}
              >
                {device.handingOver ? "Finish without it" : "Remove"}
              </button>
            ) : null}
          </li>
        ))}
      </ul>
      {overDeviceLimit ? (
        <p className="m-0 text-label-sm font-bold text-text" role="alert">
          You're over your device limit. Remove a device, or buy device linking again. Sync is paused until then, and your changes wait on this device.
        </p>
      ) : null}
      {canUnlock ? (
        <div className="grid gap-2xs">
          <p className="m-0 text-label-sm text-text-secondary">
            Facets is free on one device. Device linking is a one-time $4.99 and lets you use up to five.
          </p>
          <BusyButton
            type="button"
            busy={busy === "unlock"}
            disabled={busy !== null}
            className="w-fit rounded-control border border-border-muted px-xs py-2xs text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
            onClick={() => void unlockDevices()}
          >
            Unlock more devices
          </BusyButton>
        </div>
      ) : atLimit ? (
        <p className="m-0 text-label-sm text-text-secondary">
          {refusalText["device-limit-reached"]}
        </p>
      ) : (
        <BusyButton
          type="button"
          busy={busy === "add"}
          disabled={busy !== null}
          className="w-fit rounded-control border border-border-muted px-xs py-2xs text-label-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-focus-ring"
          onClick={() => void addDevice()}
        >
          {busy === "add" ? "Waiting for your new device…" : "Add a device"}
        </BusyButton>
      )}
      <p
        className={`m-0 text-label-sm text-text-secondary ${message ? "" : "sr-only"}`}
        role="status"
        aria-live="polite"
      >
        {message ?? ""}
      </p>
    </section>
  );
};
