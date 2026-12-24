// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { test } from "node:test";
import { pose, type Moment } from "../src/pose.ts";
import { ACCESSORIES, BACKDROPS, FINISHES, KINDS, initial, random, recipeOf } from "../src/recipe.ts";
import { own, wholes, write } from "../src/uniforms.ts";

const at = (state: string, more: Partial<Moment> = {}): Moment => ({ state, time: 3.3, since: 2, energy: 0, animate: true, look: null, events: [], ...more });
const STATES = ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"];

test("anything saved becomes a whole recipe", () => {
  assert.deepEqual(recipeOf({}), recipeOf({ kind: "dragon", finish: 7, color: "red; }", glow: "yes" }));
  assert.equal(recipeOf({ kind: "cat" }).finish, "soft");
  assert.equal(recipeOf({ kind: "cat", color: "#AABBCC" }).color, "#aabbcc");
});

test("a seed always gives the same character, and rolls stay within what exists", () => {
  assert.deepEqual(initial("Maya"), initial("Maya"));
  let n = 0;
  for (let i = 0; i < 200; i++) {
    const r = random(() => ((n += 0.6180339887) % 1));
    assert.ok(KINDS.includes(r.kind) && FINISHES.includes(r.finish) && ACCESSORIES.includes(r.accessory) && r.backdrop in BACKDROPS);
    assert.deepEqual(recipeOf({ ...r }), r);
  }
});

test("each state looks different from the others", () => {
  const seen = new Set(STATES.map((s) => { const p = pose(at(s)); return `${p.eyes} ${p.mouth} ${p.props.join()}`; }));
  assert.equal(seen.size, STATES.length);
});

test("a character looks at the pointer, and up on screen is up", () => {
  assert.deepEqual(pose(at("idle", { look: { x: 1, y: -1 } })).look, { x: 1, y: 1 });
});

test("a still does not depend on the clock", () => {
  for (const s of STATES) assert.deepEqual(pose(at(s, { animate: false, time: 1 })), pose(at(s, { animate: false, time: 900, since: 40 })));
});

test("a poke wins hearts for a moment, even asleep", () => {
  const poked = pose(at("asleep", { events: [{ name: "poke", age: 0.2 }] }));
  assert.equal(poked.eyes, "heart");
  assert.ok(poked.props.includes("heart") && !poked.props.includes("zzz"));
  assert.equal(pose(at("asleep", { events: [{ name: "poke", age: 1.2 }] })).eyes, "closed");
});

test("PixiJS 3D's own uniforms are written where a uniform buffer expects them", () => {
  const matrix = { elements: Float32Array.from({ length: 9 }, (_, i) => i + 1) };
  const out = new Float32Array(12);
  write(out, 0, own({ type: "mat3x3<f32>", value: matrix })!(matrix));
  assert.deepEqual([...out], [1, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0]);
  assert.deepEqual(own({ type: "vec3<f32>", size: 1, value: { x: 1, y: 2, z: 3 } })!({ x: 1, y: 2, z: 3 }), [1, 2, 3]);
  // PixiJS's own colour and arrays stay with PixiJS
  assert.equal(own({ type: "vec3<f32>", value: { red: 1, green: 1, blue: 1 } }), null);
  assert.equal(own({ type: "vec4<f32>", size: 8, value: new Float32Array(32) }), null);
});

test("whole-number uniforms keep their places", () => {
  assert.deepEqual(wholes("vec4<i32>", 2, false), [0, 1, 2, 3, 4, 5, 6, 7]);
  assert.deepEqual(wholes("u32", 2, true), [0, 4]);
  assert.deepEqual(wholes("vec2<u32>", 2, false), [0, 1, 2, 3]);
  assert.equal(wholes("vec4<f32>", 1, false), null);
});
