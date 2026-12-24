// SPDX-License-Identifier: Apache-2.0
/**
 * What a character does at one moment, worked out from the engine's frame alone: no memory and no clock of its own, so one built
 * scene can serve many boxes, and a still is simply one frame. Positions are in the scene's units, angles in radians.
 */
export type Eyes = "open" | "wide" | "closed" | "happy" | "sad" | "heart" | "narrow";
export type Mouth = "smile" | "grin" | "open" | "flat" | "sad" | "o";
export type Prop = "dots" | "gear" | "pencil" | "question" | "confetti" | "drop" | "zzz" | "waves" | "heart";

export interface Moment {
  state: string; time: number; since: number; energy: number; animate: boolean;
  look: { x: number; y: number } | null; events: { name: string; age: number }[];
}

export interface Pose {
  /** The whole character: height off its resting place, how it leans and turns, and a squash (1 is none). */
  lift: number; turn: number; nod: number; lean: number; squash: number;
  /** Where the eyes point, -1 to 1 on each axis, up being positive. */
  look: { x: number; y: number };
  eyes: Eyes; blink: number; mouth: Mouth; talk: number;
  /** Ears, antennae, leaves and the like: 0 is rest, 1 perked up, -1 drooping. */
  perk: number;
  /** How fast and how far what orbits or flickers does so. */
  spin: number; shine: number;
  props: Prop[];
  /** A colour the light takes on, and how strongly. */
  tint: number; tinted: number;
}

const clamp = (n: number, lo = -1, hi = 1) => Math.max(lo, Math.min(hi, n));
const ease = (t: number) => 1 - (1 - clamp(t, 0, 1)) ** 3;

export function pose(m: Moment): Pose {
  const t = m.animate ? m.time : 1.2;
  const s = m.animate ? m.since : 1.2;
  const into = ease(s / 0.35);
  const breathe = Math.sin(t * 1.7);
  // wandering eyes when nobody is pointing anywhere
  const wander = { x: Math.sin(t * 0.43) * 0.45 + Math.sin(t * 1.13) * 0.15, y: Math.sin(t * 0.31) * 0.25 };
  const pointed = m.look ? { x: clamp(m.look.x), y: clamp(-m.look.y) } : null;
  const at = pointed ?? (m.animate ? wander : { x: 0, y: 0 });
  const beat = (t + 0.7) % 3.9;
  const p: Pose = {
    lift: breathe * 0.035, turn: at.x * 0.38, nod: -at.y * 0.2, lean: 0, squash: 1 + breathe * 0.012,
    look: at, eyes: "open", blink: m.animate && beat < 0.16 ? Math.sin((beat / 0.16) * Math.PI) : 0,
    mouth: "smile", talk: 0, perk: 0, spin: 0.5, shine: 1, props: [], tint: 0xffffff, tinted: 0,
  };
  const to = (changes: Partial<Pose>) => Object.assign(p, changes);
  switch (m.state) {
    case "listening":
      to({ eyes: "wide", mouth: "smile", perk: into, lean: 0.14 * into, spin: 0.8, props: ["waves"], shine: 1.15 });
      break;
    case "thinking":
      to({ look: { x: Math.sin(t * 0.9) * 0.55, y: 0.7 }, mouth: "flat", lean: -0.12 * into, nod: -0.16 * into, turn: Math.sin(t * 0.9) * 0.18,
        spin: 1.8, perk: 0.2, props: ["dots"] });
      break;
    case "working":
      to({ eyes: "narrow", mouth: "flat", lift: Math.abs(Math.sin(t * 5)) * 0.06, turn: Math.sin(t * 2.4) * 0.22, spin: 3, props: ["gear"], shine: 1.2 });
      break;
    case "writing":
      to({ look: { x: Math.sin(t * 4.2) * 0.6, y: -0.55 }, mouth: "smile", nod: 0.2 * into, turn: Math.sin(t * 4.2) * 0.07,
        lift: Math.abs(Math.sin(t * 8.4)) * 0.025, spin: 2, props: ["pencil"], shine: 1.15 });
      break;
    case "speaking":
      to({ mouth: "open", talk: m.animate ? 0.25 + 0.75 * Math.abs(Math.sin(t * 11) * Math.sin(t * 3.7 + 1)) : 0.6, lift: Math.sin(t * 3) * 0.04,
        spin: 1.4, props: ["waves"], shine: 1 + m.energy * 0.5 });
      break;
    case "waiting":
      to({ eyes: "wide", mouth: "o", lean: Math.sin(t * 1.6) * 0.14, perk: 0.7, spin: 0.4, props: ["question"], tint: 0xffc861, tinted: 0.5 + 0.5 * Math.abs(Math.sin(t * 2.6)) });
      break;
    case "success": {
      const hop = s < 1.4 ? Math.abs(Math.sin(s * Math.PI * 2.2)) * (1 - s / 1.4) : 0;
      to({ eyes: "happy", mouth: "grin", lift: hop * 0.3 + breathe * 0.03, squash: 1 - (s < 1.4 ? Math.cos(s * Math.PI * 4.4) * 0.05 * (1 - s / 1.4) : 0),
        turn: s < 0.7 && m.animate ? ease(s / 0.7) * Math.PI * 2 : at.x * 0.3, perk: 1, spin: 2.4, shine: 1.5, props: ["confetti"], tint: 0xffe9a8, tinted: 0.5 });
      break;
    }
    case "failed":
      to({ eyes: "sad", mouth: "sad", look: { x: 0, y: -0.6 }, lift: -0.1 * into, nod: 0.26 * into, lean: 0.1 * into,
        turn: s < 0.8 && m.animate ? Math.sin(s * 28) * 0.22 * (1 - s / 0.8) : 0, perk: -into, spin: 0.15, shine: 0.55, props: ["drop"], tint: 0xff5470, tinted: 0.85 });
      break;
    case "asleep":
      to({ eyes: "closed", mouth: "o", blink: 0, look: { x: 0, y: 0 }, turn: 0, nod: 0.2 * into, lean: 0.17 * into,
        lift: -0.12 * into + Math.sin(t * 0.9) * 0.03, squash: 1 + Math.sin(t * 0.9) * 0.025, perk: -0.8 * into, spin: 0.1, shine: 0.45, props: ["zzz"], tint: 0x7a8cff, tinted: 0.35 });
      break;
  }
  const poke = m.events.find((e) => e.name === "poke" && e.age < 0.9);
  if (poke) {
    const bounce = Math.sin(poke.age * Math.PI * 5) * (1 - poke.age / 0.9);
    to({ eyes: "heart", mouth: "grin", squash: 1 - bounce * 0.12, lift: p.lift + Math.max(0, bounce) * 0.14, perk: 1, props: [...p.props.filter((x) => x !== "zzz"), "heart"] });
  }
  return p;
}
