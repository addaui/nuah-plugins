// A diagram on a page that is not live: its source is one of its settings.
import { describe, expect, it, vi } from "vitest";
import type { LoroText } from "loro-crdt";
import { openPage, BASIC, tick } from "@nuah/editor/testing";
import register, { DECL, KIND } from "../src/index";

const mods = [BASIC, { plugin: "@nuah/mermaid", module: { default: register }, kinds: [DECL] }];
const diagram = (data: object) => ({ type: "element", attrs: { blockId: "d", kind: KIND, v: 1, plugin: "@nuah/mermaid", data, fallback: null } });
async function plain(...content: unknown[]) {
  let full: HTMLElement | null = null, closed: (() => void) | void;
  const modal = vi.fn((_t: string, render: (el: HTMLElement, close: () => void) => (() => void) | void) => { full = document.createElement("div"); closed = render(full, () => {}); return () => closed?.(); });
  const ui = { menu() {}, popover: () => () => {}, modal, toast() {}, loading: () => () => {}, askText: async () => null, askUrl: async () => null, icon: () => null };
  const m = await openPage(mods as never, { hooks: { live: undefined, content: { type: "doc", content }, ui } } as never);
  const data = () => (m.handle.json() as any).content.find((n: any) => n.type === "element")?.attrs;
  return { ...m, data, full: () => full!, area: () => full!.querySelector("textarea")! };
}

describe("a diagram on a page that is not live", () => {
  it("the card draws data.source", async () => {
    const m = await plain(diagram({ source: "not a diagram ((" }));
    await tick(800);
    expect(m.place.querySelector(".nuah-mermaid-error")).not.toBeNull();
    await tick(400);
    expect(m.data().fallback).toEqual({ text: "not a diagram ((" });
    m.handle.destroy();
  });
  it("writing in the full view changes data.source and is one step of undo", async () => {
    const m = await plain(diagram({ source: "flowchart LR", theme: "dark" }));
    m.place.querySelector<HTMLElement>(".nuah-mermaid-edit")!.click();
    const area = m.area();
    expect(area.value).toBe("flowchart LR");
    for (const t of ["flowchart LR\n", "flowchart LR\n A --> B"]) { area.value = t; area.dispatchEvent(new Event("input")); }
    expect(m.data().data).toEqual({ source: "flowchart LR\n A --> B", theme: "dark" });
    m.engine.undo();
    expect(m.data().data).toEqual({ source: "flowchart LR", theme: "dark" });
    // what changed outside shows in the open view
    expect(area.value).toBe("flowchart LR");
    m.handle.destroy();
  });
  it("a new one begins with an example, kept where this page keeps it", async () => {
    const add = async (m: any) => {
      await m.loader.loadPlugin("@nuah/mermaid");
      const v = m.engine.view;
      v.dispatch(v.state.tr.insertText("```mermaid"));
      v.someProp("handleKeyDown", (f: any) => f(v, new KeyboardEvent("keydown", { key: "Enter" })));
      await tick(10);
      return (m.handle.json() as any).content.find((n: any) => n.type === "element").attrs;
    };
    const p = await plain({ type: "paragraph" });
    expect((await add(p)).data.source).toContain("flowchart");
    p.handle.destroy();
    const live = await openPage(mods as never);
    const a = await add(live);
    expect(a.data).toEqual({});
    expect((live.doc.getMap("elements").get(a.blockId) as LoroText).toString()).toContain("flowchart");
    live.handle.destroy();
  });
});
