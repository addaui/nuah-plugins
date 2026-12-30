// SPDX-License-Identifier: Apache-2.0
// Builds the module into @nuah/editor-image's crate (crates/nuah-editor-image/browser) with kinds.json for its manifest (ADR 0095).
import { buildModule } from "@nuah/browser-kit/build";
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const out = here("../../crates/nuah-editor-image/browser");
const r = await buildModule({ entry: here("./src/index.ts"), outfile: `${out}/index.js`, minify: true });
const { DECL } = await import("./src/decl.ts");
writeFileSync(`${out}/kinds.json`, JSON.stringify({ kinds: [DECL] }, null, 1) + "\n");
console.log(`editor-image: ${(r.bytes / 1024).toFixed(0)} kB`);
