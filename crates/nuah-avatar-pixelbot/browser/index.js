// SPDX-License-Identifier: Apache-2.0
// Pixel bots (ADR 0162): a bot of 42 by 42 pixels from a seed, mirrored, that acts out each state.

/** A seed as a stream of numbers, the same every time. */
function dice(seed) {
  let h = 2166136261;
  for (const c of seed) h = Math.imul(h ^ c.codePointAt(0), 16777619);
  return () => {
    h = (h + 0x6d2b79f5) | 0;
    let t = Math.imul(h ^ (h >>> 15), 1 | h);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The art is a square of 42 pixels; it is shown at any size, best at a multiple of 42. */
export const GRID = 42;
const HALF = GRID / 2;
/** The tones of a pixel: the agent's white, its shadow, a dark inset, and the line round the whole figure. */
export const BODY = 1, SHADE = 2, DARK = 3, LINE = 4;
const CROWN = 0, MAIN = 1, FEET = 2;

/** One row of pixels as a piece of an SVG path. */
const run = (x, y, w) => `M${x} ${y}h${w}v1h-${w}z`;
/** How far a row of a rounded shape starts inside its straight edge: `k` rows from the end, for a corner of radius `r`. */
const inset = (k, r) => (k >= r ? 0 : r - Math.round(Math.sqrt(r * r - (r - k - 0.5) ** 2)));

/** A bot drawn from its seed, mirrored left to right: antennae, a head with ears, eyes and a mouth, a body, arms and feet. */
export function faceArt(seed) {
  const next = dice(seed);
  const any = (list) => list[Math.floor(next() * list.length)];
  const tone = new Uint8Array(GRID * GRID);
  const part = new Uint8Array(GRID * GRID);
  /** A pixel and its mirror. */
  const dot = (x, y, t, p) => {
    for (const cx of [x, GRID - 1 - x]) { tone[y * GRID + cx] = t; part[y * GRID + cx] = p; }
  };
  /** From column `x0` to `x1` (the middle unless said), rows `y0` to `y1`. */
  const box = (x0, y0, y1, t, p, x1 = HALF - 1) => { for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) dot(x, y, t, p); };
  const round = (x0, y0, y1, top, bottom, t, p) => {
    for (let y = y0; y <= y1; y++) for (let x = x0 + Math.max(inset(y - y0, top), inset(y1 - y, bottom)); x < HALF; x++) dot(x, y, t, p);
  };

  const left = any([7, 8, 9, 10]);
  const top = any([10, 11, 12]);
  const low = 28;

  // what sits on the head
  const crown = any(["stalk", "twin", "horns", "crest", "cap"]);
  if (crown === "stalk") { box(20, top - 5, top - 1, SHADE, CROWN); round(18, top - 8, top - 4, 2, 2, BODY, CROWN); }
  if (crown === "twin") { const x = left + any([3, 4, 5]); box(x, top - 4, top - 1, SHADE, CROWN, x); box(x - 1, top - 7, top - 5, BODY, CROWN, x + 1); }
  if (crown === "horns") { const x = left + 1; for (let k = 0; k < 6; k++) box(x, top - 1 - k, top - 1 - k, BODY, CROWN, x + 4 - Math.ceil(k * 0.75)); }
  if (crown === "crest") { box(19, top - 6, top - 1, BODY, CROWN); box(16, top - 3, top - 1, BODY, CROWN); }
  if (crown === "cap") { round(left + any([4, 5, 6]), top - 4, top - 1, 3, 0, SHADE, CROWN); }

  const ears = any(["pods", "bolts", "fins", "none"]);
  if (ears === "pods") for (let y = 16; y <= 23; y++) box(left - 4 + inset(Math.min(y - 16, 23 - y), 3), y, y, SHADE, MAIN, left);
  if (ears === "bolts") { box(left - 2, 18, 21, SHADE, MAIN, left); box(left - 4, 17, 22, BODY, MAIN, left - 3); }
  if (ears === "fins") for (let k = 0; k < 11; k++) box(left - 1 - Math.floor(k / 2.5), 12 + k, 12 + k, SHADE, MAIN, left);

  round(left, top, low, any([2, 5, 8]), any([2, 3, 5]), BODY, MAIN);

  // the face: a dark visor with light eyes, or dark eyes set straight into the head
  const visor = next() < 0.55;
  if (visor) round(left + 2, 14, any([22, 23]), 3, 3, DARK, MAIN);

  const shape = any([{ w: 7, h: 7, r: 3 }, { w: 6, h: 6, r: 1 }, { w: 5, h: 7, r: 2 }, { w: 7, h: 5, r: 2 }]);
  const cx = any([13, 14, 15]);
  const ex = cx - Math.floor(shape.w / 2), ey = 15 + Math.floor((7 - shape.h) / 2);
  const size = shape.h < 6 || shape.w < 6 ? 2 : any([2, 3]);
  const eyes = [ex, GRID - ex - shape.w].map((x) => {
    let socket = "";
    for (let k = 0; k < shape.h; k++) { const i = inset(Math.min(k, shape.h - 1 - k), shape.r); socket += run(x + i, ey + k, shape.w - 2 * i); }
    return { x, y: ey, socket, lit: visor, pupil: { x: x + Math.floor((shape.w - size) / 2), y: ey + Math.floor((shape.h - size) / 2), size } };
  });

  const mouth = any(["grille", "smile", "line", "round", "teeth"]);
  const ink = DARK;
  if (mouth === "grille") { box(15, 24, 26, ink, MAIN); for (let x = 16; x < HALF; x += 2) box(x, 24, 26, SHADE, MAIN, x); }
  if (mouth === "smile") { dot(15, 24, ink, MAIN); dot(16, 25, ink, MAIN); box(17, 26, 26, ink, MAIN); }
  if (mouth === "line") box(any([15, 17]), 25, 25, ink, MAIN);
  if (mouth === "round") round(18, 23 + (visor ? 1 : 0), 26, 2, 2, ink, MAIN);
  if (mouth === "teeth") { box(14, 24, 26, ink, MAIN); for (let x = 15; x < HALF; x += 3) box(x, 24, 24, BODY, MAIN, x + 1); }

  // neck, body, arms and feet
  const waist = any([11, 12, 13, 14]);
  box(17, low + 1, low + 1, SHADE, MAIN);
  round(waist, low + 2, 37, 3, 1, BODY, MAIN);
  const arms = any(["short", "long", "claws"]);
  box(waist - 3, 31, arms === "long" ? 37 : 34, SHADE, MAIN, waist - 2);
  if (arms === "claws") { box(waist - 4, 35, 36, BODY, MAIN, waist - 4); box(waist - 1, 35, 36, BODY, MAIN, waist - 1); }
  const chest = any(["panel", "core", "stripes"]);
  if (chest === "panel") { box(16, 32, 35, DARK, MAIN); dot(17, 33, BODY, MAIN); dot(19, 33, BODY, MAIN); }
  if (chest === "core") { round(17, 31, 36, 3, 3, DARK, MAIN); box(19, 33, 34, BODY, MAIN); }
  if (chest === "stripes") { box(waist + 3, 32, 32, SHADE, MAIN); box(waist + 3, 34, 34, SHADE, MAIN); }
  const feet = any(["boots", "wheels", "hover", "stand"]);
  if (feet === "boots") { box(waist + 1, 38, 38, SHADE, FEET, waist + 4); box(waist - 1, 39, 40, BODY, FEET, waist + 5); }
  if (feet === "wheels") for (let y = 38; y <= 40; y++) { const i = inset(Math.min(y - 38, 40 - y), 2); box(waist + i, y, y, SHADE, FEET, waist + 5 - i); }
  if (feet === "hover") { box(waist + 2, 38, 38, SHADE, FEET); box(waist + 5, 40, 40, SHADE, FEET); }
  if (feet === "stand") { box(18, 38, 38, SHADE, FEET); box(waist + 2, 39, 40, BODY, FEET); }

  // a shadow along every lower edge, then a line round the figure
  const at = (x, y) => (x < 0 || y < 0 || x >= GRID || y >= GRID ? 0 : tone[y * GRID + x]);
  const shaded = tone.slice();
  for (let y = 0; y < GRID; y++) for (let x = 0; x < GRID; x++) if (at(x, y) === BODY && (at(x, y + 1) === 0 || at(x, y + 2) === 0)) shaded[y * GRID + x] = SHADE;
  tone.set(shaded);
  const edged = tone.slice();
  for (let y = 0; y < GRID; y++) for (let x = 0; x < GRID; x++) {
    if (at(x, y)) continue;
    const beside = [[x, y + 1], [x, y - 1], [x + 1, y], [x - 1, y]].find(([a, b]) => at(a, b));
    if (beside) { edged[y * GRID + x] = LINE; part[y * GRID + x] = part[beside[1] * GRID + beside[0]]; }
  }

  // each part as one path for each tone, a row at a time
  const parts = [CROWN, MAIN, FEET].map((p) => [LINE, BODY, SHADE, DARK].map((t) => {
    let d = "";
    for (let y = 0; y < GRID; y++) for (let x = 0; x < GRID; x++) {
      if (edged[y * GRID + x] !== t || part[y * GRID + x] !== p) continue;
      let w = 1;
      while (x + w < GRID && edged[y * GRID + x + w] === t && part[y * GRID + x + w] === p) w++;
      d += run(x, y, w);
      x += w - 1;
    }
    return { tone: t, d };
  }).filter((l) => l.d));
  return { parts, eyes, pixels: edged };
}


export const COLORS = {
  slate: "#334155", rose: "#be123c", orange: "#c2410c", amber: "#92400e", emerald: "#065f46", teal: "#115e59",
  sky: "#075985", indigo: "#4338ca", violet: "#6d28d9", fuchsia: "#86198f",
};
const TONES = { 1: "#ffffff", 2: "rgba(255,255,255,0.72)", 3: "rgba(0,0,0,0.55)", 4: "rgba(0,0,0,0.35)" };
const kept = new Map();

/** The art of a seed with each part drawn once on a 42 pixel canvas of its own. */
function sprites(seed) {
  let made = kept.get(seed);
  if (made) return made;
  const art = faceArt(seed);
  const layers = art.parts.map((tones) => {
    const c = document.createElement("canvas");
    c.width = GRID; c.height = GRID;
    const g = c.getContext("2d");
    for (const { tone, d } of tones) {
      g.fillStyle = TONES[tone];
      for (const m of d.matchAll(/M(\d+) (\d+)h(\d+)/g)) g.fillRect(+m[1], +m[2], +m[3], 1);
    }
    return c;
  });
  made = { art, layers };
  kept.set(seed, made);
  if (kept.size > 300) kept.delete(kept.keys().next().value);
  return made;
}

/** How the bot holds itself in a state at a moment: moves in whole art pixels, eyes, and what floats beside it. */
export function pose(f, pace) {
  const t = f.time + pace.late;
  const step = (period, values) => values[Math.floor((((t / period) % 1) + 1) % 1 * values.length)];
  const p = { x: 0, y: 0, crown: 0, breathe: 0, eyes: "open", look: { x: 0, y: 0 }, extra: null, mouth: false };
  if (f.look) p.look = { x: Math.round(f.look.x * 1.4), y: Math.round(f.look.y * 1.4) };
  if (f.animate) {
    p.breathe = step(pace.breath, [0, 0, 1, 1]);
    p.crown = step(pace.breath * 1.7, [0, 0, 0, 1, 0, 0, -1, 0]);
    if (((t % pace.wink) + pace.wink) % pace.wink < 0.14) p.eyes = "shut";
  }
  if (f.state === "listening") { p.look = { x: p.look.x, y: 1 }; if (f.animate) p.crown = step(0.7, [0, 1, 0, -1]); }
  if (f.state === "thinking") { p.look = f.animate ? { x: step(2.4, [-1, -1, 1, 1]), y: -1 } : { x: 1, y: -1 }; p.extra = "dots"; }
  if (f.state === "working") { if (f.animate) { p.y = step(0.5, [0, -1]); p.crown = step(0.4, [1, -1]); } p.extra = "gear"; }
  if (f.state === "writing") { if (f.animate) p.breathe = step(0.36, [0, 1]); p.look = { x: f.animate ? step(1.1, [-1, 0, 1, 0]) : 0, y: 1 }; p.extra = "lines"; }
  if (f.state === "speaking") p.mouth = f.animate ? step(0.3, [true, false]) : true;
  if (f.state === "waiting") { if (f.animate) p.x = step(1.6, [0, 0, 1, 0, 0, -1]); p.extra = "ask"; }
  if (f.state === "success") { p.eyes = "happy"; if (f.animate && f.since < 2.4) p.y = step(0.5, [0, -2, -3, -1]); p.extra = "sparks"; }
  if (f.state === "failed") { p.eyes = "crossed"; if (f.animate && f.since < 0.8) p.x = step(0.2, [-1, 1]); p.extra = "drop"; }
  if (f.state === "asleep") { p.eyes = "shut"; p.crown = 0; if (f.animate) p.breathe = step(pace.breath * 1.8, [0, 1]); p.extra = "zz"; }
  const poke = f.events.find((e) => e.name === "poke" && e.age < 0.7);
  if (poke) { p.y = -[1, 3, 4, 3, 1, 0, 0][Math.floor(poke.age * 10)]; p.eyes = "wide"; }
  const done = f.events.find((e) => e.name === "sent" && e.age < 0.5);
  if (done) p.breathe = done.age < 0.25 ? 2 : 0;
  return p;
}

const bits = (g, x, y, rows) => rows.forEach((row, dy) => Array.from(row).forEach((c, dx) => { if (c === "#") g.fillRect(x + dx, y + dy, 1, 1); }));

function draw(g, f) {
  const seed = String(f.settings.seed ?? "bot");
  const { art, layers } = sprites(seed);
  const colour = COLORS[f.settings.color] ?? (/^#[0-9a-f]{6}$/i.test(f.settings.color) ? f.settings.color : COLORS.slate);
  const { width: w, height: h } = f;
  // the tile behind the bot is the generator's own
  g.fillStyle = colour;
  g.fillRect(0, 0, w, h);
  const light = g.createLinearGradient(0, 0, w, h);
  light.addColorStop(0, "rgba(255,255,255,0.16)"); light.addColorStop(0.55, "rgba(255,255,255,0)");
  g.fillStyle = light; g.fillRect(0, 0, w, h);
  g.fillStyle = "rgba(0,0,0,0.09)";
  for (let x = 7; x < w; x += 8) g.fillRect(x, 0, 1, h);
  for (let y = 7; y < h; y += 8) g.fillRect(0, y, w, 1);
  // whole device pixels for each pixel of the art, where there is room for one
  const dpr = f.dpr || 1, tall = h * (1 - (f.inset || 0)), room = Math.min(w, tall) * dpr * 0.94;
  const scale = room >= GRID ? Math.floor(room / GRID) : (Math.min(w, tall) * dpr) / GRID;
  const ox = Math.round((w * dpr - GRID * scale) / 2), oy = Math.round((tall * dpr - GRID * scale) / 2);
  g.setTransform(scale, 0, 0, scale, ox, oy);
  g.imageSmoothingEnabled = scale < 1 || room < GRID;
  const next = dice(`${seed}:pace`);
  const pace = { late: next() * 6, breath: 2.4 + next() * 1.4, wink: 3.5 + next() * 3 };
  const p = pose(f, pace);
  const [crown, main, feet] = layers;
  g.drawImage(feet, p.x, p.y);
  const by = p.y + p.breathe;
  g.drawImage(crown, p.x + p.crown, by);
  g.drawImage(main, p.x, by);
  if (f.state === "asleep") g.globalAlpha = 0.9;
  for (const e of art.eyes) {
    const rows = Array.from(e.socket.matchAll(/M(\d+) (\d+)h(\d+)/g), (m) => [+m[1] + p.x, +m[2] + by, +m[3]]);
    const ink = e.lit ? "#ffffff" : "rgba(0,0,0,0.65)", dark = e.lit ? "rgba(0,0,0,0.75)" : "#ffffff";
    const wide = Math.max(...rows.map((r) => r[0] + r[2])) - (e.x + p.x), cx = e.x + p.x, cy = e.y + by, mid = cy + Math.floor(rows.length / 2);
    g.fillStyle = ink;
    if (p.eyes === "shut") { g.fillRect(cx, mid, wide, 1); continue; }
    if (p.eyes === "happy") { for (let k = 0; k < wide; k++) g.fillRect(cx + k, mid - (k > 0 && k < wide - 1 ? 1 : 0), 1, 1); continue; }
    if (p.eyes === "crossed") { for (let k = 0; k < Math.min(wide, 5); k++) { g.fillRect(cx + 1 + k - (wide < 7 ? 1 : 0), mid - 2 + k, 1, 1); g.fillRect(cx + 1 + k - (wide < 7 ? 1 : 0), mid + 2 - k, 1, 1); } continue; }
    for (const [x, y, n] of rows) g.fillRect(x, y, n, 1);
    const size = p.eyes === "wide" ? Math.max(1, e.pupil.size - 1) : e.pupil.size;
    g.fillStyle = dark;
    g.fillRect(e.pupil.x + p.x + p.look.x, e.pupil.y + by + p.look.y, size, size);
  }
  g.globalAlpha = 1;
  if (p.mouth) { g.fillStyle = "rgba(0,0,0,0.6)"; g.fillRect(18 + p.x, 24 + by, 6, 3); }
  const beat = f.animate ? Math.floor(f.time * 3) : 1;
  g.fillStyle = "#ffffff";
  if (p.extra === "dots") for (let k = 0; k <= beat % 3; k++) g.fillRect(31 + k * 4, 6 - k, 2, 2);
  if (p.extra === "gear") bits(g, 33, 5, beat % 2 ? [".#.#.", "#####", ".#.#.", "#####", ".#.#."] : ["..#..", ".###.", "##.##", ".###.", "..#.."]);
  if (p.extra === "lines") for (let k = 0; k < 3; k++) g.fillRect(33, 5 + k * 2, 2 + ((beat + k * 2) % 6), 1);
  if (p.extra === "ask") { g.fillStyle = "#fde047"; if (!f.animate || beat % 2 === 0) bits(g, 35, 3, ["##", "##", "##", "##", "..", "##"]); }
  if (p.extra === "sparks") { g.fillStyle = "#fef08a"; for (const [x, y, o] of [[4, 8, 0], [34, 5, 1], [37, 22, 2], [3, 26, 3]]) if (!f.animate || (beat + o) % 3 !== 0) bits(g, x, y, [".#.", "###", ".#."]); }
  if (p.extra === "drop") { g.fillStyle = "#7dd3fc"; bits(g, 34, 9 + (f.animate ? beat % 3 : 0), [".#.", ".#.", "###", "###", ".#."]); }
  if (p.extra === "zz") { const up = f.animate ? beat % 4 : 1; bits(g, 31, 8 - up, ["###", ".#.", "###"]); bits(g, 36, 3 - Math.min(up, 2), ["####", "..#.", ".#..", "####"]); }
}

const anyColour = (n) => Object.keys(COLORS)[Math.floor(n * Object.keys(COLORS).length)];
const fresh = () => Math.random().toString(36).slice(2, 10);

function builder(el, { settings, onChange, lang, ui }) {
  let now = { ...settings };
  const box = el.appendChild(document.createElement("div"));
  const colour = ui.colour(box, {
    label: lang === "ar" ? "اللون" : "Colour", value: COLORS[now.color] ?? now.color ?? COLORS.slate, choices: Object.values(COLORS), custom: true,
    // a ready colour is kept by its name, as before
    onChange: (hex) => { now = { ...now, color: Object.keys(COLORS).find((name) => COLORS[name] === hex) ?? hex }; onChange(now); },
  });
  return { destroy: () => { colour.destroy(); box.remove(); } };
}

export function generators() {
  return [{
    id: "pixelbot", order: 10,
    title: { en: "Pixel bots", ar: "روبوتات البكسل" },
    description: { en: "A small robot of your own, in pixel art", ar: "روبوت صغير خاص بك بفن البكسل" },
    states: ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"],
    variations: Infinity,
    initial: (seed) => ({ seed, color: anyColour(dice(seed)()) }),
    random: () => ({ seed: fresh(), color: anyColour(Math.random()) }),
    builder,
    draw,
  }];
}
