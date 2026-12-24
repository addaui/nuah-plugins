// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";
import { onPageTurn, pageIsDark } from "../src/page";

const root = document.documentElement;
let device = false;
const listeners = new Set<() => void>();
window.matchMedia = ((q: string) => ({ matches: device, media: q, addEventListener: (_: string, f: () => void) => listeners.add(f), removeEventListener: (_: string, f: () => void) => listeners.delete(f) })) as never;
const settle = () => new Promise((r) => setTimeout(r, 0));

describe("the page a module stands in", () => {
  afterEach(() => { root.removeAttribute("style"); device = false; });

  it("is dark when the page says so, whatever the device is", () => {
    root.style.colorScheme = "dark";
    expect(pageIsDark(document.body)).toBe(true);
    device = true;
    root.style.colorScheme = "light";
    expect(pageIsDark(document.body)).toBe(false);
  });

  it("is light when the page says nothing, as a browser draws it, and as the device where the page follows it", () => {
    device = true;
    expect(pageIsDark(document.body)).toBe(false);
    root.style.colorScheme = "light dark";
    expect(pageIsDark(document.body)).toBe(true);
    device = false;
    expect(pageIsDark(document.body)).toBe(false);
  });

  it("tells when the page turns, only then, and not after it was stopped", async () => {
    const said: boolean[] = [];
    const stop = onPageTurn((d) => said.push(d)), other = onPageTurn(() => undefined);
    root.style.setProperty("--px", "4px");
    await settle();
    expect(said).toEqual([]);
    root.style.colorScheme = "dark";
    await settle();
    expect(said).toEqual([true]);
    root.style.colorScheme = "light dark";
    await settle();
    device = true;
    listeners.forEach((f) => f());
    expect(said).toEqual([true, false, true]);
    expect(listeners.size, "one watch for all").toBe(1);
    stop();
    other();
    root.style.colorScheme = "light";
    await settle();
    expect([said.length, listeners.size]).toEqual([3, 0]);
  });
});
