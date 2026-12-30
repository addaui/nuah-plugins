// SPDX-License-Identifier: Apache-2.0
/**
 * Files on their way into the page: a note stands where each will be, drawn beside the document and never part of it, so a page saved
 * meanwhile holds nothing half made. A note goes along with the text around it. When a file cannot be taken in, its note says why and
 * offers another try.
 */
import { Plugin, PluginKey, type EditorState, type Transaction } from "prosemirror-state";
import { Decoration, DecorationSet, type EditorView } from "prosemirror-view";
import { landing } from "./commands";
import { msg } from "./messages";

interface Note { id: number; pos: number; dom: HTMLElement }
type Step = { add: Note[] } | { done: number };

const key = new PluginKey<Note[]>("nuahPending");
let last = 0;

export function pendingPlugin(): Plugin {
  return new Plugin<Note[]>({
    key,
    state: {
      init: () => [],
      apply(tr, notes, old) {
        const step = tr.getMeta(key) as Step | undefined;
        if (tr.docChanged && notes.length) {
          const at = step && "done" in step ? notes.findIndex((n) => n.id === step.done) : -1;
          const put = at < 0 ? null : landing(old.doc, notes[at]!.pos);
          notes = notes.map((n, i) => {
            // several files at one place keep their order: those before the one that came in stay before it
            const land = put && landing(old.doc, n.pos);
            const together = land && land.from === put!.from && land.to === put!.to;
            return { ...n, pos: together ? tr.mapping.map(i < at ? put!.from : put!.to, i < at ? -1 : 1) : tr.mapping.map(n.pos) };
          });
        }
        if (step && "add" in step) notes = [...notes, ...step.add];
        if (step && "done" in step) notes = notes.filter((n) => n.id !== step.done);
        return notes;
      },
    },
    props: {
      decorations: (state) => DecorationSet.create(state.doc, (key.getState(state) ?? []).map((n) => Decoration.widget(landing(state.doc, n.pos).to, n.dom, { side: 1, key: `pending-${n.id}`, ignoreSelection: true, stopEvent: () => true }))),
    },
  });
}

export interface Pending {
  /** Where it goes now, or null when its note is gone. */
  pos(): number | null;
  /** To be put on the transaction that puts the element in: the note leaves with it. */
  settle(tr: Transaction): Transaction;
  drop(): void;
  busy(): void;
  failed(why: string, again: () => void): void;
}

/** One note for each file, in their order. */
export function addPending(view: EditorView, names: string[], pos: number, lang: string): Pending[] {
  const made = names.map((name) => {
    const id = ++last, dom = document.createElement("div");
    dom.className = "nuah-pending";
    dom.contentEditable = "false";
    const note = (s: EditorState) => (key.getState(s) ?? []).find((n) => n.id === id);
    const p: Pending = {
      pos: () => (view.isDestroyed ? null : note(view.state)?.pos ?? null),
      settle: (tr) => tr.setMeta(key, { done: id } satisfies Step),
      drop: () => { if (p.pos() !== null) view.dispatch(p.settle(view.state.tr)); },
      busy: () => {
        dom.className = "nuah-pending";
        dom.setAttribute("role", "status");
        dom.textContent = msg(lang, "adding", { name });
      },
      failed: (why, again) => {
        dom.className = "nuah-pending is-failed";
        dom.setAttribute("role", "alert");
        const text = Object.assign(document.createElement("span"), { textContent: `${msg(lang, "notAdded", { name })} ${why}`.trim() });
        const button = (label: "tryAgain" | "remove", run: () => void) => { const b = Object.assign(document.createElement("button"), { type: "button", textContent: msg(lang, label) }); b.addEventListener("click", run); return b; };
        dom.replaceChildren(text, button("tryAgain", again), button("remove", p.drop));
      },
    };
    p.busy();
    return { p, note: { id, pos, dom } };
  });
  view.dispatch(view.state.tr.setMeta(key, { add: made.map((m) => m.note) } satisfies Step));
  return made.map((m) => m.p);
}
