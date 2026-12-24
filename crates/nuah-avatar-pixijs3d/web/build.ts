// SPDX-License-Identifier: Apache-2.0
// Builds the Browser module into ../browser: index.js, the chunks it loads on demand, files.rs listing them for the crate, and
// the licences of what is bundled (Numas ADR 0163). The builder is this repository's browser-kit, as for other plugins (ADR 0095).
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { buildModule, writeFilesRs } from "../../../packages/browser-kit/src/build.ts";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const out = here("../browser");
rmSync(out, { recursive: true, force: true });
const r = await buildModule({ entry: here("./src/index.ts"), outdir: out, shared: [], minify: true });
const licences = ["pixi.js", "@pixi/3d"].map((name) => `## ${name}\n\n${readFileSync(here(`./node_modules/${name}/LICENSE`), "utf8").trim()}\n`);
writeFileSync(`${out}/LICENSES.txt`, `Bundled in this module:\n\n${licences.join("\n")}`);
const n = await writeFilesRs(out);
console.log(`avatar-pixijs3d: ${n} files, ${(r.bytes / 1024).toFixed(0)} kB`);
