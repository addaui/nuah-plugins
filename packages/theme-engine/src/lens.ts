// SPDX-License-Identifier: Apache-2.0
// Liquid glass (ADR 0201): an edge lens made for each card's size. A displacement map bends what is behind the card where its edge
// curves, as a thick piece of glass would. The browser must be able to run an SVG filter as a backdrop filter, which only Chromium
// does; elsewhere the card keeps its frost and nothing is added.

/** A map of how far each pixel of a card pulls the picture behind it: red is across, green is down, 128 is no pull. */
export function lensMap(w: number, h: number, radius: number): Uint8ClampedArray {
  const out = new Uint8ClampedArray(w * h * 4), bevel = Math.min(20, h / 2.4);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const cx = Math.max(radius - x, 0, x - (w - radius)), cy = Math.max(radius - y, 0, y - (h - radius));
    let d: number, nx = 0, ny = 0;
    if (cx > 0 && cy > 0) { const l = Math.hypot(cx, cy); d = radius - l; nx = ((x < w / 2 ? -1 : 1) * cx) / l; ny = ((y < h / 2 ? -1 : 1) * cy) / l; }
    else { const e = [x, w - 1 - x, y, h - 1 - y]; d = Math.min(...e); const i = e.indexOf(d); nx = i === 0 ? -1 : i === 1 ? 1 : 0; ny = i === 2 ? -1 : i === 3 ? 1 : 0; }
    const k = d < bevel ? Math.pow(1 - Math.max(d, 0) / bevel, 2) : 0, p = (y * w + x) * 4;
    out[p] = 128 - nx * k * 127; out[p + 1] = 128 - ny * k * 127; out[p + 2] = 128; out[p + 3] = 255;
  }
  return out;
}

export const isChromium = (): boolean => {
  const n = typeof navigator === "undefined" ? undefined : (navigator as Navigator & { userAgentData?: { brands: { brand: string }[] } });
  return !!n?.userAgentData?.brands?.some((b) => b.brand === "Chromium") || (!n?.userAgentData && /Chrome\//.test(n?.userAgent ?? ""));
};

interface Held { id: string; key: string }
let held = new Map<HTMLElement, Held>(), selector: string | null = null, watchers: { r: ResizeObserver; m: MutationObserver } | null = null, serial = 0;
const host = (): SVGSVGElement => {
  let s = document.getElementById("lens-filters") as SVGSVGElement | null;
  if (!s) { s = document.createElementNS("http://www.w3.org/2000/svg", "svg") as SVGSVGElement; s.id = "lens-filters"; s.setAttribute("aria-hidden", "true"); s.setAttribute("width", "0"); s.setAttribute("height", "0"); s.setAttribute("focusable", "false"); document.body.prepend(s); }
  return s;
};

function lens(el: HTMLElement): void {
  const w = el.offsetWidth, h = el.offsetHeight;
  if (!w || !h) return;
  const key = `${w}x${h}`; let f = held.get(el);
  if (f?.key === key) return;
  const radius = parseFloat(getComputedStyle(el).borderTopLeftRadius) || 18, c = document.createElement("canvas"); c.width = w; c.height = h;
  const g = c.getContext("2d"); if (!g) return;
  const img = g.createImageData(w, h); img.data.set(lensMap(w, h, radius)); g.putImageData(img, 0, 0);
  const id = f?.id ?? `lens${++serial}`;
  document.getElementById(id)?.remove();
  host().insertAdjacentHTML("beforeend", `<filter id="${id}" x="0" y="0" width="${w}" height="${h}" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="${c.toDataURL()}" x="0" y="0" width="${w}" height="${h}" result="m"/><feDisplacementMap in="SourceGraphic" in2="m" scale="46" xChannelSelector="R" yChannelSelector="G"/></filter>`);
  f = { id, key }; held.set(el, f);
  el.style.setProperty("backdrop-filter", `url(#${id}) blur(7px) saturate(200%) brightness(1.12)`);
}

function sweep(): void {
  if (!selector) return;
  const now = new Set(document.querySelectorAll<HTMLElement>(selector));
  for (const el of held.keys()) if (!now.has(el)) { held.delete(el); watchers?.r.unobserve(el); }
  for (const el of now) { watchers?.r.observe(el); lens(el); }
}

/** Put a lens on every element that matches `css` (and on those that appear later); `null` takes them all away. */
export function setLiquid(css: string | null): void {
  watchers?.r.disconnect(); watchers?.m.disconnect(); watchers = null;
  for (const el of held.keys()) el.style.removeProperty("backdrop-filter");
  held = new Map(); document.getElementById("lens-filters")?.remove(); selector = null;
  if (!css || !isChromium()) return;
  selector = css;
  watchers = { r: new ResizeObserver(() => sweep()), m: new MutationObserver(() => requestAnimationFrame(sweep)) };
  watchers.m.observe(document.body, { childList: true, subtree: true });
  sweep();
}
