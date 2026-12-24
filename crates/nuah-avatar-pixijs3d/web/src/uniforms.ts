// SPDX-License-Identifier: Apache-2.0
/** The uniforms PixiJS's eval-free module does not write by itself; see csp.ts. Pure, so it is tested without a browser. */
export type Value = any; // the shapes PixiJS and PixiJS 3D put in uniforms

/** How many floats @pixi/3d's parsers write for a uniform, and where from; null when PixiJS's own code handles it. */
export function own(data: { type: string; size?: number; value: Value }): ((v: Value) => ArrayLike<number>) | null {
  const v = data.value;
  if (!v || typeof v !== "object") return null;
  if (data.type === "mat4x4<f32>" && v.elements?.length === 16) return (m) => m.elements;
  if (data.type === "mat3x3<f32>" && v.elements?.length === 9) return (m) => m.elements;
  if (data.type !== "vec3<f32>" || v.red !== undefined) return null;
  if ((data.size ?? 1) === 1 && v.x !== undefined) return (p) => [p.x, p.y, p.z];
  if (v.r !== undefined && v.g !== undefined && v.b !== undefined) return (c) => [c.r, c.g, c.b];
  return null;
}

/** Writes one such uniform into a uniform buffer: a 3×3 matrix leaves the fourth float of each column empty. */
export function write(data: Float32Array, offset: number, values: ArrayLike<number>) {
  if (values.length === 9) for (let i = 0; i < 9; i++) data[offset + i + Math.floor(i / 3)] = values[i]!;
  else for (let i = 0; i < values.length; i++) data[offset + i] = values[i]!;
}

/** Where each number of a whole-number uniform goes, counted from its start: in an array, each item takes `stride` slots. */
export function wholes(type: string, size: number, std140: boolean): number[] | null {
  const found = /^(?:vec([234])<)?[iu]32>?$/.exec(type);
  if (!found) return null;
  const parts = Number(found[1] ?? 1);
  const stride = std140 ? 4 : parts === 3 ? 4 : parts;
  return Array.from({ length: size * parts }, (_, n) => Math.floor(n / parts) * stride + (n % parts));
}
