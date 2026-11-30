import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Link, type PulseHandlers } from "../src";

/** A stand-in for the browser's EventSource: each instance is one stream, which the test drives. */
class FakeSource {
  static CONNECTING = 0;
  static CLOSED = 2;
  static made: FakeSource[] = [];
  readyState = 0;
  onerror: (() => void) | null = null;
  listeners: Record<string, (e: { data: string }) => void> = {};
  constructor() { FakeSource.made.push(this); }
  addEventListener(k: string, f: (e: { data: string }) => void) { this.listeners[k] = f; }
  close() { this.readyState = 2; }
  ready() { this.readyState = 1; this.listeners.ready!({ data: "{}" }); }
  /** The server's `closed` event. */
  ended() { this.listeners.closed!({ data: "{}" }); }
  /** The server answered with an error, so the browser gives the stream up. */
  refused() { this.readyState = 2; this.onerror!(); }
  /** The connection dropped and the browser is reconnecting by itself. */
  dropped() { this.readyState = 0; this.onerror!(); }
}

const made = FakeSource.made;
const last = () => made.at(-1)!;

let page: EventTarget & { visibilityState: string };
let win: EventTarget;
const hide = () => { page.visibilityState = "hidden"; page.dispatchEvent(new Event("visibilitychange")); };
const show = () => { page.visibilityState = "visible"; page.dispatchEvent(new Event("visibilitychange")); };

function watch(extra: Partial<PulseHandlers> = {}) {
  const onReset = vi.fn(), onState = vi.fn();
  const stop = new Link({ face: "web-react" }).watch({ onEvent: () => {}, onReset, onState, ...extra });
  return { stop, onReset, onState };
}

describe("Link.watch after a stream is given up", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    made.length = 0;
    page = Object.assign(new EventTarget(), { visibilityState: "visible" });
    win = new EventTarget();
    vi.stubGlobal("EventSource", FakeSource);
    vi.stubGlobal("document", page);
    vi.stubGlobal("addEventListener", win.addEventListener.bind(win));
    vi.stubGlobal("removeEventListener", win.removeEventListener.bind(win));
  });
  afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

  it("opens a new stream when the server answers a reconnect with an error, and asks for a reload once it is live", () => {
    const { onReset, onState } = watch();
    last().ready();
    last().refused();
    expect(onState).toHaveBeenLastCalledWith("closed");
    vi.advanceTimersByTime(999);
    expect(made).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(made).toHaveLength(2);
    expect(onState).toHaveBeenLastCalledWith("connecting");
    expect(onReset).not.toHaveBeenCalled();
    last().ready();
    last().ready();
    expect(onState).toHaveBeenLastCalledWith("live");
    expect(onReset).toHaveBeenCalledTimes(1);
  });

  it("opens a new stream after the server's closed event", () => {
    const { onReset, onState } = watch();
    last().ready();
    last().ended();
    expect(made[0]!.readyState).toBe(FakeSource.CLOSED);
    expect(onState).toHaveBeenLastCalledWith("closed");
    vi.advanceTimersByTime(1000);
    expect(made).toHaveLength(2);
    last().ready();
    expect(onReset).toHaveBeenCalledTimes(1);
  });

  it("does not ask for a reload on the first stream", () => {
    const { onReset } = watch();
    last().ready();
    expect(onReset).not.toHaveBeenCalled();
  });

  it("waits longer after each failure, up to 30 s", () => {
    watch();
    for (const wait of [1000, 2000, 4000, 8000, 16000, 30000, 30000]) {
      const n = made.length;
      last().refused();
      vi.advanceTimersByTime(wait - 1);
      expect(made).toHaveLength(n);
      vi.advanceTimersByTime(1);
      expect(made).toHaveLength(n + 1);
    }
  });

  it("starts with a short delay again after a stream has stayed live", () => {
    watch();
    last().refused();
    vi.advanceTimersByTime(1000);
    last().refused();
    vi.advanceTimersByTime(2000);
    last().ready();
    vi.advanceTimersByTime(30_000);
    last().refused();
    vi.advanceTimersByTime(1000);
    expect(made).toHaveLength(4);
  });

  it("keeps waiting longer when each new stream is closed soon after it is live, so that windows do not keep taking each other's places", () => {
    watch();
    last().ready();
    last().ended();
    vi.advanceTimersByTime(1000);
    last().ready();
    last().ended();
    vi.advanceTimersByTime(1999);
    expect(made).toHaveLength(2);
    vi.advanceTimersByTime(1);
    expect(made).toHaveLength(3);
  });

  it("leaves a drop the browser is mending to the browser", () => {
    const { onReset, onState } = watch();
    last().ready();
    last().dropped();
    expect(onState).toHaveBeenLastCalledWith("down");
    vi.advanceTimersByTime(60_000);
    show();
    win.dispatchEvent(new Event("online"));
    expect(made).toHaveLength(1);
    expect(made[0]!.readyState).toBe(FakeSource.CONNECTING);
    last().ready();
    expect(onReset).not.toHaveBeenCalled();
  });

  it("waits for a hidden tab to be looked at", () => {
    watch();
    hide();
    last().ended();
    vi.advanceTimersByTime(60_000);
    expect(made).toHaveLength(1);
    show();
    expect(made).toHaveLength(2);
  });

  it("does not open a stream if the tab is hidden while it waits", () => {
    watch();
    last().refused();
    hide();
    vi.advanceTimersByTime(60_000);
    expect(made).toHaveLength(1);
    show();
    expect(made).toHaveLength(2);
    vi.advanceTimersByTime(60_000);
    expect(made).toHaveLength(2);
  });

  it("tries at once when the browser is back online", () => {
    watch();
    last().refused();
    win.dispatchEvent(new Event("online"));
    expect(made).toHaveLength(2);
    vi.advanceTimersByTime(60_000);
    expect(made).toHaveLength(2);
  });

  it("stays closed once stopped, whether a retry is waiting or a new stream is open", () => {
    const first = watch();
    last().refused();
    first.stop();
    vi.advanceTimersByTime(60_000);
    show();
    win.dispatchEvent(new Event("online"));
    expect(made).toHaveLength(1);

    const second = watch();
    last().refused();
    vi.advanceTimersByTime(1000);
    second.stop();
    expect(last().readyState).toBe(FakeSource.CLOSED);
    vi.advanceTimersByTime(60_000);
    expect(made).toHaveLength(3);
  });

  it("opens nothing more when the caller stops it on being told it closed", () => {
    let stop = () => {};
    stop = watch({ onState: (s) => { if (s === "closed") stop(); } }).stop;
    last().ended();
    vi.advanceTimersByTime(60_000);
    show();
    expect(made).toHaveLength(1);
  });

  it("works without a page, as outside a browser", () => {
    vi.stubGlobal("document", undefined);
    vi.stubGlobal("addEventListener", undefined);
    vi.stubGlobal("removeEventListener", undefined);
    const { stop } = watch();
    last().refused();
    vi.advanceTimersByTime(1000);
    expect(made).toHaveLength(2);
    stop();
  });
});
