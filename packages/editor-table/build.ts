// SPDX-License-Identifier: Apache-2.0
// Builds the module into @nuah/editor-table's crate (crates/nuah-editor-table/browser) with kinds.json for its manifest (ADR 0095).
// ProseMirror's own libraries come from the editor's table: a second copy would not know the page's nodes.
import { buildModule } from "@nuah/browser-kit/build";
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const out = here("../../crates/nuah-editor-table/browser");
const shared = ["prosemirror-model", "prosemirror-state", "prosemirror-view", "prosemirror-transform", "prosemirror-keymap"];
const r = await buildModule({ entry: here("./src/index.ts"), outfile: `${out}/index.js`, shared, minify: true });
const { DECL } = await import("./src/decl.ts");
writeFileSync(`${out}/kinds.json`, JSON.stringify({ kinds: [DECL] }, null, 1) + "\n");
console.log(`editor-table: ${(r.bytes / 1024).toFixed(0)} kB`);
