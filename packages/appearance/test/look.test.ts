import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import module, { type Place } from "../src/index";

const presets = JSON.parse(readFileSync("../../crates/nuah-appearance/presets.json", "utf8"));
const list: { id: string; tokens: unknown }[] = presets.map((p: { id: string; theme: unknown }) => ({ id: "@nuah/theme-" + p.id, tokens: p.theme }));

/** An instance where some Operations are there, each with its answer. */
function place(answers: Record<string, unknown>, more: Partial<Place> = {}): Place {
  return {
    describe: { themes: list, operations: Object.fromEntries(Object.keys(answers).map((o) => [o, { allowed: true }])) },
    call: async (op) => { if (!(op in answers)) throw new Error("called " + op); return answers[op]; },
    dark: false, language: "en", ...more,
  };
}
const hex = /^#[0-9a-f]{6}$/i;

describe("the look for a Face that asks", () => {
  it("gives the colours of the theme and mode the person chose", async () => {
    const theme = (id: string) => (list.find((t) => t.id === "@nuah/theme-" + id)!.tokens as { light: Record<string, string>; dark: Record<string, string> });
    const light = (await module.look(place({ "prefs.get": { theme: "terminal", scheme: "light", language: "en" }, "appearance.get": { overrides: {} } })))!;
    const dark = (await module.look(place({ "prefs.get": { theme: "terminal", scheme: "dark", language: "ar" }, "appearance.get": { overrides: {} } })))!;
    expect([light.scheme, dark.scheme]).toEqual(["light", "dark"]);
    expect(light.values.bg).toBe(theme("terminal").light.bg);
    expect(dark.values.bg).toBe(theme("terminal").dark.bg);
    expect(dark.language).toBe("ar");
  });

  it("gives every value a Face was promised, for every theme in both modes", async () => {
    for (const t of list) for (const scheme of ["light", "dark"]) {
      const l = (await module.look(place({ "prefs.get": { theme: t.id.replace("@nuah/theme-", ""), scheme }, "appearance.get": { overrides: {} } })))!;
      for (const k of ["bg", "surface", "text", "muted", "accent", "accent-ink", "primary", "on-primary", "danger", "warn", "ok"]) expect(l.values[k], `${t.id} ${scheme} ${k}`).toMatch(hex);
      for (const k of ["line", "radius", "font", "size"]) expect(l.values[k], `${t.id} ${scheme} ${k}`).toBeTruthy();
    }
  });

  it("keeps what the person changed themselves", async () => {
    const l = (await module.look(place({ "prefs.get": { theme: "shadcn", scheme: "light" }, "appearance.get": { overrides: { "light:accent": "#123456", fs: 18 } } })))!;
    expect(l.values.accent).toBe("#123456");
    expect(l.values.size).toBe("18px");
  });

  it("follows the device when the person said so", async () => {
    const auto = { "prefs.get": { theme: "shadcn", scheme: "auto" }, "appearance.get": { overrides: {} } };
    expect((await module.look(place(auto, { dark: true })))!.scheme).toBe("dark");
    expect((await module.look(place(auto)))!.scheme).toBe("light");
  });

  it("works without preferences, and has nothing to say without themes or for somebody who may not ask", async () => {
    expect((await module.look(place({ "appearance.get": { overrides: {} } })))!.values.bg).toMatch(hex);
    const p = place({ "appearance.get": { overrides: {} } });
    p.describe.themes = [];
    expect(await module.look(p)).toBeNull();
    const no = place({ "appearance.get": { overrides: {} } });
    no.describe.operations["appearance.get"]!.allowed = false;
    expect(await module.look(no)).toBeNull();
  });

  it("says its version and what is heard when the choice changes", () => {
    expect(module.version).toBe("1.0.0");
    expect(module.events).toEqual(["appearance.changed", "prefs.changed"]);
  });
});
