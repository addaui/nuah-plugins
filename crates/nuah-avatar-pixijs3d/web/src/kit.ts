// SPDX-License-Identifier: Apache-2.0
/** The pieces characters are made of: materials of a finish, a face that can change its mind, and the props that show a state. */
import { CapsuleGeometry, Container3D, FlatMaterial, Material3D, Mesh3D, SphereGeometry, TorusGeometry, ConeGeometry, CubeGeometry, type BaseMaterial3D, type Geometry3D } from "@pixi/3d";
import { ToonMaterial } from "@pixi/3d/extras";
import { Color } from "pixi.js";
import type { Moment, Pose, Prop } from "./pose.ts";
import type { Recipe } from "./recipe.ts";
import { gear, heart, slab, star } from "./shapes.ts";

type V = [number, number, number];
export const mix = (a: string | number, b: string | number, t: number): number => {
  const x = new Color(a).toNumber(), y = new Color(b).toNumber();
  const part = (shift: number) => Math.round(((x >> shift) & 255) * (1 - t) + ((y >> shift) & 255) * t) << shift;
  return part(16) | part(8) | part(0);
};

export interface Kit {
  recipe: Recipe;
  /** The material of the character's chosen finish, in a colour. */
  skin(color?: string | number): BaseMaterial3D;
  /** Smooth and dark or bright, whatever the finish: screens, pupils, buttons. */
  gloss(color: string | number, roughness?: number, metallic?: number): BaseMaterial3D;
  /** Light of its own, which the glow picks up. */
  light(color: string | number, strength?: number): BaseMaterial3D;
  /** A drop of water. */
  water(): BaseMaterial3D;
  /** Unshaded colour. */
  flat(color: string | number, alpha?: number): BaseMaterial3D;
  geo<T extends Geometry3D>(key: string, make: () => T): T;
  /** Frees every shape and material this kit made, which a scene's own destruction leaves alone. */
  destroy(): void;
  ball(): Geometry3D;
  mesh(parent: Container3D, geometry: Geometry3D, material: BaseMaterial3D, at?: V, scale?: V | number, rotate?: V): Mesh3D;
  group(parent: Container3D, at?: V): Container3D;
  /** Part of a ring seen from the front, centred on `towards` (radians; up is half pi). */
  arc(parent: Container3D, radius: number, tube: number, length: number, towards: number, material: BaseMaterial3D, at?: V): Container3D;
}

export function makeKit(recipe: Recipe): Kit {
  const shapes = new Map<string, Geometry3D>(), materials = new Map<string, BaseMaterial3D>();
  const once = (key: string, make: () => BaseMaterial3D) => materials.get(key) ?? materials.set(key, make()).get(key)!;
  const kit: Kit = {
    recipe,
    skin(color = recipe.color) {
      return once(`skin ${color}`, () => {
        switch (recipe.finish) {
          case "soft": return new Material3D({ baseColor: color, roughness: 0.82, sheen: { color: mix(color, 0xffffff, 0.5), roughness: 0.45 } });
          case "toon": return new ToonMaterial({ baseColor: color, bands: 3, rimIntensity: 0.35, outline: true });
          case "metal": return new Material3D({ baseColor: color, metallic: 0.95, roughness: 0.26 });
          case "glass": return new Material3D({ baseColor: mix(color, 0xffffff, 0.25), roughness: 0.06, ior: 1.45, transmission: { factor: 0.82, thickness: 0.7 }, emissive: { color, strength: 0.12 } });
          case "holo": return new Material3D({ baseColor: color, alpha: 0.42, alphaMode: "blend", roughness: 0.3, emissive: { color, strength: 0.75 } });
          default: return new Material3D({ baseColor: color, roughness: 0.24, clearcoat: { factor: 1, roughness: 0.12 } });
        }
      });
    },
    gloss: (color, roughness = 0.12, metallic = 0) => once(`gloss ${color} ${roughness} ${metallic}`, () => new Material3D({ baseColor: color, roughness, metallic })),
    light: (color, strength = 1.7) => once(`light ${color} ${strength}`, () => new Material3D({ baseColor: 0x000000, roughness: 1, emissive: { color, strength: recipe.glow ? strength : Math.min(strength, 1) } })),
    water: () => once("water", () => new Material3D({ baseColor: 0x8fd3ff, roughness: 0.08, emissive: { color: 0x2a8fe0, strength: 0.5 } })),
    flat: (color, alpha = 1) => once(`flat ${color} ${alpha}`, () => new FlatMaterial({ baseColor: color, alpha, alphaMode: alpha < 1 ? "blend" : "opaque", doubleSided: true })),
    geo: <T extends Geometry3D>(key: string, make: () => T) => (shapes.get(key) ?? shapes.set(key, make()).get(key)!) as T,
    destroy() {
      for (const m of materials.values()) m.destroy();
      for (const g of shapes.values()) g.destroy();
      materials.clear();
      shapes.clear();
    },
    ball: () => kit.geo("ball", () => new SphereGeometry({ radius: 1, widthSegments: 40, heightSegments: 28 })),
    mesh(parent, geometry, material, at = [0, 0, 0], scale = 1, rotate) {
      const m = new Mesh3D({ geometry, material });
      m.position.set(...at);
      if (typeof scale === "number") m.scale.set(scale, scale, scale);
      else m.scale.set(...scale);
      if (rotate) m.rotation.set(...rotate);
      parent.addChild(m);
      return m;
    },
    group(parent, at = [0, 0, 0]) {
      const g = new Container3D();
      g.position.set(...at);
      parent.addChild(g);
      return g;
    },
    arc(parent, radius, tube, length, towards, material, at = [0, 0, 0]) {
      const g = kit.group(parent, at);
      g.rotation.z = towards + length / 2;
      kit.mesh(g, kit.geo(`arc ${radius} ${tube} ${length}`, () => new TorusGeometry({ radius, tube, arc: length, radialSegments: 10, tubularSegments: 36 })), material, [0, 0, 0], 1, [Math.PI / 2, 0, 0]);
      // round ends
      for (const a of [0, -length]) kit.mesh(g, kit.ball(), material, [Math.cos(a) * radius, Math.sin(a) * radius, 0], tube);
      return g;
    },
  };
  return kit;
}

export interface FaceStyle {
  /** Where each eye sits: half the distance between them, height, and depth. */
  gap: number; y: number; z: number; mouthY: number; mouthZ: number;
  /** Size of an open eye. */
  w: number; h: number;
  ink: BaseMaterial3D;
  /** A small white spot in each eye, for eyes of a creature rather than a screen. */
  spark?: boolean;
  /** How far the eyes slide towards what they look at. */
  slide?: number;
}

/** Eyes and a mouth that take the shape a pose asks for. */
export function makeFace(kit: Kit, parent: Container3D, f: FaceStyle) {
  const root = kit.group(parent);
  const line = f.w * 0.34;
  const eyes = [-1, 1].map((side) => {
    const g = kit.group(root, [side * f.gap, f.y, f.z]);
    // the two eyes turn a little outward, as on a round head
    g.rotation.y = side * Math.atan2(f.gap, Math.max(0.2, f.z)) * 0.7;
    const open = kit.group(g);
    kit.mesh(open, kit.ball(), f.ink, [0, 0, 0], [f.w, f.h, f.w * 0.45]);
    if (f.spark) {
      const white = kit.flat(0xffffff);
      kit.mesh(open, kit.ball(), white, [-f.w * 0.28, f.h * 0.32, f.w * 0.42], f.w * 0.26);
      kit.mesh(open, kit.ball(), white, [f.w * 0.3, -f.h * 0.3, f.w * 0.4], f.w * 0.12);
    }
    const closed = kit.arc(g, f.w * 0.9, line, Math.PI * 0.8, -Math.PI / 2, f.ink, [0, f.w * 0.4, f.w * 0.2]);
    const happy = kit.arc(g, f.w * 0.95, line, Math.PI * 0.85, Math.PI / 2, f.ink, [0, -f.w * 0.35, f.w * 0.2]);
    const love = kit.mesh(g, kit.geo(`heart ${f.w}`, () => slab(heart(f.w * 1.35), f.w * 0.4)), kit.light(0xff4f8b, 1.3), [0, 0, f.w * 0.3]);
    const brow = kit.mesh(g, kit.geo(`brow ${f.w}`, () => new CapsuleGeometry({ radius: line * 0.8, height: f.w * 1.5 })), f.ink, [0, f.h * 1.25, f.w * 0.2], 1, [0, 0, Math.PI / 2 - side * 0.45]);
    return { g, open, closed, happy, love, brow };
  });
  const m = kit.group(root, [0, f.mouthY, f.mouthZ]);
  const r = f.w * 0.85;
  const mouths = {
    smile: kit.arc(m, r, line * 0.75, Math.PI * 0.62, -Math.PI / 2, f.ink, [0, r * 0.55, 0]),
    grin: kit.group(m),
    open: kit.group(m),
    flat: kit.group(m),
    sad: kit.arc(m, r, line * 0.75, Math.PI * 0.6, Math.PI / 2, f.ink, [0, -r * 0.9, 0]),
    o: kit.group(m),
  };
  const half = Array.from({ length: 17 }, (_, i): [number, number] => [Math.cos(Math.PI + (i / 16) * Math.PI) * r * 0.95, Math.sin(Math.PI + (i / 16) * Math.PI) * r * 0.9]);
  kit.mesh(mouths.grin, kit.geo(`grin ${r}`, () => slab(half, f.w * 0.3, [0, -r * 0.35])), f.ink, [0, r * 0.3, 0]);
  const opening = kit.mesh(mouths.open, kit.ball(), f.ink, [0, 0, 0], [r * 0.5, r * 0.45, f.w * 0.2]);
  kit.mesh(mouths.flat, kit.geo(`flat ${r}`, () => new CapsuleGeometry({ radius: line * 0.75, height: r * 0.85 })), f.ink, [0, 0, 0], 1, [0, 0, Math.PI / 2]);
  kit.mesh(mouths.o, kit.ball(), f.ink, [0, 0, 0], [r * 0.28, r * 0.32, f.w * 0.2]);
  return (p: Pose) => {
    const slide = f.slide ?? 0.4;
    root.position.set(p.look.x * f.w * slide, p.look.y * f.w * slide, 0);
    for (const e of eyes) {
      const shut = p.eyes === "closed" || (p.blink > 0.82 && p.eyes !== "happy" && p.eyes !== "heart");
      e.open.visible = !shut && p.eyes !== "happy" && p.eyes !== "heart";
      e.closed.visible = shut;
      e.happy.visible = p.eyes === "happy";
      e.love.visible = p.eyes === "heart";
      e.brow.visible = p.eyes === "sad";
      const wide = p.eyes === "wide" ? 1.18 : p.eyes === "sad" ? 0.82 : 1;
      const tall = (p.eyes === "narrow" ? 0.48 : wide) * (1 - p.blink * 0.9);
      e.open.scale.set(wide, Math.max(0.08, tall), 1);
    }
    for (const [name, g] of Object.entries(mouths)) g.visible = name === p.mouth;
    opening.scale.set(r * (0.38 + p.talk * 0.2), r * (0.14 + p.talk * 0.6), f.w * 0.2);
  };
}

/** Everything that appears around a character to say what it is doing. Each is built the first time it is wanted. */
export function makeProps(kit: Kit, parent: Container3D) {
  const accent = kit.recipe.accent;
  const made = new Map<Prop, { g: Container3D; move(p: Pose, m: Moment, t: number, s: number): void }>();
  const build: Record<Prop, () => (p: Pose, m: Moment, t: number, s: number) => void> = {
    dots: () => {
      const g = last!;
      const dots = [0, 1, 2].map((i) => kit.mesh(g, kit.ball(), kit.light(mix(accent, 0xffffff, 0.35), 1.8), [0.72 + i * 0.27, 0.92 + i * 0.16, 0.4], 0.07 + i * 0.025));
      return (_p, _m, t) => dots.forEach((d, i) => { const k = Math.max(0, Math.sin(t * 4 - i * 0.9)); d.position.y = 0.9 + i * 0.17 + k * 0.1; });
    },
    gear: () => {
      const g = last!;
      const big = kit.mesh(g, kit.geo("gear", () => slab(gear(9, 0.27, 0.2), 0.1)), kit.gloss(mix(accent, 0xffffff, 0.2), 0.25, 0.8), [1.02, -0.72, 0.75]);
      kit.mesh(big, kit.ball(), kit.gloss(0x14141f), [0, 0, 0.05], [0.08, 0.08, 0.05]);
      const small = kit.mesh(g, kit.geo("gear small", () => slab(gear(7, 0.17, 0.12), 0.08)), kit.gloss(0xd7dbe8, 0.3, 0.8), [0.72, -1.02, 0.75]);
      return (_p, _m, t) => { big.rotation.z = t * 2.4; small.rotation.z = -t * 3.8 + 0.2; };
    },
    pencil: () => {
      const g = last!;
      const pen = kit.group(g, [0.8, -0.8, 0.95]);
      kit.mesh(pen, kit.geo("shaft", () => new CapsuleGeometry({ radius: 0.075, height: 0.5 })), kit.gloss(0xffc93c, 0.35), [0, 0.1, 0]);
      kit.mesh(pen, kit.geo("tip", () => new ConeGeometry({ radius: 0.075, height: 0.18 })), kit.gloss(0xf0cfa0, 0.7), [0, -0.3, 0], 1, [Math.PI, 0, 0]);
      kit.mesh(pen, kit.ball(), kit.gloss(0xff6fa5, 0.4), [0, 0.43, 0], 0.08);
      const ink = [0, 1, 2, 3, 4].map((i) => kit.mesh(g, kit.ball(), kit.light(accent, 1.6), [0.25 + i * 0.13, -1.14, 0.95], 0.032));
      return (_p, _m, t) => {
        const x = Math.sin(t * 8.4);
        pen.position.set(0.62 + ((t * 0.35) % 1) * 0.4, -0.76 + Math.abs(x) * 0.05, 0.95);
        pen.rotation.z = -0.65 + x * 0.12;
        ink.forEach((d, i) => { d.visible = (t * 4) % 6 > i; });
      };
    },
    question: () => {
      const g = last!;
      const q = kit.group(g, [0.98, 0.86, 0.55]);
      const gold = kit.light(0xffc238, 1.5);
      kit.arc(q, 0.14, 0.05, Math.PI * 1.45, Math.PI * 0.3, gold, [0, 0.14, 0]);
      kit.mesh(q, kit.geo("stem", () => new CapsuleGeometry({ radius: 0.05, height: 0.08 })), gold, [0, -0.06, 0]);
      kit.mesh(q, kit.ball(), gold, [0, -0.24, 0], 0.062);
      return (_p, _m, t) => { q.rotation.z = Math.sin(t * 3) * 0.18; const k = 1 + Math.abs(Math.sin(t * 2.6)) * 0.18; q.scale.set(k, k, k); };
    },
    confetti: () => {
      const g = last!;
      const colours = [0xff6fa5, 0xffd166, 0x5ee6a8, 0x4cc9f0, 0x8b7cff];
      const bits = Array.from({ length: 34 }, (_, i) => {
        const a = i * 2.39996, speed = 1.1 + ((i * 7) % 10) / 9;
        return { a, speed, mesh: kit.mesh(g, kit.geo("bit", () => new CubeGeometry()), kit.light(colours[i % colours.length]!, 1.1), [0, 0, 0], [0.11, 0.06, 0.015]) };
      });
      const stars = [-1, 1].map((side) => kit.mesh(g, kit.geo("star", () => slab(star(5, 0.17, 0.075), 0.06)), kit.light(0xffd166, 1.7), [side * 1.05, 0.7, 0.5]));
      return (_p, m, t, s) => {
        const burst = m.animate ? (s % 2.6) : 0.55;
        bits.forEach((b, i) => {
          b.mesh.visible = burst < 1.8;
          b.mesh.position.set(Math.cos(b.a) * b.speed * burst, Math.sin(b.a) * b.speed * burst * 0.8 + burst * 0.9 - burst * burst * 0.95, 0.5 + Math.sin(i) * 0.4);
          b.mesh.rotation.set(t * 5 + i, t * 3 + i * 2, i);
        });
        stars.forEach((st, i) => { st.rotation.y = Math.sin(t * 3 + i) * 0.7; const k = Math.min(1, s * 4) * (0.8 + Math.abs(Math.sin(t * 5 + i * 2)) * 0.35); st.scale.set(k, k, k); });
      };
    },
    drop: () => {
      const g = last!;
      const water = kit.water();
      const d = kit.group(g, [0.88, 0.55, 0.75]);
      kit.mesh(d, kit.ball(), water, [0, 0, 0], 0.11);
      kit.mesh(d, kit.geo("tear", () => new ConeGeometry({ radius: 0.104, height: 0.2 })), water, [0, 0.12, 0]);
      return (_p, m, _t, s) => { const fall = m.animate ? (s % 1.5) / 1.5 : 0.2; d.position.y = 0.72 - fall * fall * 0.55; const k = fall > 0.92 ? (1 - fall) * 12 : 1; d.scale.set(k, k, k); };
    },
    zzz: () => {
      const g = last!;
      const z: [number, number][] = [[-0.5, 0.5], [0.5, 0.5], [0.5, 0.28], [-0.1, -0.26], [0.5, -0.26], [0.5, -0.5], [-0.5, -0.5], [-0.5, -0.28], [0.1, 0.26], [-0.5, 0.26]];
      // a Z is not seen whole from its middle, so it is three bars
      const letters = [0, 1, 2].map(() => {
        const l = kit.group(g);
        const ink = kit.light(0xb8c2ff, 1.4);
        const bar = kit.geo("zbar", () => slab([[-0.5, -0.12], [0.5, -0.12], [0.5, 0.12], [-0.5, 0.12]], 0.2));
        kit.mesh(l, bar, ink, [0, 0.4, 0]);
        kit.mesh(l, bar, ink, [0, -0.4, 0]);
        kit.mesh(l, bar, ink, [0, 0, 0], [1.2, 1, 1], [0, 0, Math.atan2(z[2]![1] - z[3]![1] + 0.2, 0.9)]);
        return l;
      });
      return (_p, m, t) => letters.forEach((l, i) => {
        const k = m.animate ? (t * 0.35 + i / 3) % 1 : 0.2 + i * 0.3;
        l.position.set(0.7 + k * 0.55 + Math.sin(k * 6) * 0.08, 0.55 + k * 0.75, 0.6);
        const size = (0.1 + k * 0.17) * (k > 0.85 ? (1 - k) / 0.15 : 1);
        l.scale.set(size, size, size);
      });
    },
    waves: () => {
      const g = last!;
      const arcs = [-1, 1].flatMap((side) => [0, 1, 2].map((i) => ({ side, i, a: kit.arc(g, 0.17 + i * 0.14, 0.026, Math.PI * 0.55, side > 0 ? 0 : Math.PI, kit.light(accent, 1.5), [side * 1.0, 0.1, 0.4]) })));
      return (p, m, t) => arcs.forEach(({ side, i, a }) => {
        // sound comes in while listening and goes out while speaking
        const talking = p.mouth === "open";
        const phase = ((talking ? t * 2.2 : -t * 1.8) % 1 + 1) % 1;
        a.visible = (talking || side < 0) && (!m.animate || Math.abs(phase * 3 - i) < 1.3);
      });
    },
    heart: () => {
      const g = last!;
      const h = kit.mesh(g, kit.geo("big heart", () => slab(heart(0.2), 0.12)), kit.light(0xff4f8b, 1.4), [0.9, 0.7, 0.7]);
      return (_p, m) => {
        const age = m.events.find((e) => e.name === "poke")?.age ?? 0;
        h.position.y = 0.55 + age * 0.75;
        const k = Math.min(1, age * 6) * (1 - Math.max(0, age - 0.55) * 2.6);
        h.scale.set(Math.max(0.01, k), Math.max(0.01, k), Math.max(0.01, k));
        h.rotation.y = Math.sin(age * 9) * 0.5;
      };
    },
  };
  let last: Container3D | null = null;
  return (p: Pose, m: Moment) => {
    for (const name of p.props) {
      if (made.has(name)) continue;
      last = kit.group(parent);
      made.set(name, { g: last, move: build[name]() });
    }
    const t = m.animate ? m.time : 1.2, s = m.animate ? m.since : 1.2;
    for (const [name, prop] of made) {
      prop.g.visible = p.props.includes(name);
      if (prop.g.visible) prop.move(p, m, t, s);
    }
  };
}
