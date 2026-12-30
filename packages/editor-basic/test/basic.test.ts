import { describe, expect, it } from "vitest";
import { runElementCompliance, openPage, tick } from "@nuah/editor/testing";
import basic, { KINDS } from "../src/index";

const mod = { default: basic };
const p = (text: string, extra: Record<string, unknown> = {}) => ({ type: "paragraph", attrs: { blockId: null, ...extra }, content: text ? [{ type: "text", text }] : undefined });
const samples: Record<string, { node?: unknown; data?: Record<string, unknown> }> = {
  "@nuah/editor-basic/paragraph": { node: p("plain words") },
  "@nuah/editor-basic/heading": { node: { type: "heading", attrs: { level: 2 }, content: [{ type: "text", text: "A title" }] } },
  "@nuah/editor-basic/bullet-list": { node: { type: "bulletList", content: [{ type: "listItem", content: [p("one")] }] } },
  "@nuah/editor-basic/ordered-list": { node: { type: "orderedList", attrs: { start: 3 }, content: [{ type: "listItem", content: [p("three")] }] } },
  "@nuah/editor-basic/checklist": { node: { type: "taskList", content: [{ type: "taskItem", attrs: { checked: true }, content: [p("done")] }] } },
  "@nuah/editor-basic/quote": { node: { type: "blockquote", content: [p("said")] } },
  "@nuah/editor-basic/divider": { node: { type: "horizontalRule" } },
  "@nuah/editor-basic/code": { node: { type: "codeBlock", attrs: { language: "python" }, content: [{ type: "text", text: "print(1)" }] } },
  "@nuah/editor-basic/callout": { node: { type: "callout", attrs: { tone: "tip" }, content: [p("Title"), p("body")] } },
  "@nuah/editor-basic/markdown": { data: { source: "<div>\n[x]: https://a.b\n</div>" } },
  "@nuah/editor-basic/toggle": { node: { type: "toggle", attrs: { open: false }, content: [p("Summary"), p("hidden")] } },
};
runElementCompliance({ plugin: "@nuah/editor-basic", module: mod, kinds: KINDS, samples }, { describe, it, expect });

const opened = (lang = "en") => openPage([{ plugin: "@nuah/editor-basic", module: mod, kinds: KINDS }], { lang });
const type = (v: any, text: string) => { for (const ch of text) { const s = v.state; if (!v.someProp("handleTextInput", (f: any) => f(v, s.selection.from, s.selection.to, ch))) v.dispatch(v.state.tr.insertText(ch)); } };
const first = (m: any) => m.engine.view.state.doc.child(0);

describe("the basic elements", () => {
  it("markdown_shortcuts_make_blocks", async () => {
    const cases: [string, (n: any) => boolean][] = [
      ["# ", (n) => n.type.name === "heading" && n.attrs.level === 1],
      ["### ", (n) => n.type.name === "heading" && n.attrs.level === 3],
      ["- ", (n) => n.type.name === "bulletList"],
      ["1. ", (n) => n.type.name === "orderedList"],
      ["[] ", (n) => n.type.name === "taskList"],
      ["> ", (n) => n.type.name === "blockquote"],
      ["``` ", (n) => n.type.name === "codeBlock"],
      ["---", (n) => n.type.name === "horizontalRule"],
    ];
    for (const [typed, ok] of cases) {
      const m = await opened();
      m.engine.view.focus();
      type(m.engine.view, typed);
      expect(ok(first(m)), `${JSON.stringify(typed)} made ${first(m).type.name}`).toBe(true);
      m.handle.destroy();
    }
  });

  it("content_nodes_name_their_plugin", async () => {
    const m = await opened();
    expect(first(m).attrs.plugin).toBe("@nuah/editor-basic");
    expect(first(m).attrs.v).toBe(1);
    m.handle.destroy();
  });

  it("link_refuses_javascript_url", async () => {
    const m = await opened();
    const s = m.engine.view.state.schema;
    const out = s.marks.link!.spec.toDOM!(s.marks.link!.create({ href: "javascript:alert(1)" }), true) as [string, Record<string, string>];
    expect(out[1].href).toBe("#");
    const parse = (s.marks.link!.spec.parseDOM![0] as any).getAttrs;
    const a = document.createElement("a"); a.setAttribute("href", "javascript:alert(1)");
    expect(parse(a)).toBe(false);
    a.setAttribute("href", "https://example.com");
    expect(parse(a)).toEqual({ href: "https://example.com" });
    m.handle.destroy();
  });

  it("arabic_paragraph_gets_rtl", async () => {
    document.documentElement.dir = "rtl";
    const m = await opened("ar");
    const p0 = () => m.place.querySelector("p")!;
    expect(p0().getAttribute("dir")).toBe("rtl"); // empty: the page's direction
    type(m.engine.view, "مرحبا");
    await tick();
    expect(p0().getAttribute("dir")).toBe("auto");
    document.documentElement.dir = "";
    m.handle.destroy();
  });

  it("slash_lists_the_basic_items_in_arabic", async () => {
    const m = await opened("ar");
    type(m.engine.view, "/");
    const menu = document.querySelector(".nuah-slash")!;
    for (const w of ["عنوان ١", "قائمة نقطية", "تنبيه", "نص"]) expect(menu.textContent).toContain(w);
    m.handle.destroy();
  });
});

describe("paragraph", () => {
  it("is the default block, so Enter never makes another plugin's block", () => {
    const defs: any[] = [];
    basic({ element: (d: any) => defs.push(d), format() {}, lang: () => "en" } as never);
    const p = defs.find((d) => d.kind.endsWith("/paragraph"));
    expect(p.nodes.find((n: any) => n.id === "paragraph")).toMatchObject({ defaultBlock: true });
  });
});

describe("Format items (ADR 0097)", () => {
  it("adds_marks_blocks_lists_and_alignment_and_bold_formats_a_whole_paragraph", async () => {
    const m = await opened();
    const v = m.engine.view;
    v.dispatch(v.state.tr.insertText("hello", 1));
    const id = v.state.doc.child(0).attrs.blockId;
    const ids = m.handle.format(id).map((f: any) => f.id);
    for (const x of ["bold", "italic", "underline", "strike", "code", "highlight", "link", "paragraph", "heading-1", "quote", "bullet-list", "ordered-list", "checklist", "align-center", "align-justify"]) expect(ids).toContain(x);
    // grouped and named, so the Element tab can show them as sections
    const groups = [...new Set(m.handle.format(id).map((f: any) => f.groupLabel))];
    expect(groups).toEqual(["Text effects", "Level", "Block", "Lists", "Alignment"]);
    // the items say which attribute they write, so the Element tab does not also show that option
    expect(m.handle.format(id).find((f: any) => f.id === "align-justify")).toMatchObject({ attr: "align" });
    await m.handle.applyFormat(id, "bold");
    expect(v.state.doc.child(0).firstChild!.marks.map((x) => x.type.name)).toEqual(["bold"]);
    await m.handle.applyFormat(id, "heading-1");
    expect(v.state.doc.child(0).type.name).toBe("heading");
    await m.handle.applyFormat(v.state.doc.child(0).attrs.blockId, "align-center");
    expect(v.state.doc.child(0).attrs.align).toBe("center");
    await m.handle.applyFormat(v.state.doc.child(0).attrs.blockId, "align-start");
    expect(v.state.doc.child(0).attrs.align).toBe("start");
    // the cursor stays in the same text when the element is wrapped (positions shift)
    v.dispatch(v.state.tr.setSelection((v.state.selection.constructor as any).create(v.state.doc, 3)));
    await m.handle.applyFormat(v.state.doc.child(0).attrs.blockId, "quote");
    expect(v.state.doc.child(0).type.name).toBe("blockquote");
    expect(v.state.selection.$from.parent.textContent).toBe("hello");
    expect(v.state.selection.$from.parentOffset).toBe(2);
    m.handle.destroy();
  });
});

describe("the divider's shortcut", () => {
  it("leaves the words where no divider may stand", async () => {
    const m = await opened();
    type(m.engine.view, "- ");
    type(m.engine.view, "---");
    expect([first(m).type.name, first(m).textContent]).toEqual(["bulletList", "---"]);
    m.engine.view.state.doc.check();
    m.handle.destroy();
  });
});

describe("what Markdown can say and a page could not", () => {
  const at = async (content: unknown[], hooks = {}) => { return openPage([{ plugin: "@nuah/editor-basic", module: mod, kinds: KINDS }], { lang: "en", hooks: { live: undefined, content: { type: "doc", content }, ...hooks } } as never); };
  it("headings go to the sixth level", async () => {
    const m = await at([{ type: "heading", attrs: { level: 5 }, content: [{ type: "text", text: "Small" }] }]);
    expect(m.place.querySelector("h5")!.textContent).toBe("Small");
    m.handle.destroy();
    const n = await opened();
    type(n.engine.view, "#### ");
    expect([first(n).type.name, first(n).attrs.level]).toEqual(["heading", 4]);
    n.handle.destroy();
  });
  it("a checklist keeps an item without a box", async () => {
    const item = (t: string, text: string, attrs = {}) => ({ type: t, attrs, content: [p(text)] });
    const m = await at([{ type: "taskList", content: [item("taskItem", "done", { checked: true }), item("listItem", "plain")] }]);
    m.engine.view.state.doc.check();
    expect((m.handle.json() as any).content[0].content.map((x: any) => x.type)).toEqual(["taskItem", "listItem"]);
    m.handle.destroy();
    const n = await opened();
    type(n.engine.view, "[] ");
    expect(first(n).firstChild!.type.name).toBe("taskItem");
    n.handle.destroy();
  });
  it("a link may lead to a file beside the document, never to code", async () => {
    const m = await opened();
    const link = m.engine.view.state.schema.marks.link!;
    const href = (h: string) => (link.spec.toDOM!(link.create({ href: h }), true) as any)[1].href;
    for (const ok of ["docs/plan.md", "../a.md#part", "?q=1", "https://a.b", "mailto:a@b.c", "/x", "#y"]) expect(href(ok)).toBe(ok);
    for (const bad of ["java\tscript:alert(1)", " javascript:x", "data:text/html,x", "vbscript:x", ""]) expect(href(bad)).toBe("#");
    m.handle.destroy();
  });
  it("raw Markdown shows its source and is written in a plain field", async () => {
    const el = { type: "element", attrs: { blockId: "r", kind: "@nuah/editor-basic/markdown", v: 1, plugin: "@nuah/editor-basic", data: { source: "<b>x</b>\ny" }, fallback: null } };
    const onChange = (json: any) => { last = json; }; let last: any;
    const m = await at([el], { onChange });
    const area = m.place.querySelector("textarea")!;
    expect([area.value, m.place.querySelector(".nuah-card b")]).toEqual(["<b>x</b>\ny", null]);
    area.value = "new"; area.dispatchEvent(new Event("input"));
    expect(last.content[0].attrs.data).toEqual({ source: "new" });
    expect(m.place.querySelector("textarea")).toBe(area);
    m.handle.destroy();
    const ro = await at([el], { editable: false });
    expect([ro.place.querySelector("textarea"), ro.place.querySelector("pre")!.textContent]).toEqual([null, "<b>x</b>\ny"]);
    ro.handle.destroy();
  });
});
