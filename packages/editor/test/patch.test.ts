// Changes from outside (an agent, another window) while a person writes, on a page that is not live.
import { describe, expect, it, vi } from "vitest";
import { TextSelection } from "prosemirror-state";
import { open } from "../src/face";
import { resetSharedForTests } from "@nuah/browser-kit";
import { kind, tick } from "./helpers";

const basic = { default: (api: any) => { api.element({ kind: "@nuah/editor-basic/paragraph", nodes: [{ id: "paragraph", group: "block", content: "inline*", ids: true, defaultBlock: true, dom: { tag: "p" } }] }); } };
const p = (id: string, text: string) => ({ type: "paragraph", attrs: { blockId: id }, content: text ? [{ type: "text", text }] : undefined });
const card = (id: string, k: string, data = {}) => ({ type: "element", attrs: { blockId: id, kind: k, v: 1, plugin: k.slice(0, k.lastIndexOf("/")), data, fallback: null } });
async function page(content: unknown[], hooks: Record<string, unknown> = {}, modules: Record<string, unknown> = {}) {
  resetSharedForTests();
  const place = document.createElement("div");
  document.body.append(place);
  const onChange = vi.fn();
  const ui = { menu: vi.fn(), popover: vi.fn(() => () => {}), modal: vi.fn(() => () => {}), toast: vi.fn(), loading: vi.fn(() => () => {}), askText: vi.fn(), askUrl: vi.fn(), icon: () => null };
  const kinds = [{ kind: "@nuah/editor-basic/paragraph", version: 1, shape: "content", placement: "block", label: { en: "Text" }, plugin: "@nuah/editor-basic", module: "/basic.js", openers: ["@nuah/editor-basic"], default: null },
    ...Object.keys(modules).map((m) => kind(`${m}/card`, m))];
  const importer = async (u: string) => (u === "/basic.js" ? basic : (() => { const m = modules[Object.keys(modules).find((x) => u.includes(x.slice(1)))!]; if (m instanceof Error) throw m; return m; })());
  const m = await open(place, { ui, lang: "en", editable: true, content: { type: "doc", content }, elements: async () => ({ kinds, runners: [] }), importer, onChange, ...hooks } as never);
  await tick();
  const v = m.engine.view;
  const caret = (block: number, at: number) => { let pos = 0; for (let i = 0; i < block; i++) pos += v.state.doc.child(i).nodeSize; v.dispatch(v.state.tr.setSelection(TextSelection.create(v.state.doc, pos + 1 + at))); };
  const texts = () => v.state.doc.content.content.map((n) => `${n.attrs.blockId}:${n.textContent}`);
  const press = (key: string, mods = {}) => v.someProp("handleKeyDown", (f: any) => f(v, new KeyboardEvent("keydown", { key, ...mods })));
  return { ...m, v, onChange, caret, texts, press };
}

describe("changes from outside", () => {
  it("a change of another block leaves cursor, selection and undo", async () => {
    const m = await page([p("a", "first"), p("b", "second"), p("c", "third")]);
    m.caret(1, 6);
    m.v.dispatch(m.v.state.tr.insertText("!"));
    m.onChange.mockClear();
    expect(m.handle.patch([{ set: "a", node: p("a", "a longer first") }, { remove: "c" }, { insert: [p("d", "new"), p("e", "newer")], after: "a" }, { insert: [p("t", "top")], after: "start" }])).toBe(true);
    expect(m.texts()).toEqual(["t:top", "a:a longer first", "d:new", "e:newer", "b:second!"]);
    expect(m.v.state.selection.$from.parent.attrs.blockId).toBe("b");
    expect(m.v.state.selection.$from.parentOffset).toBe(7);
    expect(m.onChange).not.toHaveBeenCalled();
    m.engine.undo();
    expect(m.texts()).toEqual(["t:top", "a:a longer first", "d:new", "e:newer", "b:second"]);
  });
  it("a change with an unknown id changes nothing and answers false", async () => {
    const m = await page([p("a", "first")]);
    expect(m.handle.patch([{ set: "a", node: p("a", "x") }, { remove: "zz" }])).toBe(false);
    expect(m.handle.patch([{ insert: [p("n", "x")], after: "zz" }])).toBe(false);
    expect(m.texts()).toEqual(["a:first"]);
  });
  it("moves a block, in both directions", async () => {
    const m = await page([p("a", "1"), p("b", "2"), p("c", "3")]);
    expect(m.handle.patch([{ move: "a", after: "c" }])).toBe(true);
    expect(m.texts()).toEqual(["b:2", "c:3", "a:1"]);
    expect(m.handle.patch([{ move: "a", after: "start" }, { move: "c", after: "c" }])).toBe(true);
    expect(m.texts()).toEqual(["a:1", "b:2", "c:3"]);
  });
  it("a changed block keeps the cursor that stands in it", async () => {
    const m = await page([p("a", "one two three")]);
    m.caret(0, 5);
    m.handle.patch([{ set: "a", node: p("a", "one two four") }]);
    expect(m.v.state.selection.$from.parentOffset).toBe(5);
    expect(m.texts()).toEqual(["a:one two four"]);
  });
  it("every block may go: an empty line stays", async () => {
    const m = await page([p("a", "1"), p("b", "2")]);
    expect(m.handle.patch([{ remove: "a" }, { remove: "b" }])).toBe(true);
    expect(m.v.state.doc.childCount).toBe(1);
    expect(m.v.state.doc.textContent).toBe("");
    const n = await page([p("a", "1")]);
    expect(n.handle.patch([{ remove: "a" }, { insert: [p("x", "9")], after: "start" }])).toBe(true);
    expect(n.texts()).toEqual(["x:9"]);
  });
  it("a block this page has no words for is not half taken over", async () => {
    const m = await page([p("a", "1")]);
    expect(m.handle.patch([{ insert: [{ type: "strange", attrs: { x: 1 } }], after: "a" }])).toBe(false);
    expect(m.handle.patch([{ set: "a", node: { type: "paragraph", attrs: { blockId: "a", colour: "red" } } }])).toBe(false);
    expect(m.texts()).toEqual(["a:1"]);
  });
  it("says whether something is being typed with an input method", async () => {
    const m = await page([p("a", "1")]);
    expect(m.handle.composing()).toBe(false);
    m.v.dom.dispatchEvent(new CompositionEvent("compositionstart"));
    expect(m.handle.composing()).toBe(true);
  });
  it("names the kinds that no plugin here draws", async () => {
    const drawn = { default: (api: any) => api.element({ kind: "@t/ok/card", views: { card: () => ({ update() {}, destroy() {} }) } }) };
    const m = await page([p("a", "1"), card("b", "@t/ok/card"), card("c", "@t/gone/card"), card("d", "@t/bad/card"), { type: "strange", attrs: { blockId: "e" } }], {}, { "@t/ok": drawn, "@t/bad": new Error("no") });
    await tick(20);
    expect(m.handle.missing().sort()).toEqual(["@t/bad/card", "@t/gone/card", "strange"]);
  });
});

describe("blocks by keyboard", () => {
  it("Alt+Up and Alt+Down move the block, with the cursor in it", async () => {
    const m = await page([p("a", "1"), p("b", "22"), p("c", "3")]);
    m.caret(1, 1);
    expect(m.press("ArrowUp", { altKey: true })).toBe(true);
    expect(m.texts()).toEqual(["b:22", "a:1", "c:3"]);
    expect([m.v.state.selection.$from.parent.attrs.blockId, m.v.state.selection.$from.parentOffset]).toEqual(["b", 1]);
    m.press("ArrowDown", { altKey: true }); m.press("ArrowDown", { altKey: true }); m.press("ArrowDown", { altKey: true });
    expect(m.texts()).toEqual(["a:1", "c:3", "b:22"]);
    m.engine.undo();
    expect(m.v.state.doc.childCount).toBe(3);
  });
  it("Mod+Shift+D makes a copy with a new id", async () => {
    const m = await page([p("a", "1"), p("b", "2")]);
    m.caret(0, 1);
    expect(m.press("D", { ctrlKey: true, shiftKey: true, keyCode: 68 })).toBe(true);
    const [x, y, z] = m.v.state.doc.content.content;
    expect([x!.attrs.blockId, y!.textContent, z!.attrs.blockId]).toEqual(["a", "1", "b"]);
    expect(y!.attrs.blockId).toMatch(/^b\w{8}$/);
    expect(m.v.state.selection.$from.parent.attrs.blockId).toBe(y!.attrs.blockId);
  });
  it("does nothing where nothing may be written", async () => {
    const m = await page([p("a", "1"), p("b", "2")], { editable: false });
    m.caret(1, 0);
    expect(!!m.press("ArrowUp", { altKey: true })).toBe(false);
    expect(m.texts()).toEqual(["a:1", "b:2"]);
  });
});
