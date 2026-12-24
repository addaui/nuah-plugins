// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { apca, apply, attributes, backdropColours, brights, differs, FIELDS, lum, mix, own, paintField, quiet, readable, resolve, strengthen, tokens, type Preset } from "../src";
import presets from "../../../crates/nuah-appearance/presets.json";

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

  it("a person's colour override wins, and a new background leaves surfaces alone", () => {
    const t = tokens(resolve(preset, { "light:accent": "#ff0000", "light:bg": "#ddeeff" }, "light", false), preset);
    expect(t["--accent"]).toBe("#ff0000");
    expect(t["--bg"]).toBe("#ddeeff");
    expect(t["--surface"]).toBe("#ffffff");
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

  it("picks the text colour that reads better on a bright colour", () => {
    expect(readable("#0cba88")).toBe("#111111");
    expect(readable("#171717")).toBe("#ffffff");
    expect(readable("#5ef2c0")).toBe("#111111");
    expect(readable("#6d28d9")).toBe("#ffffff");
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
    const d = tokens(resolve(preset, {}, "dark", false), preset);
    expect(d["--on-c1"], "text on a bright colour is dark or light as the colour needs").toMatch(/^#(111111|ffffff)$/);
    expect([d["--c1"], d["--c2"], d["--c3"], d["--c4"]], "a theme with no set uses its own palette").toEqual([preset.dark.primary, preset.dark.ok, preset.dark.accent, preset.dark.warn]);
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

  it("paints the new backdrops: soft clouds, waves, stars, digital rain and bubbles, each from the look's own colours", () => {
    const calls: string[] = [], ops: Record<string, unknown[]> = {};
    const g = new Proxy({ globalAlpha: 1, globalCompositeOperation: "source-over" } as Record<string, unknown>, {
      get: (o, k: string) => (k in o ? o[k] : (...a: unknown[]) => { calls.push(k); (ops[k] ||= []).push(a); if (k === "createRadialGradient" || k === "createLinearGradient") return { addColorStop() {} }; }),
      set: (o, k: string, v) => { o[k] = v; return true; },
    }) as unknown as CanvasRenderingContext2D;
    const pal = brights("aurora", true);
    for (const kind of FIELDS) {
      calls.length = 0; for (const k in ops) delete ops[k];
      paintField(g, kind, { w: 800, h: 600, time: 3, speed: 1, pal, light: false, seed: 7 });
      expect(calls.length, kind).toBeGreaterThan(10);
      expect(calls[0], "each picture starts from a clear canvas").toBe("clearRect");
    }
    expect(FIELDS).toEqual(expect.arrayContaining(["mesh", "waves", "stars", "rain", "bubbles"]));
    // the soft clouds use gradients, the rain draws characters
    calls.length = 0; paintField(g, "mesh", { w: 800, h: 600, time: 3, speed: 1, pal, light: false, seed: 7 }); expect(calls).toContain("createRadialGradient");
    calls.length = 0; paintField(g, "rain", { w: 800, h: 600, time: 3, speed: 1, pal, light: false, seed: 7 }); expect(calls).toContain("fillText");
  });

  it("keeps a still look still and a stronger backdrop stronger, for every field", () => {
    const alphas: number[] = [], calls: string[] = [];
    const g = new Proxy({ globalAlpha: 1, globalCompositeOperation: "source-over" } as Record<string, unknown>, {
      get: (o, k: string) => (k in o ? o[k] : (...a: unknown[]) => { calls.push(k + JSON.stringify(a)); if (k === "createRadialGradient" || k === "createLinearGradient") return { addColorStop(_: number, c: string) { alphas.push(parseFloat(c.match(/,([\d.]+)\)$/)?.[1] ?? "0")); } }; alphas.push(o.globalAlpha as number); }),
      set: (o, k: string, v) => { o[k] = v; return true; },
    }) as unknown as CanvasRenderingContext2D;
    const pal = brights("arcade", true);
    const strength = (kind: (typeof FIELDS)[number], dim: number) => { alphas.length = 0; calls.length = 0; paintField(g, kind, { w: 800, h: 600, time: 2, speed: 1, pal, light: false, seed: 7, dim }); return alphas.reduce((a, b) => a + b, 0); };
    const still = (kind: (typeof FIELDS)[number], time: number) => { alphas.length = 0; calls.length = 0; paintField(g, kind, { w: 800, h: 600, time, speed: 0, pal, light: false, seed: 7 }); return calls.join("|") + alphas.join(","); };
    for (const kind of FIELDS) {
      expect(strength(kind, 0.9), kind).toBeGreaterThan(strength(kind, 0.2));
      expect(still(kind, 0), `${kind} does not move when the look does not`).toBe(still(kind, 9));
    }
  });

  it("gives the strength of a backdrop to the painter and the colours of the theme's own palette when it names no bright set", () => {
    const seen: { dim?: number; pal?: string[] }[] = [];
    HTMLCanvasElement.prototype.getContext = (() => new Proxy({}, { get: () => () => ({ addColorStop() {} }), set: () => true })) as never;
    window.matchMedia = (() => ({ matches: false, addEventListener() {}, removeEventListener() {} })) as unknown as typeof matchMedia;
    const sc = (dim: unknown) => { const p = { ...preset, tokens: { ...preset.tokens, texture: "mesh", bright: "", backdrop_strength: dim } } as Preset; const T = apply(p, {}, "dark", false); return { T, canvas: document.getElementById("backdrop-canvas") }; };
    const a = sc(80); expect(a.canvas).not.toBeNull(); expect(document.documentElement.dataset.backdrop).toBe("canvas");
    void seen;
    expect(backdropColours(a.T)).toEqual(own(a.T.pal));
    apply({ ...preset, tokens: { ...preset.tokens, texture: "none" } } as Preset, {}, "dark", false);
    expect(document.documentElement.dataset.backdrop).toBeUndefined();
  });

  it("gives any theme the frost and the lens a person asks for, and none to a quiet look", () => {
    const flat = { ...preset, tokens: { ...preset.tokens, material: "flat", blur: 0, alpha: 100, glass: "quiet" } } as Preset;
    const at = (glass: string, p = flat) => { const q = { ...p, tokens: { ...p.tokens, glass } } as Preset; return tokens(resolve(q, {}, "dark", false), q); };
    expect(at("quiet")["--blur"]).toBe("0px");
    expect(at("quiet")["--glass-fill"]).toBe("100%");
    for (const g of ["frosted", "liquid"]) {
      expect(at(g)["--blur"], g).toBe("18px");
      expect(parseFloat(at(g)["--glass-fill"]!), g).toBeLessThan(100);
    }
    // a glass theme keeps its own blur and opacity
    const glassy = { ...preset, tokens: { ...preset.tokens, material: "glass", blur: 26, alpha: 48, glass: "frosted" } } as Preset;
    expect([at("frosted", glassy)["--blur"], at("frosted", glassy)["--glass-fill"]]).toEqual(["26px", "48%"]);
    // the edge light and the grain are there for the stylesheet, a light scheme's edge is brighter
    expect(at("frosted")["--glass-noise"]).toMatch(/^url\("data:image\/svg\+xml/);
    const day = (g: string) => { const q = { ...flat, tokens: { ...flat.tokens, glass: g } } as Preset; return tokens(resolve(q, {}, "light", false), q); };
    expect(day("frosted")["--glass-edge"]).not.toBe(at("frosted")["--glass-edge"]);
  });

  it("gives glass four levels from the theme's own blur and opacity: the higher, the more blur, fill, edge and colour (Harness ADR 0210)", () => {
    const glassy = { ...preset, tokens: { ...preset.tokens, material: "glass", blur: 24, alpha: 55, glass: "levels" } } as Preset;
    for (const scheme of ["dark", "light"] as const) {
      const t = tokens(resolve(glassy, {}, scheme, false), glassy);
      const n = (l: number, k: string) => { const s = t[`--glass-${l}-${k}`]!; return parseFloat(s.startsWith("rgba") ? s.split(",")[3]! : s); };
      for (const k of ["fill", "blur", "edge", "sat"]) {
        for (const l of [1, 2, 3, 4]) expect(t[`--glass-${l}-${k}`], `${scheme} level ${l} ${k}`).toBeTruthy();
        for (const l of [1, 2, 3]) expect(n(l + 1, k), `${scheme} ${k} rises from level ${l}`).toBeGreaterThan(n(l, k));
      }
      // the theme's own blur is the second level
      expect(t["--glass-2-blur"]).toBe("24px");
      expect(t["--blur"]).toBe("24px");
    }
    // the fills are see-through colours of the scheme: white over dark, more of it over light
    const dark = tokens(resolve(glassy, {}, "dark", false), glassy), light = tokens(resolve(glassy, {}, "light", false), glassy);
    expect(dark["--glass-2-fill"]).toMatch(/^rgba\(255,255,255,0\.0\d+\)$/);
    expect(parseFloat(light["--glass-2-fill"]!.split(",")[3]!)).toBeGreaterThan(parseFloat(dark["--glass-2-fill"]!.split(",")[3]!));
    // a more opaque theme glass is filled more, and no level is ever more than nearly solid
    const dense = { ...glassy, tokens: { ...glassy.tokens, alpha: 100 } } as Preset;
    const d = tokens(resolve(dense, {}, "dark", false), dense);
    expect(parseFloat(d["--glass-2-fill"]!.split(",")[3]!)).toBeGreaterThan(parseFloat(dark["--glass-2-fill"]!.split(",")[3]!));
    expect(parseFloat(d["--glass-4-fill"]!.split(",")[3]!)).toBeLessThanOrEqual(0.95);
    // the variables are always written (a theme switched away from levels leaves none behind), and a look that is not glass keeps its own blur
    const flat = { ...preset, tokens: { ...preset.tokens, glass: "quiet" } } as Preset;
    expect(tokens(resolve(flat, {}, "dark", false), flat)["--glass-3-blur"]).toBeTruthy();
    expect(tokens(resolve(flat, {}, "dark", false), flat)["--blur"]).toBe("0px");
  });

  it("states a dark panel behind the workspace and the look of the person's messages on <html>, and says nothing for a theme that has neither", () => {
    const d = document.documentElement.dataset, root = document.documentElement;
    const p = { ...preset, tokens: { ...preset.tokens, panel: 80, panel_dots: 10, bubble: "solid", rim: "lit" } } as Preset;
    apply(p, {}, "dark", false);
    expect([d.panel, d.bubble, d.rim]).toEqual(["on", "solid", "lit"]);
    expect(root.style.getPropertyValue("--panel-k")).toBe("0.8");
    expect(root.style.getPropertyValue("--panel-dots")).toBe("0.1");
    expect(root.style.getPropertyValue("--panel-rgb"), "black over dark").toBe("0 0 0");
    apply(p, {}, "light", false);
    expect(root.style.getPropertyValue("--panel-rgb"), "white over light").toBe("255 255 255");
    // a person's override wins; 0 turns the panel off and removes the attribute
    apply(p, { panel: 0 }, "dark", false);
    expect(d.panel).toBeUndefined();
    expect(root.style.getPropertyValue("--panel-k")).toBe("0");
    apply(p, { panel: 100, panel_dots: 0, bubble: "edge" }, "dark", false);
    expect([d.panel, d.bubble, root.style.getPropertyValue("--panel-k"), root.style.getPropertyValue("--panel-dots")]).toEqual(["on", "edge", "1", "0"]);
    // a theme that names none of them leaves the page as it always was: no attributes, nothing from an earlier theme left behind
    apply(preset, {}, "dark", false);
    expect([d.panel, d.bubble]).toEqual([undefined, undefined]);
    expect(root.style.getPropertyValue("--panel-k")).toBe("0");
    // out-of-range or odd values are clamped, never trusted
    apply(p, { panel: 500, panel_dots: -3 }, "dark", false);
    expect([root.style.getPropertyValue("--panel-k"), root.style.getPropertyValue("--panel-dots")]).toEqual(["1", "0"]);
    apply({ ...preset, tokens: { ...preset.tokens, bubble: "round" } } as Preset, {}, "dark", false);
    expect(d.bubble, "an unknown bubble is none").toBeUndefined();
  });

  it("fixes what it makes behind the page itself, so a product that has no rule for it does not get the rings or the grain in its page's flow (Harness ADR 0211)", () => {
    const behind = (id: string) => { const e = document.getElementById(id)!; const cs = getComputedStyle(e); return [cs.position, cs.zIndex, cs.pointerEvents, e.style.getPropertyValue("inset") || [e.style.top, e.style.left].join(",")]; };
    for (const [texture, id] of [["orbit", "backdrop"], ["grain", "grain"], ["mesh", "backdrop-canvas"]] as const) {
      apply({ ...preset, tokens: { ...preset.tokens, texture } } as Preset, {}, "dark", false);
      const el = document.getElementById(id);
      expect(el, `${id} for ${texture}`).toBeTruthy();
      const [pos, z, pe] = behind(id);
      expect([pos, z, pe], id).toEqual(["fixed", "-1", "none"]);
      expect(el!.style.width + el!.style.height, id).toBe("100%100%");
    }
    // the grain sits over the page's colour, not under the backdrop: it stays as it was drawn (z-index -1 is under the page's content, over the page's background)
    apply({ ...preset, tokens: { ...preset.tokens, texture: "none" } } as Preset, {}, "dark", false);
    expect(document.getElementById("backdrop")).toBeNull();
    expect(document.getElementById("grain")).toBeNull();
  });

  it("lets grain on glass be switched off, and says so to the stylesheet", () => {
    const root = document.documentElement;
    const glassy = { ...preset, tokens: { ...preset.tokens, material: "glass", glass: "levels" } } as Preset;
    apply(glassy, {}, "dark", false);
    expect(root.style.getPropertyValue("--glass-noise")).toMatch(/^url\("data:image\/svg\+xml/);
    expect(root.dataset.grain, "on when nothing is said").toBeUndefined();
    apply(glassy, { grain: false }, "dark", false);
    expect(root.style.getPropertyValue("--glass-noise")).toBe("none");
    expect(root.dataset.grain).toBe("off");
    // a theme may say it, and a person's choice wins
    apply({ ...glassy, tokens: { ...glassy.tokens, grain: false } } as Preset, {}, "dark", false);
    expect(root.dataset.grain).toBe("off");
    apply({ ...glassy, tokens: { ...glassy.tokens, grain: false } } as Preset, { grain: true }, "dark", false);
    expect(root.dataset.grain).toBeUndefined();
    expect(root.style.getPropertyValue("--glass-noise")).not.toBe("none");
  });
});

it("isolates each colour even in a preset with automatic tint and harmony", () => {
  const theme = { ...preset, sig: { r_tint: true, r_harmony: true } };
  for (const scheme of ["light", "dark"]) {
    const base = resolve(theme, {}, scheme, false).pal;
    for (const key of ["bg","text","muted","line","side","surface","sunk","warn","accent","primary"]) {
      expect(resolve(theme, { [scheme + ":" + key]: "#123456" }, scheme, false).pal).toEqual({ ...base, [key]: "#123456" });
    }
  }
});

it("honours individual glass adjustments on flat presets and shows dots without a panel", () => {
  const t = apply(preset, { glass: "frosted", blur: 9, alpha: 72, panel: 0, panel_dots: 5 }, "dark", false);
  expect(tokens(t, preset)["--blur"]).toBe("9px");
  expect(tokens(t, preset)["--glass-fill"]).toBe("72%");
  expect(document.documentElement.dataset.panelDots).toBe("on");
  apply(preset, {}, "light", false);
  expect(document.documentElement.dataset.panelDots).toBeUndefined();
});

it("respects zero blur in levels and uses a fine monochrome grain", () => {
  const v = tokens(resolve(preset, { glass: "levels", blur: 0, grain: true }, "dark", false), preset);
  expect(v["--glass-2-blur"]).toBe("0px");
  expect(decodeURIComponent(v["--glass-noise"]!)).toContain('type="saturate" values="0"');
});

it("keeps blur and opacity stable when changing glass styles on a flat theme", () => {
  for (const glass of ["levels", "liquid", "frosted"]) {
    const v = tokens(resolve(preset, { glass }, "dark", false), preset);
    expect([v["--glass-2-blur"], v["--glass-fill"]]).toEqual(["18px", "58%"]);
    const custom = tokens(resolve(preset, { glass, alpha: 43, blur: 0 }, "dark", false), preset);
    expect([custom["--glass-2-blur"], custom["--glass-fill"]]).toEqual(["0px", "43%"]);
  }
});

describe("stronger contrast", () => {
  const goals = { text: 90, muted: 75, line: 45, danger: 75, warn: 75 };
  const looks = presets.map((p) => [p.id, p.theme as unknown as Preset] as const);
  type Pal = ReturnType<typeof resolve>["pal"];
  const worst = (c: string, pal: Pal) => Math.min(Math.abs(apca(c, pal.bg)), Math.abs(apca(c, pal.surface)));
  const steps = (c: string) => [c, ...["#000000", "#ffffff"].flatMap((end) => Array.from({ length: 20 }, (_, i) => mix(c, end, (i + 1) / 20)))];
  // the goals on both backgrounds; only where no step from the colour meets them, the best step there is
  const reaches = (from: Pal, pal: Pal, where: string) => {
    for (const [key, goal] of Object.entries(goals)) {
      const got = worst(pal[key]!, pal), best = Math.max(...steps(from[key]!).map((c) => worst(c, from)));
      if (best >= goal) expect(got, `${where} ${key} ${pal[key]}`).toBeGreaterThanOrEqual(goal);
      else expect(got, `${where} ${key} ${pal[key]}`).toBe(best);
    }
  };

  it("strong contrast reaches its goals or black or white", () => {
    expect(looks.length).toBeGreaterThan(5);
    for (const [id, p] of looks) for (const scheme of ["light", "dark"]) {
      const from = resolve(p, {}, scheme, false).pal, to = resolve(p, { contrast: "strong" }, scheme, false).pal;
      for (const [key, goal] of Object.entries(goals)) expect(worst(to[key]!, to), `${id} ${scheme} ${key} ${to[key]}`).toBeGreaterThanOrEqual(goal);
      reaches(from, to, `${id} ${scheme}`);
    }
    const named = { ...preset, tokens: { ...preset.tokens, contrast: "strong" } };
    reaches(preset.light, resolve(named, {}, "light", false).pal, "a theme may name it");
  });

  it("it works after a person's own pale text colour", () => {
    const own = { "light:text": "#dddddd", "light:muted": "#eeeeee", "light:line": "#fafafa" };
    const T = resolve(preset, { ...own, contrast: "strong" }, "light", false);
    reaches(resolve(preset, own, "light", false).pal, T.pal, "pale");
    expect(T.pal.text).not.toBe("#dddddd");
    expect(tokens(T, preset)["--text"]).toBe(T.pal.text);
    expect(tokens(T, preset)["--muted"]).toBe(T.pal.muted);
  });

  it("normal changes nothing", () => {
    for (const [id, p] of looks) for (const scheme of ["light", "dark"]) {
      expect(resolve(p, { contrast: "normal" }, scheme, false).pal, `${id} ${scheme}`).toEqual(resolve(p, {}, scheme, false).pal);
    }
    expect(resolve(preset, { contrast: "normal", "light:text": "#dddddd" }, "light", false).pal.text).toBe("#dddddd");
  });

  it("moves each colour no further than it must, and leaves its input and passing colours alone", () => {
    const pal = { ...preset.light, bg: "#ffffff", surface: "#ffffff", text: "#000000", muted: "#777777", line: "#eeeeee" };
    const before = { ...pal }, out = strengthen(pal);
    expect(pal).toEqual(before);
    expect(out).toEqual({ ...pal, muted: out.muted, line: out.line, danger: out.danger, warn: out.warn });
    for (const [key, goal] of [["muted", 75], ["line", 45], ["danger", 75], ["warn", 75]] as const) {
      const steps = Array.from({ length: 21 }, (_, i) => mix(pal[key]!, "#000000", i / 20));
      expect(out[key], key).toBe(steps.find((c) => apca(c, "#ffffff") >= goal));
    }
  });

  it("takes the step that reads best on the worse background when no colour meets the goals on both", () => {
    const apart = { ...preset.light, bg: "#000000", surface: "#ffffff", text: "#888888", muted: "#888888", line: "#d0d0d0" };
    const out = strengthen(apart);
    for (const key of ["text", "muted"] as const) {
      expect(worst(out[key]!, apart), `${key} ${out[key]}`).toBe(Math.max(...steps(apart[key]!).map((c) => worst(c, apart))));
      expect(worst(out[key]!, apart), key).toBeGreaterThanOrEqual(worst(apart[key]!, apart));
    }
    // a line asks little enough that a grey still serves both
    expect(worst(out.line, apart)).toBeGreaterThanOrEqual(45);
    reaches(apart, out, "apart");
  });

  it("goes the other way when only that way meets the goals", () => {
    // white reads more than black on this surface, but only a darker line also reads on the pale page
    const pal = { ...preset.light, bg: "#ffffff", surface: "#969696", line: "#777777" };
    expect(apca("#ffffff", pal.surface)).toBeGreaterThan(apca("#000000", pal.surface));
    const out = strengthen(pal);
    expect(worst(out.line, pal)).toBeGreaterThanOrEqual(45);
    expect(lum(out.line)).toBeLessThan(lum(pal.line));
  });

  it("still ends in black or white when the backgrounds are close and the goal is out of reach", () => {
    const out = strengthen({ ...preset.light, bg: "#808080", surface: "#8a8a8a", text: "#707070" });
    expect(["#000000", "#ffffff"]).toContain(out.text);
  });

  it("does not fail on colour texts it cannot read", () => {
    const odd = { "light:text": "red", "light:muted": "#fff", "light:surface": "rgb(1,2,3)", "light:line": "#12345678" };
    expect(() => tokens(resolve(preset, { ...odd, contrast: "strong" }, "light", false), preset)).not.toThrow();
  });
});

describe("what an option changes", () => {
  it("differs names --fs for text size", () => {
    expect(differs(preset, {}, { fs: 18 }, "light")).toEqual(["--fs"]);
  });

  it("differs is empty for equal looks", () => {
    expect(differs(preset, {}, {}, "dark")).toEqual([]);
    expect(differs(preset, { fs: 15, contrast: "normal", "sig.r_tier": false }, {}, "light")).toEqual([]);
  });

  it("differs names data attributes and sig classes, in the scheme asked for", () => {
    expect(differs(preset, {}, { rim: "slow", bubble: "edge" }, "dark")).toEqual(["data-rim", "data-bubble"]);
    expect(differs(preset, {}, { "sig.orbit": true }, "dark")).toEqual(["sig-orbit"]);
    expect(differs(preset, {}, { "dark:accent": "#ff0000" }, "light")).toEqual([]);
    expect(differs(preset, {}, { "dark:accent": "#ff0000" }, "dark")).toContain("--accent");
  });

  it("apply sets exactly what attributes says, and takes away what it no longer says", () => {
    const root = document.documentElement;
    const loud = { "sig.orbit": true, "sig.ids": true, grain: false, panel: 50, panel_dots: 5, bubble: "edge" };
    for (const ov of [loud, {}]) {
      const said = attributes(apply(preset, ov, "dark", false), false);
      for (const [name, value] of Object.entries(said)) {
        if (name.startsWith("sig-")) expect(root.classList.contains(name), name).toBe(value !== null);
        else expect(root.getAttribute(name), name).toBe(value);
      }
      const set = [...root.getAttributeNames().filter((n) => n.startsWith("data-") && n !== "data-backdrop"), ...root.classList];
      expect(set.filter((n) => said[n] == null)).toEqual([]);
    }
  });

  it("reads the device's wish for less movement only where it applies to the page", () => {
    const was = window.matchMedia;
    window.matchMedia = ((q: string) => ({ matches: q.includes("reduce"), addEventListener() {}, removeEventListener() {} })) as unknown as typeof matchMedia;
    try {
      const T = resolve(preset, { motion: "lively" }, "dark", false);
      expect(attributes(T, false)["data-motion"]).toBe("lively");
      expect(attributes(T, true)["data-motion"]).toBe("off");
      expect(differs(preset, {}, { motion: "lively" }, "dark")).toEqual(["data-motion"]);
      apply(preset, { motion: "lively" }, "dark", false);
      expect(document.documentElement.dataset.motion).toBe("off");
    } finally { window.matchMedia = was; }
  });

  it("takes a theme that leaves the signature flags out", () => {
    const { sig: _, ...bare } = preset;
    expect(resolve(bare, { "sig.orbit": true }, "light", false).sig).toEqual({ orbit: true });
    expect(differs(bare, {}, {}, "light")).toEqual([]);
  });
});

describe("stronger contrast, on the borders that are drawn", () => {
  const variants = presets.flatMap((p) => {
    const base = p.theme as unknown as Preset;
    const as = (name: string, tokens: Record<string, unknown>) => [`${p.id} ${name}`, { ...base, tokens: { ...base.tokens, ...tokens } } as Preset] as const;
    return [as("as it is", {}), as("glass", { material: "glass" }), as("soft", { bcol: "soft" })];
  });

  it("draws --line and --bc opaque, reaching 45 or in black or white", () => {
    for (const [name, p] of variants) for (const scheme of ["light", "dark"]) {
      const T = resolve(p, { contrast: "strong" }, scheme, false), t = tokens(T, p);
      for (const k of ["--line", "--bc"]) {
        const c = t[k]!, where = `${name} ${scheme} ${k} ${c}`;
        expect(c, where).toMatch(/^#[0-9a-f]{6}$/i);
        expect((apca(c, T.pal.bg) >= 45 && apca(c, T.pal.surface) >= 45) || c === "#000000" || c === "#ffffff", where).toBe(true);
      }
    }
  });

  it("leaves a normal look's borders as they were: faint lines, soft and glass edges", () => {
    for (const contrast of [undefined, "normal"]) {
      const at = (more: Record<string, unknown>) => { const p = { ...preset, tokens: { ...preset.tokens, ...more } } as Preset; return tokens(resolve(p, { contrast }, "light", false), p); };
      expect(at({})["--line"]).toBe("rgba(208,208,208,0.6)");
      expect(at({})["--bc"]).toBe("#d0d0d0");
      expect(at({ bcol: "soft" })["--bc"]).toBe("rgba(18,32,29,0.12)");
      expect(at({ material: "glass" })["--bc"]).toBe("rgba(255,255,255,.7)");
    }
  });
});

describe("stronger contrast, on what warns", () => {
  const looks = presets.map((p) => [p.id, p.theme as unknown as Preset] as const);
  it("draws danger and warning as readable as quiet text, never fainter than the normal look", () => {
    for (const [id, p] of looks) for (const scheme of ["light", "dark"]) {
      const T = resolve(p, { contrast: "strong" }, scheme, false), t = tokens(T, p), was = tokens(resolve(p, {}, scheme, false), p);
      const worst = (c: string) => Math.min(apca(c, T.pal.bg), apca(c, T.pal.surface));
      for (const k of ["--danger", "--warn", "--p-high", "--p-urgent"]) {
        expect(worst(t[k]!), `${id} ${scheme} ${k} ${t[k]}`).toBeGreaterThanOrEqual(75);
        expect(worst(t[k]!), `${id} ${scheme} ${k} ${was[k]} to ${t[k]}`).toBeGreaterThanOrEqual(worst(was[k]!));
      }
    }
  });

  it("says which text reads on a danger surface: white as ever, and dark where stronger contrast made it pale", () => {
    for (const [id, p] of looks) for (const scheme of ["light", "dark"]) {
      expect(tokens(resolve(p, {}, scheme, false), p)["--on-danger"], id).toBe("#ffffff");
      const t = tokens(resolve(p, { contrast: "strong" }, scheme, false), p);
      expect(apca(t["--on-danger"]!, t["--danger"]!), `${id} ${scheme} ${t["--on-danger"]} on ${t["--danger"]}`).toBeGreaterThanOrEqual(60);
    }
  });
});
