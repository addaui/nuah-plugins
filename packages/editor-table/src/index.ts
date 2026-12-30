// SPDX-License-Identifier: Apache-2.0
/**
 * @nuah/editor-table (ADR 0094): tables as Markdown can say them: rows, columns, a header row and one alignment a column. No merged cells and
 * no column widths: what a table says is all in its text form, so an agent that changes it by text loses nothing. A cell holds words.
 *
 * Selecting cells and moving between them come from prosemirror-tables; rows and columns are changed here, since no cell is ever merged.
 */
import type { EditorApi, MenuItem } from "@nuah/editor-api";
import { keydownHandler } from "prosemirror-keymap";
import type { Node as PmNode, Slice } from "prosemirror-model";
import { Plugin, TextSelection, type EditorState, type Transaction } from "prosemirror-state";
import { CellSelection, goToNextCell, tableEditing } from "prosemirror-tables";
import type { EditorView } from "prosemirror-view";
import { DECL, KIND } from "./decl";
import { cleanTables, markdownOf } from "./text";

export { DECL, KIND };
type Align = null | "left" | "center" | "right";
const ALIGN: Align[] = [null, "left", "center", "right"];

/** A cell by its row and column, in the table that begins at `pos`. */
interface Spot { table: PmNode; pos: number; row: number; col: number }
const cellPos = (table: PmNode, pos: number, row: number, col: number) => {
  let p = pos + 1;
  for (let r = 0; r < row; r++) p += table.child(r).nodeSize;
  p += 1;
  for (let c = 0; c < col; c++) p += table.child(row).child(c).nodeSize;
  return p;
};
const rowPos = (table: PmNode, pos: number, row: number) => { let p = pos + 1; for (let r = 0; r < row; r++) p += table.child(r).nodeSize; return p; };

/** The cells the selection is in: the one with the cursor, and the rows and columns a selection of cells covers. */
function selected(state: EditorState): (Spot & { rows: [number, number]; cols: [number, number] }) | null {
  const sel = state.selection;
  const at = ($p: typeof sel.$from) => {
    for (let d = $p.depth; d > 0; d--) {
      if ($p.node(d).type.name !== "tableRow") continue;
      return { table: $p.node(d - 1), pos: $p.before(d - 1), row: $p.index(d - 1), col: Math.min($p.index(d), $p.node(d).childCount - 1) };
    }
    return null;
  };
  if (sel instanceof CellSelection) {
    const a = at(sel.$anchorCell)!, h = at(sel.$headCell)!;
    const range = (x: number, y: number): [number, number] => [Math.min(x, y), Math.max(x, y)];
    return { ...h, rows: range(a.row, h.row), cols: range(a.col, h.col) };
  }
  const h = at(sel.$head);
  return h && { ...h, rows: [h.row, h.row], cols: [h.col, h.col] };
}

const cursorIn = (tr: Transaction, pos: number, row: number, col: number) => {
  const t = tr.doc.nodeAt(pos);
  if (!t || t.type.name !== "table") return tr;
  const r = Math.min(row, t.childCount - 1), c = Math.min(col, t.child(0).childCount - 1);
  return tr.setSelection(TextSelection.create(tr.doc, cellPos(t, pos, r, c) + 1)).scrollIntoView();
};

function removeTable(state: EditorState, pos: number): Transaction {
  const $p = state.doc.resolve(pos), end = pos + $p.nodeAfter!.nodeSize, line = state.schema.nodes.paragraph;
  // what held only the table keeps a line
  const tr = $p.parent.childCount === 1 && line ? state.tr.replaceWith(pos, end, line.create()) : state.tr.delete(pos, end);
  return tr.setSelection(TextSelection.near(tr.doc.resolve(Math.min(pos, tr.doc.content.size)))).scrollIntoView();
}

type Change = (state: EditorState, at: NonNullable<ReturnType<typeof selected>>) => Transaction | null;
const addRow = (after: boolean): Change => (state, s) => {
  const to = after ? s.rows[1] + 1 : s.rows[0], like = s.table.child(0), { tableCell, tableHeader } = state.schema.nodes;
  const type = to === 0 && like.child(0).type === tableHeader ? tableHeader! : tableCell!;
  const cells = Array.from({ length: like.childCount }, (_, c) => type.create({ align: like.child(c).attrs.align }));
  return cursorIn(state.tr.insert(rowPos(s.table, s.pos, to), state.schema.nodes.tableRow!.create(null, cells)), s.pos, to, s.col);
};
const addColumn = (after: boolean): Change => (state, s) => {
  const to = after ? s.cols[1] + 1 : s.cols[0], tr = state.tr;
  for (let r = s.table.childCount - 1; r >= 0; r--) tr.insert(cellPos(s.table, s.pos, r, to), s.table.child(r).child(0).type.create());
  return cursorIn(tr, s.pos, s.row, to);
};
const removeRows: Change = (state, s) => {
  if (s.rows[1] - s.rows[0] + 1 >= s.table.childCount) return removeTable(state, s.pos);
  return cursorIn(state.tr.delete(rowPos(s.table, s.pos, s.rows[0]), rowPos(s.table, s.pos, s.rows[1] + 1)), s.pos, s.rows[0], s.col);
};
const removeColumns: Change = (state, s) => {
  if (s.cols[1] - s.cols[0] + 1 >= s.table.child(0).childCount) return removeTable(state, s.pos);
  const tr = state.tr;
  for (let r = s.table.childCount - 1; r >= 0; r--) tr.delete(cellPos(s.table, s.pos, r, s.cols[0]), cellPos(s.table, s.pos, r, s.cols[1] + 1));
  return cursorIn(tr, s.pos, s.row, s.cols[0]);
};
const hasHeader = (t: PmNode) => t.child(0).child(0).type.name === "tableHeader";
const switchHeader: Change = (state, s) => {
  const type = state.schema.nodes[hasHeader(s.table) ? "tableCell" : "tableHeader"]!, tr = state.tr, first = s.table.child(0);
  for (let c = 0; c < first.childCount; c++) tr.setNodeMarkup(cellPos(s.table, s.pos, 0, c), type, first.child(c).attrs);
  return tr;
};
const align = (value: (was: Align) => Align): Change => (state, s) => {
  const now = value(s.table.child(0).child(s.col).attrs.align as Align), tr = state.tr;
  for (let r = 0; r < s.table.childCount; r++) for (let c = s.cols[0]; c <= s.cols[1]; c++) tr.setNodeMarkup(cellPos(s.table, s.pos, r, c), undefined, { ...s.table.child(r).child(c).attrs, align: now });
  return tr;
};
const nextAlign = (was: Align) => ALIGN[(ALIGN.indexOf(was) + 1) % ALIGN.length]!;

/** What every table keeps to: header cells only in the first row (all or none there), one alignment a column, no merged cell. */
function tidy(state: EditorState): Transaction | null {
  const { tableCell, tableHeader } = state.schema.nodes, tr = state.tr;
  state.doc.descendants((t, pos) => {
    if (t.type.name !== "table") return !t.isTextblock;
    const header = hasHeader(t), first = t.child(0);
    t.forEach((row, offset, r) => row.forEach((cell, at, c) => {
      const type = header && r === 0 ? tableHeader! : tableCell!, a = cell.attrs, side = c < first.childCount ? first.child(c).attrs.align : null;
      if (cell.type !== type || a.align !== side || a.colspan !== 1 || a.rowspan !== 1 || a.colwidth) tr.setNodeMarkup(pos + 1 + offset + 1 + at, type, { ...a, align: side, colspan: 1, rowspan: 1, colwidth: null });
    }));
    return false;
  });
  return tr.docChanged ? tr : null;
}

export default function register(api: EditorApi) {
  let view: EditorView | null = null;
  // the cell the person was in last, by table: a table's menu works on it, also when its handle has taken the selection
  const last = new Map<string, { row: number; col: number }>();
  const run = (v: EditorView, change: Change, blockId?: string): boolean => {
    if (!v.editable) return false;
    let s = selected(v.state);
    if (blockId && s?.table.attrs.blockId !== blockId) {
      v.state.doc.descendants((n, pos) => {
        if (n.attrs.blockId !== blockId) return true;
        const row = Math.min(last.get(blockId)?.row ?? n.childCount - 1, n.childCount - 1), col = Math.min(last.get(blockId)?.col ?? 0, n.child(0).childCount - 1);
        s = { table: n, pos, row, col, rows: [row, row], cols: [col, col] };
        return false;
      });
    }
    const tr = s && change(v.state, s);
    if (!tr) return false;
    v.dispatch(tr);
    v.focus();
    return true;
  };
  const key = (change: Change) => (_s: EditorState, _d: unknown, v?: EditorView) => !!v && run(v, change);
  const inCell = (state: EditorState) => state.selection.$from.parent.type.spec.tableRole === "cell" || state.selection.$from.parent.type.spec.tableRole === "header_cell";
  const next = (state: EditorState, dispatch?: (tr: Transaction) => void, v?: EditorView) => goToNextCell(1)(state, dispatch) || (!!v && !!selected(state) && run(v, (st, s) => cursorIn(addRow(true)(st, s)!, s.pos, s.rows[1] + 1, 0)));
  const keys = keydownHandler({
    Tab: next,
    "Shift-Tab": (s, d) => goToNextCell(-1)(s, d) || !!selected(s),
    Enter: (s, d) => {
      if (!inCell(s)) return false;
      const br = s.schema.nodes.hardBreak;
      if (br) d?.(s.tr.replaceSelectionWith(br.create()).scrollIntoView());
      return true;
    },
    "Mod-Enter": key((state, s) => {
      const end = s.pos + s.table.nodeSize, tr = state.tr.insert(end, state.schema.nodes.paragraph!.create());
      return tr.setSelection(TextSelection.create(tr.doc, end + 1)).scrollIntoView();
    }),
    ...Object.fromEntries(["Backspace", "Delete", "Mod-Backspace", "Mod-Delete"].map((k) => [k, key((state, s) => {
      const whole = state.selection instanceof CellSelection && s.rows[1] - s.rows[0] + 1 === s.table.childCount && s.cols[1] - s.cols[0] + 1 === s.table.child(0).childCount;
      return whole ? removeTable(state, s.pos) : null;
    })])),
    "Alt-Shift-ArrowDown": key(addRow(true)), "Alt-Shift-ArrowUp": key(addRow(false)),
    "Alt-Shift-ArrowRight": key(addColumn(true)), "Alt-Shift-ArrowLeft": key(addColumn(false)),
    "Alt-Shift-Backspace": key(removeRows), "Alt-Shift-Delete": key(removeColumns),
    "Alt-Shift-h": key(switchHeader), "Alt-Shift-a": key(align(nextAlign)),
  });

  const role = (type: string) => ({
    tableRole: type === "tableHeader" ? "header_cell" : "cell", isolating: true,
    toDOM: (n: PmNode) => [type === "tableHeader" ? "th" : "td", { dir: "auto", ...(n.attrs.align ? { style: `text-align: ${n.attrs.align}` } : {}) }, 0],
    parseDOM: [{ tag: type === "tableHeader" ? "th" : "td", getAttrs: (d: HTMLElement) => { const a = (d.style.textAlign || d.getAttribute("align")) as Align; return { align: ALIGN.includes(a) ? a : null }; } }],
  });
  const attrs = { align: { default: null }, colspan: { default: 1 }, rowspan: { default: 1 }, colwidth: { default: null } };
  const word = (type: string) => ({ type });
  api.element({
    kind: KIND,
    nodes: [
      { id: "table", group: "block", content: "tableRow+", ids: true },
      { id: "tableRow", group: "", content: "(tableHeader | tableCell)+" } as never,
      { id: "tableHeader", group: "", content: "inline*", attrs } as never,
      { id: "tableCell", group: "", content: "inline*", attrs } as never,
    ],
    ways: {
      slash: [{
        id: "table", label: DECL.label, icon: DECL.icon, group: DECL.group, keywords: DECL.keywords,
        apply: (c) => {
          const id = "b" + Array.from(crypto.getRandomValues(new Uint8Array(8)), (x) => (x % 36).toString(36)).join("");
          c.insertNode({ type: "table", attrs: { blockId: id }, content: ["tableHeader", "tableCell", "tableCell"].map((t) => ({ type: "tableRow", content: [word(t), word(t), word(t)] })) });
          if (view) run(view, (state, s) => cursorIn(state.tr, s.pos, 0, 0), id);
        },
      }],
    },
    prosemirror: () => ({
      nodes: {
        table: { tableRole: "table", isolating: true, toDOM: (n: PmNode) => ["div", { class: "nuah-table", ...(n.attrs.blockId ? { "data-bid": n.attrs.blockId } : {}) }, ["table", ["tbody", 0]]], parseDOM: [{ tag: "table" }] },
        tableRow: { tableRole: "row", toDOM: () => ["tr", 0], parseDOM: [{ tag: "tr" }] },
        tableHeader: role("tableHeader"), tableCell: role("tableCell"),
      },
      plugins: () => [
        new Plugin({
          view(v) {
            view = v;
            const note = () => { const s = selected(v.state), id = s?.table.attrs.blockId as string | undefined; if (s && id) last.set(id, { row: s.row, col: s.col }); };
            note();
            return { update: note };
          },
          appendTransaction: (trs, _old, state) => (trs.some((t) => t.docChanged) ? tidy(state) : null),
          props: {
            handleKeyDown: (v, e) => keys(v, e),
            transformPastedHTML: cleanTables,
            clipboardTextSerializer: (slice: Slice) => markdownOf(slice),
          },
        }),
        tableEditing({ allowTableNodeSelection: true }),
      ],
    }),
  });

  api.menu((b): MenuItem[] => {
    if (b.type !== "table" || !view?.editable) return [];
    const v = view, item = (label: string, change: Change, more: Partial<MenuItem> = {}): MenuItem => ({ label, onclick: () => { run(v, change, b.blockId); }, ...more });
    let table: PmNode | null = null;
    v.state.doc.descendants((n) => { if (n.attrs.blockId === b.blockId) table = n; return !table; });
    if (!table) return [];
    const t = table as PmNode, side = t.child(0).child(Math.min(last.get(b.blockId)?.col ?? 0, t.child(0).childCount - 1)).attrs.align as Align;
    const names: [Align, string][] = [[null, "As the text"], ["left", "Left"], ["center", "Center"], ["right", "Right"]];
    return [
      { label: "Row", sub: [item("Add below (Alt+Shift+↓)", addRow(true)), item("Add above (Alt+Shift+↑)", addRow(false)), item("Remove (Alt+Shift+Backspace)", removeRows, { danger: true })] },
      { label: "Column", sub: [item("Add after (Alt+Shift+→)", addColumn(true)), item("Add before (Alt+Shift+←)", addColumn(false)), item("Remove (Alt+Shift+Delete)", removeColumns, { danger: true })] },
      { label: "Align column (Alt+Shift+A)", sub: names.map(([value, label]) => item(label, align(() => value), { checked: side === value })) },
      item("Header row (Alt+Shift+H)", switchHeader, { checked: hasHeader(t) }),
      item("Remove table", (state, s) => removeTable(state, s.pos), { danger: true }),
    ];
  });
}
