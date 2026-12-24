// SPDX-License-Identifier: Apache-2.0
/**
 * 3D characters on PixiJS 3D (Numas ADR 0163): a generator for @nuah/avatars. This file is small; the renderer and the libraries are
 * loaded the first time a 3D avatar is shown.
 */
import { builder } from "./builder.ts";
import { ACCESSORIES, BACKDROPS, FINISHES, KINDS, STARTS, SWATCHES, initial, random, recipeOf } from "./recipe.ts";
import { words } from "./words.ts";
import type { Moment } from "./pose.ts";

type Stage = typeof import("./stage.ts");
let stage: Stage | null = null;
const load = async (): Promise<Stage> => (stage ??= await import("./stage.ts"));

interface Frame extends Moment { settings: Record<string, unknown>; width: number; height: number; dpr: number; inset?: number }

export function generators() {
  return [{
    id: "pixi3d", order: 25,
    title: { en: "3D characters", ar: "شخصيات ثلاثية الأبعاد" },
    description: { en: "Little characters drawn live in 3D with PixiJS 3D", ar: "شخصيات صغيرة تُرسم حيّة بالأبعاد الثلاثة عبر PixiJS 3D" },
    states: ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"],
    initial: (seed: string) => ({ ...initial(seed) }),
    random: (_seed: string, current?: Record<string, unknown>) => ({ ...random(Math.random, current ? recipeOf(current).kind : undefined) }),
    dimension: "3d",
    // one character's looks from the choices offered: materials, two colours, what it wears, backdrops, glow
    variations: FINISHES.length * SWATCHES.length * SWATCHES.length * ACCESSORIES.length * Object.keys(BACKDROPS).length * 2,
    characters: KINDS.map((kind) => ({ key: kind, title: { en: words("en").kind[kind], ar: words("ar").kind[kind] }, settings: () => ({ kind, ...STARTS[kind] }) })),
    characterOf: (settings: Record<string, unknown>) => recipeOf(settings).kind,
    builder: (el: HTMLElement, props: Parameters<typeof builder>[1]) => builder(el, props, load),
    prepare: async () => { await (await load()).ready(); },
    draw(g: CanvasRenderingContext2D, f: Frame) { stage?.draw(g, f.settings, f, f.width, f.height, f.dpr, f.inset ?? 0); },
  }];
}
