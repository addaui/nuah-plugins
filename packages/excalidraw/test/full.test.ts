import { afterEach, describe, expect, it, vi } from "vitest";
import { LoroDoc, LoroMap } from "loro-crdt";
import type { ElementCtx, View } from "@nuah/editor-api";
import { applyDiff } from "../src/scene";

// Excalidraw needs a canvas; what it is handed is what is looked at here
const seen = vi.hoisted(() => ({ props: [] as Record<string, any>[], updates: [] as Record<string, unknown>[], scrolls: 0 }));
vi.mock("@excalidraw/excalidraw", () => ({
  Excalidraw: (props: Record<string, any>) => {
    if (!seen.props.length) props.excalidrawAPI({ updateScene: (s: Record<string, unknown>) => seen.updates.push(s), scrollToContent: () => { seen.scrolls++; }, getSceneElements: () => [] });
    seen.props.push(props);
    return null;
  },
  restoreElements: (els: unknown) => els,
  convertToExcalidrawElements: (els: unknown) => els,
  getCommonBounds: (els: { x: number; y: number; width: number; height: number }[]) => [Math.min(...els.map((e) => e.x)), Math.min(...els.map((e) => e.y)), Math.max(...els.map((e) => e.x + e.width)), Math.max(...els.map((e) => e.y + e.height))],
  CaptureUpdateAction: { NEVER: "NEVER" },
}));
import register from "../src/index";

let full!: (place: HTMLElement, ctx: ElementCtx) => View;
register({ element: (d: { views: { full: typeof full } }) => { full = d.views.full; } } as never);

const shape = (id: string, x: number, y: number, width: number, height: number, version = 1) => ({ id, version, type: "rectangle", x, y, width, height, isDeleted: false });
const opened: View[] = [];
/** The full view of a sketch, in a window of 1000 by 700. */
async function open(...shapes: ReturnType<typeof shape>[]) {
  const map = new LoroDoc().getMap("e").ensureMergeableMap("s") as LoroMap;
  applyDiff(map, { put: shapes as never, remove: [] });
  const ctx = { state: map, data: {}, editable: true, lang: "en", commit() {}, set() {}, files: { upload: async () => "" } } as unknown as ElementCtx;
  const place = document.body.appendChild(document.createElement("div"));
  const view = full(place, ctx);
  opened.push(view);
  await vi.waitFor(() => expect(seen.props.length).toBeGreaterThan(0));
  return { view, map, ctx };
}
const size = (el: "clientWidth" | "clientHeight", v: number) => vi.spyOn(HTMLElement.prototype, el, "get").mockReturnValue(v);

describe("the full view", () => {
  afterEach(() => { for (const v of opened.splice(0)) v.destroy(); seen.props.length = seen.updates.length = seen.scrolls = 0; vi.restoreAllMocks(); });

  it("opens with the drawing in the middle, at its own size when it fits", async () => {
    size("clientWidth", 1000); size("clientHeight", 700);
    await open(shape("a", 0, 0, 160, 80), shape("b", 220, 0, 160, 80));
    const first = seen.props[0]!.initialData;
    expect(first.scrollToContent).toBe(true);
    expect(first.appState.zoom).toEqual({ value: 1 });
  });

  it("opens a drawing larger than the window smaller, clear of the toolbars", async () => {
    size("clientWidth", 1000); size("clientHeight", 700);
    await open(shape("a", 0, 0, 2000, 500), shape("b", 0, 1000, 100, 1000));
    const zoom = seen.props[0]!.initialData.appState.zoom.value;
    expect(zoom).toBeLessThan(1);
    expect(2000 * zoom).toBeLessThanOrEqual(700 - 2 * 60);
    expect(2000 * zoom).toBeGreaterThan(300);
  });

  it("opens an empty sketch, and one in a window without a size, as it is", async () => {
    await open();
    expect(seen.props[0]!.initialData.appState.zoom).toEqual({ value: 1 });
  });

  it("does not move the person's view when somebody else draws", async () => {
    size("clientWidth", 1000); size("clientHeight", 700);
    const { view, map, ctx } = await open(shape("a", 0, 0, 160, 80));
    applyDiff(map, { put: [shape("far", 5000, 5000, 100, 100)] as never, remove: [] });
    view.update(ctx);
    expect(seen.updates).toHaveLength(1);
    expect(Object.keys(seen.updates[0]!).sort()).toEqual(["captureUpdate", "elements"]);
    expect(seen.scrolls).toBe(0);
  });
});
