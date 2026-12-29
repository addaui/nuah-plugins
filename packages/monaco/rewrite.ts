// SPDX-License-Identifier: Apache-2.0
/** Sends each place where Monaco writes a style the page's policy forbids through `src/policy.ts`. */
import { readFileSync } from "node:fs";
import type { Plugin } from "esbuild";

const RULES: [RegExp, string][] = [
  [/([\w.]*\bdocument|\w+\.ownerDocument)\.createElement\('style'\)/g, "__policy.styleElement($1)"],
  [/([\w.]+)\.innerHTML = ([\w.]+);/g, "__policy.setHtml($1, $2);"],
  [/([\w.]+)\.insertAdjacentHTML\(('\w+'), (\w+)\);/g, "__policy.addHtml($1, $2, $3);"],
  [/([\w.]+)\.setAttribute\('style', (`[^`]*`)\);/g, "$1.style.cssText = $2;"],
];
/** What must not be left. */
const LEFT = /createElement\(['"]style|\.innerHTML\s*=[^=]|\.insertAdjacentHTML\(|setAttribute\(['"]style/;
/** Cleans HTML in a document of its own that is never shown; its styles are taken out by it. */
const OTHER = /dompurify\.js$/;

export function rewrite(source: string): { code: string; places: number } {
  let places = 0;
  const code = RULES.reduce((s, [from, to]) => s.replace(from, (...m) => { places++; return to.replace(/\$(\d)/g, (_, n) => m[Number(n)]); }), source);
  return { code, places };
}

/** Counts what it changed, so that a new version of Monaco with other places is noticed. */
export function policyPlugin(policy: string, count: { places: number }): Plugin {
  return {
    name: "nuah-policy",
    setup(b) {
      b.onLoad({ filter: /monaco-editor[\\/]esm[\\/].*\.js$/ }, (a) => {
        const source = readFileSync(a.path, "utf8");
        if (OTHER.test(a.path) || !LEFT.test(source)) return undefined;
        const { code, places } = rewrite(source);
        if (LEFT.test(code)) return { errors: [{ text: `a style is still written in a way the page's policy forbids: ${code.split("\n").find((l) => LEFT.test(l))?.trim()}` }] };
        count.places += places;
        return { contents: `import * as __policy from ${JSON.stringify(policy)};\n${code}`, loader: "js" };
      });
    },
  };
}
