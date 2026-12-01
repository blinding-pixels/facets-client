import { useEffect, useRef, useState } from "react";
import { useRuntimeStatus } from "../providers/RuntimeStatusProvider";
import { hasUnsentWork } from "../../platform/runtime";

export const SyncActivityAnnouncer = () => {
  const { runtimeStatus } = useRuntimeStatus();
  const unsentWork =
    runtimeStatus?.localStore.state === "open" ? hasUnsentWork(runtimeStatus.sync.unsentWork) : null;
  const announcedUnsentWork = useRef(false);
  const [announcement, setAnnouncement] = useState("");

  useEffect(() => {
    if (unsentWork === null) {
      announcedUnsentWork.current = false;
      return;
    }
    if (unsentWork === announcedUnsentWork.current) {
      return;
    }
    announcedUnsentWork.current = unsentWork;
    setAnnouncement(unsentWork ? "Syncing" : "All changes sent");
  }, [unsentWork]);

  return (
    <p role="status" aria-label="Sync activity" aria-live="polite" aria-atomic="true" className="sr-only">
      {announcement}
    </p>
  );
};
