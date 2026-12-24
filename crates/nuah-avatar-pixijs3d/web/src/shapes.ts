// SPDX-License-Identifier: Apache-2.0
/** Shapes PixiJS 3D has no built-in geometry for, made from their outlines. */
import { Geometry3D } from "@pixi/3d";

type Point = [number, number];

/** Builds a flat-shaded geometry from triangles: every face gets its own corners and normal. */
export function faceted(triangles: [number, number, number][][]): Geometry3D {
  const positions = new Float32Array(triangles.length * 9), normals = new Float32Array(triangles.length * 9), uvs = new Float32Array(triangles.length * 6);
  triangles.forEach((tri, n) => {
    const a = tri[0]!, b = tri[1]!, c = tri[2]!;
    const u = [b[0]! - a[0]!, b[1]! - a[1]!, b[2]! - a[2]!], v = [c[0]! - a[0]!, c[1]! - a[1]!, c[2]! - a[2]!];
    const nx = u[1]! * v[2]! - u[2]! * v[1]!, ny = u[2]! * v[0]! - u[0]! * v[2]!, nz = u[0]! * v[1]! - u[1]! * v[0]!;
    const len = Math.hypot(nx, ny, nz) || 1;
    tri.forEach((p, k) => {
      positions.set(p, n * 9 + k * 3);
      normals.set([nx / len, ny / len, nz / len], n * 9 + k * 3);
      uvs.set([k === 1 ? 1 : 0, k === 2 ? 1 : 0], n * 6 + k * 2);
    });
  });
  return new Geometry3D({ positions, normals, uvs, indices: Uint16Array.from({ length: triangles.length * 3 }, (_, i) => i) });
}

/** A gem: a ring of `sides` corners between a point above and a point below. */
export function gem(sides: number, radius: number, top: number, bottom: number, waist = 0.62): Geometry3D {
  const ring = (y: number, r: number) => Array.from({ length: sides }, (_, i): [number, number, number] => {
    const a = (i / sides) * Math.PI * 2 + Math.PI / sides;
    return [Math.sin(a) * r, y, Math.cos(a) * r];
  });
  const upper = ring(top * waist, radius), lower = ring(-bottom * (waist * 0.7), radius);
  const tris: [number, number, number][][] = [];
  for (let i = 0; i < sides; i++) {
    const j = (i + 1) % sides;
    tris.push([upper[i]!, upper[j]!, [0, top, 0]], [lower[i]!, lower[j]!, upper[j]!], [lower[i]!, upper[j]!, upper[i]!], [lower[j]!, lower[i]!, [0, -bottom, 0]]);
  }
  return faceted(tris);
}

/** A flat outline given thickness: its two faces and its edge. The outline must be seen whole from its middle (stars, hearts, leaves). */
export function slab(outline: Point[], depth: number, centre: Point = [0, 0]): Geometry3D {
  const area = outline.reduce((s, [x, y], i) => { const [u, v] = outline[(i + 1) % outline.length]!; return s + x * v - u * y; }, 0);
  const o = area < 0 ? [...outline].reverse() : outline;
  const z = depth / 2, tris: [number, number, number][][] = [];
  for (let i = 0; i < o.length; i++) {
    const [ax, ay] = o[i]!, [bx, by] = o[(i + 1) % o.length]!;
    tris.push([[centre[0], centre[1], z], [ax, ay, z], [bx, by, z]], [[centre[0], centre[1], -z], [bx, by, -z], [ax, ay, -z]],
      [[ax, ay, z], [ax, ay, -z], [bx, by, -z]], [[ax, ay, z], [bx, by, -z], [bx, by, z]]);
  }
  return faceted(tris);
}

/** A curve through the points of an outline (Catmull-Rom), so a few points give a round shape. */
export function smooth(points: Point[], between = 6): Point[] {
  const at = (i: number) => points[Math.max(0, Math.min(points.length - 1, i))]!;
  const out: Point[] = [];
  for (let i = 0; i < points.length - 1; i++) {
    const [p0, p1, p2, p3] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    for (let n = 0; n < between; n++) {
      const t = n / between;
      const v = (k: 0 | 1) => 0.5 * (2 * p1[k] + (p2[k] - p0[k]) * t + (2 * p0[k] - 5 * p1[k] + 4 * p2[k] - p3[k]) * t * t + (3 * p1[k] - p0[k] - 3 * p2[k] + p3[k]) * t * t * t);
      // a radius never goes past the axis
      out.push([Math.max(0, v(0)), v(1)]);
    }
  }
  out.push(at(points.length - 1));
  return out;
}

/** A shape turned around the upright axis from its side profile, as [radius, height] from bottom to top; smooth. */
export function turned(outline: Point[], segments = 48): Geometry3D {
  const profile = smooth(outline);
  const rows = profile.length, cols = segments + 1;
  const positions = new Float32Array(rows * cols * 3), normals = new Float32Array(rows * cols * 3), uvs = new Float32Array(rows * cols * 2);
  for (let r = 0; r < rows; r++) {
    const [radius, y] = profile[r]!;
    const [r0, y0] = profile[Math.max(0, r - 1)]!, [r1, y1] = profile[Math.min(rows - 1, r + 1)]!;
    const len = Math.hypot(y1 - y0, r1 - r0) || 1;
    const out = (y1 - y0) / len, up = -(r1 - r0) / len;
    for (let c = 0; c < cols; c++) {
      const a = (c / segments) * Math.PI * 2, i = r * cols + c;
      positions.set([Math.sin(a) * radius, y, Math.cos(a) * radius], i * 3);
      normals.set([Math.sin(a) * out, up, Math.cos(a) * out], i * 3);
      uvs.set([c / segments, r / (rows - 1)], i * 2);
    }
  }
  const indices: number[] = [];
  for (let r = 0; r < rows - 1; r++) for (let c = 0; c < segments; c++) {
    const a = r * cols + c, b = a + cols;
    indices.push(a, a + 1, b + 1, a, b + 1, b);
  }
  return new Geometry3D({ positions, normals, uvs, indices: new Uint16Array(indices) });
}

export const star = (points: number, outer: number, inner: number): Point[] => Array.from({ length: points * 2 }, (_, i) => {
  const a = (i / (points * 2)) * Math.PI * 2 + Math.PI / 2, r = i % 2 ? inner : outer;
  return [Math.cos(a) * r, Math.sin(a) * r];
});
export const heart = (size: number): Point[] => Array.from({ length: 28 }, (_, i) => {
  const a = (i / 28) * Math.PI * 2;
  return [(16 * Math.sin(a) ** 3 * size) / 16, ((13 * Math.cos(a) - 5 * Math.cos(2 * a) - 2 * Math.cos(3 * a) - Math.cos(4 * a) + 3) * size) / 16];
});
export const leaf = (length: number, width: number): Point[] => [
  ...Array.from({ length: 12 }, (_, i): Point => { const t = i / 12; return [t * length, Math.sin(t * Math.PI) ** 0.9 * width]; }),
  ...Array.from({ length: 12 }, (_, i): Point => { const t = 1 - i / 12; return [t * length, -(Math.sin(t * Math.PI) ** 0.9) * width * 0.7]; }),
];
export const gear = (teeth: number, outer: number, inner: number): Point[] => Array.from({ length: teeth * 4 }, (_, i) => {
  const a = (i / (teeth * 4)) * Math.PI * 2, r = i % 4 < 2 ? outer : inner;
  return [Math.cos(a) * r, Math.sin(a) * r];
});
