import type { Plugin } from "prettier";
import { canonical } from "./names";
import type { Problem } from "./json";

/** What Prettier made of some code: it laid it out, or it found a mistake. */
export interface Ran { formatted?: string; problem?: Problem }

/** The most code worth giving it: longer than this is left as it is. */
export const MOST = 200_000;

interface How { parser: string; plugins: () => Promise<Plugin[]> }
/** Each language's parser, and the files of it, fetched only when that language is first laid out. */
const HOW: Record<string, How> = {
  javascript: { parser: "babel", plugins: async () => [(await import("prettier/plugins/babel")).default, await import("prettier/plugins/estree")] as Plugin[] },
  typescript: { parser: "typescript", plugins: async () => [(await import("prettier/plugins/typescript")).default, await import("prettier/plugins/estree")] as Plugin[] },
  css: { parser: "css", plugins: async () => [await import("prettier/plugins/postcss")] as Plugin[] },
  scss: { parser: "scss", plugins: async () => [await import("prettier/plugins/postcss")] as Plugin[] },
  yaml: { parser: "yaml", plugins: async () => [await import("prettier/plugins/yaml")] as Plugin[] },
  html: { parser: "html", plugins: async () => [await import("prettier/plugins/html")] as Plugin[] },
  markdown: { parser: "markdown", plugins: async () => [await import("prettier/plugins/markdown")] as Plugin[] },
};
const NAMES: Record<string, string> = { jsx: "javascript", mjs: "javascript", tsx: "typescript", yml: "yaml", md: "markdown", htm: "html", less: "css" };
// a Vue file is not plain HTML, and laying it out as one would damage it
const languageOf = (name: string): string | undefined => { if (name.trim().toLowerCase() === "vue") return undefined; const n = canonical(name); const l = NAMES[n] ?? n; return HOW[l] ? l : undefined; };

/** Whether Prettier lays out this language here. (Markdown and HTML are laid out, but any text is Markdown, so it is not checked.) */
export const handles = (name: string): boolean => !!languageOf(name);

let core: Promise<typeof import("prettier/standalone")> | null = null;

/** Lays code out in one style, or says where it is not valid. None for a language it does not do, or code that is too long. */
export async function run(name: string, code: string): Promise<Ran | null> {
  const language = languageOf(name);
  if (!language || code.length > MOST) return null;
  const how = HOW[language]!;
  try {
    core ??= import("prettier/standalone");
    const [prettier, plugins] = await Promise.all([core, how.plugins()]);
    const out = await prettier.format(code, { parser: how.parser, plugins, embeddedLanguageFormatting: "off" });
    return { formatted: out.replace(/\n+$/, "") };
  } catch (e) {
    const err = e as { loc?: { start?: { line?: number; column?: number }; line?: number; column?: number }; message?: string };
    const start = err.loc?.start ?? err.loc;
    const message = String(err.message ?? "").split("\n")[0]!.replace(/\s*\(\d+:\d+\)\s*$/, "").trim();
    return { problem: { line: start?.line ?? 1, column: (start?.column ?? 0) + (start?.column === undefined ? 1 : 0), code: "syntax", arg: message || "Syntax error" } };
  }
}
