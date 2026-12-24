// SPDX-License-Identifier: Apache-2.0
/**
 * Elements (ADR 0094): what a plugin declares about each kind of element it brings, and what every element stores. The editor knows
 * no kind; these types are the agreement between it and the plugins that fill `editor.element`.
 */
import type { OptionDecl } from "./options";

/** One kind of element, as a plugin declares it in its `provides` data (and its module repeats with code). */
export interface ElementKindDecl {
  /** `@<scope>/<plugin>/<name>`: the first two parts are the declaring plugin. */
  kind: string;
  version: number;
  /** A card is one closed thing the plugin draws; a content element holds editable text. */
  shape: "card" | "content";
  placement: "block" | "inline" | "floating";
  label: { en: string; ar?: string };
  icon?: string;
  group?: string;
  keywords?: string;
  /** JSON Schema of the element's settings (`attrs.data`), checked by the Core. */
  schema?: Record<string, unknown>;
  /** The Loro container the element's own data lives in, under the root map `elements`. */
  state?: "text" | "map" | "list" | "movableList" | "tree";
  /** File types and extensions it can be made from (`text/csv`, `.mmd`). */
  accepts?: string[];
  /** Other plugins' kinds it can open, as `kind@version`. */
  opens?: string[];
  options?: OptionDecl[];
  /** A content kind's node types (the schema's names), so a Face can show the kind's options without an element selected. */
  nodes?: string[];
  /** ADR 0103: the input a caller gives to write a block of this kind through operations, and how it becomes the block. */
  input?: InputDecl;
}

/**
 * How a kind is written from an input (ADR 0103). `schema` is what callers see. A card names the field that becomes its own content
 * (`content`) and the one shown as its fallback text (`fallback`); its other settings come from the fields its settings schema names.
 * A content kind gives a node template: an attribute `{ $: field, default? }`, and in content `{ $text: field }` (inline Markdown),
 * `{ $plain: field }` (text as it is) or `{ $each: field, as: template }`; the field `.` is the value itself.
 */
export interface InputDecl {
  schema: Record<string, unknown>;
  content?: string;
  fallback?: string;
  node?: Record<string, unknown>;
  /** A card's content is given as an object holding a list, and kept as a map: one entry an item, under its `key`, its place in `order`. */
  entries?: { list: string; key: string; order: string };
}

/** What every element stores as its attributes. */
export interface ElementAttrs {
  blockId: string;
  kind: string;
  v: number;
  plugin: string;
  data: Record<string, unknown>;
  fallback: { text: string; picture?: string } | null;
}

const KIND = /^(@[a-z0-9][a-z0-9-]*\/[a-z0-9][a-z0-9.-]*)\/([a-z0-9][a-z0-9-]*)$/;

/** The plugin and the name of a kind; anything not of the form `@scope/plugin/name` is refused. */
export function parseKind(kind: string): { plugin: string; name: string } {
  const m = KIND.exec(kind);
  if (!m) throw new Error(`"${kind}" is not an element kind: it must be @scope/plugin/name, in lower case`);
  return { plugin: m[1]!, name: m[2]! };
}

/**
 * The one change that turns `before` into `after`: where, how much to remove, what to insert (common start and end kept). Writing a
 * text area's new value into an element's Loro text this way keeps other people's edits elsewhere in it.
 */
export function textEdit(before: string, after: string): { at: number; remove: number; insert: string } | null {
  if (before === after) return null;
  let s = 0;
  while (s < before.length && s < after.length && before[s] === after[s]) s++;
  let e = 0;
  while (e < before.length - s && e < after.length - s && before[before.length - 1 - e] === after[after.length - 1 - e]) e++;
  return { at: s, remove: before.length - s - e, insert: after.slice(s, after.length - e) };
}
