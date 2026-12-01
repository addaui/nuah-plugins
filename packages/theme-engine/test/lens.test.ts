// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { lensMap, setLiquid, isChromium } from "../src";

afterEach(() => { setLiquid(null); document.body.innerHTML = ""; vi.unstubAllGlobals(); });

describe("liquid glass", () => {
  it("bends the light at the edge of a card and leaves the middle alone", () => {
    const m = lensMap(120, 60, 18);
    const at = (x: number, y: number) => [m[(y * 120 + x) * 4], m[(y * 120 + x) * 4 + 1]];
    expect(at(60, 30)).toEqual([128, 128]);
    expect(at(0, 30)[0]).toBeGreaterThan(200);      // the left edge pulls the picture inwards
    expect(at(119, 30)[0]).toBeLessThan(60);        // the right edge pushes it the other way
    expect(at(60, 0)[1]).toBeGreaterThan(200);
    expect(m[3]).toBe(255);
  });

  it("is for Chromium only: elsewhere the frost stays and nothing is added", () => {
    vi.stubGlobal("navigator", { userAgentData: { brands: [{ brand: "Safari" }] }, userAgent: "Safari" });
    expect(isChromium()).toBe(false);
    document.body.innerHTML = '<div class="c"></div>';
    setLiquid(".c");
    expect(document.getElementById("lens-filters")).toBeNull();
  });

  it("puts a lens on each matching card in Chromium and takes them all away when turned off", () => {
    vi.stubGlobal("navigator", { userAgentData: { brands: [{ brand: "Chromium" }] }, userAgent: "Chrome" });
    vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
    HTMLCanvasElement.prototype.getContext = (() => ({ createImageData: (w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4) }), putImageData() {} })) as never;
    HTMLCanvasElement.prototype.toDataURL = () => "data:image/png;base64,AAAA";
    document.body.innerHTML = '<div class="c"></div><div class="c"></div>';
    for (const el of document.querySelectorAll<HTMLElement>(".c")) Object.defineProperty(el, "offsetWidth", { value: 100 }), Object.defineProperty(el, "offsetHeight", { value: 50 });
    // jsdom does not keep a backdrop-filter, so what is set and removed is watched instead
    const set = vi.spyOn(CSSStyleDeclaration.prototype, "setProperty"), gone = vi.spyOn(CSSStyleDeclaration.prototype, "removeProperty");
    setLiquid(".c");
    expect(document.querySelectorAll("#lens-filters filter")).toHaveLength(2);
    expect(set.mock.calls.filter(([k, v]) => k === "backdrop-filter" && /^url\(#lens/.test(String(v)))).toHaveLength(2);
    setLiquid(null);
    expect(document.getElementById("lens-filters")).toBeNull();
    expect(gone.mock.calls.filter(([k]) => k === "backdrop-filter")).toHaveLength(2);
  });
});
