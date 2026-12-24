// SPDX-License-Identifier: Apache-2.0
/**
 * `console.look` 1.0.0: the look a person chose, for a Face that asks. It reads what the person may read themselves and answers with plain
 * values; the Face decides what it does with them, and has a look of its own where there is no answer.
 */
import { resolve, tokens, type Overrides, type Preset } from "@nuah/theme-engine";

export interface Place {
  describe: { themes?: { id: string; tokens: unknown }[]; operations: Record<string, { allowed?: boolean } | undefined> };
  call(operation: string, input: Record<string, unknown>): Promise<unknown>;
  /** Whether the device is dark, for a person who follows it. */
  dark: boolean;
  /** The language the Face speaks now. */
  language: string;
}
export interface Look { scheme: "light" | "dark"; language?: string; values: Record<string, string> }

const isPreset = (t: unknown): t is Preset => (t as Preset | null)?.schema === "theme/1";
const NAMES: Record<string, string> = {
  bg: "--bg", surface: "--surface", text: "--text", muted: "--muted", line: "--line", accent: "--accent", "accent-ink": "--on-accent",
  primary: "--primary", "on-primary": "--on-primary", danger: "--danger", warn: "--warn", ok: "--ok", radius: "--r-sm", font: "--font", size: "--fs",
};

async function look({ describe, call, dark, language }: Place): Promise<Look | null> {
  const may = (op: string) => !!describe.operations[op] && describe.operations[op]!.allowed !== false;
  const themes = (describe.themes ?? []).filter((t) => isPreset(t.tokens));
  if (!themes.length || !may("appearance.get")) return null;
  const [prefs, mine] = await Promise.all([
    may("prefs.get") ? (call("prefs.get", {}) as Promise<{ theme?: string; scheme?: string; language?: string }>) : {} as { theme?: string; scheme?: string; language?: string },
    call("appearance.get", {}) as Promise<{ overrides?: Overrides }>,
  ]);
  const named = (n: string | undefined) => themes.find((t) => t.id === n || t.id === "@nuah/theme-" + n);
  const preset = (named(prefs.theme) ?? named("shadcn") ?? themes[0]!).tokens as Preset;
  const scheme = prefs.scheme === "light" || prefs.scheme === "dark" ? prefs.scheme : dark ? "dark" : "light";
  const css = tokens(resolve(preset, mine.overrides, scheme, (prefs.language ?? language) === "ar"), preset);
  return { scheme, language: prefs.language, values: Object.fromEntries(Object.entries(NAMES).map(([k, v]) => [k, css[v]!])) };
}

export default { version: "1.0.0", events: ["appearance.changed", "prefs.changed"], look };
