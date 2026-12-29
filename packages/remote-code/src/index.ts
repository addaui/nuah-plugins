// SPDX-License-Identifier: Apache-2.0
/**
 * @nuah/remote-code (ADR 0096): a Runner whose code runs at the place the person connected. The browser asks its own instance, which holds
 * the key and asks the place; a long run is asked about again until it ends, so no request stays open for as long as a run may take.
 */
import type { EditorApi, RunReport, RunResult } from "@nuah/editor-api";

type Call = (operation: string, input: unknown) => Promise<unknown>;
interface At { connection: string; run: string; result?: Omit<RunResult, "files"> & { files: { name: string; type: string; data: string }[] } }

/** How often in a row an answer may fail to come before a run that goes on is given up, and the wait between two tries. */
export const AGAIN = { times: 3, ms: 2000 };
const bytes = (data: string) => Uint8Array.from(atob(data), (c) => c.charCodeAt(0));

function inWords(e: unknown, lang: string): unknown {
  if (lang === "ar" && (e as { reason?: string } | null)?.reason === "remote_code.not_connected") return Object.assign(new Error("صِل مكانًا يشغّل الشيفرة من الإعدادات"), { reason: "remote_code.not_connected" });
  return e;
}

export function makeRunner(call: Call, lang: () => string) {
  return async (req: { language: string; source: string }, report: (r: RunReport) => void): Promise<RunResult> => {
    report({ stage: "running" });
    let at: At;
    try { at = (await call("remote_code.run", { language: req.language, source: req.source })) as At; } catch (e) { throw inWords(e, lang()); }
    for (let failed = 0; !at.result;) {
      try {
        at = (await call("remote_code.look", { connection: at.connection, run: at.run })) as At;
        failed = 0;
      } catch (e) {
        // the run goes on without this page: it is asked about again, never begun again
        if (++failed >= AGAIN.times) throw inWords(e, lang());
        await new Promise((r) => setTimeout(r, AGAIN.ms));
      }
    }
    return { ...at.result, files: at.result.files.map((f) => ({ name: f.name, type: f.type, bytes: bytes(f.data) })) };
  };
}

export default function register(api: EditorApi) {
  api.runner(["python"], makeRunner((op, input) => api.call(op, input), () => api.lang()));
}
