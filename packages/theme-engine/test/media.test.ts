// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { clearMedia, setMediaResolver, showMedia, veilOf } from "../src";

afterEach(() => { clearMedia(); setMediaResolver(null); document.body.innerHTML = ""; });
const box = () => document.getElementById("backdrop-media");
const veil = () => (box()!.querySelector("[data-veil]") as HTMLElement).style.opacity;

describe("an own backdrop", () => {
  it("lays more of the page's colour over the picture the quieter it is meant to be", () => {
    expect(veilOf(1)).toBe(0);
    expect(veilOf(0.5)).toBeCloseTo(0.4);
    expect(veilOf(0.1)).toBeGreaterThan(veilOf(0.5));
    expect(veilOf(0)).toBeLessThanOrEqual(0.85);
  });

  it("plays a video muted and looping behind the page, hidden from assistive technology", async () => {
    setMediaResolver(async (id) => (id === "f1" ? { url: "blob:vid", type: "video/webm" } : null));
    expect(await showMedia("f1", { strength: 0.5, still: false })).toBe(true);
    const v = box()!.querySelector("video")!;
    expect([v.muted, v.loop, v.autoplay, v.src]).toEqual([true, true, true, "blob:vid"]);
    expect(box()!.getAttribute("aria-hidden")).toBe("true");
    expect(box()!.style.position).toBe("fixed");
    expect(box()!.style.zIndex).toBe("-1");
    expect(document.documentElement.dataset.backdrop).toBe("media");
    expect(veil()).toBe(String(veilOf(0.5)));
  });

  it("shows a GIF or a picture as an image, and a still look shows it as one frame", async () => {
    setMediaResolver(async () => ({ url: "blob:gif", type: "image/gif" }));
    await showMedia("g", { strength: 0.8, still: false });
    expect(box()!.querySelector("img")!.getAttribute("src")).toBe("blob:gif");
    expect(veil()).toBe(String(veilOf(0.8)));
    clearMedia();
    HTMLCanvasElement.prototype.getContext = (() => ({ drawImage() {} })) as never;
    await showMedia("g", { strength: 0.8, still: true });
    const img = box()!.querySelector("img")!;
    Object.defineProperty(img, "naturalWidth", { value: 40 }); Object.defineProperty(img, "naturalHeight", { value: 20 });
    img.dispatchEvent(new Event("load"));
    expect(box()!.querySelector("img")).toBeNull();
    expect(box()!.querySelector("canvas")).not.toBeNull();
  });

  it("pauses a video for a still look and while the tab is hidden, and plays it again after", async () => {
    setMediaResolver(async () => ({ url: "blob:vid", type: "video/mp4" }));
    await showMedia("v", { strength: 0.5, still: true });
    const v = box()!.querySelector("video")!;
    const pause = vi.fn(); v.pause = pause;
    v.dispatchEvent(new Event("loadeddata"));
    expect(v.autoplay).toBe(false);
    expect(pause).toHaveBeenCalled();
    clearMedia();
    await showMedia("v", { strength: 0.5, still: false });
    const w = box()!.querySelector("video")!;
    const p = vi.fn(), play = vi.fn(async () => {}); w.pause = p; w.play = play;
    Object.defineProperty(document, "hidden", { value: true, configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
    expect(p).toHaveBeenCalled();
    Object.defineProperty(document, "hidden", { value: false, configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
    expect(play).toHaveBeenCalled();
  });

  it("does not load the same file twice, changes only the veil when only the strength changes, and shows nothing it cannot get", async () => {
    const get = vi.fn(async () => ({ url: "blob:x", type: "image/png" }));
    setMediaResolver(get);
    await showMedia("a", { strength: 0.3, still: false });
    await showMedia("a", { strength: 0.9, still: false });
    expect(get).toHaveBeenCalledTimes(1);
    expect(veil()).toBe(String(veilOf(0.9)));
    setMediaResolver(async () => null);
    expect(await showMedia("gone", { strength: 0.5, still: false })).toBe(false);
    expect(box()).toBeNull();
    expect(document.documentElement.dataset.backdrop).toBeUndefined();
    setMediaResolver(async () => { throw new Error("no"); });
    expect(await showMedia("broken", { strength: 0.5, still: false })).toBe(false);
  });

  it("answers the last thing asked: a slow file does not come back over a newer choice", async () => {
    let release: (f: { url: string; type: string }) => void = () => {};
    setMediaResolver((id) => (id === "slow" ? new Promise((r) => { release = r; }) : Promise.resolve({ url: "blob:fast", type: "image/png" })));
    const slow = showMedia("slow", { strength: 0.5, still: false });
    await showMedia("fast", { strength: 0.5, still: false });
    release({ url: "blob:slow", type: "image/png" });
    expect(await slow).toBe(false);
    expect(box()!.querySelector("img")!.getAttribute("src")).toBe("blob:fast");
  });
});
