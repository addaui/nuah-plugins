// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { apca, apply, brights, lum, mix, paintField, quiet, resolve, tokens, type Preset } from "../src";

const pal = (bg: string, text: string) => ({ bg, surface: "#ffffff", side: "#f4f4f4", sunk: "#eeeeee", text, muted: "#666666", line: "#d0d0d0", accent: "#0b7a70", primary: "#111111", warn: "#d9a232", ok: "#3fa56b", danger: "#c23b28", sh: "20,40,36" });
const preset: Preset = {
  schema: "theme/1",
  tokens: { d: 1, r: 16, rbtn: 12, rcard: "auto", rchip: "auto", material: "hairline", depth: 50, alpha: 100, blur: 0, bw: 1, bcol: "line", gap: 12, frame: 12, fs: 15, font: "system", head: "system", hw: 650, hls: "0", ls: "0", tt: "none", texture: "none" },
  sig: { r_tier: false },
  light: pal("#e4eae8", "#12201d"),
  dark: pal("#0f1112", "#e8eceb"),
};

describe("theme engine", () => {
  it("mixes and measures colours", () => {
    expect(mix("#000000", "#ffffff", 0.5)).toBe("#808080");
    expect(lum("#ffffff")).toBeCloseTo(1, 3);
    expect(apca("#000000", "#ffffff")).toBeGreaterThan(100);
  });

  it("writes the variables the stylesheet reads, for the chosen scheme", () => {
    const light = tokens(resolve(preset, {}, "light", false), preset);
    expect(light["--bg"]).toBe("#e4eae8");
    expect(light["--r-lg"]).toBe("16px");
    const dark = tokens(resolve(preset, {}, "dark", false), preset);
    expect(dark["--bg"]).toBe("#0f1112");
  });

  it("a floating surface always lifts: its own background and a shadow whatever the material", () => {
    for (const material of ["hairline", "flat", "glass", "clay", "brutal"]) {
      const p = { ...preset, tokens: { ...preset.tokens, material } } as Preset;
      for (const scheme of ["light", "dark"] as const) {
        const t = tokens(resolve(p, {}, scheme, false), p);
        expect(t["--shadow-float"], material + scheme).toBeTruthy();
        expect(t["--shadow-float"]).not.toBe("none");
        expect(t["--float-bg"]).toBeTruthy();
        expect(t["--float-bg"]).not.toBe(t["--surface"]);
      }
    }
  });

  it("a person's colour override wins, and a new background re-derives the surfaces", () => {
    const t = tokens(resolve(preset, { "light:accent": "#ff0000", "light:bg": "#ddeeff" }, "light", false), preset);
    expect(t["--accent"]).toBe("#ff0000");
    expect(t["--bg"]).toBe("#ddeeff");
    expect(t["--surface"]).not.toBe("#ffffff");
  });

  it("puts the Arabic font first for right-to-left, and lets a product supply its own with --font-ar", () => {
    expect(tokens(resolve(preset, {}, "light", true), preset)["--font"]).toMatch(/^var\(--font-ar,"Noto Sans Arabic"\)/);
  });
  it("takes the interface font of the language for font: ui, with no Arabic font in front of it in either direction", () => {
    const ui = { ...preset, tokens: { ...preset.tokens, font: "ui", head: "ui" } };
    for (const rtl of [false, true]) {
      const t = tokens(resolve(ui, {}, "light", rtl), ui);
      expect(t["--font"]).toMatch(/^var\(--font-ui,system-ui/);
      expect(t["--head"]).toBe(t["--font"]);
    }
  });


  it("applies to <html> through the CSSOM", () => {
    apply(preset, {}, "dark", false);
    expect(document.documentElement.dataset.scheme).toBe("dark");
    expect(document.documentElement.style.getPropertyValue("--bg")).toBe("#0f1112");
  });

  it("sets the five bright colours of the chosen set, deeper in the light scheme", () => {
    expect(brights("aurora", true)).toHaveLength(5);
    expect(brights("aurora", false)).not.toEqual(brights("aurora", true));
    expect(brights("nonsense", true)).toEqual(brights("arcade", true));
    expect(brights("lime", true).every((c) => c === "#c8ff2e")).toBe(true);
    const p = { ...preset, tokens: { ...preset.tokens, bright: "ember" } } as Preset;
    const dark = tokens(resolve(p, {}, "dark", false), p), light = tokens(resolve(p, {}, "light", false), p);
    expect(dark["--c1"]).toBe("#ff8a3d");
    expect(light["--c1"]).toBe("#f26a0f");
    expect(tokens(resolve(preset, {}, "dark", false), preset)["--c1"]).toBe(brights("arcade", true)[0]);
  });

  it("states the look on <html> so the product's styles can follow it, and moves less when asked", () => {
    const set = (m: boolean) => { window.matchMedia = ((q: string) => ({ matches: m && q.includes("reduce"), addEventListener() {}, removeEventListener() {} })) as unknown as typeof matchMedia; };
    const p = { ...preset, tokens: { ...preset.tokens, glass: "liquid", motion: "lively", rim: "slow", icons: "pixel", headface: "pixel", bright: "ember" } } as Preset;
    set(false); apply(p, {}, "dark", false);
    const d = document.documentElement.dataset;
    expect([d.glass, d.motion, d.rim, d.icons, d.headface, d.bright]).toEqual(["liquid", "lively", "slow", "pixel", "pixel", "ember"]);
    set(true); apply(p, {}, "dark", false);
    expect(document.documentElement.dataset.motion).toBe("off");
    expect(document.documentElement.dataset.rim, "the sweep is a light, not travel: the person's own setting stays").toBe("slow");
    apply(preset, {}, "dark", false);
    expect([d.glass, d.motion, d.rim, d.icons, d.headface]).toEqual(["quiet", "off", "off", "line", "clean"]);
  });

  it("draws headings in the pixel face when the look says so, and Arabic headings still get an Arabic face first", () => {
    const px = { ...preset, tokens: { ...preset.tokens, headface: "pixel" } } as Preset;
    expect(tokens(resolve(px, {}, "dark", false), px)["--head"]).toMatch(/^"Pixelify Sans"/);
    expect(tokens(resolve(preset, {}, "dark", false), preset)["--head"]).not.toMatch(/Pixelify/);
    expect(tokens(resolve(px, {}, "dark", true), px)["--head"]).toMatch(/^var\(--font-ar,"Noto Sans Arabic"\).*Pixelify Sans/);
  });

  it("lets the light on glass follow the pointer only while the look moves", () => {
    window.matchMedia = (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as unknown as typeof matchMedia;
    const move = (x: number, y: number) => window.dispatchEvent(new MouseEvent("pointermove", { clientX: x, clientY: y }));
    const live = { ...preset, tokens: { ...preset.tokens, motion: "calm" } } as Preset;
    apply(live, {}, "dark", false); move(40, 90);
    expect([document.documentElement.style.getPropertyValue("--px"), document.documentElement.style.getPropertyValue("--py")]).toEqual(["40px", "90px"]);
    apply(preset, {}, "dark", false); move(5, 6);
    expect(document.documentElement.style.getPropertyValue("--px"), "a still look keeps its light still").toBe("40px");
  });

  it("draws the backdrop on one hidden canvas, and takes it away for any other texture", () => {
    HTMLCanvasElement.prototype.getContext = (() => null) as never; // jsdom draws nothing; the canvas element is what is checked
    window.matchMedia = (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as unknown as typeof matchMedia;
    for (const texture of ["voxels", "dust", "aurora"]) {
      const p = { ...preset, tokens: { ...preset.tokens, texture } } as Preset;
      apply(p, {}, "dark", false);
      const c = document.querySelectorAll("canvas#backdrop-canvas");
      expect(c, texture).toHaveLength(1);
      expect(c[0].getAttribute("aria-hidden")).toBe("true");
    }
    apply(preset, {}, "dark", false);
    expect(document.getElementById("backdrop-canvas")).toBeNull();
  });

  it("paints each field with squares, keeps the page's middle quiet, and paints nothing for none", () => {
    const calls: string[] = [], alphas: number[] = [];
    const g = new Proxy({ globalAlpha: 1 } as Record<string, unknown>, {
      get: (o, k: string) => (k in o ? o[k] : (...a: unknown[]) => { calls.push(k); if (k === "fillRect" || k === "fill" || k === "stroke") alphas.push(o.globalAlpha as number); void a; }),
      set: (o, k: string, v) => { o[k] = v; return true; },
    }) as unknown as CanvasRenderingContext2D;
    const pal = brights("arcade", true);
    for (const kind of ["voxels", "dust", "aurora"] as const) { calls.length = 0; paintField(g, kind, { w: 800, h: 600, time: 2, speed: 1, pal, light: false, seed: 7 }); expect(calls.length, kind).toBeGreaterThan(20); }
    calls.length = 0; paintField(g, "none" as never, { w: 800, h: 600, time: 0, speed: 0, pal, light: false, seed: 7 });
    expect(calls).toEqual(["clearRect"]);
    expect(quiet(0.55)).toBeLessThan(quiet(0.05));
    expect(quiet(0.95)).toBeGreaterThan(quiet(0.55));
    const still = (time: number) => { alphas.length = 0; calls.length = 0; paintField(g, "voxels", { w: 800, h: 600, time, speed: 0, pal, light: false, seed: 7 }); return calls.join(",") + alphas.join(","); };
    expect(still(0), "with no speed the picture does not change over time").toBe(still(9));
  });
});
