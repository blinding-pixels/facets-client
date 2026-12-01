import { useEffect, useState, useSyncExternalStore } from "react";

export type WallClockChangeInstants = (now: Date) => Iterable<number>;

const WALL_CLOCK_RECHECK_MS = 60_000;

const noChangeInstants: WallClockChangeInstants = () => [];

let recheckVersion = 0;
const recheckListeners = new Set<() => void>();

const subscribeRecheck = (listener: () => void): (() => void) => {
  recheckListeners.add(listener);
  return () => {
    recheckListeners.delete(listener);
  };
};

const currentRecheckVersion = (): number => recheckVersion;

export const requestWallClockRecheck = (): void => {
  recheckVersion += 1;
  for (const listener of recheckListeners) {
    listener();
  }
};

export const nextLocalMidnight = (now: Date): number =>
  new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1).getTime();

export const nextWallClockChangeAt = (now: Date, changeInstants: WallClockChangeInstants): number => {
  const nowMs = now.getTime();
  let next = nextLocalMidnight(now);
  for (const instant of changeInstants(now)) {
    if (Number.isFinite(instant) && instant > nowMs && instant < next) {
      next = instant;
    }
  }
  return next;
};

export const useWallClock = (changeInstants: WallClockChangeInstants = noChangeInstants): Date => {
  const version = useSyncExternalStore(subscribeRecheck, currentRecheckVersion, currentRecheckVersion);
  const [clock, setClock] = useState(() => ({ changeInstants, version, now: new Date() }));
  const current =
    clock.changeInstants === changeInstants && clock.version === version
      ? clock
      : { changeInstants, version, now: new Date() };
  if (current !== clock) {
    setClock(current);
  }

  useEffect(() => {
    const changeAt = nextWallClockChangeAt(current.now, current.changeInstants);
    let timer: number | undefined;
    const arm = () => {
      const wait = changeAt - Date.now();
      if (wait < 0) {
        setClock({ changeInstants: current.changeInstants, version: current.version, now: new Date() });
        return;
      }
      timer = window.setTimeout(arm, Math.min(wait + 1, WALL_CLOCK_RECHECK_MS));
    };
    arm();
    return () => window.clearTimeout(timer);
  }, [current]);

  return current.now;
};
