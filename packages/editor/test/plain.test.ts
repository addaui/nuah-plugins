// A page that is not live: it has undo, and never loads Loro (Numas' project docs; the browser downloads less).
import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import { resetSharedForTests } from "@nuah/browser-kit";

vi.mock("loro-crdt", () => { throw new Error("Loro was loaded"); });
vi.mock("loro-prosemirror", () => { throw new Error("Loro was loaded"); });
import { open } from "../src/face";

const basic = { default: (api: any) => api.element({ kind: "@nuah/editor-basic/paragraph", nodes: [{ id: "paragraph", group: "block", content: "inline*", ids: true, dom: { tag: "p" } }] }) };
const doc = (...texts: string[]) => ({ type: "doc", content: texts.map((text, n) => ({ type: "paragraph", attrs: { blockId: `b${n}` }, content: [{ type: "text", text }] })) });
async function page(content: unknown, hooks = {}) {
  resetSharedForTests();
  const place = document.createElement("div");
  document.body.append(place);
  const ui = { menu: vi.fn(), popover: vi.fn(() => () => {}), modal: vi.fn(() => () => {}), toast: vi.fn(), loading: vi.fn(() => () => {}), askText: vi.fn(), askUrl: vi.fn(), icon: () => null };
  const elements = async () => ({ kinds: [{ kind: "@nuah/editor-basic/paragraph", version: 1, shape: "content", placement: "block", label: { en: "Text" }, plugin: "@nuah/editor-basic", module: "/basic.js", openers: [], default: null }], runners: [] });
  const m = await open(place, { ui, lang: "en", editable: true, content, elements, importer: async () => basic, ...hooks } as never);
  const view = m.engine.view;
  return { ...m, view, type: (t: string) => view.dispatch(view.state.tr.insertText(t, view.state.doc.child(0).nodeSize - 1)), text: () => view.state.doc.textContent };
}

describe("a page that is not live", () => {
  it("opens, writes and undoes without Loro", async () => {
    const p = await page(doc("one"));
    p.type("two");
    expect(p.text()).toBe("onetwo");
    p.engine.undo();
    expect(p.text()).toBe("one");
    p.engine.redo();
    expect(p.text()).toBe("onetwo");
  });
  it("undo takes back only the person's words", async () => {
    const p = await page(doc("one"));
    p.type("two");
    p.view.dispatch(p.view.state.tr.insertText("three", p.view.state.doc.content.size - 1).setMeta("addToHistory", false));
    p.engine.undo();
    expect(p.text()).toBe("onethree");
  });
  it("another document has no undo from the one before", async () => {
    const p = await page(doc("one"));
    p.type("two");
    p.handle.set(doc("other"));
    p.engine.undo();
    expect(p.text()).toBe("other");
  });
  it("only the live file names Loro", () => {
    const dir = `${process.cwd()}/../../crates/nuah-editor/browser/`;
    const files = readdirSync(dir).filter((f) => f.endsWith(".js"));
    expect(files.filter((f) => /loro-(crdt|prosemirror)/.test(readFileSync(dir + f, "utf8")))).toEqual(["live.js"]);
  });
});
