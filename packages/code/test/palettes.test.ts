// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { applyCodeOptions, DEFAULTS, PALETTES, SLOTS, type CodeOptions } from "../src/options";
import { logoFor, letters } from "../src/logos";

const lum = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
};
const ratio = (a: string, b: string) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x! + 0.05) / (y! + 0.05); };
// the code surface of the Harness: oklch(0.269 0 0) and oklch(0.97 0 0)
const SURFACE = { dark: "#262626", light: "#f5f5f5" };

describe("palettes", () => {
  it("every named palette is readable on the code surface in both modes", () => {
    for (const [name, p] of Object.entries(PALETTES)) {
      if (name === "match") continue;
      for (const mode of ["dark", "light"] as const) {
        for (const slot of SLOTS) expect(ratio(p[mode][slot], SURFACE[mode]), `${name} ${mode} ${slot}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });
  it("match the theme uses the theme's own colours, deepened on a light surface", () => {
    expect(PALETTES.match.dark.k).toBe("var(--c3)");
    expect(PALETTES.match.light.k).toContain("color-mix");
  });
});

describe("the options of a code block", () => {
  const on = (o: Partial<CodeOptions>) => { const root = document.createElement("html"); applyCodeOptions({ ...DEFAULTS, ...o }, root); return root; };
  it("are set as attributes and custom properties on the page, no style attribute", () => {
    const r = on({ palette: "dracula", numbers: false, wrap: true, size: 15, tab: 2, maxLines: 10 });
    expect(r.dataset.codePalette).toBe("dracula");
    expect(r.dataset.codeNumbers).toBe("off");
    expect(r.dataset.codeWrap).toBe("on");
    expect(r.style.getPropertyValue("--code-fs")).toBe("15px");
    expect(r.style.getPropertyValue("--code-tab")).toBe("2");
    expect(r.style.getPropertyValue("--code-max")).toBe("10");
    expect(r.style.getPropertyValue("--ck-d")).toBe(PALETTES.dracula.dark.k);
    expect(r.style.getPropertyValue("--ck-l")).toBe(PALETTES.dracula.light.k);
  });
  it("allow a height without a limit", () => {
    expect(on({ maxLines: 0 }).style.getPropertyValue("--code-max")).toBe("none");
  });
  it("fall back to the defaults for what is wrong", () => {
    const r = on({ palette: "nope" as never, size: 3, tab: 99, maxLines: -4 });
    expect(r.dataset.codePalette).toBe(DEFAULTS.palette);
    expect(r.style.getPropertyValue("--code-fs")).toBe(`${DEFAULTS.size}px`);
    expect(r.style.getPropertyValue("--code-tab")).toBe(String(DEFAULTS.tab));
    expect(r.style.getPropertyValue("--code-max")).toBe(String(DEFAULTS.maxLines));
  });
});

describe("language logos", () => {
  it("draw a known language with plain shapes only", () => {
    const l = logoFor("python")!;
    expect(l.viewBox).toMatch(/^0 0 \d+ \d+$/);
    expect(l.body).toContain("<path");
    expect(l.body).not.toMatch(/style=|<script|on\w+=/i);
  });
  it("know common names, and have none for what they do not know", () => {
    expect(logoFor("ts")).toBe(logoFor("typescript"));
    expect(logoFor("klingon")).toBeUndefined();
  });
  it("give the letters of a language for a square badge", () => {
    expect(letters("typescript")).toBe("TS");
    expect(letters("python")).toBe("PY");
    expect(letters("")).toBe("TXT");
    expect(letters("some-long-name")).toBe("SO");
  });
});
