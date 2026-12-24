// SPDX-License-Identifier: Apache-2.0
/**
 * What a Browser module can know of the page it stands in without knowing the product: whether it is dark. A page says so with the CSS
 * property `color-scheme`, which the browser itself draws by.
 */
/** The device's own light or dark; null where there is no way to ask (a test, a page drawn on a server). */
const device = (): MediaQueryList | null => (typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)") : null);

/** `color-scheme` is inherited, but a detached element has none, so the page's own is read. */
export function pageIsDark(at: Element): boolean {
  const el = at.isConnected ? at : document.documentElement;
  const says = getComputedStyle(el).colorScheme || document.documentElement.style.colorScheme || "";
  const dark = /\bdark\b/.test(says), light = /\blight\b/.test(says);
  return dark && (!light || !!device()?.matches);
}

type Heard = (dark: boolean) => void;
const heard = new Set<Heard>();
let stop: (() => void) | null = null;

/** One watch for every module on the page. The look writes to the page often (the light that follows the pointer), so only a turn is passed on. */
function watch(): () => void {
  let last = pageIsDark(document.documentElement);
  const look = () => {
    const dark = pageIsDark(document.documentElement);
    if (dark === last) return;
    last = dark;
    for (const f of [...heard]) f(dark);
  };
  const seen = new MutationObserver(look), own = device();
  seen.observe(document.documentElement, { attributes: true, attributeFilter: ["style", "class", "data-scheme", "data-theme"] });
  own?.addEventListener("change", look);
  return () => { seen.disconnect(); own?.removeEventListener("change", look); };
}

/** Calls back when the page turns dark or light. Returns a function that stops it. */
export function onPageTurn(turned: Heard): () => void {
  const mine: Heard = (dark) => turned(dark);
  heard.add(mine);
  stop ??= watch();
  return () => {
    heard.delete(mine);
    if (!heard.size) { stop?.(); stop = null; }
  };
}
