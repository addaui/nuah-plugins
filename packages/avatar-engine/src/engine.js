// SPDX-License-Identifier: Apache-2.0
// The browser half of @nuah/avatars (Numas ADR 0162): states and their fallbacks, the stage that draws avatars in boxes a Face owns,
// and the stills kept for clients that cannot. No framework and no library: a Face imports it as it is.

export const STATES = ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"];
/** Where a state a generator does not draw goes next; every chain ends at idle. */
const NEXT = { listening: "idle", thinking: "idle", working: "thinking", writing: "thinking", speaking: "writing", waiting: "listening", success: "idle", failed: "idle", asleep: "idle" };
/** The states a still is kept for. */
export const STILL_STATES = ["idle", "thinking", "writing", "success", "failed", "asleep"];
/** A box narrower than this, in CSS pixels, is shown still. */
export const STILL_BELOW = 28;
const FRAME_MS = 1000 / 30;

/** The state a generator that draws `supported` shows for `state`. */
export function nearest(state, supported) {
  const has = new Set(supported?.length ? supported : ["idle"]);
  let s = STATES.includes(state) ? state : "idle";
  while (s !== "idle" && !has.has(s)) s = NEXT[s] ?? "idle";
  return s;
}

/** Where a pointer is as seen from a box: -1 to 1 on each axis, reaching the end `reach` pixels from the middle. */
export function lookAt(box, point, reach = 260) {
  if (!point) return null;
  const clamp = (n) => Math.max(-1, Math.min(1, n));
  return { x: clamp((point.x - (box.left + box.width / 2)) / reach), y: clamp((point.y - (box.top + box.height / 2)) / reach) };
}

const quiet = () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/* One clock, one pointer listener and one observer serve every avatar on screen. */
const live = new Set();
let pointer = null, frame = 0, last = 0, seeing = null;
const moved = (e) => { pointer = { x: e.clientX, y: e.clientY }; };
const left = () => { pointer = null; };
function listen(on) {
  const act = on ? "addEventListener" : "removeEventListener";
  globalThis[act]?.("pointermove", moved, { passive: true });
  globalThis[act]?.("pointerdown", moved, { passive: true });
  globalThis.document?.documentElement[act]("pointerleave", left);
}
function tick(now) {
  frame = 0;
  if (now - last >= FRAME_MS - 1) {
    last = now;
    // every place is read before anything is drawn
    const due = [...live].filter((a) => a.moving());
    const boxes = due.map((a) => a.el.getBoundingClientRect());
    due.forEach((a, n) => a.paint(now, boxes[n]));
  }
  if ([...live].some((a) => a.moving())) frame = requestAnimationFrame(tick);
}
const wake = () => { if (!frame && typeof requestAnimationFrame === "function") frame = requestAnimationFrame(tick); };

/**
 * Draws one avatar in `el`, a box the Face sized. The generator owns what is inside; the engine owns the state shown, the clock,
 * and whether anything moves. Answers {update({settings?, state?, energy?}), react(event), destroy()}.
 */
export function stage(el, generator, first, onError = () => {}) {
  let props = { settings: {}, state: "idle", energy: 0, lang: "en", ...first };
  let seen = typeof IntersectionObserver !== "function", dead = false, failed = false, assets, since = 0, events = [], custom = null, size = { w: 0, h: 0 };
  const canvas = generator.draw ? el.appendChild(document.createElement("canvas")) : null;
  if (canvas) { canvas.style.width = "100%"; canvas.style.height = "100%"; canvas.style.display = "block"; canvas.setAttribute("aria-hidden", "true"); }
  const animate = () => !quiet() && size.w >= STILL_BELOW && props.animate !== false;
  const frameOf = (now, box) => ({
    settings: props.settings, state: nearest(props.state, generator.states), asked: props.state, time: now / 1000, since: Math.max(0, (now - since) / 1000),
    look: animate() && box ? lookAt(box, pointer) : null, energy: props.energy, lang: props.lang, size: Math.min(size.w, size.h), width: size.w, height: size.h, inset: Math.max(0, Math.min(0.4, props.inset || 0)),
    animate: animate(), assets, events: events.map((e) => ({ name: e.name, age: (now - e.at) / 1000 })),
  });
  const fail = (e) => { if (!failed) { failed = true; onError(e); } };
  const self = {
    el,
    moving: () => !dead && !failed && seen && animate(),
    paint(now = performance.now(), box) {
      if (dead || failed) return;
      size = { w: el.clientWidth, h: el.clientHeight };
      if (!size.w || !size.h) return;
      events = events.filter((e) => now - e.at < 1500);
      try {
        const f = frameOf(animate() ? now : since + 1200, box);
        if (canvas) {
          const dpr = Math.min(globalThis.devicePixelRatio || 1, 3);
          const w = Math.round(size.w * dpr), h = Math.round(size.h * dpr);
          if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
          const g = canvas.getContext("2d");
          if (!g) return;
          g.setTransform(dpr, 0, 0, dpr, 0, 0);
          g.clearRect(0, 0, size.w, size.h);
          g.save();
          generator.draw(g, { ...f, dpr });
          g.restore();
        } else if (custom) custom.update(f);
        else custom = generator.mount(el, f);
      } catch (e) { fail(e); }
    },
  };
  let asked = 0;
  const prepare = async () => {
    const mine = ++asked;
    try {
      const made = generator.prepare ? await generator.prepare(props.settings) : undefined;
      if (dead || mine !== asked) return;
      assets = made;
      self.paint();
      wake();
    } catch (e) { fail(e); }
  };
  since = typeof performance === "object" ? performance.now() : 0;
  const sized = typeof ResizeObserver === "function" ? new ResizeObserver(() => { size = { w: el.clientWidth, h: el.clientHeight }; self.paint(); wake(); }) : null;
  sized?.observe(el);
  if (typeof IntersectionObserver === "function") {
    seeing ??= new IntersectionObserver((list) => { for (const e of list) e.target.__avatar?.(e.isIntersecting); });
    el.__avatar = (v) => { seen = v; if (v) { self.paint(); wake(); } };
    seeing.observe(el);
  }
  live.add(self);
  if (live.size === 1) listen(true);
  void prepare();
  return {
    update(next) {
      const settings = "settings" in next && JSON.stringify(next.settings) !== JSON.stringify(props.settings);
      if ("state" in next && next.state !== props.state) since = performance.now();
      props = { ...props, ...next };
      if (settings) { failed = false; void prepare(); } else { self.paint(); wake(); }
    },
    react(name) { events.push({ name, at: performance.now() }); self.paint(); wake(); },
    destroy() {
      dead = true;
      live.delete(self);
      if (!live.size) listen(false);
      sized?.disconnect();
      seeing?.unobserve(el);
      delete el.__avatar;
      custom?.destroy?.();
      canvas?.remove();
    },
  };
}

/** The stills of one recipe: a small picture for each state worth keeping, for clients that cannot draw it. */
export async function stills(generator, settings, px = 168) {
  const out = {};
  const assets = generator.prepare ? await generator.prepare(settings) : undefined;
  for (const state of STILL_STATES) {
    const shown = nearest(state, generator.states);
    if (state !== "idle" && shown !== state) continue;
    const f = { settings, state: shown, asked: state, time: 1.2, since: 1.2, look: null, energy: 0.5, lang: "en", size: px, width: px, height: px, inset: 0, animate: false, assets, events: [], dpr: 1 };
    let url;
    if (generator.draw) {
      const canvas = document.createElement("canvas");
      canvas.width = px;
      canvas.height = px;
      const g = canvas.getContext("2d");
      if (!g) return out;
      generator.draw(g, f);
      url = canvas.toDataURL("image/webp", 0.86);
    } else url = await generator.still(f, px);
    if (url && url.length < 90000) out[state] = url;
  }
  return out;
}

/** Loads every generator the instance's enabled plugins offer, as `describe` lists their modules. One that fails is left out. */
export async function loadGenerators(modules, host, importer = (url) => import(/* @vite-ignore */ url)) {
  const list = [], managers = [];
  await Promise.all(modules.filter((m) => m.point === "avatars.generator").map(async (m) => {
    try {
      const mod = await importer(m.url);
      for (const g of await mod.generators(host)) if (g?.id && (g.draw || (g.mount && g.still)) && g.initial) list.push({ ...g, plugin: m.plugin });
      if (mod.manage) managers.push({ plugin: m.plugin, title: mod.manageTitle, manage: mod.manage });
    } catch (e) { console.warn(`avatar generator of ${m.plugin} could not be loaded`, e); }
  }));
  list.sort((a, b) => (a.order ?? 50) - (b.order ?? 50) || a.id.localeCompare(b.id));
  return { generators: list, managers };
}
