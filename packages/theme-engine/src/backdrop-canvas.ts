// SPDX-License-Identifier: Apache-2.0
// The backdrops of a look (ADR 0201, 0208): isometric voxels, pixel dust and a dithered pixel aurora, and soft colour clouds, waves, stars, digital
// rain and bubbles, drawn on one canvas behind the page.
// `paintField` draws one picture from numbers alone, so it can be tested with a recording context. `startBackdrop` runs it:
// slowly, dimmed, quiet in the middle of the page where the words are, still when the person asked for less movement, and
// not at all while the tab is hidden.

export const FIELDS = ["voxels", "dust", "aurora", "mesh", "waves", "stars", "rain", "bubbles"] as const;
export type Field = (typeof FIELDS)[number];
export const isField = (s: string): s is Field => (FIELDS as readonly string[]).includes(s);
export interface Pointer { x: number; y: number }
export interface Scene { w: number; h: number; time: number; speed: number; pal: string[]; light: boolean; seed: number; pointer?: Pointer; dim?: number }

/** A `#rrggbb` colour as `rgba()`. */
const hexa = (hex: string, a: number): string => { const n = parseInt(hex.slice(1), 16); return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${Math.max(0, Math.min(1, a)).toFixed(3)})`; };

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
  if (!isField(kind)) return;
  // how strong the picture is: the person's strength, with 0.5 as it always was
  const k = dim * 2, tone = s.light ? 1.45 : 1;
  if (kind === "mesh") {
    // soft clouds of the look's colours drifting slowly: glass needs colour behind it to be seen, and clouds give it that without making words hard to read
    g.globalCompositeOperation = s.light ? "source-over" : "lighter";
    for (let i = 0; i < 5; i++) {
      const r = Math.min(w, h) * (0.5 + 0.14 * Math.sin(i * 2.1));
      let x = w * (0.5 + 0.4 * Math.sin(time * 0.11 * (1 + i * 0.23) + i * 1.7)), y = h * (0.5 + 0.36 * Math.cos(time * 0.09 * (1 + i * 0.31) + i * 2.3));
      const near = Math.max(0, 1 - Math.hypot(x - mx, y - my) / (r * 1.2)); x += (mx - x) * near * 0.12; y += (my - y) * near * 0.12;
      const a = Math.min(0.85, 0.3 * k * (s.light ? 1.3 : 1));
      const grad = g.createRadialGradient(x, y, 0, x, y, r);
      grad.addColorStop(0, hexa(pal[i % pal.length], a)); grad.addColorStop(0.5, hexa(pal[i % pal.length], a * 0.45)); grad.addColorStop(1, hexa(pal[i % pal.length], 0));
      g.fillStyle = grad; g.fillRect(0, 0, w, h);
    }
    g.globalCompositeOperation = "source-over";
    return;
  }
  if (kind === "waves") {
    for (let i = 0; i < 5; i++) {
      const base = h * (0.5 + i * 0.1), amp = h * (0.03 + 0.012 * i), f = 1.2 + i * 0.4;
      g.beginPath(); g.moveTo(0, h);
      for (let x = 0; x <= w + 12; x += 12) g.lineTo(x, base + Math.sin((x / w) * Math.PI * f * 2 + time * (0.25 + 0.07 * i) + i * 1.3) * amp + Math.sin((x / w) * Math.PI * 5 - time * 0.4 + i) * amp * 0.35 + ((mx > 0 && Math.abs(x - mx) < 160) ? (1 - Math.abs(x - mx) / 160) * -10 : 0));
      g.lineTo(w, h); g.closePath();
      const grad = g.createLinearGradient(0, base - amp, 0, h);
      const a = Math.min(0.6, 0.22 * k * tone);
      grad.addColorStop(0, hexa(pal[i % pal.length], a)); grad.addColorStop(1, hexa(pal[i % pal.length], 0));
      g.fillStyle = grad; g.fill();
    }
    return;
  }
  if (kind === "stars") {
    for (const v of pieces("dust", w, h, s.seed)) {
      const x = (((v.x - time * speed * (2 + v.z * 10)) % w) + w) % w, y = v.y;
      const dx = mx - x, dy = my - y, near = Math.max(0, 1 - Math.hypot(dx, dy) / 140), tw = 0.5 + 0.5 * Math.sin(time * 1.6 * (0.4 + v.z) + v.p);
      g.globalAlpha = Math.min(1, (0.2 + 0.8 * tw * v.z + near * 0.5) * k * tone * (0.45 + 0.55 * quiet(x / w)));
      g.fillStyle = s.light ? pal[v.c] : v.z > 0.7 ? "#ffffff" : pal[v.c];
      g.beginPath(); g.arc(x, y, 0.6 + v.z * 1.5 + near, 0, Math.PI * 2); g.fill();
    }
    g.globalAlpha = 1;
    if (speed) {
      // now and then a star crosses the sky
      const n = Math.floor(time / 9), t = (time % 9) / 1.1;
      if (t < 1) {
        const r = rng(n + s.seed * 7), sx = r() * w * 0.7, sy = r() * h * 0.4, len = 140, x = sx + t * 260, y = sy + t * 120;
        const grad = g.createLinearGradient(x, y, x - len, y - len * 0.46);
        grad.addColorStop(0, hexa(s.light ? pal[0] : "#ffffff", 0.8 * k * (1 - t))); grad.addColorStop(1, hexa(pal[0], 0));
        g.strokeStyle = grad; g.lineWidth = 1.5; g.beginPath(); g.moveTo(x, y); g.lineTo(x - len, y - len * 0.46); g.stroke();
      }
    }
    return;
  }
  if (kind === "rain") {
    const cell = 18, rows = Math.ceil(h / cell), cols = Math.ceil(w / cell), chars = "01アイウエオカキクケコサシスセソタチツテトナニヌネ", r = rng(s.seed);
    g.font = `${cell - 4}px ui-monospace, "IBM Plex Mono", monospace`; g.textBaseline = "top";
    for (let c = 0; c < cols; c++) {
      const sp = 0.5 + r() * 1.3, off = r() * (rows + 16), len = 8 + Math.floor(r() * 10), x = c * cell, calm = 0.25 + 0.75 * quiet(x / w);
      const head = Math.floor((time * speed * sp * 7 + off) % (rows + len));
      for (let i = 0; i < len; i++) {
        const row = head - i; if (row < 0 || row >= rows) continue;
        g.globalAlpha = Math.min(1, Math.pow(1 - i / len, 1.6) * 0.8 * k * tone * calm * (i === 0 ? 1.4 : 1));
        g.fillStyle = i === 0 ? (s.light ? pal[1] : "#ffffff") : pal[c % 2];
        g.fillText(chars[(c * 31 + row * 17 + (i === 0 ? 0 : Math.floor(time * speed * 2))) % chars.length]!, x, row * cell);
      }
    }
    g.globalAlpha = 1;
    return;
  }
  if (kind === "bubbles") {
    for (const v of pieces("voxels", w, h, s.seed)) {
      const rad = 6 + v.z * v.z * 44, span = h + rad * 2 + 40;
      let x = v.x + Math.sin(time * 0.6 + v.p) * 18, y = h + rad + 20 - (((time * speed * (8 + v.z * 26) + v.y * span) % span + span) % span);
      const dx = x - mx, dy = y - my, d = Math.hypot(dx, dy); if (d < rad + 120) { const push = (1 - d / (rad + 120)) * 30; x += (dx / (d || 1)) * push; y += (dy / (d || 1)) * push; }
      const a = Math.min(0.9, (0.1 + v.z * 0.3) * k * tone * (0.35 + 0.65 * quiet(v.x / w)));
      const grad = g.createRadialGradient(x - rad * 0.3, y - rad * 0.3, rad * 0.1, x, y, rad);
      grad.addColorStop(0, hexa(pal[v.c], a * 0.1)); grad.addColorStop(0.8, hexa(pal[v.c], a * 0.35)); grad.addColorStop(1, hexa(pal[v.c], a));
      g.fillStyle = grad; g.beginPath(); g.arc(x, y, rad, 0, Math.PI * 2); g.fill();
      g.strokeStyle = hexa(s.light ? pal[v.c] : "#ffffff", a * 0.9); g.lineWidth = 1; g.beginPath(); g.arc(x - rad * 0.28, y - rad * 0.28, rad * 0.5, Math.PI * 1.1, Math.PI * 1.55); g.stroke();
    }
    return;
  }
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
      g.globalAlpha = Math.min(1, (0.12 + 0.5 * tw * v.z + glow * 0.6) * (dim + 0.15) * (s.light ? 1.6 : 1) * (0.3 + 0.7 * quiet(v.x / w))); g.fillStyle = pal[v.c];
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
      g.globalAlpha = Math.min(0.75, level * 0.6 * (dim + 0.1) * (s.light ? 1.5 : 1) * (0.3 + 0.7 * quiet(u))); g.fillStyle = pal[Math.floor((u * 3 + time * 0.08) % 5)];
      g.fillRect(x, y, 3, 3);
    }
    g.globalAlpha = 1;
  }
}

export interface Running { stop(): void; update(next: Partial<{ kind: Field; pal: string[]; light: boolean; speed: number; dim: number }>): void }
const SPEED: Record<string, number> = { lively: 1, calm: 0.3, off: 0 };
export const speedOf = (motion: string): number => SPEED[motion] ?? 0;

/** Put the canvas behind the page and keep it painted. A still look is painted again only now and then (and on resize). */
export function startBackdrop(canvas: HTMLCanvasElement, first: { kind: Field; pal: string[]; light: boolean; speed: number; dim?: number }): Running {
  let cur = { ...first }, raf = 0, last = 0, w = 0, h = 0, dpr = 1, pointer: Pointer | undefined, dead = false;
  const g = canvas.getContext?.("2d") ?? null;
  const size = () => { dpr = Math.min(window.devicePixelRatio || 1, 2); w = window.innerWidth; h = window.innerHeight; canvas.width = w * dpr; canvas.height = h * dpr; g?.setTransform(dpr, 0, 0, dpr, 0, 0); };
  const paint = (ms: number) => { if (g) paintField(g, cur.kind, { w, h, time: ms / 1000, speed: cur.speed, pal: cur.pal, light: cur.light, seed: 11, pointer, dim: cur.dim }); };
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
