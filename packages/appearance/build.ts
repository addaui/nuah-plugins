// SPDX-License-Identifier: Apache-2.0
// Builds the module into @nuah/appearance's crate (crates/nuah-appearance/browser): look.js, and files.rs listing it for the crate (ADR 0095).
import { buildModule, writeFilesRs } from "@nuah/browser-kit/build";
import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const out = here("../../crates/nuah-appearance/browser");
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
const r = await buildModule({ entry: here("./src/index.ts"), outfile: `${out}/look.js`, shared: [], minify: true });
const n = await writeFilesRs(out);
console.log(`appearance: ${n} file, ${(r.bytes / 1024).toFixed(0)} kB`);
