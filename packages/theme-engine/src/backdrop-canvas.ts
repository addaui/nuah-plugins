// SPDX-License-Identifier: Apache-2.0
// The backdrops of a look (ADR 0201): isometric voxels, pixel dust and a dithered pixel aurora, drawn on one canvas behind the page.
// `paintField` draws one picture from numbers alone, so it can be tested with a recording context. `startBackdrop` runs it:
// slowly, dimmed, quiet in the middle of the page where the words are, still when the person asked for less movement, and
// not at all while the tab is hidden.

export type Field = "voxels" | "dust" | "aurora";
export interface Pointer { x: number; y: number }
export interface Scene { w: number; h: number; time: number; speed: number; pal: string[]; light: boolean; seed: number; pointer?: Pointer; dim?: number }

/** A small, repeatable random sequence, so the same seed always scatters the same pieces. */
function rng(seed: number): () => number {
  let a = seed >>> 0 || 1;
  return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}

/** 1 near the page's edges, less in the middle (a little right of centre, where the conversation sits), so words stay easy to read. */
export const quiet = (xFraction: number): number => Math.min(1, Math.abs(xFraction - 0.55) * 2.4 + 0.12);

interface Piece { x: number; y: number; z: number; c: number; p: number; solid: boolean }
const cache = { key: "", pieces: [] as Piece[] };
function pieces(kind: Field, w: number, h: number, seed: number): Piece[] {
  const key = `${kind}:${w}x${h}:${seed}`;
  if (cache.key === key) return cache.pieces;
  const r = rng(seed), n = kind === "voxels" ? Math.round(w / 46) : Math.round((w * h) / 9000);
  const list = Array.from({ length: n }, () => ({ x: r() * w, y: r() * h, z: r(), c: Math.floor(r() * 5), p: r() * 6.28, solid: r() > 0.55 }));
  list.sort((a, b) => a.z - b.z);
  cache.key = key; cache.pieces = list;
  return list;
}

function iso(g: CanvasRenderingContext2D, x: number, y: number, s: number, col: string, a: number, solid: boolean) {
  const h = s * 0.5;
  const face = (pts: number[][], al: number) => {
    g.beginPath(); pts.forEach(([px, py], i) => (i ? g.lineTo(px, py) : g.moveTo(px, py))); g.closePath(); g.globalAlpha = al;
    if (solid) { g.fillStyle = col; g.fill(); } else { g.strokeStyle = col; g.lineWidth = 1; g.stroke(); }
  };
  face([[x, y - s], [x + s, y - h], [x, y], [x - s, y - h]], a);
  face([[x - s, y - h], [x, y], [x, y + s], [x - s, y + h]], a * 0.5);
  face([[x + s, y - h], [x, y], [x, y + s], [x + s, y + h]], a * 0.25);
  g.globalAlpha = 1;
}

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/** Draw one picture. With `speed` 0 nothing depends on `time`. */
export function paintField(g: CanvasRenderingContext2D, kind: Field, s: Scene): void {
  const { w, h, pal, speed } = s, time = speed ? s.time : 0, dim = s.dim ?? 0.5, mx = s.pointer?.x ?? -999, my = s.pointer?.y ?? -999;
  g.clearRect(0, 0, w, h);
  if (kind !== "voxels" && kind !== "dust" && kind !== "aurora") return;
  if (kind === "voxels") {
    for (const v of pieces(kind, w, h, s.seed)) {
      const size = 4 + v.z * v.z * 22;
      let y = ((((v.y - time * speed * (5 + v.z * 14)) % (h + 80)) + h + 80) % (h + 80)) - 40, x = v.x + Math.sin(time * 0.4 + v.p) * 14 * speed;
      const dx = x - mx, dy = y - my, d = Math.hypot(dx, dy); let glow = 0;
      if (d < 150) { glow = 1 - d / 150; x += (dx / (d || 1)) * glow * 34; y += (dy / (d || 1)) * glow * 34; }
      iso(g, x, y, size, pal[v.c], (0.08 + v.z * 0.34 + glow * 0.5) * dim * quiet(v.x / w) * (s.light ? 1.9 : 1), v.solid);
    }
  } else if (kind === "dust") {
    for (const v of pieces(kind, w, h, s.seed)) {
      const size = 1 + Math.round(v.z * 3);
      let x = (v.x + time * speed * (3 + v.z * 9)) % w, y = (v.y + Math.sin(time * 0.5 + v.p) * 12) % h;
      const dx = mx - x, dy = my - y, d = Math.hypot(dx, dy); let glow = 0;
      if (d < 170) { glow = 1 - d / 170; x += dx * glow * 0.35; y += dy * glow * 0.35; }
      const tw = 0.5 + 0.5 * Math.sin(time * 2 * (0.4 + v.z) + v.p);
      g.globalAlpha = Math.min(1, (0.12 + 0.5 * tw * v.z + glow * 0.6) * (dim + 0.15) * (s.light ? 1.6 : 1)); g.fillStyle = pal[v.c];
      g.fillRect(Math.round(x / 3) * 3, Math.round(y / 3) * 3, size + glow * 2, size + glow * 2);
    }
    g.globalAlpha = 1;
  } else {
    const cell = 9;
    for (let j = 0; j * cell < h; j++) for (let i = 0; i * cell < w; i++) {
      const x = i * cell, y = j * cell, u = x / w, v = y / h;
      const band = Math.exp(-Math.pow((v - (0.12 + 0.09 * Math.sin(u * 5 + time * 0.35) + 0.05 * Math.sin(u * 11 - time * 0.5))) * 6, 2));
      const low = Math.exp(-Math.pow((v - (0.98 + 0.08 * Math.sin(u * 4 - time * 0.3))) * 7, 2));
      const near = Math.max(0, 1 - Math.hypot(x - mx, y - my) / 120);
      const level = (band + low) * (0.55 + 0.45 * Math.sin(u * 9 + time * 0.6)) + near * 0.7;
      if (level * 16 <= BAYER[(j % 4) * 4 + (i % 4)] + 1.5) continue;
      g.globalAlpha = Math.min(0.75, level * 0.6 * (dim + 0.1) * (s.light ? 1.5 : 1)); g.fillStyle = pal[Math.floor((u * 3 + time * 0.08) % 5)];
      g.fillRect(x, y, 3, 3);
    }
    g.globalAlpha = 1;
  }
}

export interface Running { stop(): void; update(next: Partial<{ kind: Field; pal: string[]; light: boolean; speed: number }>): void }
const SPEED: Record<string, number> = { lively: 1, calm: 0.3, off: 0 };
export const speedOf = (motion: string): number => SPEED[motion] ?? 0;

/** Put the canvas behind the page and keep it painted. A still look is painted again only now and then (and on resize). */
export function startBackdrop(canvas: HTMLCanvasElement, first: { kind: Field; pal: string[]; light: boolean; speed: number }): Running {
  let cur = { ...first }, raf = 0, last = 0, w = 0, h = 0, dpr = 1, pointer: Pointer | undefined, dead = false;
  const g = canvas.getContext?.("2d") ?? null;
  const size = () => { dpr = Math.min(window.devicePixelRatio || 1, 2); w = window.innerWidth; h = window.innerHeight; canvas.width = w * dpr; canvas.height = h * dpr; g?.setTransform(dpr, 0, 0, dpr, 0, 0); };
  const paint = (ms: number) => { if (g) paintField(g, cur.kind, { w, h, time: ms / 1000, speed: cur.speed, pal: cur.pal, light: cur.light, seed: 11, pointer }); };
  const loop = (ms: number) => {
    if (dead) return;
    raf = requestAnimationFrame(loop);
    if (document.hidden) return;
    if (ms - last >= (cur.speed ? 33 : 800)) { last = ms; paint(ms); }
  };
  const move = (e: PointerEvent) => { pointer = { x: e.clientX, y: e.clientY }; };
  size(); paint(0);
  window.addEventListener("resize", size); window.addEventListener("pointermove", move, { passive: true });
  raf = requestAnimationFrame(loop);
  return {
    stop() { dead = true; cancelAnimationFrame(raf); window.removeEventListener("resize", size); window.removeEventListener("pointermove", move); },
    update(next) { cur = { ...cur, ...next }; last = 0; },
  };
}
