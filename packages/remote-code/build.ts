// SPDX-License-Identifier: Apache-2.0
// Builds the Runner's module into @nuah/remote-code's crate (crates/nuah-remote-code/browser); files.rs lists it for the crate (ADR 0095).
import { buildModule, writeFilesRs } from "@nuah/browser-kit/build";
import { rmSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const out = here("../../crates/nuah-remote-code/browser");
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
await buildModule({ entry: here("./src/index.ts"), outfile: join(out, "index.js"), shared: [], minify: true });
console.log(`remote-code: ${await writeFilesRs(out)} files`);
