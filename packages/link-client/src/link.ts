import { NuahError, type ErrorBody } from "./errors";
import type { Describe, OperationTypes } from "./types";

/** What any operation map must satisfy: every key has input, output and kind (the generated `Ops` interface does). */
export type OpsOf<Ops> = { [K in keyof Ops]: OperationTypes };

export interface LinkOptions {
  /** Where the Core is. Empty means the page's own origin (the Face is served by the Core). */
  baseUrl?: string;
  /** The Face's name, sent as `X-Nuah-Face`. It must match what the Face declares. */
  face: string;
  /** The contract hash this Face was built for, sent as `X-Nuah-Contract`. */
  contract?: () => string | undefined;
  fetch?: typeof fetch;
  /** Retries after a network failure; each retry reuses the idempotency key. */
  retries?: number;
  /** Per call, in milliseconds. 0 means none. */
  timeoutMs?: number;
  onUnauthenticated?: () => void;
  onIncompatible?: () => void;
}

export interface CallOptions {
  signal?: AbortSignal;
  /** A Command's key. Make it before the first attempt and keep it (a retry must reuse it); one is made if absent. */
  idempotencyKey?: string;
  /** Called with 0 to 1 while the request body is sent (uploads). Uses XMLHttpRequest, because `fetch` cannot report this. */
  onProgress?: (fraction: number) => void;
  /** Extra headers, for example `X-Nuah-Session: cookie` on sign-in. */
  headers?: Record<string, string>;
}

export type PulseState = "connecting" | "live" | "down" | "closed";

export interface PulseHandlers {
  onEvent: (kind: string, data: unknown) => void;
  onState?: (state: PulseState) => void;
  /** The Core lost its place for this watcher, or a new stream replaced one that was given up: reload what you show. */
  onReset?: () => void;
  /** A Signal (ADR 0093): something that matters only now, such as Presence or a Live document's update. Never stored, so a Signal missed while away is gone. */
  onSignal?: (signal: PulseSignal) => void;
}

/** A Signal as Pulse delivers it. */
export interface PulseSignal { seq: number; kind: string; data: unknown; at: number; actor: string }

const sleep = (ms: number, signal?: AbortSignal) =>
  new Promise<void>((resolve, reject) => {
    const t = setTimeout(resolve, ms);
    signal?.addEventListener("abort", () => { clearTimeout(t); reject(signal.reason); }, { once: true });
  });

/** The delays before `watch` opens a new Pulse stream: the first, and the longest. */
const FIRST_WAIT = 1000, LONGEST_WAIT = 30_000;

/** A fresh idempotency key. `crypto.randomUUID` exists only in secure contexts (https, localhost); a Core on a plain-http address still needs keys. */
export const newKey = (): string => {
  if (typeof crypto.randomUUID === "function") return crypto.randomUUID();
  const b = crypto.getRandomValues(new Uint8Array(16));
  b[6] = (b[6]! & 0x0f) | 0x40; b[8] = (b[8]! & 0x3f) | 0x80;
  const h = [...b].map((x) => x.toString(16).padStart(2, "0")).join("");
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
};

/** The Link over HTTP: `call`, `describe` and `watch` (Pulse). Typed by the operation map the generator writes. */
export class Link<Ops extends OpsOf<Ops> = Record<string, OperationTypes>> {
  readonly #o: Required<Pick<LinkOptions, "baseUrl" | "face" | "retries" | "timeoutMs">> & LinkOptions;
  #desc: Describe | null = null;

  constructor(options: LinkOptions) {
    this.#o = { baseUrl: "", retries: 2, timeoutMs: 60_000, ...options };
  }

  get description(): Describe | null { return this.#desc; }

  /** Whether the Core offers an operation to this person (a Face shows no control for one it may not use). */
  has(op: string): boolean {
    const d = this.#desc?.operations[op];
    return !!d && d.allowed !== false;
  }

  #headers(key: string | undefined, extra?: Record<string, string>): Headers {
    const h = new Headers({ "Content-Type": "application/json", "X-Nuah-Face": this.#o.face });
    const hash = this.#o.contract?.() ?? this.#desc?.contract;
    if (hash) h.set("X-Nuah-Contract", hash);
    if (key) h.set("Idempotency-Key", key);
    for (const [k, v] of Object.entries(extra ?? {})) h.set(k, v);
    return h;
  }

  async describe(): Promise<Describe> {
    const f = this.#o.fetch ?? fetch;
    const res = await f(`${this.#o.baseUrl}/link/describe`, { credentials: "same-origin", headers: { "X-Nuah-Face": this.#o.face } });
    if (!res.ok) throw new NuahError({ category: "internal", message: "describe failed" }, res.status);
    this.#desc = (await res.json()) as Describe;
    return this.#desc;
  }

  async call<K extends keyof Ops & string>(op: K, input?: Ops[K]["input"], options: CallOptions = {}): Promise<Ops[K]["output"]> {
    // whatever may change something carries one: a retry after a lost answer must not do it, or pay for it, twice
    const key = (this.#desc?.operations[op]?.kind ?? "command") !== "query" ? options.idempotencyKey ?? newKey() : undefined;
    const body = JSON.stringify(input ?? {});
    const url = `${this.#o.baseUrl}/link/call/${op}`;
    for (let attempt = 0; ; attempt++) {
      try {
        const reply = options.onProgress ? await this.#xhr(url, body, key, options) : await this.#fetch(url, body, key, options);
        return this.#unwrap(reply.status, reply.body);
      } catch (e) {
        if (options.signal?.aborted) throw e;
        const network = !(e instanceof NuahError);
        if (network && attempt < this.#o.retries) { await sleep(400 * (attempt + 1), options.signal); continue; }
        if (network) throw new NuahError({ category: "unavailable", message: "The server cannot be reached." });
        throw e;
      }
    }
  }

  async #fetch(url: string, body: string, key: string | undefined, o: CallOptions) {
    const f = this.#o.fetch ?? fetch;
    const signals = [o.signal, this.#o.timeoutMs ? AbortSignal.timeout(this.#o.timeoutMs) : undefined].filter((s): s is AbortSignal => !!s);
    const res = await f(url, { method: "POST", headers: this.#headers(key, o.headers), credentials: "same-origin", body, signal: signals.length ? AbortSignal.any(signals) : undefined });
    return { status: res.status, body: await res.json().catch(() => null) };
  }

  #xhr(url: string, body: string, key: string | undefined, o: CallOptions): Promise<{ status: number; body: unknown }> {
    return new Promise((resolve, reject) => {
      const x = new XMLHttpRequest();
      x.open("POST", url);
      x.withCredentials = true;
      this.#headers(key, o.headers).forEach((v, k) => x.setRequestHeader(k, v));
      x.upload.onprogress = (e) => { if (e.lengthComputable) o.onProgress?.(e.loaded / e.total); };
      x.onerror = x.ontimeout = () => reject(new TypeError("network"));
      o.signal?.addEventListener("abort", () => { x.abort(); reject(o.signal?.reason); }, { once: true });
      x.onload = () => { let b: unknown = null; try { b = JSON.parse(x.responseText); } catch { /* not json */ } resolve({ status: x.status, body: b }); };
      x.send(body);
    });
  }

  #unwrap(status: number, body: unknown): never | Ops[keyof Ops]["output"] {
    const b = body as { ok?: boolean; output?: unknown; error?: ErrorBody } | null;
    if (b?.ok) return b.output as Ops[keyof Ops]["output"];
    const err = new NuahError(b?.error ?? { category: "internal", message: "Unreadable answer" }, status);
    if (err.category === "unauthenticated") this.#o.onUnauthenticated?.();
    if (err.category === "incompatible" || status === 426) this.#o.onIncompatible?.();
    throw err;
  }

  /**
   * Watches Pulse. Returns a function that stops it.
   *
   * The browser mends a dropped connection by itself and resumes where it was (state `down`). It gives a stream up for good
   * when the server answers with an error (a proxy's 502 while the server restarts), and the server may close one (`closed`).
   * A new stream is then opened, later each time (1 s up to 30 s) and only while the tab is visible, because the server keeps
   * a limited number of streams per person and drops the oldest. A new stream starts at the present, so `onReset` is called
   * once it is live.
   */
  watch(handlers: PulseHandlers): () => void {
    let es: EventSource | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let wait = FIRST_WAIT, liveSince: number | undefined, missed = false, stopped = false;
    const hidden = () => typeof document !== "undefined" && document.visibilityState === "hidden";

    const open = () => {
      clearTimeout(timer);
      timer = undefined;
      const mine = new EventSource(`${this.#o.baseUrl}/pulse`, { withCredentials: true });
      es = mine;
      const gone = () => {
        mine.close();
        es = undefined;
        // a stream closed soon after it was live (another one took its place) must not bring the short delay back
        if (liveSince !== undefined && Date.now() - liveSince >= LONGEST_WAIT) wait = FIRST_WAIT;
        liveSince = undefined;
        missed = true;
        handlers.onState?.("closed");
        // the caller may have stopped the watch just now; a hidden tab waits until it is looked at
        if (stopped || hidden()) return;
        // the page may be hidden by the time the delay is over
        timer = setTimeout(() => { timer = undefined; if (!hidden()) open(); }, wait);
        wait = Math.min(wait * 2, LONGEST_WAIT);
      };
      handlers.onState?.("connecting");
      mine.addEventListener("ready", () => {
        liveSince ??= Date.now();
        handlers.onState?.("live");
        if (missed) { missed = false; handlers.onReset?.(); }
      });
      mine.addEventListener("reset", () => handlers.onReset?.());
      mine.addEventListener("closed", gone);
      mine.addEventListener("signal", (ev) => {
        try { handlers.onSignal?.(JSON.parse((ev as MessageEvent<string>).data) as PulseSignal); } catch { /* a malformed Signal is ignored */ }
      });
      mine.onerror = () => { if (mine.readyState === EventSource.CLOSED) gone(); else handlers.onState?.("down"); };
      for (const kind of Object.keys(this.#desc?.events ?? {})) {
        mine.addEventListener(kind, (ev) => {
          handlers.onState?.("live");
          try { handlers.onEvent(kind, JSON.parse((ev as MessageEvent<string>).data)); } catch { /* a malformed event is ignored */ }
        });
      }
    };

    // the tab is looked at again, or the network is back: no need to wait for the delay
    const retry = () => { if (!stopped && !es && !hidden()) open(); };
    const page = typeof document === "undefined" ? undefined : document;
    page?.addEventListener("visibilitychange", retry);
    globalThis.addEventListener?.("online", retry);
    open();
    return () => {
      stopped = true;
      clearTimeout(timer);
      page?.removeEventListener("visibilitychange", retry);
      globalThis.removeEventListener?.("online", retry);
      es?.close();
    };
  }
}
