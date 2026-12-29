// SPDX-License-Identifier: Apache-2.0
/**
 * A server may forbid inline styles: `<style>` elements with text, and `style="…"` in HTML. Monaco uses both. The browser allows the same
 * rules when a script sets them through the style objects, so the build (`rewrite.ts`) sends every such place through here.
 */
const TAG = "nuah-style";

/** Stands where Monaco puts a `<style>` element, and works like one: `textContent`, `sheet`, `remove()`. */
function define() {
  customElements.define(TAG, class extends HTMLElement {
    #rules = new CSSStyleSheet();
    #at: Document | ShadowRoot | null = null;
    get sheet() { return this.#rules; }
    override get textContent() { return [...this.#rules.cssRules].map((r) => r.cssText).join("\n"); }
    override set textContent(css: string) { this.#rules.replaceSync(css ?? ""); }
    connectedCallback() {
      this.style.display = "none";
      this.#at = this.getRootNode() as Document | ShadowRoot;
      this.#at.adoptedStyleSheets = [...this.#at.adoptedStyleSheets, this.#rules];
    }
    disconnectedCallback() {
      if (this.#at) this.#at.adoptedStyleSheets = this.#at.adoptedStyleSheets.filter((s) => s !== this.#rules);
      this.#at = null;
    }
  });
}
export function styleElement(doc: Document): HTMLElement {
  if (!customElements.get(TAG)) define();
  return doc.createElement(TAG);
}

const HELD = "data-nuah-style";
/** Every `<` that is code is written as `&lt;` by Monaco, so what stands between `<` and `>` is a tag. Code that says ` style="` is not touched. */
export const hold = (html: string) => html.replace(/<[a-zA-Z][^>]*>/g, (tag) => tag.replace(/(\s)style="/g, `$1${HELD}="`));
function apply(root: ParentNode) {
  for (const el of root.querySelectorAll<HTMLElement>(`[${HELD}]`)) {
    el.style.cssText = el.getAttribute(HELD)!;
    el.removeAttribute(HELD);
  }
}
/** `el.innerHTML = html` */
export function setHtml(el: Element, html: unknown): void {
  el.innerHTML = hold(String(html));
  apply(el);
}
/** `el.insertAdjacentHTML(where, html)` */
export function addHtml(el: Element, where: InsertPosition, html: unknown): void {
  el.insertAdjacentHTML(where, hold(String(html)));
  apply(where === "beforeend" || where === "afterbegin" ? el : el.parentNode!);
}
