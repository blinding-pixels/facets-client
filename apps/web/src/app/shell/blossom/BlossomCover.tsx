import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { blossomDesign as d, blossomFrame } from "./blossomFrame";

export type BlossomTarget = "closed" | "open" | null;

const BlossomReport = createContext<{ target: (target: BlossomTarget) => void; ready: (ready: boolean) => void }>({
  target: () => undefined,
  ready: () => undefined,
});

export const BlossomStage = ({ target }: { target: BlossomTarget }) => {
  const report = useContext(BlossomReport);
  useEffect(() => report.target(target), [report, target]);
  return null;
};

export const useBlossomReady = (ready: boolean) => {
  const report = useContext(BlossomReport);
  useEffect(() => {
    report.ready(ready);
    return () => report.ready(false);
  }, [report, ready]);
};

export const BlossomLayer = ({ children }: { children: ReactNode }) => {
  const [target, setTarget] = useState<BlossomTarget>(null);
  const [ready, setReady] = useState(false);
  const [report] = useState(() => ({ target: setTarget, ready: setReady }));
  const [words, setWords] = useState("");
  const wasLocked = useRef(false);
  useEffect(() => {
    if (target === null) setWords("");
    if (target === "closed" && !wasLocked.current) setWords("Facets is locked.");
    if (target === "open" && ready && wasLocked.current) setWords("Facets is open.");
    wasLocked.current = target === "closed" || (target === "open" && !ready && wasLocked.current);
  }, [target, ready]);
  return (
    <BlossomReport.Provider value={report}>
      {children}
      <BlossomCover target={target} ready={ready} />
      <p className="sr-only" role="status">{words}</p>
    </BlossomReport.Provider>
  );
};

const FACE = { paper: "fill-bg stroke-bg", ruby: "fill-primary-container stroke-primary-container" };

const useWindowSize = () => {
  const [size, setSize] = useState(() => [window.innerWidth, window.innerHeight] as const);
  useEffect(() => {
    const resize = () => setSize([window.innerWidth, window.innerHeight]);
    window.addEventListener("resize", resize);
    return () => window.removeEventListener("resize", resize);
  }, []);
  return size;
};

const BlossomCover = ({ target, ready }: { target: BlossomTarget; ready: boolean }) => {
  const [t, setT] = useState(target === "closed" ? 0 : 1);
  const [reduced, setReduced] = useState(false);
  const [stillOpening, setStillOpening] = useState(false);
  const progress = useRef(t);
  const last = useRef(target);
  const [width, height] = useWindowSize();

  useEffect(() => {
    const previous = last.current;
    last.current = target;
    setStillOpening(false);
    if (target === null || previous === null) {
      progress.current = target === "closed" ? 0 : 1;
      setT(progress.current);
      return;
    }
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;
    const ms = reduce ? d.crossfadeMs : d.openMs;
    const waiting = target === "open" && !ready && progress.current < 1;
    const goal = target === "closed" ? 0 : !waiting ? 1 : reduce ? 0 : d.paperAt;
    setReduced(reduce);
    if (progress.current === goal && !waiting) return;
    let frame = 0;
    let before = performance.now();
    let waited = 0;
    const step = (now: number) => {
      const from = progress.current;
      const elapsed = now - before;
      before = now;
      waited += elapsed;
      const to = from < goal ? Math.min(goal, from + elapsed / ms) : Math.max(goal, from - elapsed / ms);
      progress.current = to;
      setT(to);
      if (waiting && waited >= ms) setStillOpening(true);
      if (to !== goal || (waiting && waited < ms)) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [target, ready]);

  if (target === null || t === 1) {
    return null;
  }
  const scene = blossomFrame(reduced ? 0 : t, width, height);
  return (
    <div data-blossom={target} className="pointer-events-none fixed inset-0 z-[45]">
      <svg aria-hidden="true" className="block size-full" viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none"
        opacity={reduced ? 1 - t : 1}>
        <defs>
          {scene.polygons.map(({ hinge }, index) => hinge ? (
            <linearGradient key={index} id={`blossom-hinge-${index}`} gradientUnits="userSpaceOnUse"
              x1={hinge.from[0]} y1={hinge.from[1]} x2={hinge.to[0]} y2={hinge.to[1]}>
              <stop offset="0" stopColor="black" stopOpacity={hinge.amount} />
              <stop offset="1" stopColor="white" stopOpacity={hinge.amount * 0.25} />
            </linearGradient>
          ) : null)}
        </defs>
        <rect width="100%" height="100%" className="fill-surface-highest" opacity={scene.groundAlpha} />
        <g opacity={scene.alpha} strokeLinejoin="round">
          {scene.polygons.map(({ face, tone, points, hinge }, index) => [
            <polygon key={`${index}-face`} points={points} className={FACE[face]} strokeWidth={0.8} />,
            <polygon key={`${index}-tone`} points={points} fill={tone.toward} fillOpacity={tone.amount} />,
            hinge && hinge.amount > 0.004
              ? <polygon key={`${index}-hinge`} points={points} fill={`url(#blossom-hinge-${index})`} />
              : null,
          ])}
          <polyline points={scene.crease.points} fill="none" className="stroke-text" strokeOpacity={0.16 * scene.crease.alpha} />
          <polyline points={scene.crease.points} fill="none" stroke="white" strokeOpacity={0.6 * scene.crease.alpha} transform="translate(0 1)" />
        </g>
      </svg>
      {stillOpening && target === "open" && !ready ? (
        <p role="status" className="absolute inset-x-0 top-1/2 m-0 text-center text-text-secondary">Still opening…</p>
      ) : null}
    </div>
  );
};
