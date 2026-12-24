// SPDX-License-Identifier: Apache-2.0
/**
 * A sketch's shapes in the element's Loro map: one entry per shape id, holding the whole shape. Two people drawing different shapes
 * both keep theirs; the same shape changed by both ends as one of the two whole shapes, never half of each.
 */
import type { LoroMap } from "loro-crdt";

export interface Shape { id: string; version: number; type: string; isDeleted?: boolean; text?: string; [k: string]: unknown }
export interface SceneDiff { put: Shape[]; remove: string[] }

/** What changed between the versions last written (`prev`, by id) and the shapes the editor has now. */
export function diffScene(prev: Map<string, number>, next: readonly Shape[]): SceneDiff {
  const put: Shape[] = [], seen = new Set<string>();
  for (const s of next) {
    seen.add(s.id);
    const v = prev.get(s.id);
    if (v === undefined || s.version > v) put.push(s);
  }
  return { put, remove: [...prev.keys()].filter((id) => !seen.has(id)) };
}

const isShape = (s: unknown): s is Shape => !!s && typeof s === "object" && typeof (s as Shape).id === "string" && typeof (s as Shape).type === "string";

/** Writes a change. A drawing kept as one list (see `readScene`) is first kept shape by shape, so the change loses none of it. */
export function applyDiff(map: LoroMap, d: SceneDiff) {
  const all = map.toJSON() as Record<string, unknown>;
  if (Array.isArray(all.elements)) {
    for (const s of all.elements.filter(isShape)) if (!isShape(all[s.id])) map.set(s.id, JSON.parse(JSON.stringify(s)));
    for (const [k, v] of Object.entries(all)) if (!isShape(v)) map.delete(k);
  }
  for (const s of d.put) map.set(s.id, JSON.parse(JSON.stringify(s)));
  for (const id of d.remove) map.delete(id);
}

/**
 * The shapes, in a stable order (by Excalidraw's own `index`, which sorts by its characters, else by id). A drawing an agent added
 * was once kept as Excalidraw's file, its list whole: those shapes are read too, in the list's order.
 */
export function readScene(map: LoroMap | null): Shape[] {
  if (!map) return [];
  const all = map.toJSON() as Record<string, unknown>, own = Object.values(all).filter(isShape), has = new Set(own.map((s) => s.id));
  const at = (s: Shape) => String(s.index ?? s.id);
  own.sort((a, b) => (at(a) < at(b) ? -1 : at(a) > at(b) ? 1 : 0));
  return [...(Array.isArray(all.elements) ? all.elements.filter((s) => isShape(s) && !has.has(s.id)) as Shape[] : []), ...own];
}

/** The versions written, by id. A shape the editor never wrote whole (no version or place yet) counts as not written, so the first change completes it. */
export const versions = (shapes: readonly Shape[]) => new Map(shapes.filter((s) => typeof s.version === "number" && typeof s.index === "string").map((s) => [s.id, s.version]));

/** The sketch's words, for its Fallback and for search. */
export function textOf(shapes: readonly Shape[]): string {
  return shapes.filter((s) => s.type === "text" && !s.isDeleted && typeof s.text === "string" && s.text.trim()).map((s) => (s.text as string).trim()).join(" · ");
}
