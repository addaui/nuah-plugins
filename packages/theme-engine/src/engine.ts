// SPDX-License-Identifier: Apache-2.0
// The customizer's engine (Nuah ADR 0028). A theme preset is a full token set; a person's overrides are sparse.
// This resolves the two, derives every shade, shadow and radius, and writes the result as CSS custom properties on
// <html> (setProperty: the Content-Security-Policy forbids inline style attributes). The Core only stores and
// checks tokens; none of this is a rule, so it lives in the Face. Ported from the first web Face's theme.js.

export type Scheme = "light" | "dark";
export interface Palette { [colour: string]: string; bg: string; surface: string; side: string; sunk: string; text: string; muted: string; line: string; accent: string; primary: string; warn: string; ok: string; danger: string; sh: string }
// Token values are checked by the Core against the theme schema; here they are read by name.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type TokenValue = any;
export interface Preset {
  schema: "theme/1";
  tokens: Record<string, TokenValue>;
  sig?: Record<string, boolean>;
  light: Palette;
  dark: Palette;
}
/** A person's changes: `<scheme>:<colour>` for palette entries, `sig.<name>` for switches, and token names. */
export type Overrides = Record<string, TokenValue>;
export interface Resolved {
  sc: Scheme; dark: boolean; pal: Palette; sig: Record<string, boolean>;
  // a token by name; the Core checks each token against the schema, so a value has the type its token declares
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  g: (k: string) => any;
  edited: (key: string) => boolean;
  density: number; R: { r: number; card: number; btn: number; chip: number }; on: (c: string) => string; rtl: boolean;
}

export const hex2rgb = (h: string): [number, number, number] => { h = h.replace("#", ""); const n = parseInt(h, 16); return [n >> 16 & 255, n >> 8 & 255, n & 255]; };
export const rgb2hex = (a: number[]): string => "#" + a.map((v) => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, "0")).join("");
export const mix = (a: string, b: string, t: number): string => { const A = hex2rgb(a), B = hex2rgb(b); return rgb2hex(A.map((v, i) => v + (B[i] - v) * t)); };
export const rgba = (h: string, a: number): string => { const [r, g, b] = hex2rgb(h); return `rgba(${r},${g},${b},${a})`; };
export const lum = (h: string): number => { const [r, g, b] = hex2rgb(h).map((v) => { v /= 255; return v <= .03928 ? v / 12.92 : Math.pow((v + .055) / 1.055, 2.4); }); return .2126 * r + .7152 * g + .0722 * b; };
// APCA, for the contrast readout (Vercel's guidelines prefer it to WCAG 2)
const Y = (h: string): number => { const [r, g, b] = hex2rgb(h).map((v) => Math.pow(v / 255, 2.4)); const y = .2126729 * r + .7151522 * g + .072175 * b; return y < .022 ? y + Math.pow(.022 - y, 1.414) : y; };
export const apca = (txt: string, bg: string): number => { const yt = Y(txt), yb = Y(bg); let s; if (yb > yt) { s = (Math.pow(yb, .56) - Math.pow(yt, .57)) * 1.14; return s < .1 ? 0 : (s - .027) * 100; } s = (Math.pow(yb, .65) - Math.pow(yt, .62)) * 1.14; return s > -.1 ? 0 : Math.abs((s + .027) * 100); };
// OKLCH, so status colours sit at the accent's own lightness and strength
export const oklab = (h: string): [number, number, number] => {
  const [r, g, b] = hex2rgb(h).map((v) => { v /= 255; return v <= .04045 ? v / 12.92 : Math.pow((v + .055) / 1.055, 2.4); });
  const l = Math.cbrt(.4122214708 * r + .5363325363 * g + .0514459929 * b), m = Math.cbrt(.2119034982 * r + .6806995451 * g + .1073969566 * b), s = Math.cbrt(.0883024619 * r + .2817188376 * g + .6299787005 * b);
  return [.2104542553 * l + .793617785 * m - .0040720468 * s, 1.9779984951 * l - 2.428592205 * m + .4505937099 * s, .0259040371 * l + .7827717662 * m - .808675766 * s];
};
export const lch2hex = (L: number, C: number, H: number): string => {
  const a = C * Math.cos(H * Math.PI / 180), b = C * Math.sin(H * Math.PI / 180);
  const l = Math.pow(L + .3963377774 * a + .2158037573 * b, 3), m = Math.pow(L - .1055613458 * a - .0638541728 * b, 3), s = Math.pow(L - .0894841775 * a - 1.291485548 * b, 3);
  const lin = [4.0767416621 * l - 3.3077115913 * m + .2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - .3413193965 * s, -.0041960863 * l - .7034186147 * m + 1.707614701 * s];
  return rgb2hex(lin.map((v) => { v = Math.max(0, Math.min(1, v)); return 255 * (v <= .0031308 ? 12.92 * v : 1.055 * Math.pow(v, 1 / 2.4) - .055); }));
};

/** A tile of fine noise for the surface of glass: a drawing, small enough to live in the stylesheet's variable. */
// Keep a tiny, neutral variation in luminance. White-only noise fogs translucent dark surfaces.
const GRAIN = 'url("data:image/svg+xml,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="160" height="160"><filter id="n"><feTurbulence type="fractalNoise" baseFrequency=".78" numOctaves="2" stitchTiles="stitch"/><feColorMatrix type="saturate" values="0"/><feComponentTransfer><feFuncA type="linear" slope="0" intercept=".042"/></feComponentTransfer></filter><rect width="100%" height="100%" filter="url(#n)"/></svg>') + '")';

export const FONTS: Record<string, string> = {
  // `ui` is the interface font of the language, which the Face's font engine registers as --font-ui (ADR 0090)
  ui: 'var(--font-ui,system-ui,-apple-system,"Segoe UI",Roboto,"Noto Sans",sans-serif)', system: 'system-ui,-apple-system,"Segoe UI Variable","Segoe UI",Roboto,"Noto Sans",sans-serif', dm: '"DM Sans",system-ui,sans-serif', manrope: "Manrope,system-ui,sans-serif",
  pixel: '"Pixelify Sans",system-ui,sans-serif', grotesk: '"Space Grotesk",system-ui,sans-serif', plex: '"IBM Plex Sans",system-ui,sans-serif', mono: '"IBM Plex Mono",ui-monospace,monospace', serif: "Fraunces,Georgia,serif", round: "Nunito,ui-rounded,system-ui,sans-serif",
};
/** The Arabic faces of a right-to-left page. A product that ships its own Arabic font sets `--font-ar` (a family name) and it goes first. */
const ARABIC = 'var(--font-ar,"Noto Sans Arabic"),"Noto Naskh Arabic",Tahoma';
/** The bright colours of a look: five colours per set, each set deeper in the light scheme so it holds on white (ADR 0201). */
const BRIGHT: Record<string, [string[], string[]]> = {
  arcade: [["#35e0ff", "#b8ff3c", "#ff4fd8", "#ffb627", "#9d7bff"], ["#0aa5d6", "#62b800", "#e62fb4", "#f09a05", "#7c5cf0"]],
  aurora: [["#5ef2c0", "#7fd4ff", "#b69cff", "#a8ffd9", "#6d8bff"], ["#0cba88", "#2b9fe0", "#8a63f0", "#14b07e", "#4a67f0"]],
  ember: [["#ff8a3d", "#ffd166", "#ff4d5e", "#ffb000", "#ff7ab0"], ["#f26a0f", "#e0a000", "#e5303f", "#f08c00", "#e8478c"]],
  lime: [Array(5).fill("#c8ff2e"), Array(5).fill("#5aa800")],
};
export const brights = (name: string, dark: boolean): string[] => (BRIGHT[name] || BRIGHT.arcade)[dark ? 0 : 1];
/** Five colours from a theme's own palette: primary, success, accent, warning and the blend of primary and accent. */
export const own = (p: Palette): string[] => [p.primary, p.ok, p.accent, p.warn, mix(p.primary, p.accent, 0.5)];
/** Dark or white text, whichever reads better on this colour (by relative luminance contrast). */
export const readable = (c: string): string => ((lum(c) + 0.05) / (lum("#111111") + 0.05) >= (1.05) / (lum(c) + 0.05) ? "#111111" : "#ffffff");
export const SIG = ["orbit", "glyph", "ids", "crop", "ruler", "keys", "prompt", "r_tier", "r_rail", "r_due", "r_mono", "r_hier", "r_harmony", "r_fill", "r_hover", "r_tint", "r_icons", "r_tabs"];

/** The scheme in use: the person's choice, or the device's. */
const scheme = (pref: string | undefined): Scheme => (pref === "light" || pref === "dark" ? pref : (typeof matchMedia === "function" && matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light"));

/** The contrast (APCA) stronger contrast asks of each colour, against the page and against a surface. */
const STRONG: Record<string, number> = { text: 90, muted: 75, line: 45, danger: 75, warn: 75 };
/** How well a colour reads on the worse of the two backgrounds it is drawn on. */
const worst = (c: string, pal: Palette) => Math.min(apca(c, pal.bg), apca(c, pal.surface));
/** Text, quiet text, lines and what warns (danger, warning) moved toward black or white only as far as their goals need, first toward the one that reaches more on a surface.
 *  Where no step meets a goal on both backgrounds, the step that reads best on the worse of the two: never harder to read than before. */
export function strengthen(pal: Palette): Palette {
  const out = { ...pal }, ends = ["#000000", "#ffffff"];
  if (apca(ends[1]!, pal.surface) > apca(ends[0]!, pal.surface)) ends.reverse();
  for (const [key, goal] of Object.entries(STRONG)) {
    const steps = [pal[key], ...ends.flatMap((end) => Array.from({ length: 20 }, (_, i) => mix(pal[key], end, (i + 1) / 20)))];
    out[key] = steps.find((c) => worst(c, pal) >= goal) ?? steps.reduce((best, c) => (worst(c, pal) > worst(best, pal) ? c : best));
  }
  return out;
}

/** preset + overrides -> every token the stylesheet reads, as plain values. */
export function resolve(preset: Preset, ov: Overrides | undefined, schemePref: string | undefined, rtl: boolean): Resolved {
  ov = ov || {};
  const sc = scheme(schemePref), dark = sc === "dark", P = preset.tokens, g = (k: string) => (ov[k] !== undefined ? ov[k] : P[k]);
  const pal = { ...preset[sc] };
  const sig = { ...preset.sig }; for (const k of SIG) if (ov["sig." + k] !== undefined) sig[k] = !!ov["sig." + k];
  if (sig.r_tint) { pal.text = mix(pal.text, pal.accent, .07); pal.muted = mix(pal.muted, pal.accent, .16); pal.line = mix(pal.line, pal.accent, .12); }
  if (sig.r_harmony) { const [L, a, b] = oklab(pal.accent), C = Math.max(Math.hypot(a, b), .1); pal.warn = lch2hex(L, C, 55); pal.ok = lch2hex(L, C, 150); }
  pal.danger = mix(pal.warn, "#e5484d", .55);
  // Derive the preset first. Explicit choices always win, independently in each scheme.
  for (const k of ["bg", "primary", "accent", "text", "side", "surface", "sunk", "muted", "line", "warn", "ok"]) {
    if (ov[sc + ":" + k]) pal[k] = ov[sc + ":" + k];
  }
  const on = (c: string) => (lum(c) > .4 ? "#111111" : "#ffffff");
  const density = P.d * (ov.dpct !== undefined ? ov.dpct / 100 : 1), r = g("r"), pill = (v: number) => (v >= 40 ? 999 : v);
  const btn = pill(g("rbtn")), rcard = g("rcard") === "auto" ? (r <= 2 ? r : Math.max(2, Math.round(r - 10 * density))) : g("rcard");
  const chip = g("rchip") === "auto" ? (btn >= 999 ? 999 : Math.max(0, Math.round(btn * .7))) : pill(g("rchip"));
  // after every other choice, so a colour the person or a lock chose is repaired too
  return { sc, dark, pal: g("contrast") === "strong" ? strengthen(pal) : pal, sig, g, edited: key => ov[key] !== undefined, density, R: { r, card: rcard, btn, chip }, on, rtl: !!rtl };
}

export function shadows(mat: string, k: number, dark: boolean, pal: Palette) {
  const c = dark ? "0,0,0" : pal.sh, hi = dark ? "rgba(255,255,255,.06)" : "rgba(255,255,255,.75)";
  let e1 = "none", e2 = "none", eb = "none";
  const e3 = mat === "brutal" ? `6px 6px 0 ${pal.text}` : `0 1px 2px rgba(${c},.10),0 12px 32px rgba(${c},${dark ? .5 : .2})`;
  if (mat === "hairline") e1 = `0 1px 0 rgba(${c},${.05 + .1 * k})`;
  if (mat === "glass") { e1 = `inset 0 1px 0 ${hi},0 1px 2px rgba(${c},${.05 + .05 * k}),0 ${4 + 8 * k}px ${12 + 10 * k}px rgba(${c},${.04 + .1 * k})`; e2 = `inset 0 1px 0 ${hi},0 2px 4px rgba(${c},${.04 + .04 * k}),0 ${10 + 14 * k}px ${30 + 20 * k}px rgba(${c},${.06 + .12 * k})`; }
  if (mat === "clay") { e1 = `0 ${1 + 3 * k}px 0 rgba(${c},${.04 + .05 * k}),0 ${4 + 10 * k}px ${10 + 14 * k}px -6px rgba(${c},${.05 + .14 * k}),inset 0 2px 0 ${hi},inset 0 -3px 6px rgba(${c},${.02 + .05 * k})`; e2 = `0 ${2 + 4 * k}px 0 rgba(${c},${.03 + .04 * k}),0 ${8 + 16 * k}px ${20 + 20 * k}px -10px rgba(${c},${.06 + .16 * k}),inset 0 2px 0 ${hi}`; eb = `0 ${2 + 2 * k}px 0 rgba(${c},.28),inset 0 1px 0 rgba(255,255,255,.25)`; }
  if (mat === "elite") { e1 = `0 0 0 1px rgba(${c},.05),0 1px 2px rgba(${c},${.05 + .05 * k}),0 ${2 + 4 * k}px ${4 + 6 * k}px rgba(${c},${.03 + .05 * k}),0 ${8 + 10 * k}px ${16 + 16 * k}px rgba(${c},${.04 + .06 * k})`; e2 = `0 0 0 1px rgba(${c},.05),0 2px 4px rgba(${c},${.04 + .04 * k}),0 ${8 + 8 * k}px ${16 + 16 * k}px rgba(${c},${.04 + .06 * k}),0 ${24 + 16 * k}px ${48 + 24 * k}px rgba(${c},${.04 + .08 * k})`; eb = `inset 0 1px 0 rgba(255,255,255,.18),0 1px 2px rgba(${c},.25)`; }
  if (mat === "brutal") { const o = Math.round(2 + 5 * k); e1 = `${o}px ${o}px 0 ${pal.text}`; e2 = `${o + 2}px ${o + 2}px 0 ${pal.text}`; eb = `${Math.max(2, o - 2)}px ${Math.max(2, o - 2)}px 0 ${pal.text}`; }
  return { e1, e2, e3, eb };
}

/** A token that is a number from 0 to 100, as a fraction of one; a theme that does not name it, or names nonsense, has none (0). */
export const percent = (T: Resolved, key: string): number => { const v = Number(T.g(key)); return Number.isFinite(v) ? Math.min(100, Math.max(0, v)) / 100 : 0; };

/** How the person's own messages may look (Nuah Harness ADR 0210). */
export const BUBBLES = ["glass", "quiet", "solid", "edge"];

/** Glass in four levels (ADR 0210): level 2 is the theme's own blur and opacity, the others follow from them, so the order of the heights always holds.
 *  The more a thing floats, the more it blurs, the more it is filled, the brighter its edge and the richer the colour behind it. The fills are white
 *  (over a dark scheme a little, over a light one more); nothing is ever more than nearly solid. */
export function glassLevels(dark: boolean, alpha: number, blur: number): Record<string, string> {
  const base = (dark ? .075 : .46) * (alpha / 55), fill = [.6, 1, 1.6, 2.4], mult = [.67, 1, 1.42, 2], sat = [125, 140, 160, 180];
  const edge = dark ? [.08, .12, .17, .23] : [.5, .62, .76, .9], b = Math.max(0, blur);
  const v: Record<string, string> = {};
  for (let i = 0; i < 4; i++) {
    const n = i + 1;
    v[`--glass-${n}-fill`] = `rgba(255,255,255,${+Math.min(.95, base * fill[i]!).toFixed(3)})`;
    v[`--glass-${n}-blur`] = Math.round(b * mult[i]!) + "px";
    v[`--glass-${n}-edge`] = `rgba(255,255,255,${edge[i]})`;
    v[`--glass-${n}-sat`] = sat[i] + "%";
  }
  return v;
}

/** A flat preset can use 0/100 to mean no glass. Use the same usable starting
 * values for every glass style. Personal edits, including zero blur, always win. */
export function glassSettings(preset: Preset, edits: Overrides = {}) {
  const base = preset.tokens;
  const solid = base.material !== "glass" && base.blur === 0 && base.alpha === 100;
  return { blur: edits.blur ?? (solid ? 18 : base.blur), alpha: edits.alpha ?? (solid ? 58 : base.alpha) };
}

/** The CSS custom properties for a resolved theme. */
export function tokens(T: Resolved, preset: Preset): Record<string, string> {
  const { pal, dark, g, sig, R, density } = T, P = preset.tokens, mat = g("material"), k = g("depth") / 100, sh = shadows(mat, k, dark, pal);
  const style = g("glass");
  const lit = style === "frosted" || style === "liquid" || style === "levels";
  const settings = glassSettings(preset, {
    blur: T.edited("blur") ? g("blur") : undefined,
    alpha: T.edited("alpha") ? g("alpha") : undefined,
  });
  const glass = mat === "glass", a = g("alpha") / 100;
  const blur = lit ? settings.blur : glass || T.edited("blur") ? g("blur") : 0;
  const al = (h: string) => glass ? rgba(h, a) : h;
  const bcol = mat === "terminal" ? pal.line : ({ text: pal.text, soft: rgba(pal.text, dark ? .16 : .12) } as Record<string, string>)[P.bcol] || pal.line;
  const ff = (n: string) => (T.rtl && n !== "ui" ? ARABIC + "," : "") + FONTS[n];
  const ln = rgba(pal.text, dark ? .1 : .08), tex = g("texture");
  const hard = mat === "brutal" || P.bcol === "text";
  // stronger contrast is for people who cannot see a faint line: every drawn border is then the solid colour
  const strong = g("contrast") === "strong";
  // on a light page the warning is a shade deeper than the palette's; under stronger contrast, whichever of the two reads better
  const deep = dark ? pal.warn : mix(pal.warn, "#000000", .15), warn = strong && worst(pal.warn, pal) > worst(deep, pal) ? pal.warn : deep;
  const v = {
    "--bg": pal.bg, "--surface": pal.surface, "--text": pal.text, "--muted": pal.muted, "--accent": pal.accent, "--danger": pal.danger, "--on-danger": strong ? readable(pal.danger) : "#ffffff", "--on-accent": T.on(pal.accent),
    "--primary": pal.primary, "--on-primary": T.on(pal.primary), "--warn": warn, "--ok": pal.ok, "--warn-bg": `color-mix(in srgb, ${pal.warn} 18%, ${pal.surface})`,
    "--line-strong": hard ? pal.text : pal.line, "--line": hard ? pal.text : strong ? pal.line : rgba(pal.line, .6), "--raised": sig.r_tier ? mix(pal.surface, pal.text, .1) : pal.surface, "--col-bg": glass ? rgba(pal.sunk, Math.max(.25, a - .25)) : pal.sunk,
    "--glass": al(pal.surface), "--glass-side": al(pal.side),
    // frosted glass is the surface at this much, over a blurred and more saturated picture, a grain, and a light along its edge (Fluent's acrylic, Apple's materials)
    "--glass-fill": (lit ? settings.alpha : glass || T.edited("alpha") ? g("alpha") : 100) + "%", "--glass-edge": dark ? "rgba(255,255,255,.16)" : "rgba(255,255,255,.95)", "--glass-noise": g("grain") === false ? "none" : GRAIN, "--p-high": pal.warn, "--p-urgent": pal.danger,
    "--r-lg": R.r + "px", "--r-md": R.card + "px", "--r-sm": Math.min(R.btn, 12) + "px", "--r-btn": R.btn + "px", "--r-chip": R.chip + "px",
    "--bw": g("bw") + "px", "--bstyle": mat === "terminal" ? "dashed" : "solid", "--bc": strong ? (hard ? pal.text : pal.line) : glass ? (dark ? "rgba(255,255,255,.12)" : "rgba(255,255,255,.7)") : (hard ? pal.text : bcol),
    "--sh": dark ? "0,0,0" : pal.sh, "--sunk": pal.sunk, "--shadow-1": sh.e2, "--shadow-card": sh.e1, "--shadow-2": sh.e3,
    // a floating surface (a menu, a popover, the Format bar before it sticks) always lifts off what is under it, whatever the
    // material: a background one step off the page's, and a medium shadow (as shadcn's popover: bg-popover, border, shadow-md)
    "--float-bg": floatBg(pal.surface, dark),
    "--shadow-float": mat === "brutal" ? sh.e2 : `0 1px 2px rgba(${dark ? "0,0,0" : pal.sh},${dark ? .3 : .06}),0 6px 16px -4px rgba(${dark ? "0,0,0" : pal.sh},${dark ? .5 : .16})`, "--shadow-btn": sh.eb, "--blur": blur + "px",
    "--gap": g("gap") + "px", "--frame": g("frame") + "px", "--d": String(density), "--fs": g("fs") + "px",
    "--font": ff(g("font")), "--head": ff(g("headface") === "pixel" ? "pixel" : g("head")), "--hw": String(g("hw")), "--hls": P.hls, "--ls": P.ls, "--tt": g("tt"),
    // a theme that names no bright set gets five colours drawn from its own palette, so its markers belong to it
    ...Object.fromEntries((g("bright") ? brights(g("bright"), dark) : own(pal)).flatMap((c, i) => [["--c" + (i + 1), c], ["--on-c" + (i + 1), readable(c)]])),
    ...glassLevels(dark, settings.alpha, settings.blur),
    // a dark panel behind the workspace and the dots on it: the page paints them (the canvas is behind everything, the dots must be over the panel); black over the dark scheme, white over the light
    "--panel-k": String(+percent(T, "panel").toFixed(2)), "--panel-dots": String(+percent(T, "panel_dots").toFixed(2)), "--panel-rgb": dark ? "0 0 0" : "255 255 255",
    "--bg-image": tex === "stripes" ? `repeating-linear-gradient(135deg,${ln} 0 1px,transparent 1px 12px)`
      : tex === "crosshatch" ? [45,135].map(angle => `repeating-linear-gradient(${angle}deg,${ln} 0 1px,transparent 1px 18px)`).join(",")
      : tex === "dots" ? `radial-gradient(${ln} 1.2px,transparent 1.4px)` : tex === "grid" ? `linear-gradient(${ln} 1px,transparent 1px),linear-gradient(90deg,${ln} 1px,transparent 1px)` : "none",
    "--bg-size": tex === "dots" ? "16px 16px" : tex === "grid" ? "24px 24px" : "auto",
  };
  return v;
}

/** What a resolved theme says on <html> beside the variables: `data-*` attributes and `sig-*` classes by name, null for one that is not there. */
export function attributes(T: Resolved, reducedMotion: boolean): Record<string, string | null> {
  const look = { bright: "arcade", glass: "quiet", motion: "off", rim: "off", icons: "line", headface: "clean" };
  const bubble = T.g("bubble");
  const v: Record<string, string | null> = { "data-scheme": T.dark ? "dark" : "light", "data-material": String(T.g("material")), "data-layout": String(T.g("layout") || "panels") };
  for (const k in look) v["data-" + k] = String(T.g(k) || look[k as keyof typeof look]);
  // grain on glass is on unless a theme or the person says it is off (ADR 0211)
  v["data-grain"] = T.g("grain") === false ? "off" : null;
  // the panel and the person's bubble are said only when a theme (or the person) names them, so an older theme looks as it always did
  v["data-panel"] = percent(T, "panel") > 0 ? "on" : null;
  v["data-panel-dots"] = percent(T, "panel_dots") > 0 ? "on" : null;
  v["data-bubble"] = typeof bubble === "string" && BUBBLES.includes(bubble) ? bubble : null;
  // less movement when the device asks for it; the border sweep is a light, not travel, so the person's own choice for it stays
  if (reducedMotion) v["data-motion"] = "off";
  v["data-texture"] = String(T.g("texture") || "none");
  for (const k of SIG) v["sig-" + k] = T.sig[k] ? "on" : null;
  return v;
}

/** The names of the CSS variables, `data-*` attributes and `sig-*` classes that two people's choices would set differently on the same preset. */
export function differs(preset: Preset, a: Overrides, b: Overrides, sc: Scheme): string[] {
  const said = (ov: Overrides): Record<string, string | null> => { const T = resolve(preset, ov, sc, false); return { ...tokens(T, preset), ...attributes(T, false) }; };
  const x = said(a), y = said(b);
  return Object.keys({ ...x, ...y }).filter((k) => (x[k] ?? null) !== (y[k] ?? null));
}

/** What the engine draws behind the page stays behind it, whatever stylesheet the product has: fixed to the window, under the content, never in the way of the pointer.
 *  Set through the CSSOM (the policy forbids style attributes, not this). A product that forgot the rule used to get the orbit rings in the page's own flow. */
export function behind(el: HTMLElement | SVGElement): void {
  const st = el.style;
  for (const [k, v] of [["position", "fixed"], ["top", "0"], ["left", "0"], ["width", "100%"], ["height", "100%"], ["z-index", "-1"], ["pointer-events", "none"]]) st.setProperty(k, v);
}

/** The backdrop (orbit rings) and the paper grain are inline SVG, never images. */
export function backdrop(T: Resolved, _preset: Preset): void {
  const tex = T.g("texture"), pal = T.pal;
  let el: Element | null = document.getElementById("backdrop");
  if (tex !== "orbit") { if (el) el.remove(); } else {
    if (!el) { el = document.createElementNS("http://www.w3.org/2000/svg", "svg"); el.id = "backdrop"; el.setAttribute("aria-hidden", "true"); el.setAttribute("focusable", "false"); el.setAttribute("viewBox", "0 0 1400 1000"); el.setAttribute("preserveAspectRatio", "xMaxYMin slice"); document.body.prepend(el); }
    behind(el as SVGElement);
    const c = pal.accent;
    el.innerHTML = `<g fill="none" stroke="${c}" stroke-opacity=".5"><circle cx="1000" cy="260" r="150" fill="${c}" fill-opacity=".22" stroke="none"/><circle cx="1000" cy="260" r="270"/><circle cx="1000" cy="260" r="400" stroke-opacity=".35"/><circle cx="1000" cy="260" r="560" stroke-opacity=".25"/><circle cx="250" cy="900" r="200" stroke-opacity=".25"/><circle cx="250" cy="900" r="340" stroke-opacity=".15"/><circle cx="870" cy="170" r="9" fill="${c}" stroke="none"/></g>`;
  }
  let gr: SVGSVGElement | HTMLElement | null = document.getElementById("grain");
  if (tex !== "grain") { if (gr) gr.remove(); return; }
  if (!gr) {
    gr = document.createElementNS("http://www.w3.org/2000/svg", "svg") as SVGSVGElement; gr.id = "grain"; gr.setAttribute("aria-hidden", "true"); gr.setAttribute("focusable", "false");
    gr.innerHTML = '<filter id="grain-f"><feTurbulence type="fractalNoise" baseFrequency=".8" numOctaves="2" stitchTiles="stitch"/><feColorMatrix values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 .55 0"/></filter><rect width="100%" height="100%" filter="url(#grain-f)"/>';
    document.body.append(gr);
  }
  behind(gr as SVGSVGElement);
  (gr as SVGSVGElement).style.opacity = T.dark ? ".07" : ".09"; (gr as SVGSVGElement).style.mixBlendMode = T.dark ? "screen" : "multiply";
}

import { startBackdrop, speedOf, isField, type Running } from "./backdrop-canvas";
import { clearMedia, showMedia } from "./media-backdrop";
const root = document.documentElement;
/** The five colours the backdrops and the markers share: the look's bright set, or the theme's own palette when it names none. */
export const backdropColours = (T: Resolved): string[] => (T.g("bright") ? brights(T.g("bright"), T.dark) : own(T.pal));

export function apply(preset: Preset, ov: Overrides | undefined, schemePref: string | undefined, rtl: boolean): Resolved {
  const T = resolve(preset, ov, schemePref, rtl), v = tokens(T, preset);
  for (const k in v) root.style.setProperty(k, v[k]);
  root.style.colorScheme = T.dark ? "dark" : "light";
  const reducedMotion = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  for (const [name, value] of Object.entries(attributes(T, reducedMotion))) {
    if (name.startsWith("sig-")) root.classList.toggle(name, value !== null);
    else if (value === null) root.removeAttribute(name);
    else root.setAttribute(name, value);
  }
  let meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]'); if (!meta) { meta = document.createElement("meta"); meta.name = "theme-color"; document.head.append(meta); } meta.content = T.pal.bg;
  backdrop(T, preset);
  field(T);
  media(T);
  followPointer(root.dataset.motion !== "off");
  return T;
}

let following = false;
const point = (e: PointerEvent) => { root.style.setProperty("--px", e.clientX + "px"); root.style.setProperty("--py", e.clientY + "px"); };
/** The specular light of glass (--px, --py) follows the pointer, but only while the look is allowed to move. */
function followPointer(on: boolean): void {
  if (on === following) return;
  following = on;
  if (on) window.addEventListener("pointermove", point, { passive: true }); else window.removeEventListener("pointermove", point);
}

let running: Running | null = null;
/** How strong the person wants the backdrop (10 to 100; 50 is how it always was). */
const strengthOf = (T: Resolved): number => { const v = Number(T.g("backdrop_strength")); return (Number.isFinite(v) && v >= 10 ? Math.min(100, v) : 50) / 100; };

/** The canvas backdrops (voxels, dust, aurora, mesh, waves, stars, rain, bubbles) live on one canvas that is put in and taken out as the texture changes. */
function field(T: Resolved): void {
  const tex = T.g("texture"), on = isField(tex);
  let c = document.getElementById("backdrop-canvas") as HTMLCanvasElement | null;
  if (!on) { running?.stop(); running = null; c?.remove(); if (document.documentElement.dataset.backdrop === "canvas") delete document.documentElement.dataset.backdrop; return; }
  const scene = { kind: tex, pal: backdropColours(T), light: !T.dark, speed: speedOf(root.dataset.motion || "off"), dim: strengthOf(T) };
  if (!c) { c = document.createElement("canvas"); c.id = "backdrop-canvas"; c.setAttribute("aria-hidden", "true"); document.body.prepend(c); }
  behind(c);
  document.documentElement.dataset.backdrop = "canvas";
  if (running) running.update(scene); else running = startBackdrop(c, scene);
}

/** An own picture, GIF or video behind the page, when the texture says `media` and a file is chosen. */
function media(T: Resolved): void {
  const id = T.g("backdrop_media");
  if (T.g("texture") === "media" && typeof id === "string" && id) void showMedia(id, { strength: strengthOf(T), still: root.dataset.motion === "off" });
  else clearMedia();
}

/** A floating surface's background: one step lighter than the surface in the dark, nearer white in the light; a white surface gets a faint grey so the two still differ. */
export function floatBg(surface: string, dark: boolean): string {
  const up = mix(surface, "#ffffff", dark ? .06 : .7);
  return up.toLowerCase() !== surface.toLowerCase() ? up : mix(surface, "#000000", .03);
}
