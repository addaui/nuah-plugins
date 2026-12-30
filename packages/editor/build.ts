// SPDX-License-Identifier: Apache-2.0
// Builds the host module into @nuah/editor's crate (crates/nuah-editor/browser), which embeds it (ADR 0095): `host.js` bundles the engine,
// and `live.js`, loaded only for a live page, has all of Loro's binding. That one reads the engine from the host's table, and loro-crdt from
// the Face's (one WebAssembly instance with the page's Live document).
import { buildModule } from "@nuah/browser-kit/build";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const out = (f: string) => here(`../../crates/nuah-editor/browser/${f}`);
const engine = ["prosemirror-model", "prosemirror-state", "prosemirror-view", "prosemirror-transform", "prosemirror-keymap", "prosemirror-commands", "prosemirror-inputrules", "prosemirror-schema-list"];
const host = await buildModule({ entry: here("./src/index.ts"), outfile: out("host.js"), shared: [], beside: { "./live-kit": "./live.js" }, minify: true });
const live = await buildModule({ entry: here("./src/live-kit.ts"), outfile: out("live.js"), shared: ["loro-crdt", ...engine], minify: true });
for (const f of ["host.js", "live.js"]) if (readFileSync(out(f), "utf8").includes("import.meta")) throw new Error(`${f} still says import.meta, which a Face's loader may not provide`);
console.log(`host.js: ${(host.bytes / 1024).toFixed(0)} kB, live.js: ${(live.bytes / 1024).toFixed(0)} kB`);
