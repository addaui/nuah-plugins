// SPDX-License-Identifier: Apache-2.0
import { expect, test } from "vitest";
import { rewrite } from "../rewrite";
import { addHtml, hold, setHtml } from "../src/policy";

test("a style in HTML is set by script, and code that looks like one stays as it is", () => {
  const line = '<div class="view-line" style="top:19px;height:19px;"><span>&lt;b style="x"&gt; a = "style="</span></div>';
  expect(hold(line)).toContain('data-nuah-style="top:19px;height:19px;"');
  const el = document.createElement("div");
  setHtml(el, line);
  const first = el.firstElementChild as HTMLElement;
  expect([first.style.top, first.style.height, first.hasAttribute("data-nuah-style")]).toEqual(["19px", "19px", false]);
  expect(first.textContent).toBe('<b style="x"> a = "style="');
  addHtml(first, "afterend", '<div style="top:38px"></div>');
  expect((el.lastElementChild as HTMLElement).style.top).toBe("38px");
});

test("each way Monaco writes a style is changed", () => {
  const from = ["const s = document.createElement('style');", "const s = owner.ownerDocument.createElement('style');", "this._domNode.innerHTML = lines;", "cell.insertAdjacentHTML('beforeend', html);", "m.setAttribute('style', `top:${i * 2}px;`);", "if (a.innerHTML === b) {}"];
  const { code, places } = rewrite(from.join("\n"));
  expect(places).toBe(5);
  expect(code.split("\n")).toEqual(["const s = __policy.styleElement(document);", "const s = __policy.styleElement(owner.ownerDocument);", "__policy.setHtml(this._domNode, lines);", "__policy.addHtml(cell, 'beforeend', html);", "m.style.cssText = `top:${i * 2}px;`;", "if (a.innerHTML === b) {}"]);
});
