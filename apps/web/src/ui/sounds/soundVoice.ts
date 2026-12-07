import { soundDesign as design } from "./soundDesign";

export const soundNames = ["unlock", "lock", "notification", "done", "error"] as const;
export type SoundName = (typeof soundNames)[number];
export const soundSampleRate = 48000;

const rate = soundSampleRate;
const floor = 0.0001;
const hz = (midi: number) => 440 * 2 ** ((midi - 69) / 12);

const fall = (from: number, start: number, end: number, t: number) =>
  t >= end ? floor : from * (floor / from) ** ((t - start) / (end - start));

const biquad = (kind: "lowpass" | "bandpass", frequency: number, q: number) => {
  const w = (2 * Math.PI * frequency) / rate;
  const alpha = kind === "lowpass" ? Math.sin(w) / (2 * 10 ** (q / 20)) : Math.sin(w) / (2 * q);
  const b = kind === "lowpass" ? [(1 - Math.cos(w)) / 2, 1 - Math.cos(w), (1 - Math.cos(w)) / 2] : [alpha, 0, -alpha];
  const a0 = 1 + alpha, a1 = -2 * Math.cos(w) / a0, a2 = (1 - alpha) / a0;
  let x1 = 0, x2 = 0, y1 = 0, y2 = 0;
  return (x: number) => {
    const y = (b[0] * x + b[1] * x1 + b[2] * x2) / a0 - a1 * y1 - a2 * y2;
    x2 = x1; x1 = x; y2 = y1; y1 = y;
    return y;
  };
};

export const renderSound = (name: SoundName, cornersMs: readonly number[] = []): Float32Array<ArrayBuffer> => {
  const whole = design.whole;
  let seed = 0x9e3779b9;
  const noise = () => {
    seed ^= seed << 13; seed ^= seed >>> 17; seed ^= seed << 5; seed >>>= 0;
    return (seed / 4294967296) * 2 - 1;
  };
  const parts: { start: number; end: number; at: (t: number) => number }[] = [];
  const add = (start: number, end: number, at: (t: number) => number) => { parts.push({ start, end, at }); return end; };

  const tone = (start: number, end: number, frequency: (t: number) => number, gain: (t: number) => number) => {
    let phase = 0;
    return add(start, end, (t) => { const v = Math.sin(phase) * gain(t); phase += (2 * Math.PI * frequency(t)) / rate; return v; });
  };
  const grain = (t0: number, center: number, level: number, length: number) => {
    if (level <= 0.001) return t0;
    const filter = biquad("bandpass", center, 1.2);
    add(t0, t0 + length + 0.02, (t) => filter(noise()) * fall(level, t0, t0 + length + 0.002, t));
    return t0 + length;
  };
  const body = (t0: number, frequency: number, level: number, decay: number) =>
    tone(t0, t0 + decay * 5 + 0.01, () => frequency, (t) => fall(level, t0, t0 + decay * 5, t)) - 0.01;
  const note = (t0: number, frequency: number, level: number, decay: number, flick = 1) => {
    const lifted = frequency * 2 ** (-whole.lift / 1200);
    tone(t0, t0 + decay * 4 + 0.02, (t) => (t >= t0 + 0.012 ? frequency : lifted * (frequency / lifted) ** ((t - t0) / 0.012)),
      (t) => (t < t0 + 0.0025 ? (level * (t - t0)) / 0.0025 : fall(level, t0 + 0.0025, t0 + decay * 4, t)));
    const bright = whole.bright / 100;
    if (bright > 0.01) tone(t0, t0 + 0.1, () => frequency * 2, (t) => fall(level * bright * 0.5, t0, t0 + 0.09, t));
    if (flick > 0) grain(t0, Math.min(frequency * 4, 9000), level * flick * (whole.paper / 100) * 0.6, 0.006);
    return t0 + decay * 4;
  };

  let dark = 0;
  let end = 0;
  const root = hz(whole.root);
  if (name === "unlock") {
    const p = design.unlock, top = root * 2 ** (p.interval / 12), level = p.level / 100, corner = (level * p.corners) / 100;
    note(0, root, level * 0.55, (p.decay / 1000) * 0.35);
    end = note(p.gap / 1000, top, level, p.decay / 1000);
    for (const at of cornersMs.map((ms) => ms / 1000)) {
      grain(at, 3500, corner * 0.5, 0.01);
      end = Math.max(end, body(at + 0.002, top * 2, corner * 0.25, 0.012));
    }
  } else if (name === "lock") {
    const p = design.lock, top = root * 2 ** (p.interval / 12), level = p.level / 100;
    dark = p.dark / 100;
    note(0, top, level * 0.8, (p.decay / 1000) * 0.35);
    end = note(p.gap / 1000, root, level * 0.75, p.decay / 1000);
  } else if (name === "notification") {
    const p = design.notification, low = hz(whole.root + p.register), high = low * 2 ** (p.interval / 12), level = p.level / 100;
    note(0, low, level * 0.5, (p.decay / 1000) * 0.3);
    end = note(0.065, high, level, (p.decay / 1000) * 0.6);
    if (p.echo > 0) end = note(0.065 + p.echoDelay / 1000, high, (level * p.echo) / 100, (p.decay / 1000) * 0.5, 0.3);
  } else if (name === "done") {
    const p = design.done, figure = p.steps === 3 ? [0, 9, 12] : [0, 7], level = p.level / 100;
    figure.forEach((semitones, i) => {
      end = note((i * p.gap) / 1000, hz(whole.root + semitones), level * (0.55 + (0.45 * i) / (figure.length - 1)),
        (p.decay / 1000) * (i === figure.length - 1 ? 1 : 0.3));
    });
  } else {
    const p = design.error, level = p.level / 100;
    dark = p.dull / 100;
    end = note(0, hz(whole.root - p.depth), level, p.decay / 1000 / 3, 0.5);
    for (let i = 0; i < p.crumple; i++) end = Math.max(end, grain(0.012 + i * 0.017, 2200, level * 0.35, 0.01));
  }

  const samples = new Float32Array(Math.ceil((end + 0.03) * rate));
  const k = 1 + (whole.warmth / 100) * 4, even = (0.1 * whole.warmth) / 100;
  const top = biquad("lowpass", whole.top * (1 - dark * 0.75), 0.5);
  const out = (whole.volume / 100) ** 2 * 0.5;
  for (let i = 0; i < samples.length; i++) {
    const t = i / rate;
    let x = 0;
    for (const part of parts) if (t >= part.start && t < part.end) x += part.at(t);
    x = Math.max(-1, Math.min(1, x));
    samples[i] = top(Math.tanh(k * (x + even * x * x)) / Math.tanh(k)) * out;
  }
  return samples;
};
