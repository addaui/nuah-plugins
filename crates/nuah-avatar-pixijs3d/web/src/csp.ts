// SPDX-License-Identifier: Apache-2.0
/**
 * PixiJS 3D under a policy without `eval`. `pixi.js/unsafe-eval` replaces PixiJS's generated code with plain functions, but
 * @pixi/3d 0.1.0 adds four uniform parsers of its own, written as code strings, that the plain functions do not know: the first
 * camera upload then fails with "func is not a function". And PixiJS's plain functions write whole-number uniforms (`i32`,
 * `u32`, which PixiJS 3D uses for its light tiles on WebGPU) as floats, or not at all, so lights go missing there. This adds
 * both and leaves the rest to PixiJS. Remove it when upstream covers them.
 */
import "pixi.js/unsafe-eval";
import { GlUboSystem, GlUniformGroupSystem, GpuUboSystem } from "pixi.js";
import { own, wholes, write, type Value } from "./uniforms.ts";


type Element = { offset: number; data: { name: string; type: string; size?: number; value: Value } };
for (const [system, std140] of [[GlUboSystem, true], [GpuUboSystem, false]] as [any, boolean][]) {
  const plain = system.prototype._generateUboSync;
  system.prototype._generateUboSync = function (elements: Element[]) {
    const mine = elements.map((e) => ({ name: e.data.name, at: e.offset / 4, read: own(e.data) })).filter((e) => e.read);
    const whole = elements.map((e) => ({ name: e.data.name, at: e.offset / 4, to: wholes(e.data.type, e.data.size ?? 1, std140) })).filter((e) => e.to);
    const rest = plain.call(this, elements.filter((e) => !own(e.data) && !wholes(e.data.type, e.data.size ?? 1, std140)));
    return (uniforms: Value, data: Float32Array, ints: Int32Array, offset: number) => {
      rest(uniforms, data, ints, offset);
      for (const e of mine) write(data, offset + e.at, e.read!(uniforms[e.name]));
      for (const e of whole) {
        const v = uniforms[e.name];
        for (let n = 0; n < e.to!.length; n++) ints[offset + e.at + e.to![n]!] = typeof v === "number" ? v : v[n];
      }
    };
  };
}

const groups = (GlUniformGroupSystem as any).prototype;
const plainUniforms = groups._generateUniformsSync;
groups._generateUniformsSync = function (group: Value, uniformData: Record<string, Value>) {
  const mine: { name: string; type: string; read: (v: Value) => ArrayLike<number> }[] = [];
  const others = { ...uniformData };
  for (const name in group.uniformStructures) {
    const read = uniformData[name] && own(group.uniformStructures[name]);
    if (read) { mine.push({ name, type: group.uniformStructures[name].type, read }); delete others[name]; }
  }
  const rest = plainUniforms.call(this, group, others);
  return (ud: Value, uv: Value, renderer: Value, ...more: unknown[]) => {
    rest(ud, uv, renderer, ...more);
    const gl = renderer.gl;
    for (const u of mine) {
      const v = u.read(uv[u.name]) as Float32Array;
      if (u.type === "mat4x4<f32>") gl.uniformMatrix4fv(ud[u.name].location, false, v);
      else if (u.type === "mat3x3<f32>") gl.uniformMatrix3fv(ud[u.name].location, false, v);
      else gl.uniform3f(ud[u.name].location, v[0], v[1], v[2]);
    }
  };
};
