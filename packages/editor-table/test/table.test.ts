import { describe, expect, it, vi } from "vitest";
import { TextSelection, NodeSelection } from "prosemirror-state";
import { CellSelection } from "prosemirror-tables";
import { DOMSerializer } from "prosemirror-model";
// jsdom has neither a clipboard nor a layout
(globalThis as any).ClipboardEvent ??= Event;
Range.prototype.getClientRects ??= () => [] as never;
Range.prototype.getBoundingClientRect ??= () => new DOMRect();
import { openPage, runElementCompliance, tick } from "@nuah/editor/testing";
import basic, { KINDS as BASIC_KINDS } from "@nuah/editor-basic";
import table from "../src/index";
import { DECL, KIND, PLUGIN } from "../src/decl";

const BASIC = { plugin: "@nuah/editor-basic", module: { default: basic }, kinds: BASIC_KINDS };
const mods = [BASIC, { plugin: PLUGIN, module: { default: table }, kinds: [DECL] }];
type C = string | unknown[];
const cell = (type: string, c: C, align: string | null = null) => ({ type, attrs: { align }, ...(c.length ? { content: typeof c === "string" ? [{ type: "text", text: c }] : c } : {}) });
const grid = (head: C[], ...rows: C[][]) => ({ type: "table", attrs: { blockId: "t" }, content: [head.map((c) => cell("tableHeader", c)), ...rows.map((r) => r.map((c) => cell("tableCell", c)))].map((content) => ({ type: "tableRow", content })) });
const para = (text: string) => ({ type: "paragraph", attrs: { blockId: "p" + text }, ...(text ? { content: [{ type: "text", text }] } : {}) });

runElementCompliance({ plugin: PLUGIN, module: { default: table }, kinds: [DECL], samples: { [KIND]: { node: grid(["A", "B"], ["1", "2"]) } }, with: [BASIC] }, { describe, it, expect });

async function page(...content: unknown[]) {
  const menu = vi.fn();
  const m = await openPage(mods as never, { hooks: { live: undefined, content: { type: "doc", content }, ui: { menu, popover: () => () => {}, modal: () => () => {}, toast() {}, loading: () => () => {}, askText: async () => null, askUrl: async () => null, icon: () => null } } as never });
  const v = m.engine.view;
  const tbl = () => { let t: any; v.state.doc.descendants((n) => { if (n.type.name === "table") t ??= n; return !t; }); return t; };
  const cells = () => tbl().content.content.map((r: any) => r.content.content.map((c: any) => (c.type.name === "tableHeader" ? "#" : "") + c.textBetween(0, c.content.size, "", (l: any) => (l.type.name === "hardBreak" ? "/" : "?"))));
  const at = (row: number, col: number, end = false) => {
    let pos = -1;
    v.state.doc.descendants((n, p) => { if (pos < 0 && n.type.name === "table") pos = p; return pos < 0; });
    pos += 1; const t = tbl();
    for (let r = 0; r < row; r++) pos += t.child(r).nodeSize;
    pos += 1;
    for (let c = 0; c < col; c++) pos += t.child(row).child(c).nodeSize;
    const inner = pos + 1 + (end ? t.child(row).child(col).content.size : 0);
    v.dispatch(v.state.tr.setSelection(TextSelection.create(v.state.doc, inner)));
    return pos;
  };
  const press = (key: string, o: Record<string, unknown> = {}) => !!v.someProp("handleKeyDown", (f: any) => f(v, new KeyboardEvent("keydown", { key, ...o } as never)));
  const type = (text: string) => { for (const ch of text) { const s = v.state; if (!v.someProp("handleTextInput", (f: any) => f(v, s.selection.from, s.selection.to, ch))) v.dispatch(v.state.tr.insertText(ch)); } };
  /** Where the cursor is, as row and column. */
  const where = () => { const { $from } = v.state.selection; for (let d = $from.depth; d > 0; d--) if ($from.node(d).type.name === "tableRow") return [$from.index(d - 1), $from.index(d)]; return null; };
  const choose = (...path: string[]) => {
    (m.place.querySelector(".nuah-gutter-handle") as HTMLElement | null)?.remove();
    const g = m.host.gutterFor!(tbl().attrs.blockId)!;
    menu.mockClear();
    (g.querySelector(".nuah-gutter-handle") as HTMLElement).click();
    let items: any[] = menu.mock.calls[0]![2];
    path.forEach((label, i) => { const it = items.find((x) => x.label.startsWith(label)); if (!it) throw new Error(`${label} not in ${items.map((x) => x.label)}`); if (i === path.length - 1) it.onclick(); else items = it.sub; });
    return items;
  };
  return { ...m, v, tbl, cells, at, press, type, where, choose, menu };
}
const SHIFT = { shiftKey: true };
const AS = { altKey: true, shiftKey: true };

describe("a table", () => {
  it("/table makes three columns and three rows with a header, and the cursor is in the first cell", async () => {
    const m = await page(para(""));
    m.v.dispatch(m.v.state.tr.setSelection(TextSelection.create(m.v.state.doc, 1)));
    m.type("/table");
    expect(document.querySelector(".nuah-slash")!.textContent).toContain("Table");
    m.press("Enter");
    await tick();
    expect(m.cells()).toEqual([["#", "#", "#"], ["", "", ""], ["", "", ""]]);
    expect(m.where()).toEqual([0, 0]);
    m.type("Name");
    expect(m.cells()[0][0]).toBe("#Name");
  });
  it("Tab goes on and adds a row at the end; Shift+Tab goes back", async () => {
    const m = await page(grid(["A", "B"], ["1", "2"]));
    m.at(0, 1);
    m.press("Tab"); expect(m.where()).toEqual([1, 0]);
    m.press("Tab", SHIFT); expect(m.where()).toEqual([0, 1]);
    m.at(1, 1);
    m.press("Tab");
    expect(m.cells()).toEqual([["#A", "#B"], ["1", "2"], ["", ""]]);
    expect(m.where()).toEqual([2, 0]);
  });
  it("Enter makes a line break in a cell, and Mod+Enter goes on after the table", async () => {
    const m = await page(grid(["A"], ["one"]));
    m.at(1, 0, true);
    m.press("Enter"); m.type("two");
    expect(m.cells()).toEqual([["#A"], ["one/two"]]);
    m.press("Enter", { ctrlKey: true });
    m.type("after");
    expect(m.v.state.doc.lastChild!.textContent).toBe("after");
    expect(m.v.state.doc.childCount).toBe(2);
  });
  it("rows and columns come and go by menu", async () => {
    const m = await page(grid(["A", "B"], ["1", "2"]));
    m.at(1, 0);
    m.choose("Row", "Add below"); expect(m.cells()).toEqual([["#A", "#B"], ["1", "2"], ["", ""]]);
    m.at(1, 0);
    m.choose("Row", "Add above"); expect(m.cells()).toEqual([["#A", "#B"], ["", ""], ["1", "2"], ["", ""]]);
    m.at(1, 0);
    m.choose("Row", "Remove"); expect(m.cells()).toEqual([["#A", "#B"], ["1", "2"], ["", ""]]);
    m.at(1, 0);
    m.choose("Column", "Add after"); expect(m.cells()[0]).toEqual(["#A", "#", "#B"]);
    m.at(1, 0);
    m.choose("Column", "Add before"); expect(m.cells()[0]).toEqual(["#", "#A", "#", "#B"]);
    m.at(1, 0);
    m.choose("Column", "Remove"); expect(m.cells()[1]).toEqual(["1", "", "2"]);
    m.choose("Remove table"); expect(m.tbl()).toBeUndefined();
  });
  it("and by keyboard", async () => {
    const m = await page(grid(["A", "B"], ["1", "2"]));
    const with_ = (key: string, r = 1, c = 0) => { m.at(r, c); expect(m.press(key, AS)).toBe(true); return m.cells(); };
    expect(with_("ArrowDown")).toEqual([["#A", "#B"], ["1", "2"], ["", ""]]);
    expect(with_("ArrowUp")).toEqual([["#A", "#B"], ["", ""], ["1", "2"], ["", ""]]);
    expect(with_("Backspace")).toEqual([["#A", "#B"], ["1", "2"], ["", ""]]);
    expect(with_("ArrowRight")[0]).toEqual(["#A", "#", "#B"]);
    expect(with_("ArrowLeft")[0]).toEqual(["#", "#A", "#", "#B"]);
    expect(with_("Delete")[0]).toEqual(["#A", "#", "#B"]);
  });
  it("the last row or column takes the table with it, and the header row is only the first", async () => {
    const m = await page(grid(["A"], ["1"]));
    m.at(0, 0); m.press("Backspace", AS);
    expect(m.cells()).toEqual([["1"]]);
    m.at(0, 0); m.press("Backspace", AS);
    expect(m.tbl()).toBeUndefined();
    const n = await page(grid(["A"], ["1"]));
    n.at(0, 0); n.press("ArrowUp", AS);
    expect(n.cells()).toEqual([["#"], ["A"], ["1"]]);
  });
  it("the header is switched, and a column is aligned as a whole", async () => {
    const m = await page(grid(["A", "B"], ["1", "2"]));
    m.at(1, 1);
    m.choose("Header row"); expect(m.cells()).toEqual([["A", "B"], ["1", "2"]]);
    m.press("H", { ...AS, keyCode: 72 }); expect(m.cells()).toEqual([["#A", "#B"], ["1", "2"]]);
    const aligned = () => m.tbl().content.content.map((r: any) => r.content.content.map((c: any) => c.attrs.align));
    m.choose("Align column", "Right"); expect(aligned()).toEqual([[null, "right"], [null, "right"]]);
    m.at(1, 1); m.press("Tab");
    expect(aligned()[2]).toEqual([null, "right"]);
    m.at(0, 0); m.press("A", { ...AS, keyCode: 65 }); expect(aligned()[1]).toEqual(["left", "right"]);
    m.press("A", { ...AS, keyCode: 65 }); expect(aligned()[1]).toEqual(["center", "right"]);
    expect(m.place.querySelector("th")!.style.textAlign).toBe("center");
  });
  it("the menu works on the cell the person was in, also after its handle took the selection", async () => {
    const m = await page(grid(["A", "B"], ["1", "2"], ["3", "4"]));
    m.at(1, 0);
    m.v.dispatch(m.v.state.tr.setSelection(NodeSelection.create(m.v.state.doc, 0)));
    m.choose("Row", "Remove");
    expect(m.cells()).toEqual([["#A", "#B"], ["3", "4"]]);
  });
  it("a pasted HTML table becomes one of ours; merged cells are split", async () => {
    const m = await page(para("x"));
    m.v.dispatch(m.v.state.tr.setSelection(TextSelection.create(m.v.state.doc, 2)));
    m.v.pasteHTML('<table><tr><th colspan="2">Both</th></tr><tr><td rowspan="2"><p>one</p><p>two</p></td><td style="text-align:right">b</td></tr><tr><td><b>c</b></td></tr></table>');
    expect(m.cells()).toEqual([["#Both", "#"], ["one/two", "b"], ["", "c"]]);
    m.v.state.doc.check();
    expect(m.tbl().child(2).child(1).firstChild.marks[0].type.name).toBe("bold");
    expect(JSON.stringify(m.handle.json())).not.toMatch(/"(col|row)span":[2-9]/);
  });
  it("a table without a header row gets none it did not have", async () => {
    const m = await page(para("x"));
    m.v.pasteHTML("<table><tr><td>a</td><td>b</td></tr><tr><td>c</td></tr></table>");
    expect(m.cells()).toEqual([["a", "b"], ["c", ""]]);
  });
  it("copying cells gives Markdown; copying words in one cell gives the words", async () => {
    const m = await page(grid(["A|x", "B"], [[{ type: "text", text: "1", marks: [{ type: "bold" }] }, { type: "hardBreak" }, { type: "text", text: "f(x)", marks: [{ type: "code" }] }], "2"]));
    const copied = () => { const slice = m.v.state.selection.content(); return m.v.someProp("clipboardTextSerializer", (f: any) => f(slice, m.v)) || slice.content.textBetween(0, slice.content.size, "\n\n"); };
    m.v.dispatch(m.v.state.tr.setSelection(CellSelection.create(m.v.state.doc, m.at(0, 0), m.at(1, 1)) as never));
    expect(copied()).toBe("| A\\|x | B |\n| --- | --- |\n| **1**<br>`f(x)` | 2 |");
    const c = m.at(1, 1);
    m.v.dispatch(m.v.state.tr.setSelection(TextSelection.create(m.v.state.doc, c + 1, c + 2)));
    expect(copied()).toBe("2");
  });
  it("signs that make blocks elsewhere are plain words in a cell", async () => {
    for (const t of ["# ", "- ", "1. ", "> ", "---", "[] ", "``` ", "/table"]) {
      const m = await page(grid(["A"], [""]));
      m.at(1, 0);
      m.type(t);
      expect(m.cells()).toEqual([["#A"], [t]]);
      expect(document.querySelector(".nuah-slash")).toBeNull();
      m.v.state.doc.check();
    }
  });
  it("all cells selected and deleted takes the table; some only empties them", async () => {
    const m = await page(grid(["A", "B"], ["1", "2"]), para("x"));
    m.v.dispatch(m.v.state.tr.setSelection(CellSelection.create(m.v.state.doc, m.at(1, 0), m.at(1, 1)) as never));
    m.press("Backspace"); expect(m.cells()).toEqual([["#A", "#B"], ["", ""]]);
    m.v.dispatch(m.v.state.tr.setSelection(CellSelection.create(m.v.state.doc, m.at(0, 0), m.at(1, 1)) as never));
    m.press("Backspace"); expect(m.tbl()).toBeUndefined();
  });
  it("Backspace at the start of a cell does not join it with another", async () => {
    const m = await page(grid(["A", "B"], ["1", "2"]));
    m.at(1, 1); m.press("Backspace");
    expect(m.cells()).toEqual([["#A", "#B"], ["1", "2"]]);
  });
  it("the copy it hands to other programs is a real table", async () => {
    const m = await page(grid(["A"], ["1"]));
    const d = document.createElement("div");
    d.append(DOMSerializer.fromSchema(m.v.state.schema).serializeFragment(m.v.state.doc.content));
    expect([d.querySelectorAll("table tr").length, d.querySelector("th")!.textContent, d.querySelector("td")!.textContent]).toEqual([2, "A", "1"]);
  });
});
