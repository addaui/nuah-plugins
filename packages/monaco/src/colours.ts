// SPDX-License-Identifier: Apache-2.0
/** The page's colours for Monaco, which knows only `#rrggbbaa`. */
let ctx: CanvasRenderingContext2D | null | undefined;

/** Any colour CSS knows, as the browser draws it. */
export function hex(css: string): string | undefined {
  ctx ??= Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true });
  if (!ctx || !css) return undefined;
  ctx.clearRect(0, 0, 1, 1);
  ctx.fillStyle = css;
  ctx.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
  return `#${[r!, g!, b!, a!].map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}
/** The first background behind an element that can be seen. */
export function behind(el: Element): string {
  for (let e: Element | null = el; e; e = e.parentElement) {
    const c = getComputedStyle(e).backgroundColor, h = hex(c);
    if (h && h.slice(7) === "ff") return h;
  }
  return "#ffffffff";
}
