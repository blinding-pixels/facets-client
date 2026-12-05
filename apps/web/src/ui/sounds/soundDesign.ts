export const soundDesign = {
  whole: { volume: 65, root: 61, warmth: 75, top: 5500, bright: 6, lift: 43, paper: 46 },
  unlock: { interval: 9, gap: 120, decay: 420, corners: 26, level: 75 },
  lock: { interval: 4, gap: 140, decay: 380, dark: 65, level: 55 },
  notification: { interval: 4, register: 12, echo: 16, echoDelay: 260, decay: 320, level: 80 },
  done: { steps: 3, gap: 80, decay: 260, level: 65 },
  error: { depth: 12, dull: 82, decay: 200, crumple: 4, level: 50 },
} as const;
