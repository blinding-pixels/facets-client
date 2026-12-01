import { useEffect, useRef } from "react";
import { useLiveAnnouncer } from "../../ui/LiveAnnouncer";
import { useAppRuntime } from "./AppRuntimeProvider";

interface AnnouncedInstall {
  identity: string;
  name: string;
}

export const SpaceDocumentInstallAnnouncer = () => {
  const { announcePolite } = useLiveAnnouncer();
  const spaces = useAppRuntime().spacesSnapshot?.spaces ?? null;
  const announcedRef = useRef(new Map<string, AnnouncedInstall>());

  useEffect(() => {
    if (!spaces) {
      return;
    }
    const announced = announcedRef.current;
    const messages: string[] = [];
    const installing = new Set<string>();
    for (const space of spaces) {
      const install = space.lifecycleStatus.documentInstall;
      if (!install) {
        continue;
      }
      installing.add(space.spaceId);
      const identity = `${space.spaceId}:${install.admissionEpoch}`;
      if (announced.get(space.spaceId)?.identity !== identity) {
        announced.set(space.spaceId, { identity, name: space.name });
        messages.push(`Joining ${space.name}.`);
      }
    }
    for (const [spaceId, install] of [...announced]) {
      if (installing.has(spaceId)) {
        continue;
      }
      announced.delete(spaceId);
      if (spaces.some((space) => space.spaceId === spaceId)) {
        messages.push(`${install.name} is ready.`);
      }
    }
    if (messages.length > 0) {
      announcePolite(messages.join(" "));
    }
  }, [announcePolite, spaces]);
  return null;
};
