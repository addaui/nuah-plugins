import { run } from "./prettier-core";

// Prettier runs here, off the page's own thread (ADR 0204); the page asks with a number and gets the same number back.
const ctx = self as unknown as { onmessage: ((e: MessageEvent<{ id: number; name: string; code: string }>) => void) | null; postMessage: (m: unknown) => void };
ctx.onmessage = async (e) => {
  const { id, name, code } = e.data;
  ctx.postMessage({ id, result: await run(name, code) });
};
