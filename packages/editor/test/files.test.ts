// Files that come into a page: while one is taken in, the page says so and keeps nothing of it; a failure offers another try.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { TextSelection } from "prosemirror-state";
import { open } from "../src/face";
import { resetSharedForTests } from "@nuah/browser-kit";
import { kind, tick } from "./helpers";

const basic = { default: (api: any) => { api.element({ kind: "@nuah/editor-basic/paragraph", nodes: [{ id: "paragraph", group: "block", content: "inline*", ids: true, defaultBlock: true, dom: { tag: "p" } }], marks: [{ id: "link", attrs: { href: { default: "" } } }],
  prosemirror: () => ({ marks: { link: { toDOM: (m: any) => ["a", { href: m.attrs.href }, 0], parseDOM: [{ tag: "a[href]", getAttrs: (d: HTMLElement) => ({ href: d.getAttribute("href") }) }] } } }) }); } };
const para = (id: string, text = "") => ({ type: "paragraph", attrs: { blockId: id }, ...(text ? { content: [{ type: "text", text }] } : {}) });
let settle: { name: string; ok(): void; no(why: string): void }[] = [];
const pictures = { default: (api: any) => api.element({ kind: "@t/pic/card", views: { card: () => ({ update() {}, destroy() {} }) },
  ways: { slash: [{ label: { en: "Picture" }, init: (c: any) => { c.insertFiles([png("chosen.png")]); return null; } }],
    files: [{ accept: ["image/png"], make: (f: File) => new Promise((ok, no) => settle.push({ name: f.name, ok: () => ok({ data: { file: f.name } }), no: (w) => no(new Error(w)) })) }] } }) };
const png = (name: string) => new File(["x"], name, { type: "image/png" });
(globalThis as any).ClipboardEvent ??= Event;

async function page(...content: unknown[]) {
  resetSharedForTests();
  const place = document.createElement("div");
  document.body.append(place);
  const ui = { menu: vi.fn(), popover: vi.fn(() => () => {}), modal: vi.fn(() => () => {}), toast: vi.fn(), loading: vi.fn(() => () => {}), askText: vi.fn(), askUrl: vi.fn(), icon: () => null };
  const kinds = [{ kind: "@nuah/editor-basic/paragraph", version: 1, shape: "content", placement: "block", label: { en: "Text" }, plugin: "@nuah/editor-basic", module: "/basic.js", openers: [], default: null }, kind("@t/pic/card", "@t/pic", 1, { accepts: ["image/png"], state: undefined, label: { en: "Picture" } })];
  const m = await open(place, { ui, lang: "en", editable: true, content: { type: "doc", content }, elements: async () => ({ kinds, runners: [] }), importer: async (u: string) => (u === "/basic.js" ? basic : pictures) } as never);
  const v = m.engine.view;
  const got = () => (m.handle.json() as any).content.map((n: any) => (n.type === "element" ? `[${n.attrs.data.file}]` : (n.content ?? []).map((t: any) => t.text).join("")));
  const notes = () => [...place.querySelectorAll<HTMLElement>(".nuah-pending")];
  const paste = (data: Record<string, string>, files: File[] = []) => { const e = new Event("paste", { cancelable: true }) as any; e.clipboardData = { files, getData: (t: string) => data[t] ?? "", types: Object.keys(data) }; return v.someProp("handlePaste", (f: any) => f(v, e, v.state.selection.content())); };
  return { ...m, v, ui, got, notes, paste, place };
}
beforeEach(() => { settle = []; document.body.replaceChildren(); });

describe("files that come in", () => {
  it("says what is being added, keeps nothing of it, and puts it where the person was", async () => {
    const m = await page(para("a", "one"), para("b", "two"));
    void m.host.files!([png("cat.png")], 2);
    await tick(5);
    expect(m.notes().map((n) => n.textContent)).toEqual([expect.stringContaining("cat.png")]);
    expect(m.got()).toEqual(["one", "two"]);
    m.v.dispatch(m.v.state.tr.insertText("zero ", 1));
    settle[0]!.ok(); await tick(5);
    expect(m.got()).toEqual(["zero one", "[cat.png]", "two"]);
    expect(m.notes()).toEqual([]);
  });
  it("a failure says why, and offers another try or to leave it", async () => {
    const m = await page(para("a", "one"));
    void m.host.files!([png("cat.png")], 2);
    await tick(5); settle[0]!.no("The file is too large"); await tick(5);
    const note = m.notes()[0]!;
    expect(note.textContent).toContain("The file is too large");
    expect(m.got()).toEqual(["one"]);
    const [again, away] = [...note.querySelectorAll("button")];
    again!.click(); await tick(5); settle[1]!.ok(); await tick(5);
    expect(m.got()).toEqual(["one", "[cat.png]"]);
    void m.host.files!([png("dog.png")], 2);
    await tick(5); settle[2]!.no("x"); await tick(5);
    [...m.notes()[0]!.querySelectorAll("button")][1]!.click();
    expect([m.notes(), away!.textContent]).toEqual([[], "Remove"]);
  });
  it("several stay in their order, and one that fails does not stop the next", async () => {
    const m = await page(para("a", "one"), para("b", "two"));
    void m.host.files!([png("1.png"), png("2.png"), png("3.png")], 2);
    await tick(5); settle[0]!.ok(); await tick(5); settle[1]!.no("x"); await tick(5); settle[2]!.ok(); await tick(5);
    expect(m.got()).toEqual(["one", "[1.png]", "[3.png]", "two"]);
    expect(m.notes().length).toBe(1);
  });
  it("a file nothing here takes is refused with words", async () => {
    const m = await page(para("a", "one"));
    await m.host.files!([new File(["<svg/>"], "x.svg", { type: "image/svg+xml" })], 2);
    expect(m.ui.toast).toHaveBeenCalledWith(expect.stringContaining("x.svg"));
    expect(m.got()).toEqual(["one"]);
  });
  it("a slash item may take files in", async () => {
    const m = await page(para("a"));
    m.v.dispatch(m.v.state.tr.setSelection(TextSelection.create(m.v.state.doc, 1)));
    m.v.dispatch(m.v.state.tr.insertText("/pic"));
    m.v.someProp("handleKeyDown", (f: any) => f(m.v, new KeyboardEvent("keydown", { key: "Enter" })));
    await tick(5); settle[0]!.ok(); await tick(5);
    expect(m.got()).toEqual(["[chosen.png]"]);
  });
  it("a copy that has words and a picture of them is taken as the words", async () => {
    const m = await page(para("a", "one"));
    // a spreadsheet's copy: the cells, and a picture of them
    expect(!!m.paste({ "text/html": "<table><tr><td>1</td></tr></table>", "text/plain": "1" }, [png("cells.png")])).toBe(false);
    expect(!!m.paste({ "text/html": '<meta><img src="https://a.b/cat.png">' }, [png("cat.png")])).toBe(true);
  });
  it("a picture of a pasted web page becomes a link to it; nothing is asked of its server", async () => {
    const m = await page(para("a", "one"));
    const asked = vi.fn(); vi.stubGlobal("Image", asked); vi.stubGlobal("fetch", asked);
    m.v.dispatch(m.v.state.tr.setSelection(TextSelection.create(m.v.state.doc, 4)));
    m.v.pasteHTML('<p>Words <img src="https://a.b/dir/cat.png" alt="A cat"> and <img src="https://a.b/dog.png?x=1"> <a href="https://c.d"><img src="https://a.b/e.png" alt="logo"></a><img src="data:image/png;base64,AA" alt="inline"></p>');
    vi.unstubAllGlobals();
    const words: [string, string | undefined][] = [];
    m.v.state.doc.descendants((n) => { if (n.isText) words.push([n.text!, n.marks[0]?.attrs.href]); });
    expect(words).toEqual([["oneWords ", undefined], ["A cat", "https://a.b/dir/cat.png"], [" and ", undefined], ["dog.png", "https://a.b/dog.png?x=1"], [" ", undefined], ["logo", "https://c.d"], ["inline", undefined]]);
    expect(asked).not.toHaveBeenCalled();
    expect(m.place.querySelector("img")).toBeNull();
  });
});
