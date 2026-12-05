export const blossomDesign = {
  openMs: 1100,
  crossfadeMs: 260,
  paperAt: 0.86,
  size: 0.42,
  lift: 0.07,
  tiltDegrees: 18,
  turnDegrees: -12,
  settleBy: 0.45,
  liftSettleBy: 0.5,
  firstPairFrom: 0.02,
  firstPairTo: 0.6,
  secondPairFrom: 0.14,
  secondPairTo: 0.72,
  foldDegrees: 166,
  growFrom: 0.5,
  growTo: 0.9,
  overgrow: 1.12,
  creaseFrom: 0.42,
  creaseIn: 0.58,
  creaseOut: 0.78,
  creaseGone: 0.98,
  groundGone: 0.87,
  camera: 2.4,
  hinge: 0.3,
} as const;

export type BlossomFace = "paper" | "ruby";
export interface BlossomPolygon {
  face: BlossomFace;
  tone: { toward: "white" | "black"; amount: number };
  points: string;
  hinge: { from: [number, number]; to: [number, number]; amount: number } | null;
}
export interface BlossomScene {
  polygons: BlossomPolygon[];
  crease: { points: string; alpha: number };
  groundAlpha: number;
  alpha: number;
}

type Vec = [number, number, number];
const d = blossomDesign;
const DEG = Math.PI / 180;
const clamp = (x: number) => Math.min(1, Math.max(0, x));
const seg = (t: number, a: number, b: number) => clamp((t - a) / (b - a));
const lerp = (a: number, b: number, k: number) => a + (b - a) * k;
const inOut = (x: number) => (x < 0.5 ? 4 * x ** 3 : 1 - (-2 * x + 2) ** 3 / 2);
const backOut = (x: number) => 1 + 2.2 * (x - 1) ** 3 + 1.2 * (x - 1) ** 2;
const springy = (x: number) => backOut(0.5 * x + 0.5 * x * x * (3 - 2 * x));

export const blossomPairFlatMs = (from: number, to: number): number => {
  let [below, above] = [0, 1];
  for (let step = 0; step < 40; step++) {
    const x = (below + above) / 2;
    if (springy(x) < 1) below = x;
    else above = x;
  }
  return d.openMs * (from + below * (to - from));
};

export const blossomCornersMs = [blossomPairFlatMs(d.firstPairFrom, d.firstPairTo), blossomPairFlatMs(d.secondPairFrom, d.secondPairTo)];
const sub = (a: Vec, b: Vec): Vec => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const add = (a: Vec, b: Vec): Vec => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const mul = (a: Vec, k: number): Vec => [a[0] * k, a[1] * k, a[2] * k];
const dot = (a: Vec, b: Vec) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec, b: Vec): Vec => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const norm = (a: Vec): Vec => mul(a, 1 / (Math.hypot(...a) || 1));
const rotate = (p: Vec, o: Vec, u: Vec, angle: number): Vec => {
  const v = sub(p, o);
  return add(o, add(add(mul(v, Math.cos(angle)), mul(cross(u, v), Math.sin(angle))), mul(u, dot(u, v) * (1 - Math.cos(angle)))));
};
const LIGHT = norm([-0.42, -0.62, 0.66]);

export const blossomFrame = (t: number, width: number, height: number): BlossomScene => {
  const half = (Math.min(width, height) * d.size) / 2;
  const scale = lerp(1, (Math.max(width, height) / (2 * half)) * d.overgrow, inOut(seg(t, d.growFrom, d.growTo)));
  const settle = 1 - inOut(seg(t, 0, d.settleBy));
  const [tilt, turn] = [d.tiltDegrees * DEG * settle, d.turnDegrees * DEG * settle];
  const first = 1 - springy(seg(t, d.firstPairFrom, d.firstPairTo));
  const second = 1 - springy(seg(t, d.secondPairFrom, d.secondPairTo));
  const distance = d.camera * Math.max(width, height);
  const centreY = height / 2 - d.lift * height * (1 - inOut(seg(t, 0, d.liftSettleBy)));
  const place = ([x, y, z]: Vec): Vec => {
    const [sx, sy] = [x * scale, y * scale];
    const [rx, ry] = [Math.cos(turn) * sx - Math.sin(turn) * sy, Math.sin(turn) * sx + Math.cos(turn) * sy];
    return [rx, Math.cos(tilt) * ry - Math.sin(tilt) * z * scale, Math.sin(tilt) * ry + Math.cos(tilt) * z * scale];
  };
  const project = (p: Vec): [number, number] => {
    const f = distance / (distance - p[2]);
    return [width / 2 + p[0] * f, centreY + p[1] * f];
  };
  const polygon = (corners: Vec[], hinge: BlossomPolygon["hinge"] = null): [number, BlossomPolygon] => {
    const placed = corners.map(place);
    const normal = norm(cross(sub(placed[1], placed[0]), sub(placed[2], placed[0])));
    const centre = mul(placed.reduce(add), 1 / placed.length);
    const facing = dot(normal, sub([0, 0, distance], centre)) > 0;
    const light = dot(facing ? normal : mul(normal, -1), LIGHT) - LIGHT[2];
    return [centre[2], {
      face: facing ? "paper" : "ruby",
      tone: light > 0 ? { toward: "white", amount: Math.min(0.4, light * 0.85) } : { toward: "black", amount: Math.min(0.42, -light) },
      points: placed.map(project).map((p) => `${p[0].toFixed(2)},${p[1].toFixed(2)}`).join(" "),
      hinge,
    }];
  };
  const [N, E, S, W]: Vec[] = [[0, -half, 0], [half, 0, 0], [0, half, 0], [-half, 0, 0]];
  const flaps: Array<[Vec, Vec, Vec, number]> = [
    [N, W, [-half, -half, 0], first], [E, N, [half, -half, 0], second],
    [S, E, [half, half, 0], first], [W, S, [-half, half, 0], second],
  ];
  const corners = flaps.map(([a, b, corner, folded]) => {
    const mid = mul(add(a, b), 0.5);
    const axis = norm(sub(b, a));
    const angle = d.foldDegrees * DEG * folded;
    const tip = rotate(corner, mid, cross(axis, sub(corner, mid))[2] < 0 ? mul(axis, -1) : axis, angle);
    return polygon([a, b, tip], { from: project(place(mid)), to: project(place(tip)), amount: d.hinge * Math.abs(Math.sin(angle)) });
  });
  const [, sheet] = polygon([N, E, S, W]);
  return {
    polygons: [sheet, ...corners.sort((a, b) => a[0] - b[0]).map(([, p]) => p)],
    crease: {
      points: [N, E, S, W, N].map(place).map(project).map((p) => `${p[0].toFixed(2)},${p[1].toFixed(2)}`).join(" "),
      alpha: seg(t, d.creaseFrom, d.creaseIn) * (1 - seg(t, d.creaseOut, d.creaseGone)),
    },
    groundAlpha: 1 - seg(t, d.paperAt, d.groundGone),
    alpha: 1 - seg(t, d.paperAt, 1),
  };
};
