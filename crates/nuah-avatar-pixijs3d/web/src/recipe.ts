// SPDX-License-Identifier: Apache-2.0
/** What is saved of a 3D avatar: a few names and colours. No model files, so any client can read it and draw it its own way. */

export const KINDS = ["robo", "cat", "sprite", "crystal", "wizard", "drone"] as const;
export const FINISHES = ["glossy", "soft", "toon", "metal", "glass", "holo"] as const;
export const ACCESSORIES = ["none", "headphones", "glasses", "crown", "halo", "bow", "flower"] as const;
export const BACKDROPS = {
  night: [0x2d2566, 0x070713], dusk: [0x7a3b78, 0x140a24], ocean: [0x12607a, 0x04141f], forest: [0x1f5a3d, 0x07140e],
  ember: [0x7a3318, 0x150806], dawn: [0xf2c9d8, 0x8f9fd6], paper: [0xf4f1ea, 0xb9b4a8], slate: [0x4a5368, 0x12141b],
} as const;
export const SWATCHES = ["#8b7cff", "#4cc9f0", "#5ee6a8", "#ffd166", "#ff8a5c", "#ff6fa5", "#f2efe9", "#8d99ae", "#2f3146"];

export type Kind = (typeof KINDS)[number];
export type Finish = (typeof FINISHES)[number];
export type Accessory = (typeof ACCESSORIES)[number];
export type Backdrop = keyof typeof BACKDROPS;
export interface Recipe { kind: Kind; finish: Finish; color: string; accent: string; accessory: Accessory; backdrop: Backdrop; glow: boolean }

/** The colours, material and backdrop each character starts with. */
export const STARTS: Record<Kind, Omit<Recipe, "kind">> = {
  robo: { finish: "glossy", color: "#f2efe9", accent: "#4cc9f0", accessory: "none", backdrop: "night", glow: true },
  cat: { finish: "soft", color: "#f2efe9", accent: "#ff6fa5", accessory: "none", backdrop: "dusk", glow: false },
  sprite: { finish: "soft", color: "#d9ffd0", accent: "#5ee6a8", accessory: "none", backdrop: "forest", glow: true },
  crystal: { finish: "glass", color: "#8b7cff", accent: "#4cc9f0", accessory: "none", backdrop: "night", glow: true },
  wizard: { finish: "toon", color: "#8b7cff", accent: "#ffd166", accessory: "none", backdrop: "slate", glow: false },
  drone: { finish: "metal", color: "#8d99ae", accent: "#ff8a5c", accessory: "none", backdrop: "ocean", glow: true },
};

const pickFrom = <T>(list: readonly T[], value: unknown, otherwise: T): T => (list.includes(value as T) ? (value as T) : otherwise);
const colour = (value: unknown, otherwise: string) => (typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value) ? value.toLowerCase() : otherwise);

/** A whole recipe out of whatever was saved: anything missing or unknown takes the character's own start. */
export function recipeOf(settings: Record<string, unknown> = {}): Recipe {
  const kind = pickFrom(KINDS, settings.kind, "robo");
  const start = STARTS[kind];
  return {
    kind,
    finish: pickFrom(FINISHES, settings.finish, start.finish),
    color: colour(settings.color, start.color),
    accent: colour(settings.accent, start.accent),
    accessory: pickFrom(ACCESSORIES, settings.accessory, start.accessory),
    backdrop: pickFrom(Object.keys(BACKDROPS) as Backdrop[], settings.backdrop, start.backdrop),
    glow: typeof settings.glow === "boolean" ? settings.glow : start.glow,
  };
}

const hash = (seed: string) => [...seed].reduce((n, c) => (n * 31 + c.codePointAt(0)!) >>> 0, 7);

/** The same character for the same seed, so an agent keeps its look before anyone chooses one. */
export function initial(seed: string): Recipe {
  const n = hash(seed);
  const kind = KINDS[n % KINDS.length]!;
  return { kind, ...STARTS[kind] };
}

export function random(dice: () => number = Math.random, keep?: Kind): Recipe {
  const roll = <T>(list: readonly T[]) => list[Math.floor(dice() * list.length) % list.length]!;
  const kind = keep ?? roll(KINDS);
  return {
    kind,
    finish: dice() < 0.5 ? STARTS[kind].finish : roll(FINISHES),
    color: roll(SWATCHES),
    accent: roll(SWATCHES.slice(0, 6)),
    accessory: dice() < 0.55 ? "none" : roll(ACCESSORIES),
    backdrop: roll(Object.keys(BACKDROPS) as Backdrop[]),
    glow: dice() < 0.65,
  };
}
