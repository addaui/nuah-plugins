import { afterEach, describe, expect, it, vi } from "vitest";
import { openPage, runElementCompliance, BASIC, tick } from "@nuah/editor/testing";
import register, { DECL, KIND } from "../src/index";

const mod = { default: register };
runElementCompliance({ plugin: "@nuah/editor-image", module: mod, kinds: [DECL], samples: { [KIND]: { data: { file: "f1", alt: "A cat", width: 50 }, other: { data: { file: "f2" } } } } }, { describe, it, expect });

const mods = [BASIC, { plugin: "@nuah/editor-image", module: mod, kinds: [DECL] }];
const picture = (data: object) => ({ type: "element", attrs: { blockId: "p", kind: KIND, v: 1, plugin: "@nuah/editor-image", data, fallback: null } });
const png = (name = "my cat.png", type = "image/png") => new File(["x"], name, { type });
const PARA = { type: "paragraph", attrs: { blockId: "a" }, content: [{ type: "text", text: "one" }] };

async function page(content: unknown[], pictures: Record<string, unknown> = {}, editable = true) {
  const services = { pictures: { upload: vi.fn(async () => "f9"), address: vi.fn(async (id: string) => `blob:${id}`), ...pictures } };
  const toast = vi.fn();
  const ui = { menu() {}, popover: () => () => {}, modal: () => () => {}, toast, loading: () => () => {}, askText: async () => null, askUrl: async () => null, icon: () => null };
  const m = await openPage(mods as never, { editable, hooks: { live: undefined, content: { type: "doc", content }, services, ui } } as never);
  await m.loader.loadPlugin("@nuah/editor-image");
  await tick(5);
  const all = () => (m.handle.json() as any).content as any[];
  const $ = <T extends HTMLElement>(s: string) => m.place.querySelector<T>(s);
  return { ...m, toast, services, all, data: () => all().find((n) => n.type === "element")?.attrs.data, $ };
}
const write = (el: HTMLInputElement, value: string) => { el.value = value; el.dispatchEvent(new Event("input")); };
afterEach(() => document.body.replaceChildren());

describe("a picture", () => {
  it("that comes in is uploaded and shown", async () => {
    for (const [name, type] of [["a.png", "image/png"], ["a.jpg", "image/jpeg"], ["a.gif", "image/gif"], ["a.webp", "image/webp"]] as const) {
      const m = await page([PARA]);
      await m.host.files!([png(name, type)], 2);
      await tick(5);
      expect(m.services.pictures.upload).toHaveBeenCalledWith(expect.any(File), name);
      expect(m.data()).toEqual({ file: "f9", alt: "a" });
      expect(m.$<HTMLImageElement>("img")!.src).toBe("blob:f9");
      expect(m.$<HTMLImageElement>("img")!.alt).toBe("a");
      m.handle.destroy();
    }
    const m = await page([PARA]);
    await m.host.files!([png("x.svg", "image/svg+xml")], 2);
    expect(m.services.pictures.upload).not.toHaveBeenCalled();
    expect(m.toast).toHaveBeenCalledWith("x.svg cannot be added here");
    m.handle.destroy();
  });
  it("a failed upload offers another try and never leaves an empty block after saving", async () => {
    const upload = vi.fn().mockRejectedValueOnce(new Error("Too large")).mockResolvedValue("f9");
    const m = await page([PARA], { upload });
    await m.host.files!([png()], 2);
    expect(m.$(".nuah-pending")!.textContent).toContain("Too large");
    expect(m.all().length).toBe(1);
    m.$<HTMLButtonElement>(".nuah-pending button")!.click();
    await tick(5);
    expect(m.data().file).toBe("f9");
    m.handle.destroy();
  });
  it("without a place for pictures says so instead of adding one", async () => {
    const m = await page([PARA], { upload: undefined });
    await m.host.files!([png()], 2);
    expect(m.$(".nuah-pending")!.textContent).toContain("Pictures cannot be uploaded here");
    m.handle.destroy();
  });
  it("its description and caption are written in it and are part of undo", async () => {
    const m = await page([picture({ file: "f1" })]);
    write(m.$<HTMLInputElement>("input.nuah-image-caption")!, "At home");
    expect(m.data()).toEqual({ file: "f1", caption: "At home" });
    m.engine.undo();
    expect(m.data()).toEqual({ file: "f1" });
    expect(m.$<HTMLInputElement>("input.nuah-image-caption")!.value).toBe("");
    write(m.$<HTMLInputElement>("input.nuah-image-alt")!, "A cat");
    expect(m.data().alt).toBe("A cat");
    expect(m.$<HTMLImageElement>("img")!.alt).toBe("A cat");
    // the file is asked for once, however often its words change
    expect(m.services.pictures.address).toHaveBeenCalledTimes(1);
    m.handle.destroy();
  });
  it("what is emptied leaves the block, as does a width that is taken back", async () => {
    const m = await page([picture({ file: "f1", caption: "At home", width: 40 })]);
    write(m.$<HTMLInputElement>("input.nuah-image-caption")!, "");
    expect(Object.keys(m.data())).toEqual(["file", "width"]);
    let def: any;
    register({ element: (d: any) => (def = d), service: () => undefined } as never);
    const set = vi.fn();
    def.ways.menu({ editable: true, data: { width: 40 }, set })[0].onclick();
    expect(set).toHaveBeenCalledWith({ width: undefined });
    expect(def.ways.menu({ editable: true, data: {}, set })).toEqual([]);
    m.handle.destroy();
  });
  it("read only it shows its caption and nothing to write in", async () => {
    const m = await page([picture({ file: "f1", alt: "A cat", caption: "At home", width: 40 })], {}, false);
    expect(m.$("figcaption")!.textContent).toBe("At home");
    expect(m.$("input, [role=slider]")).toBeNull();
    expect(m.$("figure")!.style.width).toBe("40%");
    m.handle.destroy();
  });
  it("its width is 25 to 100 percent, by keyboard", async () => {
    const m = await page([picture({ file: "f1", width: 90 })]);
    const s = m.$("[role=slider]")!;
    const press = (key: string) => s.dispatchEvent(new KeyboardEvent("keydown", { key, cancelable: true }));
    press("ArrowRight"); press("ArrowRight"); press("ArrowRight");
    expect(m.data().width).toBe(100);
    expect(s.getAttribute("aria-valuenow")).toBe("100");
    press("ArrowLeft"); expect(m.data().width).toBe(95);
    press("Home"); expect(m.data().width).toBe(25);
    press("ArrowLeft"); expect(m.data().width).toBe(25);
    m.handle.destroy();
  });
  it("and by dragging, as one step of undo", async () => {
    const m = await page([picture({ file: "f1" })]);
    const box = m.$("figure")!, s = m.$("[role=slider]")!;
    box.parentElement!.getBoundingClientRect = () => new DOMRect(0, 0, 1000, 10);
    box.getBoundingClientRect = () => new DOMRect(0, 0, 1000, 10);
    const go = (type: string, x: number) => s.dispatchEvent(Object.assign(new MouseEvent(type, { clientX: x, bubbles: true, cancelable: true }), { pointerId: 1 }));
    go("pointerdown", 1000); go("pointermove", 700);
    expect(box.style.width).toBe("70%");
    expect(m.data()).toEqual({ file: "f1" });
    go("pointermove", 100); go("pointerup", 100);
    expect(m.data().width).toBe(25);
    m.engine.undo();
    expect(m.data()).toEqual({ file: "f1" });
    m.handle.destroy();
  });
  it("that cannot be read shows its description and says it is not here", async () => {
    const m = await page([picture({ file: "gone", alt: "A cat" })], { address: async () => { throw new Error("no"); } });
    expect(m.$(".nuah-image-missing")!.textContent).toContain("A cat");
    expect(m.$(".nuah-image-missing")!.textContent).toContain("This picture is not here");
    expect(m.$("img")).toBeNull();
    m.handle.destroy();
    const n = await page([picture({ file: "broken" })]);
    n.$("img")!.dispatchEvent(new Event("error"));
    expect(n.$(".nuah-image-missing")!.textContent).toBe("This picture is not here");
    n.handle.destroy();
  });
  it("a change of the file shows the new one, also when the old one answers late", async () => {
    const answers: Record<string, (a: string) => void> = {};
    const m = await page([picture({ file: "f1" })], { address: (id: string) => new Promise((ok) => (answers[id] = ok)) });
    m.handle.patch([{ set: "p", node: picture({ file: "f2" }) }]);
    answers.f2!("blob:f2"); answers.f1!("blob:f1");
    await tick(5);
    expect(m.$<HTMLImageElement>("img")!.src).toBe("blob:f2");
    m.handle.destroy();
  });
  it("the slash menu takes one from the computer, or one the Face knows", async () => {
    let def: any;
    const services: Record<string, unknown> = { pictures: { choose: async () => "f3" } };
    register({ element: (d: any) => (def = d), service: (n: string) => services[n] } as never);
    const [own, chosen] = def.ways.slash;
    const click = vi.spyOn(HTMLInputElement.prototype, "click").mockImplementation(function (this: HTMLInputElement) {
      expect(this.accept).toContain("image/png");
      Object.defineProperty(this, "files", { value: [png()] });
      this.dispatchEvent(new Event("change"));
    });
    const insertFiles = vi.fn();
    expect(own.init({ insertFiles })).toBeNull();
    expect(insertFiles).toHaveBeenCalledWith([expect.any(File)]);
    click.mockRestore();
    expect(await chosen.init()).toEqual({ data: { file: "f3" } });
    services.pictures = {};
    register({ element: (d: any) => (def = d), service: (n: string) => services[n] } as never);
    expect(def.ways.slash.length).toBe(1);
  });
});
