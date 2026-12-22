import type { Slot } from "./highlight";

export const SLOTS: Slot[] = ["k", "s", "n", "c", "f", "t", "v", "m"];
type Colours = Record<Slot, string>;
export interface Palette { dark: Colours; light: Colours }

/** The colours of code. `match` takes the theme's own five colours (deepened on a light surface); the others are fixed and
 *  each colour holds 4.5 to 1 on the code surface in both modes. */
export const PALETTES = {
  match: {
    dark: { k: "var(--c3)", s: "var(--c2)", n: "var(--c4)", c: "color-mix(in oklch, var(--foreground) 60%, transparent)", f: "var(--c1)", t: "var(--c5)", v: "color-mix(in oklch, var(--c1) 55%, var(--foreground))", m: "color-mix(in oklch, var(--foreground) 80%, transparent)" },
    light: { k: "color-mix(in oklch, var(--c3) 62%, black)", s: "color-mix(in oklch, var(--c2) 55%, black)", n: "color-mix(in oklch, var(--c4) 55%, black)", c: "color-mix(in oklch, var(--foreground) 66%, transparent)", f: "color-mix(in oklch, var(--c1) 58%, black)", t: "color-mix(in oklch, var(--c5) 62%, black)", v: "color-mix(in oklch, var(--c1) 45%, var(--foreground))", m: "color-mix(in oklch, var(--foreground) 82%, transparent)" },
  },
  classic: {
    dark: { k: "#ff7b72", s: "#a5d6ff", n: "#79c0ff", c: "#8b949e", f: "#d2a8ff", t: "#ffa657", v: "#7ee787", m: "#c9d1d9" },
    light: { k: "#cf222e", s: "#0a3069", n: "#0550ae", c: "#57606a", f: "#7f4cde", t: "#953800", v: "#116329", m: "#24292f" },
  },
  monokai: {
    dark: { k: "#fa4e8c", s: "#e6db74", n: "#ae81ff", c: "#a1a18f", f: "#a6e22e", t: "#66d9ef", v: "#fd971f", m: "#f8f8f2" },
    light: { k: "#c4105a", s: "#7a6a00", n: "#6a3fc4", c: "#6b6b5c", f: "#3f7a00", t: "#00708a", v: "#a34a00", m: "#272822" },
  },
  solarized: {
    dark: { k: "#a5b300", s: "#2fb5a8", n: "#e66c42", c: "#8fa0a2", f: "#4aa0e6", t: "#e1a100", v: "#db68a4", m: "#c9d3d4" },
    light: { k: "#637000", s: "#0b6f66", n: "#b8431a", c: "#586e75", f: "#1d5e9e", t: "#8a6100", v: "#a8266f", m: "#073642" },
  },
  dracula: {
    dark: { k: "#ff79c6", s: "#f1fa8c", n: "#bd93f9", c: "#9aa3c7", f: "#50fa7b", t: "#8be9fd", v: "#ffb86c", m: "#f8f8f2" },
    light: { k: "#b3267e", s: "#6b6f00", n: "#6b3fb8", c: "#5a6290", f: "#0a7a2a", t: "#00657d", v: "#9a4d00", m: "#282a36" },
  },
  mono: {
    dark: { k: "#ffffff", s: "#d0d0d0", n: "#d0d0d0", c: "#9a9a9a", f: "#ffffff", t: "#e6e6e6", v: "#d0d0d0", m: "#bdbdbd" },
    light: { k: "#000000", s: "#2e2e2e", n: "#2e2e2e", c: "#555555", f: "#000000", t: "#1a1a1a", v: "#2e2e2e", m: "#3d3d3d" },
  },
} satisfies Record<string, Palette>;
export type PaletteName = keyof typeof PALETTES;
export const PALETTE_NAMES = Object.keys(PALETTES) as PaletteName[];

/** How a block of code is shown. `maxLines` of 0 means no limit. */
export interface CodeOptions { palette: PaletteName; numbers: boolean; wrap: boolean; size: number; tab: number; maxLines: number; autoFormat: boolean }
export const DEFAULTS: CodeOptions = { palette: "match", numbers: true, wrap: false, size: 13, tab: 4, maxLines: 24, autoFormat: false };
export const SIZES = [12, 13, 15, 17];
export const TABS = [2, 4, 8];
export const HEIGHTS = [12, 24, 40, 80, 0];

/** The options as the page's own attributes and custom properties (the policy forbids a style attribute, and this sets none). */
export function applyCodeOptions(raw: Partial<CodeOptions>, root: HTMLElement = document.documentElement): CodeOptions {
  const o: CodeOptions = {
    palette: raw.palette && raw.palette in PALETTES ? raw.palette : DEFAULTS.palette,
    numbers: raw.numbers ?? DEFAULTS.numbers,
    wrap: raw.wrap ?? DEFAULTS.wrap,
    size: raw.size !== undefined && raw.size >= 10 && raw.size <= 24 ? Math.round(raw.size) : DEFAULTS.size,
    tab: raw.tab !== undefined && raw.tab >= 1 && raw.tab <= 8 ? Math.round(raw.tab) : DEFAULTS.tab,
    autoFormat: raw.autoFormat ?? DEFAULTS.autoFormat,
    maxLines: raw.maxLines !== undefined && Number.isFinite(raw.maxLines) && raw.maxLines >= 0 ? Math.min(Math.round(raw.maxLines), 1000) : DEFAULTS.maxLines,
  };
  root.dataset.codePalette = o.palette;
  root.dataset.codeNumbers = o.numbers ? "on" : "off";
  root.dataset.codeWrap = o.wrap ? "on" : "off";
  root.style.setProperty("--code-fs", `${o.size}px`);
  root.style.setProperty("--code-tab", String(o.tab));
  root.style.setProperty("--code-max", o.maxLines === 0 ? "none" : String(o.maxLines));
  for (const slot of SLOTS) {
    root.style.setProperty(`--c${slot}-d`, PALETTES[o.palette].dark[slot]);
    root.style.setProperty(`--c${slot}-l`, PALETTES[o.palette].light[slot]);
  }
  return o;
}
