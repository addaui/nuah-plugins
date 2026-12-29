// SPDX-License-Identifier: Apache-2.0
// Builds the module into @nuah/monaco's crate (crates/nuah-monaco/browser): index.js and index.css, the worker that compares texts, the
// languages as chunks, the icons' font, Monaco's licence, and files.rs listing them for the crate (ADR 0095).
import { writeFilesRs } from "@nuah/browser-kit/build";
import { build } from "esbuild";
import { copyFileSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { policyPlugin } from "./rewrite.ts";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const out = here("../../crates/nuah-monaco/browser");
/** The places in the parts that are built in where Monaco writes a style. Another number: look at the new ones, then write it here. */
const PLACES = 14;
rmSync(out, { recursive: true, force: true });
const count = { places: 0 };
const common = { bundle: true, format: "esm", platform: "browser", target: "es2022", minify: true, legalComments: "none", logLevel: "warning", absWorkingDir: here(".") } as const;
await build({ ...common, entryPoints: { index: here("./src/index.ts") }, outdir: out, splitting: true, chunkNames: "chunks/[name]-[hash]", assetNames: "[name]", loader: { ".ttf": "file" }, plugins: [policyPlugin(here("./src/policy.ts"), count)] });
await build({ ...common, entryPoints: { "editor.worker": "monaco-editor/editor/editor.worker.js" }, outdir: out });
if (count.places !== PLACES) throw new Error(`Monaco writes styles in ${count.places} places, not ${PLACES}`);
copyFileSync(here("./node_modules/monaco-editor/LICENSE"), `${out}/LICENSE-monaco.txt`);
console.log(`monaco: ${await writeFilesRs(out)} files, ${count.places} places`);
