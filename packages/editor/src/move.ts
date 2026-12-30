// SPDX-License-Identifier: Apache-2.0
/**
 * Moving a block by dragging it: from its handle in the margin, or a card itself. It drops only between top-level blocks (inside a
 * callout, a toggle or columns comes later): while dragging, one line shows the gap it will land in, the gap nearest the pointer,
 * so there is no place where a drop does something unseen. The same by keyboard: Alt+Up and Alt+Down, and Mod+Shift+D for a copy.
 */
import { NodeSelection, Plugin, TextSelection, type EditorState, type Transaction } from "prosemirror-state";
import type { EditorView } from "prosemirror-view";
import { keydownHandler } from "prosemirror-keymap";

type Dragging = { slice: import("prosemirror-model").Slice; move: boolean; node?: NodeSelection };
const dragging = (view: EditorView) => (view as unknown as { dragging: Dragging | null }).dragging;

/** Whether this drag carries files (from the desktop): those are the files' to handle, never a block move. */
const carriesFiles = (e: DragEvent) => [...(e.dataTransfer?.types ?? [])].includes("Files");

/**
 * The dragged thing, when it is one whole top-level block on a page that can be written. Positions taken when the drag began
 * may have moved (someone else typed meanwhile): the block is found again by its id, and nothing moves when it is gone.
 */
function movedBlock(view: EditorView, e: DragEvent): { from: number; to: number } | null {
  if (!view.editable || carriesFiles(e)) return null;
  const sel = dragging(view)?.node;
  if (!sel || !(sel instanceof NodeSelection) || sel.$from.depth !== 0 || !sel.node.isBlock) return null;
  const id = sel.node.attrs.blockId;
  if (view.state.doc.nodeAt(sel.from) === sel.node) return { from: sel.from, to: sel.to };
  let found: { from: number; to: number } | null = null;
  if (id) view.state.doc.forEach((n, offset) => { if (!found && n.attrs.blockId === id) found = { from: offset, to: offset + n.nodeSize }; });
  return found;
}

/** The gap nearest a height on screen: the position between two top-level blocks (before the first block whose middle is below it). */
export function gapAt(view: EditorView, y: number): { pos: number; top: number } | null {
  let found: { pos: number; top: number } | null = null, last: DOMRect | null = null;
  view.state.doc.forEach((_n, offset) => {
    if (found) return;
    const dom = view.nodeDOM(offset) as HTMLElement | null;
    if (!dom?.getBoundingClientRect) return;
    const r = dom.getBoundingClientRect();
    if (y < r.top + r.height / 2) found = { pos: offset, top: last ? (last.bottom + r.top) / 2 : r.top - 2 };
    last = r;
  });
  return found ?? (last ? { pos: view.state.doc.content.size, top: (last as DOMRect).bottom + 2 } : null);
}

/** Moves the block at from..to to a gap; nothing when the gap is the block's own place. */
export function moveBlock(state: EditorState, block: { from: number; to: number }, gap: number) {
  if (gap >= block.from && gap <= block.to) return null;
  const node = state.doc.slice(block.from, block.to).content;
  const tr = state.tr.delete(block.from, block.to);
  const at = tr.mapping.map(gap);
  tr.insert(at, node);
  return tr.setSelection(NodeSelection.create(tr.doc, at)).scrollIntoView();
}

/** The top-level blocks the selection touches: from the first child to the last, with where they begin and end. */
function touched(state: EditorState) {
  const { $from, $to } = state.selection, first = $from.index(0);
  // a selection that ends at a block's edge does not touch the next one
  const last = Math.max(first, $to.depth === 0 ? $to.index(0) - 1 : $to.index(0));
  let from = 0;
  for (let i = 0; i < first; i++) from += state.doc.child(i).nodeSize;
  let to = from;
  for (let i = first; i <= last; i++) to += state.doc.child(i).nodeSize;
  return { first, last, from, to };
}

/** The selected blocks one place up or down. The neighbour is what moves, so the cursor stays in its text. */
export function moveSelected(state: EditorState, dir: -1 | 1): Transaction | null {
  const b = touched(state), at = dir < 0 ? b.first - 1 : b.last + 1;
  if (at < 0 || at >= state.doc.childCount) return null;
  const beside = state.doc.child(at), tr = state.tr;
  if (dir < 0) tr.insert(b.to, beside).delete(b.from - beside.nodeSize, b.from);
  else tr.delete(b.to, b.to + beside.nodeSize).insert(b.from, beside);
  return tr.scrollIntoView();
}

/** A copy of the selected blocks after them, with the cursor at the same place in it. New ids come from the engine. */
export function copySelected(state: EditorState): Transaction {
  const b = touched(state), size = b.to - b.from, tr = state.tr;
  tr.insert(b.to, state.doc.slice(b.from, b.to).content);
  const s = state.selection;
  tr.setSelection(s instanceof NodeSelection ? NodeSelection.create(tr.doc, s.from + size) : TextSelection.create(tr.doc, s.anchor + size, s.head + size));
  return tr.scrollIntoView();
}

const keys = keydownHandler({
  "Alt-ArrowUp": (s, d, v) => !!v?.editable && (((t) => { if (t) d?.(t); })(moveSelected(s, -1)), true),
  "Alt-ArrowDown": (s, d, v) => !!v?.editable && (((t) => { if (t) d?.(t); })(moveSelected(s, 1)), true),
  "Mod-Shift-d": (s, d, v) => !!v?.editable && (d?.(copySelected(s)), true),
});

export function movePlugin(): Plugin {
  let line: HTMLElement | null = null;
  const hide = () => { if (line) line.hidden = true; };
  return new Plugin({
    view(view) {
      line = document.createElement("div");
      line.className = "nuah-drop-line";
      line.hidden = true;
      document.body.append(line);
      return { destroy: () => { line?.remove(); line = null; } };
    },
    props: {
      handleKeyDown: (view, e) => keys(view, e),
      handleDOMEvents: {
        dragover(view, e) {
          if (!movedBlock(view, e)) { hide(); return false; }
          e.preventDefault();
          const g = gapAt(view, e.clientY);
          if (g && line) {
            const r = view.dom.getBoundingClientRect();
            Object.assign(line.style, { position: "fixed", left: `${r.left}px`, width: `${r.width}px`, top: `${g.top - 1}px` });
            line.hidden = false;
          }
          return true; // the block line replaces the caret-shaped drop cursor
        },
        dragleave(view, e) { if (!view.dom.contains(e.relatedTarget as Node | null)) hide(); return false; },
        dragend() { hide(); return false; },
        drop(view, e) {
          hide();
          const block = movedBlock(view, e);
          if (!block) return false;
          e.preventDefault();
          hide();
          const g = gapAt(view, e.clientY);
          const tr = g ? moveBlock(view.state, block, g.pos) : null;
          if (tr) view.dispatch(tr);
          (view as unknown as { dragging: Dragging | null }).dragging = null;
          return true;
        },
      },
    },
  });
}
