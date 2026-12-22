import hljs from "highlight.js/lib/core";
import { canonical } from "./names";

/** One piece of a line. `c` says what it is: k keyword, s string, n number, c comment, f function or title, t type or class,
 *  v variable or attribute, m punctuation or meta. A piece without it is plain. */
export interface Seg { t: string; c?: Slot }
export type Slot = "k" | "s" | "n" | "c" | "f" | "t" | "v" | "m";
export interface Line { segs: Seg[]; diff?: "add" | "del" }
export interface Coloured { language: string; lines: Line[] }

/** Each language is fetched when it is first needed, so a page that shows no code carries none of them. */
const LOADERS: Record<string, () => Promise<{ default: Parameters<typeof hljs.registerLanguage>[1] }>> = {
  javascript: () => import("highlight.js/lib/languages/javascript"), typescript: () => import("highlight.js/lib/languages/typescript"),
  python: () => import("highlight.js/lib/languages/python"), css: () => import("highlight.js/lib/languages/css"), scss: () => import("highlight.js/lib/languages/scss"),
  xml: () => import("highlight.js/lib/languages/xml"), html: () => import("highlight.js/lib/languages/xml"), json: () => import("highlight.js/lib/languages/json"),
  bash: () => import("highlight.js/lib/languages/bash"), rust: () => import("highlight.js/lib/languages/rust"), go: () => import("highlight.js/lib/languages/go"),
  java: () => import("highlight.js/lib/languages/java"), kotlin: () => import("highlight.js/lib/languages/kotlin"), c: () => import("highlight.js/lib/languages/c"),
  cpp: () => import("highlight.js/lib/languages/cpp"), csharp: () => import("highlight.js/lib/languages/csharp"), sql: () => import("highlight.js/lib/languages/sql"),
  yaml: () => import("highlight.js/lib/languages/yaml"), markdown: () => import("highlight.js/lib/languages/markdown"), diff: () => import("highlight.js/lib/languages/diff"),
  php: () => import("highlight.js/lib/languages/php"), ruby: () => import("highlight.js/lib/languages/ruby"), swift: () => import("highlight.js/lib/languages/swift"),
  lua: () => import("highlight.js/lib/languages/lua"), dockerfile: () => import("highlight.js/lib/languages/dockerfile"), ini: () => import("highlight.js/lib/languages/ini"),
  powershell: () => import("highlight.js/lib/languages/powershell"), makefile: () => import("highlight.js/lib/languages/makefile"),
};
/** The languages tried when a block names none. */
const GUESS = ["javascript", "typescript", "python", "css", "xml", "json", "bash", "rust", "go", "java", "c", "cpp", "sql", "yaml", "markdown", "diff"];

const loading = new Map<string, Promise<boolean>>();
/** Registers a language; false for one that does not exist. */
function load(name: string): Promise<boolean> {
  let p = loading.get(name);
  if (!p) {
    const get = LOADERS[name];
    p = get ? get().then((m) => { hljs.registerLanguage(name === "html" ? "xml" : name, m.default); if (name === "html") hljs.registerAliases("html", { languageName: "xml" }); return true; }) : Promise.resolve(false);
    loading.set(name, p);
  }
  return p;
}

const SLOT: Record<string, Slot> = {
  keyword: "k", built_in: "k", literal: "k", selector: "k", "selector-tag": "k", doctag: "k", name: "k", section: "k", tag: "k",
  string: "s", regexp: "s", symbol: "s", "template-variable": "s", addition: "s", quote: "s", bullet: "s", link: "s",
  number: "n", unit: "n",
  comment: "c", deletion: "c",
  title: "f", function: "f",
  type: "t", class: "t", "selector-id": "t", "selector-class": "t", "selector-pseudo": "t", meta: "m",
  variable: "v", attr: "v", attribute: "v", property: "v", params: "v", subst: "v", operator: "m", punctuation: "m",
};
const slotOf = (classes: string): Slot | undefined => {
  for (const c of classes.split(/\s+/)) {
    if (!c.startsWith("hljs-")) continue;
    const s = SLOT[c.slice(5)];
    if (s) return s;
  }
  return undefined;
};
const ENTITY: Record<string, string> = { "&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#x27;": "'", "&#39;": "'" };
const decode = (s: string) => s.replace(/&(amp|lt|gt|quot|#x27|#39);/g, (m) => ENTITY[m] ?? m);

/** highlight.js writes HTML; this reads it back into lines of pieces, so nothing of it is ever put in a page. */
function toLines(html: string, diff: boolean): Line[] {
  const lines: Line[] = [{ segs: [] }];
  const stack: { slot?: Slot; add: boolean; del: boolean }[] = [];
  const add = (t: string, c: Slot | undefined) => {
    if (!t) return;
    const segs = lines[lines.length - 1]!.segs, last = segs[segs.length - 1];
    if (last && last.c === c) last.t += t; else segs.push(c ? { t, c } : { t });
  };
  const flat: { classes?: string; kind: "open" | "close" | "text"; text?: string }[] = [];
  for (const m of html.matchAll(/<span class="([^"]*)">|<\/span>|([^<]+)/g)) flat.push(m[1] !== undefined ? { kind: "open", classes: m[1] } : m[2] !== undefined ? { kind: "text", text: m[2] } : { kind: "close" });
  const added: boolean[] = [], removed: boolean[] = [];
  let inAdd = 0, inDel = 0;
  const marks = (l: number) => { added[l] = added[l] || inAdd > 0; removed[l] = removed[l] || inDel > 0; };
  for (const tok of flat) {
    if (tok.kind === "open") {
      const add = /\bhljs-addition\b/.test(tok.classes!), del = /\bhljs-deletion\b/.test(tok.classes!);
      stack.push({ slot: slotOf(tok.classes!), add, del });
      if (add) inAdd++;
      if (del) inDel++;
      continue;
    }
    if (tok.kind === "close") {
      const done = stack.pop();
      if (done?.add) inAdd--;
      if (done?.del) inDel--;
      continue;
    }
    const c = [...stack].reverse().find((s) => s.slot !== undefined)?.slot;
    decode(tok.text!).split("\n").forEach((part, i) => {
      if (i > 0) lines.push({ segs: [] });
      marks(lines.length - 1);
      add(part, c);
    });
  }
  if (diff) lines.forEach((l, i) => { if (added[i]) l.diff = "add"; else if (removed[i]) l.diff = "del"; });
  return lines;
}

const plain = (code: string): Coloured => ({ language: "text", lines: code.split("\n").map((t) => ({ segs: t ? [{ t }] : [] })) });

/** Colours code. A block that names no language is guessed; a language it does not know, or a guess it is not sure of, is plain text. */
export async function highlight(code: string, language: string): Promise<Coloured> {
  const name = canonical(language);
  if (name === "text") return plain(code);
  if (name) {
    if (!(await load(name))) return plain(code);
    const lang = name === "html" ? "xml" : name;
    return { language: lang === "xml" ? (name === "html" ? "xml" : "xml") : lang, lines: toLines(hljs.highlight(code, { language: lang, ignoreIllegals: true }).value, lang === "diff") };
  }
  await Promise.all(GUESS.map(load));
  const best = hljs.highlightAuto(code, GUESS.map((g) => (g === "html" ? "xml" : g)));
  if (!best.language || best.relevance < 3) return plain(code);
  return { language: best.language, lines: toLines(best.value, best.language === "diff") };
}
