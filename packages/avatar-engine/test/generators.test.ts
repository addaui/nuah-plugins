// @vitest-environment jsdom
// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it, vi } from "vitest";
// @ts-expect-error a Browser module of a plugin, plain JavaScript
import * as bots from "../../../crates/nuah-avatar-pixelbot/browser/index.js";
// @ts-expect-error a Browser module of a plugin, plain JavaScript
import * as orbs from "../../../crates/nuah-avatar-orb/browser/index.js";
// @ts-expect-error a Browser module of a plugin, plain JavaScript
import * as uploads from "../../../crates/nuah-avatar-upload/browser/index.js";
// @ts-expect-error a Browser module of a plugin, plain JavaScript
import * as scenes from "../../../crates/nuah-avatar-scene/browser/index.js";
import example from "../../../crates/nuah-avatar-scene/browser/example.json";
import showcase from "../../../crates/nuah-avatar-scene/presets/lumen-moon-fox.json";
import { loadGenerators, STATES, type Controls, type Frame, type Generator } from "../src/engine.js";

/** A canvas context that accepts every call, and counts them. */
function paper() {
  const calls: string[] = [];
  const g: Record<string, unknown> = new Proxy({}, {
    get: (store: Record<string, unknown>, key: string) => (key in store ? store[key] : (...args: unknown[]) => {
      if (args.some((a) => typeof a === "number" && !Number.isFinite(a))) throw new Error(`${key} got a number that is not one`);
      calls.push(key);
      return { addColorStop: () => {} };
    }),
    set: (store: Record<string, unknown>, key: string, v) => { store[key] = v; return true; },
  });
  return { g: g as unknown as CanvasRenderingContext2D, calls };
}
const frame = (g: Generator, state: Frame["state"], animate: boolean): Frame => ({
  settings: g.initial("Scout"), state, asked: state, time: 12.3, since: 0.3, look: animate ? { x: 0.5, y: -0.5 } : null, energy: 0.5, lang: "en",
  size: 96, width: 96, height: 96, dpr: 2, animate, events: [{ name: "poke", age: 0.1 }],
});

HTMLCanvasElement.prototype.getContext = vi.fn(function (this: HTMLCanvasElement, kind: string) { return kind === "2d" ? paper().g : null; }) as never;
vi.stubGlobal("Path2D", class {});

const all = async (): Promise<Generator[]> => [...bots.generators(), ...orbs.generators(), ...uploads.generators(), scenes.generatorOf(example)];

describe("every avatar generator", () => {
  it("draws every state, moving and still, and makes the same start from the same seed", async () => {
    for (const g of await all()) {
      expect(g.initial("a")).toEqual(g.initial("a"));
      expect(g.states).toContain("idle");
      for (const state of STATES) for (const animate of [true, false]) {
        const { g: ctx, calls } = paper();
        g.draw!(ctx, frame(g, state, animate));
        expect(calls.length, `${g.id} draws ${state}`).toBeGreaterThan(0);
      }
      if (g.random) expect(typeof g.random("x")).toBe("object");
    }
  });
  it("builds its own editor and takes it away again", async () => {
    for (const g of await all()) {
      if (!g.builder) continue;
      const el = document.createElement("div");
      let fields = 0;
      const ui: Controls = { colour: () => { fields++; return { set: () => {}, destroy: () => { fields--; } }; } };
      const made = g.builder(el, { settings: g.initial("a"), onChange: () => {}, lang: "ar", ui });
      expect(el.childElementCount).toBeGreaterThan(0);
      made.destroy();
      expect(el.childElementCount).toBe(0);
      expect(fields, `${g.id} takes its colour fields away`).toBe(0);
    }
  });
  it("pixel bots are 42 by 42, mirrored, with two eyes", () => {
    for (let n = 0; n < 300; n++) {
      const art = bots.faceArt(`seed-${n}`);
      expect(art.pixels).toHaveLength(42 * 42);
      expect(art.eyes).toHaveLength(2);
      for (let y = 0; y < 42; y++) for (let x = 0; x < 21; x++) expect(art.pixels[y * 42 + x]).toBe(art.pixels[y * 42 + 41 - x]);
    }
  });
  it("a scene pack hides and changes layers by state", () => {
    expect(scenes.inState({ only: ["asleep"] }, "idle")).toBeNull();
    expect(scenes.inState({ except: ["asleep"] }, "asleep")).toBeNull();
    expect(scenes.inState({ x: 1, when: { thinking: { x: 2 } } }, "thinking").x).toBe(2);
    expect(scenes.wave("blink", 0.5)).toBe(0);
    expect(scenes.wave("sine", 0.5)).toBe(1);
  });
  it("keeps its figure above a caption", async () => {
    for (const g of await all()) for (const inset of [0, 0.24]) {
      const { g: ctx, calls } = paper();
      g.draw!(ctx, { ...frame(g, "idle", true), width: 160, height: 200, inset });
      expect(calls.length).toBeGreaterThan(0);
    }
  });
  it("a scene pack takes any colour a person picks, and says what its choices make", () => {
    const pack = scenes.generatorOf(example, { added: 5 });
    expect(pack.added).toBe(5);
    expect(pack.variations).toBe((example.options as { choices: string[] }[]).reduce((n, o) => n * o.choices.length, 1));
    let picked: Record<string, unknown> = {};
    const fields: { custom?: unknown; onChange(v: string): void }[] = [];
    pack.builder(document.createElement("div"), { settings: pack.initial("a"), onChange: (s: Record<string, unknown>) => { picked = s; }, lang: "en", ui: { colour: (_el: HTMLElement, f: never) => { fields.push(f); return { set: () => {}, destroy: () => {} }; } } });
    expect(fields[0]!.custom).toBe(true);
    fields[0]!.onChange("#123456");
    expect(picked[(example.options as { key: string }[])[0]!.key]).toBe("#123456");
  });
  it("an installed pack can be taken away, and updated under its own id", async () => {
    const calls: [string, unknown][] = [];
    const host = { call: async (op: string, input: object) => { calls.push([op, input]); return op === "avatarscene.list" ? { packs: [example] } : {}; } };
    await scenes.generatorOf(example, { added: 1, host }).installed.remove();
    expect(calls).toEqual([["avatarscene.remove", { id: example.id }]]);
    expect(scenes.generatorOf(example).installed, "a preset cannot be changed").toBeFalsy();
    const el = document.createElement("div");
    let done = false;
    const made = scenes.manage(el, host, () => {}, "en", { id: example.id, source: JSON.stringify({ ...example, id: "renamed" }), done: () => { done = true; } });
    expect(el.querySelector("input")!.value).toBe(example.name);
    [...el.querySelectorAll("button")].find((b) => b.textContent === "Update")!.click();
    await vi.waitFor(() => expect(done).toBe(true));
    expect((calls.find(([op]) => op === "avatarscene.install")![1] as { pack: { id: string } }).pack.id).toBe(example.id);
    made.destroy();
  });
  it("the showcase preset acts out every state and stays within a pack's limits", () => {
    const fox = scenes.generatorOf(showcase);
    const drawn = new Set(STATES.map((state) => {
      const shown = (showcase.layers as object[]).map((l) => scenes.inState(l, state)).filter(Boolean);
      const { g: ctx, calls } = paper();
      fox.draw!(ctx, { ...frame(fox, state, true), settings: fox.initial("a") });
      expect(calls.length).toBeGreaterThan(100);
      return JSON.stringify(shown);
    }));
    expect(drawn.size, "no two states look alike").toBe(STATES.length);
    expect(showcase.layers.length).toBeLessThanOrEqual(120);
    expect(JSON.stringify(showcase).length).toBeLessThanOrEqual(48000);
  });
  it("reads a pack out of what an agent answered", () => {
    expect(scenes.readPack("Here it is:\n```json\n{\"id\": \"x\", \"name\": \"X\"}\n```")).toEqual({ id: "x", name: "X" });
    expect(scenes.readPack("not yet {")).toBeNull();
    expect(scenes.readPack("[1]")).toBeNull();
  });
  it("an orb's hue survives the colour field", () => {
    for (let hue = 0; hue < 360; hue += 7) expect(Math.abs(((orbs.hueOfHex(orbs.hexOfHue(hue)) - hue + 540) % 360) - 180)).toBeLessThanOrEqual(1);
  });
  it("loading keeps what works and leaves out a module that fails", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const got = await loadGenerators(
      [{ plugin: "a", point: "avatars.generator", url: "bots" }, { plugin: "b", point: "avatars.generator", url: "broken" }, { plugin: "c", point: "editor.element", url: "other" }],
      { call: async () => ({}) }, async (url) => { if (url !== "bots") throw new Error("no"); return bots; });
    expect(got.generators.map((g) => g.id)).toEqual(["pixelbot"]);
  });
});
