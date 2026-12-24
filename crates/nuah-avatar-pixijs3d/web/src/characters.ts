// SPDX-License-Identifier: Apache-2.0
/** The six characters. Each is built once from code, then only moved. Units: a character stands about 2.6 tall around the middle. */
import { CapsuleGeometry, ConeGeometry, Container3D, CylinderGeometry, TorusGeometry } from "@pixi/3d";
import { makeFace, mix, type Kit } from "./kit.ts";
import type { Pose } from "./pose.ts";
import type { Accessory, Kind } from "./recipe.ts";
import { gem, heart, leaf, slab, star, turned } from "./shapes.ts";

/** Where accessories go: the top of the head, the eyes, how far out the ears are, and under the chin. */
export interface Anchors { top: number; eyes: { y: number; z: number; gap: number; size: number }; ears: { x: number; y: number }; neck: { y: number; z: number } }
export interface Character { anchors: Anchors; head: Container3D; move(p: Pose, t: number): void }
type Build = (kit: Kit, body: Container3D) => Character;

const capsule = (kit: Kit, radius: number, height: number) => kit.geo(`capsule ${radius} ${height}`, () => new CapsuleGeometry({ radius, height, radialSegments: 24 }));
const cone = (kit: Kit, radius: number, height: number) => kit.geo(`cone ${radius} ${height}`, () => new ConeGeometry({ radius, height, radialSegments: 32 }));
const rod = (kit: Kit, radius: number, height: number) => kit.geo(`rod ${radius} ${height}`, () => new CylinderGeometry({ radiusTop: radius, radiusBottom: radius, height }));
const ring = (kit: Kit, radius: number, tube: number) => kit.geo(`ring ${radius} ${tube}`, () => new TorusGeometry({ radius, tube, tubularSegments: 64 }));

const robo: Build = (kit, body) => {
  const shell = kit.skin(), trim = kit.skin(kit.recipe.accent), dark = kit.gloss(0x0b0d18, 0.08), ink = kit.light(kit.recipe.accent, 2.1);
  const head = kit.group(body, [0, 0.28, 0]);
  kit.mesh(head, kit.ball(), shell, [0, 0, 0], [0.98, 0.82, 0.82]);
  kit.mesh(head, kit.ball(), dark, [0, -0.02, 0.36], [0.76, 0.56, 0.54]);
  const face = makeFace(kit, head, { gap: 0.28, y: 0.04, z: 0.89, mouthY: -0.27, mouthZ: 0.87, w: 0.115, h: 0.15, ink, slide: 0.7 });
  for (const side of [-1, 1]) {
    kit.mesh(head, rod(kit, 0.25, 0.2), trim, [side * 0.96, 0, 0], 1, [0, 0, Math.PI / 2]);
    kit.mesh(head, ring(kit, 0.15, 0.035), ink, [side * 1.065, 0, 0], 1, [0, 0, Math.PI / 2]);
  }
  const antenna = kit.group(head, [0, 0.76, 0]);
  kit.mesh(antenna, rod(kit, 0.032, 0.34), kit.gloss(0x9aa3bd, 0.25, 0.9), [0, 0.16, 0]);
  const bulb = kit.mesh(antenna, kit.ball(), ink, [0, 0.39, 0], 0.11);
  const torso = kit.group(body, [0, -0.78, 0]);
  kit.mesh(torso, turned_(kit, "torso", [[0, -0.36], [0.26, -0.32], [0.42, -0.12], [0.45, 0.08], [0.34, 0.24], [0.16, 0.3], [0, 0.31]]), shell);
  const core = kit.mesh(torso, kit.ball(), ink, [0, 0.01, 0.42], [0.1, 0.1, 0.05]);
  const hands = [-1, 1].map((side) => kit.mesh(torso, capsule(kit, 0.11, 0.18), shell, [side * 0.66, -0.02, 0.1], 1, [0, 0, side * 0.5]));
  const flame = kit.mesh(torso, cone(kit, 0.17, 0.36), kit.light(kit.recipe.accent, 1.8), [0, -0.56, 0], 1, [Math.PI, 0, 0]);
  return {
    head, anchors: { top: 0.82, eyes: { y: 0.04, z: 0.98, gap: 0.28, size: 0.2 }, ears: { x: 1.1, y: 0 }, neck: { y: -0.66, z: 0.62 } },
    move(p, t) {
      face(p);
      antenna.rotation.z = Math.sin(t * 2.1) * 0.12 * (1 + p.spin) - Math.min(0, p.perk) * 0.7;
      const pulse = 0.1 + Math.max(0, p.perk) * 0.035 + Math.sin(t * 3 * (p.spin + 0.5)) * 0.015;
      bulb.scale.set(pulse, pulse, pulse);
      const beat = 0.09 + Math.abs(Math.sin(t * (1 + p.spin))) * 0.035;
      core.scale.set(beat, beat, 0.05);
      const flicker = (0.75 + Math.abs(Math.sin(t * 23)) * 0.25 + Math.max(0, p.lift) * 2) * p.shine;
      flame.scale.set(0.85, flicker, 0.85);
      hands.forEach((h, i) => { const side = i ? 1 : -1; h.position.y = -0.02 + Math.sin(t * 2 + i * 2) * 0.05 + Math.max(0, p.perk) * (p.eyes === "happy" ? 0.4 : 0); h.rotation.z = side * (0.5 + (p.eyes === "happy" ? 1.4 : 0)); });
    },
  };
};

const turned_ = (kit: Kit, key: string, profile: [number, number][]) => kit.geo(key, () => turned(profile));

const cat: Build = (kit, body) => {
  const fur = kit.skin(), pink = kit.skin(mix(kit.recipe.accent, 0xffffff, 0.45)), ink = kit.gloss(0x17101c, 0.06);
  const whisker = kit.flat(mix(kit.recipe.color, 0x302436, 0.62));
  const torso = kit.group(body, [0, -0.82, -0.12]);
  kit.mesh(torso, turned_(kit, "cat body", [[0, -0.52], [0.5, -0.48], [0.66, -0.24], [0.56, 0.12], [0.36, 0.38], [0, 0.45]]), fur);
  for (const side of [-1, 1]) kit.mesh(torso, kit.ball(), fur, [side * 0.25, -0.43, 0.5], [0.19, 0.13, 0.22]);
  const tail = kit.group(torso, [0.46, -0.28, -0.2]);
  kit.arc(tail, 0.38, 0.1, Math.PI * 1.05, Math.PI * 0.02, fur, [0.1, 0.32, 0]);
  const head = kit.group(body, [0, 0.22, 0]);
  kit.mesh(head, kit.ball(), fur, [0, 0, 0], [0.98, 0.79, 0.8]);
  const ears = [-1, 1].map((side) => {
    const ear = kit.group(head, [side * 0.55, 0.58, 0]);
    kit.mesh(ear, cone(kit, 0.31, 0.56), fur, [0, 0.17, 0], [1, 1, 0.62]);
    kit.mesh(ear, cone(kit, 0.19, 0.38), pink, [0, 0.12, 0.13], [1, 1, 0.4]);
    return ear;
  });
  const face = makeFace(kit, head, { gap: 0.36, y: 0.02, z: 0.73, mouthY: -0.34, mouthZ: 0.76, w: 0.15, h: 0.18, ink, spark: true, slide: 0.35 });
  kit.mesh(head, kit.geo("nose", () => slab(heart(0.075), 0.06)), pink, [0, -0.19, 0.8], 1, [0, 0, Math.PI]);
  for (const side of [-1, 1]) {
    for (const [n, tilt] of [[0, 0.12], [1, -0.1]] as const) kit.mesh(head, rod(kit, 0.008, 0.44), whisker, [side * 0.84, -0.18 - n * 0.12, 0.52], 1, [0, side * 0.45, Math.PI / 2 + side * tilt]);
    kit.mesh(head, kit.ball(), kit.flat(0xff7d9c, 0.42), [side * 0.6, -0.2, 0.6], [0.13, 0.075, 0.03], [0, side * 0.7, 0]);
  }
  kit.mesh(body, ring(kit, 0.44, 0.065), kit.skin(kit.recipe.accent), [0, -0.5, -0.05], [1, 1, 0.92], [0.16, 0, 0]);
  const bell = kit.mesh(body, kit.ball(), kit.gloss(0xffcc4d, 0.18, 1), [0, -0.62, 0.43], 0.12);
  return {
    head, anchors: { top: 0.8, eyes: { y: 0.02, z: 0.88, gap: 0.36, size: 0.22 }, ears: { x: 0.98, y: 0.05 }, neck: { y: -0.62, z: 0.55 } },
    move(p, t) {
      face(p);
      ears.forEach((e, i) => { const side = i ? 1 : -1; const twitch = (t + i * 1.7) % 5.3 < 0.18 ? 0.2 : 0; e.rotation.z = -side * (0.34 - p.perk * 0.2 + twitch) + (p.perk < 0 ? side * p.perk * 0.5 : 0); });
      tail.rotation.z = Math.sin(t * (1 + p.spin * 1.4)) * 0.28;
      bell.position.x = Math.sin(t * 2.6) * 0.04 * (1 + p.spin);
    },
  };
};

const sprite: Build = (kit, body) => {
  const skin = kit.skin(), green = kit.skin(kit.recipe.accent), ink = kit.gloss(0x10231a, 0.08);
  const head = kit.group(body, [0, -0.12, 0]);
  kit.mesh(head, turned_(kit, "drop", [[0, -0.98], [0.5, -0.9], [0.8, -0.62], [0.9, -0.2], [0.83, 0.22], [0.63, 0.58], [0.34, 0.8], [0.1, 0.92], [0, 0.94]]), skin);
  const face = makeFace(kit, head, { gap: 0.3, y: 0, z: 0.9, mouthY: -0.27, mouthZ: 0.9, w: 0.11, h: 0.14, ink, spark: true });
  for (const side of [-1, 1]) {
    kit.mesh(head, kit.ball(), kit.flat(0xff8fa8, 0.5), [side * 0.55, -0.18, 0.7], [0.12, 0.07, 0.03], [0, side * 0.66, 0]);
    kit.mesh(head, capsule(kit, 0.09, 0.24), skin, [side * 0.84, -0.45, 0.2], 1, [0, 0, side * 0.75]);
  }
  const stem = kit.group(head, [0, 0.9, 0]);
  kit.mesh(stem, rod(kit, 0.04, 0.3), green, [0, 0.13, 0]);
  const blade = kit.geo("leaf", () => slab(leaf(0.62, 0.24), 0.07, [0.31, 0]));
  const leaves = [-1, 1].map((side) => kit.mesh(stem, blade, green, [0, 0.27, 0], [side, 1, 1]));
  const motes = [0, 1, 2, 3].map(() => kit.mesh(body, blade, kit.light(kit.recipe.accent, 1.3), [0, 0, 0], 0.26));
  return {
    head, anchors: { top: 0.9, eyes: { y: 0, z: 1.0, gap: 0.3, size: 0.17 }, ears: { x: 0.95, y: -0.05 }, neck: { y: -0.74, z: 0.88 } },
    move(p, t) {
      face(p);
      leaves.forEach((l, i) => { const side = i ? 1 : -1; l.rotation.z = side * (0.34 + p.perk * 0.36 + Math.sin(t * 2.2 + i) * 0.1); });
      stem.rotation.z = Math.sin(t * 1.3) * 0.1;
      motes.forEach((m, i) => {
        const a = t * (0.35 + p.spin * 0.4) + (i / 4) * Math.PI * 2;
        m.position.set(Math.sin(a) * 1.3, -0.35 + Math.sin(a * 1.7 + i) * 0.5, Math.cos(a) * 0.8);
        m.rotation.set(a, a * 1.4, a * 0.7);
        const k = 0.2 * p.shine;
        m.scale.set(k, k, k);
      });
    },
  };
};

const crystal: Build = (kit, body) => {
  const stone = kit.skin(), ink = kit.gloss(0x0d0b22, 0.06);
  const head = kit.group(body, [0, 0.05, 0]);
  const shell = kit.group(head);
  kit.mesh(shell, kit.geo("gem", () => gem(6, 0.82, 1.28, 1.18)), stone);
  const heartLight = kit.mesh(head, kit.geo("gem core", () => gem(6, 0.26, 0.5, 0.46)), kit.light(kit.recipe.accent, 1.5), [0, 0, -0.3]);
  const face = makeFace(kit, head, { gap: 0.25, y: 0.06, z: 0.84, mouthY: -0.22, mouthZ: 0.84, w: 0.1, h: 0.13, ink, spark: true, slide: 0.5 });
  const orbits = [0.0, 1.0].map((n) => {
    const tilt = kit.group(head, [0, -0.1 + n * 0.14, 0]);
    tilt.rotation.set(0.22 - n * 0.5, 0, n ? 0.38 : -0.3);
    const spin = kit.group(tilt);
    kit.mesh(spin, ring(kit, 1.18 + n * 0.14, 0.017), kit.light(mix(kit.recipe.accent, 0xffffff, 0.3), 1.6));
    kit.mesh(spin, kit.ball(), kit.light(0xffffff, 2), [1.18 + n * 0.14, 0, 0], 0.07);
    return spin;
  });
  const shards = [0, 1, 2, 3, 4].map((i) => kit.mesh(body, kit.geo("shard", () => gem(5, 0.55, 1, 0.9)), stone, [0, 0, 0], 0.1 + (i % 3) * 0.035));
  return {
    head, anchors: { top: 1.2, eyes: { y: 0.06, z: 0.93, gap: 0.25, size: 0.16 }, ears: { x: 0.84, y: 0.05 }, neck: { y: -0.62, z: 0.66 } },
    move(p, t) {
      face(p);
      shell.rotation.y = Math.sin(t * 0.5) * 0.18;
      const k = p.shine * (0.9 + Math.sin(t * 2.5) * 0.1);
      heartLight.scale.set(k, k, k);
      heartLight.rotation.y = t * p.spin;
      orbits.forEach((o, i) => { o.rotation.y = t * (0.5 + p.spin) * (i ? -1 : 1); });
      shards.forEach((s, i) => {
        const a = t * (0.2 + p.spin * 0.45) + (i / 5) * Math.PI * 2;
        s.position.set(Math.sin(a) * 1.38, Math.sin(a * 2 + i * 1.3) * 0.55 - 0.25 + p.perk * 0.2, Math.cos(a) * 0.9);
        s.rotation.set(a * 1.3, a, 0.4);
      });
    },
  };
};

const wizard: Build = (kit, body) => {
  const robe = kit.skin(), gold = kit.skin(kit.recipe.accent), skin = kit.skin("#ffd9c0"), hair = kit.skin("#8a5230"), ink = kit.gloss(0x1b1024, 0.07);
  const torso = kit.group(body, [0, -0.82, 0]);
  kit.mesh(torso, turned_(kit, "robe", [[0, -0.56], [0.72, -0.52], [0.62, -0.3], [0.4, 0.2], [0.24, 0.42], [0, 0.45]]), robe);
  kit.mesh(torso, ring(kit, 0.5, 0.05), gold, [0, -0.1, 0]);
  const head = kit.group(body, [0, 0.05, 0]);
  kit.mesh(head, kit.ball(), skin, [0, 0, 0], [0.7, 0.64, 0.64]);
  kit.mesh(head, kit.ball(), hair, [0, 0.12, -0.14], [0.76, 0.66, 0.66]);
  for (const side of [-1, 1]) kit.mesh(head, kit.ball(), hair, [side * 0.63, -0.1, 0.04], [0.17, 0.34, 0.22]);
  const face = makeFace(kit, head, { gap: 0.25, y: -0.04, z: 0.61, mouthY: -0.3, mouthZ: 0.6, w: 0.1, h: 0.125, ink, spark: true, slide: 0.35 });
  for (const side of [-1, 1]) kit.mesh(head, kit.ball(), kit.flat(0xff8c8c, 0.4), [side * 0.43, -0.2, 0.47], [0.1, 0.06, 0.03], [0, side * 0.72, 0]);
  const hat = kit.group(head, [0, 0.42, -0.03]);
  kit.mesh(hat, turned_(kit, "brim", [[0, -0.04], [0.98, -0.07], [1.02, -0.02], [0.62, 0.07], [0, 0.1]]), robe);
  kit.mesh(hat, turned_(kit, "crown", [[0.62, 0.02], [0.5, 0.24], [0.33, 0.55], [0.18, 0.82], [0, 1.0]]), robe);
  kit.mesh(hat, ring(kit, 0.55, 0.06), gold, [0, 0.15, 0]);
  const tip = kit.mesh(hat, kit.geo("hat star", () => slab(star(5, 0.15, 0.068), 0.08)), kit.light(kit.recipe.accent, 1.5), [0.02, 0.98, 0.04]);
  const wand = kit.group(torso, [0.66, 0.06, 0.3]);
  kit.mesh(wand, rod(kit, 0.035, 0.78), kit.skin("#7a4a2a"), [0, 0.1, 0]);
  const wandStar = kit.mesh(wand, kit.geo("wand star", () => slab(star(5, 0.2, 0.09), 0.09)), kit.light(0xffd166, 1.9), [0, 0.58, 0]);
  kit.mesh(torso, kit.ball(), skin, [0.65, 0, 0.34], 0.13);
  kit.mesh(torso, kit.ball(), skin, [-0.55, -0.02, 0.32], 0.13);
  return {
    head, anchors: { top: 1.15, eyes: { y: -0.04, z: 0.72, gap: 0.25, size: 0.16 }, ears: { x: 0.74, y: -0.08 }, neck: { y: -0.62, z: 0.5 } },
    move(p, t) {
      face(p);
      hat.rotation.z = -0.08 + Math.sin(t * 1.2) * 0.035 - p.perk * 0.06 + (p.perk < 0 ? -p.perk * 0.28 : 0);
      tip.rotation.y = t * (0.6 + p.spin);
      wand.rotation.z = -0.18 + Math.sin(t * (1 + p.spin * 1.6)) * 0.12 * (1 + p.spin) - p.perk * 0.2;
      const k = p.shine * (0.9 + Math.abs(Math.sin(t * (2 + p.spin * 2))) * 0.25);
      wandStar.scale.set(k, k, k);
      wandStar.rotation.z = t * p.spin;
    },
  };
};

const drone: Build = (kit, body) => {
  const hull = kit.skin(), trim = kit.skin(kit.recipe.accent), steel = kit.gloss(0xb9c0d4, 0.22, 1), dark = kit.gloss(0x07080e, 0.05);
  const head = kit.group(body, [0, 0, 0]);
  kit.mesh(head, kit.ball(), hull, [0, 0, 0], 0.9);
  kit.mesh(head, ring(kit, 0.9, 0.025), steel, [0, 0, 0]);
  kit.mesh(head, kit.ball(), dark, [0, 0, 0.55], [0.54, 0.54, 0.44]);
  kit.mesh(head, ring(kit, 0.55, 0.085), steel, [0, 0, 0.74], 1, [Math.PI / 2, 0, 0]);
  const eye = kit.group(head, [0, 0, 0.98]);
  // one great eye: the iris is the whole expression
  const iris = kit.group(eye);
  kit.mesh(iris, kit.ball(), kit.light(kit.recipe.accent, 1.7), [0, 0, 0], [0.24, 0.24, 0.07]);
  kit.mesh(iris, kit.ball(), dark, [0, 0, 0.065], [0.09, 0.09, 0.03]);
  kit.mesh(iris, kit.ball(), kit.flat(0xffffff), [-0.09, 0.09, 0.09], 0.036);
  const happy = kit.arc(eye, 0.22, 0.055, Math.PI * 0.85, Math.PI / 2, kit.light(kit.recipe.accent, 1.8), [0, -0.07, 0.06]);
  const shut = kit.arc(eye, 0.22, 0.045, Math.PI * 0.8, -Math.PI / 2, kit.light(kit.recipe.accent, 1.2), [0, 0.1, 0.06]);
  const love = kit.mesh(eye, kit.geo("lens heart", () => slab(heart(0.24), 0.07)), kit.light(0xff4f8b, 1.5), [0, 0, 0.07]);
  const lids = [1, -1].map((side) => kit.mesh(eye, capsule(kit, 0.075, 0.62), hull, [0, side * 0.55, 0.0], 1, [0, 0, Math.PI / 2]));
  const wings = [-1, 1].map((side) => {
    const w = kit.group(head, [side * 0.98, 0, 0]);
    kit.mesh(w, kit.ball(), trim, [side * 0.12, 0, 0], [0.17, 0.42, 0.3]);
    kit.mesh(w, rod(kit, 0.022, 0.4), steel, [side * 0.18, 0.5, 0], 1, [0, 0, -side * 0.5]);
    kit.mesh(w, kit.ball(), kit.light(kit.recipe.accent, 1.8), [side * 0.29, 0.69, 0], 0.065);
    return w;
  });
  const halo = kit.mesh(body, ring(kit, 0.5, 0.035), kit.light(kit.recipe.accent, 1.5), [0, -1.14, 0]);
  return {
    head, anchors: { top: 0.9, eyes: { y: 0, z: 1.1, gap: 0.3, size: 0.2 }, ears: { x: 1.28, y: 0 }, neck: { y: -0.74, z: 0.7 } },
    move(p, t) {
      const closed = p.eyes === "closed";
      iris.visible = !closed && p.eyes !== "happy" && p.eyes !== "heart";
      happy.visible = p.eyes === "happy";
      shut.visible = closed;
      love.visible = p.eyes === "heart";
      const wide = p.eyes === "wide" ? 1.25 : p.eyes === "sad" ? 0.62 : 1;
      iris.scale.set(wide, wide * (p.eyes === "narrow" ? 0.45 : 1) * (1 - p.blink * 0.9) * (1 + p.talk * 0.3), 1);
      iris.position.set(p.look.x * 0.17, p.look.y * 0.15, 0);
      const cover = p.eyes === "narrow" ? 0.55 : p.eyes === "sad" ? 0.45 : p.blink;
      lids.forEach((l, i) => { const side = i ? -1 : 1; l.position.y = side * (0.5 - cover * 0.24); l.rotation.z = Math.PI / 2 + (p.eyes === "sad" ? 0.22 : 0); });
      wings.forEach((w, i) => { const side = i ? 1 : -1; w.rotation.z = side * (p.perk * 0.42 + Math.sin(t * 2 + i * 3) * 0.08 * (1 + p.spin)); });
      halo.rotation.set(Math.sin(t * 1.4) * 0.18, 0, Math.cos(t * 1.1) * 0.14);
      const k = p.shine * (0.9 + Math.sin(t * (2 + p.spin * 3)) * 0.1);
      halo.scale.set(k, k, k);
    },
  };
};

export const CHARACTERS: Record<Kind, Build> = { robo, cat, sprite, crystal, wizard, drone };

/** Puts an accessory on a character's head, where it moves with it. */
export function wear(kit: Kit, c: Character, what: Accessory) {
  const { anchors: a, head } = c, accent = kit.skin(kit.recipe.accent);
  if (what === "headphones") {
    kit.arc(head, a.ears.x + 0.04, 0.07, Math.PI, Math.PI / 2, kit.gloss(0x23253a, 0.3, 0.4), [0, a.ears.y, 0]);
    for (const side of [-1, 1]) {
      kit.mesh(head, rod(kit, 0.26, 0.2), accent, [side * (a.ears.x + 0.06), a.ears.y, 0], 1, [0, 0, Math.PI / 2]);
      kit.mesh(head, kit.ball(), kit.gloss(0x23253a, 0.4), [side * (a.ears.x - 0.04), a.ears.y, 0], [0.1, 0.3, 0.3]);
    }
  } else if (what === "glasses") {
    const frame = kit.gloss(0x1a1a28, 0.2, 0.6), r = a.eyes.size + 0.04;
    for (const side of [-1, 1]) {
      kit.mesh(head, ring(kit, r, 0.028), frame, [side * (r + 0.04), a.eyes.y, a.eyes.z + 0.06], 1, [Math.PI / 2, 0, 0]);
      kit.mesh(head, kit.ball(), kit.flat(0xbfe6ff, 0.14), [side * (r + 0.04), a.eyes.y, a.eyes.z + 0.05], [r, r, 0.02]);
    }
    kit.mesh(head, rod(kit, 0.026, 0.1), frame, [0, a.eyes.y + 0.04, a.eyes.z + 0.06], 1, [0, 0, Math.PI / 2]);
  } else if (what === "crown") {
    const gold = kit.gloss(0xffcb47, 0.2, 1), g = kit.group(head, [0, a.top + 0.05, 0]);
    g.rotation.z = -0.14;
    kit.mesh(g, ring(kit, 0.34, 0.065), gold, [0, 0, 0]);
    for (let i = 0; i < 5; i++) {
      const at = (i / 5) * Math.PI * 2;
      kit.mesh(g, cone(kit, 0.09, 0.28), gold, [Math.sin(at) * 0.34, 0.17, Math.cos(at) * 0.34]);
      kit.mesh(g, kit.ball(), kit.light(kit.recipe.accent, 1.4), [Math.sin(at) * 0.34, 0.33, Math.cos(at) * 0.34], 0.045);
    }
  } else if (what === "halo") {
    kit.mesh(head, ring(kit, 0.46, 0.05), kit.light(0xffe08a, 1.8), [0, a.top + 0.34, 0], 1, [0.28, 0, -0.1]);
  } else if (what === "bow") {
    const g = kit.group(head, [0, a.neck.y - head.position.y, a.neck.z]);
    for (const side of [-1, 1]) kit.mesh(g, cone(kit, 0.16, 0.32), accent, [side * 0.17, 0, 0], [1, 1, 0.55], [0, 0, side * Math.PI / 2]);
    kit.mesh(g, kit.ball(), accent, [0, 0, 0.02], 0.09);
  } else if (what === "flower") {
    const g = kit.group(head, [-a.ears.x * 0.62, a.top * 0.72, a.eyes.z * 0.52]);
    for (let i = 0; i < 6; i++) {
      const at = (i / 6) * Math.PI * 2;
      kit.mesh(g, kit.ball(), accent, [Math.cos(at) * 0.15, Math.sin(at) * 0.15, 0], [0.12, 0.12, 0.06]);
    }
    kit.mesh(g, kit.ball(), kit.gloss(0xffd166, 0.3), [0, 0, 0.06], 0.09);
  }
}

