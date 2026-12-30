// SPDX-License-Identifier: Apache-2.0
/**
 * Changes that come from outside while a person writes (an agent's, another window's): by block id, all or nothing, on a page that is
 * not live. They are no part of the person's undo and are not told as the person's change; cursor and selection stay where they are.
 */
import type { Node as PmNode } from "prosemirror-model";
import type { Transaction } from "prosemirror-state";
import type { EditorView } from "prosemirror-view";
import { outgrows, scanJson } from "./schema";

export type OutsideChange = { set: string; node: unknown } | { remove: string } | { insert: unknown[]; after: string | "start" } | { move: string; after: string | "start" };
/** Marks a transaction that is not the person's: the page is not told of it. */
export const OUTSIDE = "nuahOutside";

const find = (tr: Transaction, id: string): { pos: number; node: PmNode } | null => {
  let out: { pos: number; node: PmNode } | null = null;
  tr.doc.forEach((node, pos) => { if (!out && node.attrs.blockId === id) out = { pos, node }; });
  return out;
};

/** Writes only what differs, so a cursor in the same block stays at its words. */
function setNode(tr: Transaction, pos: number, was: PmNode, now: PmNode) {
  if (was.type !== now.type || was.isAtom || now.content.size === 0) { tr.replaceWith(pos, pos + was.nodeSize, now); return; }
  if (!was.sameMarkup(now)) tr.setNodeMarkup(pos, undefined, now.attrs);
  const from = was.content.findDiffStart(now.content);
  if (from === null) return;
  const end = was.content.findDiffEnd(now.content)!;
  // where both ends overlap (a letter repeated), the shorter side decides
  const over = Math.max(0, from - Math.min(end.a, end.b));
  tr.replace(pos + 1 + from, pos + 1 + end.a + over, now.slice(from, end.b + over));
}

export function patch(view: EditorView, changes: OutsideChange[]): boolean {
  const { state } = view, { schema } = state;
  const tr = state.tr.setMeta("addToHistory", false).setMeta(OUTSIDE, true);
  try {
    const made = (json: unknown[]) => {
      if (outgrows(schema, scanJson({ type: "doc", content: json }))) throw new Error("this page has no words for it");
      return json.map((j) => { const n = schema.nodeFromJSON(j); n.check(); return n; });
    };
    const after = (id: string) => { if (id === "start") return 0; const at = find(tr, id); if (!at) throw new Error("not there"); return at.pos + at.node.nodeSize; };
    const block = (id: string) => { const at = find(tr, id); if (!at) throw new Error("not there"); return at; };
    for (const c of changes) {
      if ("set" in c) { const at = block(c.set); setNode(tr, at.pos, at.node, made([c.node])[0]!); }
      else if ("insert" in c) tr.insert(after(c.after), made(c.insert));
      else if ("move" in c && c.move !== c.after) {
        const at = block(c.move), to = after(c.after);
        if (to === at.pos || to === at.pos + at.node.nodeSize) continue;
        tr.delete(at.pos, at.pos + at.node.nodeSize);
        tr.insert(to > at.pos ? to - at.node.nodeSize : to, at.node);
      }
    }
    // last, so that the page is never empty in between, and "after" may name a block that goes
    for (const c of changes) if ("remove" in c) {
      const at = block(c.remove);
      if (tr.doc.childCount === 1) tr.replaceWith(0, tr.doc.content.size, schema.topNodeType.contentMatch.defaultType!.createAndFill()!);
      else tr.delete(at.pos, at.pos + at.node.nodeSize);
    }
  } catch {
    return false;
  }
  if (tr.docChanged) view.dispatch(tr);
  return true;
}
