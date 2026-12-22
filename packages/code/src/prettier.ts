import { handles, run, type Ran } from "./prettier-core";
import { canonical } from "./names";

export { handles, type Ran };

/** One worker, made when code is first laid out. Where a worker cannot be made (a test, an old browser), the work is done on the page's own thread. */
let worker: Worker | null | undefined;
let next = 0;
const waiting = new Map<number, { name: string; code: string; done: (r: Ran | null) => void }>();

function start(): Worker | null {
  if (worker !== undefined) return worker;
  try {
    worker = typeof Worker === "undefined" ? null : new Worker(new URL("./prettier.worker.ts", import.meta.url), { type: "module" });
  } catch { worker = null; }
  worker?.addEventListener("message", (e: MessageEvent<{ id: number; result: Ran | null }>) => {
    const job = waiting.get(e.data.id);
    waiting.delete(e.data.id);
    job?.done(e.data.result);
  });
  worker?.addEventListener("error", () => {
    // the worker could not run: what it was asked is done here instead, and later asks stay here
    worker = null;
    for (const [id, job] of [...waiting]) { waiting.delete(id); void run(job.name, job.code).then(job.done); }
  });
  return worker;
}

const kept = new Map<string, Promise<Ran | null>>();
const KEEP = 60;

/** Lays code out in one style, or says where it is not valid; none for a language it does not do. The same code is asked once. */
export function layOut(name: string, code: string): Promise<Ran | null> {
  if (!handles(name)) return Promise.resolve(null);
  const key = `${canonical(name)}\0${code}`;
  let p = kept.get(key);
  if (!p) {
    p = new Promise<Ran | null>((done) => {
      const w = start();
      if (!w) { void run(name, code).then(done); return; }
      const id = ++next;
      waiting.set(id, { name, code, done });
      w.postMessage({ id, name, code });
    });
    kept.set(key, p);
    if (kept.size > KEEP) kept.delete(kept.keys().next().value!);
  }
  return p;
}
