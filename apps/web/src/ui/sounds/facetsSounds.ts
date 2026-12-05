import { renderSound, soundSampleRate, type SoundName } from "./soundVoice";

const names: SoundName[] = ["unlock", "lock", "notification", "done", "error"];
const cache = new Map<SoundName, AudioBuffer>();
let context: AudioContext | null = null;
let playing: AudioBufferSourceNode | null = null;
let idle = 0;
let on: boolean | null = null;
let unlockWaiting = false;

const start = (name: SoundName) => {
  const buffer = cache.get(name);
  if (!buffer) return;
  context ??= new AudioContext();
  void context.resume();
  playing?.stop();
  playing = context.createBufferSource();
  playing.buffer = buffer;
  playing.connect(context.destination);
  playing.start();
  window.clearTimeout(idle);
  idle = window.setTimeout(() => void context?.suspend(), 30_000);
};

export const facetsSounds = {
  prepare(cornersMs: readonly number[]) {
    if (typeof AudioBuffer === "undefined" || cache.size) return;
    names.forEach((name, index) => window.setTimeout(() => {
      const samples = renderSound(name, cornersMs);
      const buffer = new AudioBuffer({ length: samples.length, sampleRate: soundSampleRate });
      buffer.copyToChannel(samples, 0);
      cache.set(name, buffer);
    }, index));
  },
  play(name: SoundName) {
    if (on === null) unlockWaiting = name === "unlock";
    else if (on) start(name);
  },
  turn(next: boolean) {
    const changed = on !== next;
    on = next;
    if (unlockWaiting && next) start("unlock");
    unlockWaiting = false;
    return changed;
  },
  notification: () => cache.get("notification")?.getChannelData(0) ?? null,
};
