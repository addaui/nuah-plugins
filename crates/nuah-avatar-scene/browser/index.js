// SPDX-License-Identifier: Apache-2.0
// Scene packs (ADRs 0162 and 0166): a generator written as data, drawn here. Presets come with the plugin and a person adds
// their own; the server has checked each pack's shape and limits, and this reads it carefully all the same. A pack holds no code.

const STATES = ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"];
const num = (v, d = 0) => (Number.isFinite(v) ? Math.max(-1000, Math.min(1000, v)) : d);
const colour = (v) => typeof v === "string" && /^#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(v);

/** A wave from 0 to 1 (and back) at a place in its period. */
export function wave(kind, at) {
  const p = ((at % 1) + 1) % 1;
  if (kind === "loop") return p;
  if (kind === "step") return p < 0.5 ? 0 : 1;
  if (kind === "blink") return p > 0.94 ? 1 : 0;
  return 0.5 - 0.5 * Math.cos(p * Math.PI * 2);
}

/** The layer as it is in a state, or null when it is not shown then. */
export function inState(layer, state) {
  if (Array.isArray(layer.only) && !layer.only.includes(state)) return null;
  if (Array.isArray(layer.except) && layer.except.includes(state)) return null;
  const over = layer.when?.[state];
  return over ? { ...layer, ...over } : layer;
}

/** Where a layer is at a moment: its place and its changes. */
export function moved(layer, time, index) {
  const m = { x: num(layer.x), y: num(layer.y), rotate: num(layer.rotate), scale: num(layer.scale, 1), scaleY: 1, opacity: num(layer.opacity, 1), orbit: 0 };
  for (const a of Array.isArray(layer.motion) ? layer.motion.slice(0, 6) : []) {
    if (!(a?.prop in m)) continue;
    m[a.prop] += num(a.by) * wave(a.wave, time / Math.max(0.1, num(a.period, 2)) + num(a.phase) * index);
  }
  return m;
}

function paintOf(g, value, settings, options, radius) {
  const one = (v) => {
    if (typeof v === "string" && v.startsWith("$")) {
      const key = v.slice(1);
      const picked = settings[key] ?? options.find((o) => o.key === key)?.choices?.[0];
      return colour(picked) ? picked : "#ffffff";
    }
    return colour(v) ? v : null;
  };
  if (typeof value === "string") return one(value);
  const stops = value?.radial ?? value?.linear;
  if (!Array.isArray(stops) || stops.length < 2) return null;
  const gr = value.radial ? g.createRadialGradient(0, -radius * 0.3, 0, 0, 0, radius * 1.15) : g.createLinearGradient(0, -radius, 0, radius);
  stops.slice(0, 6).forEach((c, n, all) => gr.addColorStop(n / (all.length - 1), one(c) ?? "#000000"));
  return gr;
}

export function drawScene(g, f, pack) {
  const options = pack.options ?? [];
  const tall = f.height * (1 - (f.inset || 0));
  const unit = Math.min(f.width, tall) / 100;
  g.save();
  g.translate(f.width / 2, f.height / 2);
  const back = paintOf(g, pack.background, f.settings, options, Math.max(f.width, f.height) / 1.4);
  if (back) { g.fillStyle = back; g.fillRect(-f.width / 2, -f.height / 2, f.width, f.height); }
  g.restore();
  g.save();
  g.translate((f.width - unit * 100) / 2, (tall - unit * 100) / 2);
  g.scale(unit, unit);
  const time = f.animate ? f.time : 0.4;
  const poke = f.events.find((e) => e.name === "poke" && e.age < 0.6);
  if (poke) { const k = 1 + Math.sin((poke.age / 0.6) * Math.PI) * 0.12; g.translate(50, 50); g.scale(k, k); g.translate(-50, -50); }
  let drawn = 0;
  for (const raw of pack.layers.slice(0, 120)) {
    const layer = inState(raw, f.state);
    if (!layer) continue;
    const rep = layer.repeat;
    const count = Math.max(1, Math.min(60, Math.floor(num(rep?.count, 1))));
    for (let n = 0; n < count && drawn < 400; n++, drawn++) {
      const m = moved(layer, time, n);
      let { x, y } = m;
      if (rep?.orbit) {
        const a = ((n / count) * 360 + m.orbit) * (Math.PI / 180);
        x = num(rep.orbit.x, 50) + Math.cos(a) * num(rep.orbit.r, 30);
        y = num(rep.orbit.y, 50) + Math.sin(a) * num(rep.orbit.ry, num(rep.orbit.r, 30));
      } else if (rep?.step) { x += n * num(rep.step.x); y += n * num(rep.step.y); }
      if (layer.follow && f.look) { x += f.look.x * num(layer.follow); y += f.look.y * num(layer.follow); }
      const r = num(layer.r, 10), rx = Math.abs(num(layer.rx, r)), ry = Math.abs(num(layer.ry, r)), w = num(layer.w, 20), h = num(layer.h, 20);
      g.save();
      g.globalAlpha = Math.max(0, Math.min(1, m.opacity));
      // a path is drawn in the scene's own coordinates and turns about its middle; everything else is placed at x, y
      const path = layer.shape === "path";
      if (path) { g.translate(50 + (x - num(layer.x)), 50 + (y - num(layer.y))); }
      else g.translate(x, y);
      g.rotate((m.rotate * Math.PI) / 180);
      g.scale(m.scale, m.scale * Math.max(0, m.scaleY));
      if (path) g.translate(-50, -50);
      const reach = path ? 50 : layer.shape === "rect" ? Math.max(w, h) / 2 : layer.shape === "text" ? num(layer.size, 12) : Math.max(rx, ry);
      const fill = paintOf(g, layer.fill, f.settings, options, reach), stroke = paintOf(g, layer.stroke, f.settings, options, reach);
      if (layer.glow) { g.shadowColor = typeof fill === "string" ? fill : typeof stroke === "string" ? stroke : "#ffffff"; g.shadowBlur = Math.min(40, num(layer.glow)) * unit * (f.dpr || 1); }
      if (layer.shape === "text") {
        g.font = `700 ${Math.max(1, num(layer.size, 12))}px sans-serif`;
        g.textAlign = "center"; g.textBaseline = "middle";
        g.fillStyle = fill ?? "#ffffff";
        g.fillText(String(layer.text ?? "").slice(0, 8), 0, 0);
      } else {
        let shape;
        if (path) shape = new Path2D(String(layer.d ?? "").slice(0, 2000));
        else {
          g.beginPath();
          if (layer.shape === "rect") g.roundRect(-w / 2, -h / 2, Math.abs(w), Math.abs(h), Math.min(Math.abs(num(layer.radius)), Math.abs(w) / 2, Math.abs(h) / 2));
          else g.ellipse(0, 0, rx, ry, 0, 0, Math.PI * 2);
        }
        if (fill) { g.fillStyle = fill; shape ? g.fill(shape) : g.fill(); }
        if (stroke) { g.strokeStyle = stroke; g.lineWidth = Math.max(0.1, num(layer.width, 1)); g.lineCap = "round"; g.lineJoin = "round"; shape ? g.stroke(shape) : g.stroke(); }
      }
      g.restore();
    }
  }
  g.restore();
}

const pickOf = (list, n) => list[Math.floor(n * list.length) % list.length];
const settingsOf = (pack, choose) => Object.fromEntries((pack.options ?? []).map((o, i) => [o.key, pickOf(o.choices, choose(i))]));
const hash = (s) => [...s].reduce((n, c) => (n * 31 + c.codePointAt(0)) >>> 0, 7);

/** One generator for one installed pack. */
export function generatorOf(pack, { added, host, order = 30 } = {}) {
  return {
    id: `scene:${pack.id}`, order, added,
    // only a pack of the person's own (one given a host) can be changed or deleted
    installed: host && { id: pack.id, source: JSON.stringify(pack, null, 1), remove: () => host.call("avatarscene.remove", { id: pack.id }) },
    variations: (pack.options ?? []).reduce((n, o) => n * o.choices.length, 1),
    title: pack.name,
    description: host ? { en: "A scene pack of yours", ar: "حزمة مشاهد خاصة بك" } : { en: "A scene pack that comes with the app", ar: "حزمة مشاهد تأتي مع التطبيق" },
    states: STATES,
    initial: (seed) => settingsOf(pack, (i) => ((hash(`${seed}:${i}`) % 1000) / 1000)),
    random: () => settingsOf(pack, () => Math.random()),
    builder(el, { settings, onChange, ui }) {
      let now = { ...settings };
      const box = el.appendChild(document.createElement("div"));
      Object.assign(box.style, { display: "flex", flexWrap: "wrap", gap: "1rem" });
      const fields = (pack.options ?? []).map((o) => ui.colour(box.appendChild(document.createElement("div")), {
        label: o.label ?? o.key, value: now[o.key] ?? o.choices[0], choices: o.choices, custom: true,
        onChange: (c) => { now = { ...now, [o.key]: c }; onChange(now); },
      }));
      return { destroy: () => { fields.forEach((f) => f.destroy()); box.remove(); } };
    },
    draw: (g, f) => drawScene(g, f, pack),
  };
}

export async function generators(host) {
  const got = await host.call("avatarscene.list", {});
  // the presets stand among the app's other styles, in their given order; a person's own come after
  const orders = [15, 22, 24];
  return [
    ...(got.presets ?? []).map((p, n) => generatorOf(p, { order: orders[n] ?? 28 })),
    ...got.packs.map((p) => generatorOf(p, { added: got.added?.[p.id], host })),
  ];
}

/** What a person gives to any AI agent so that it writes a pack. */
export const GUIDE = `Write an avatar "scene pack": ONE JSON object and nothing else. It draws an animated character that acts out what an AI agent is doing.

Canvas: 100 by 100, x to the right, y down, centre 50,50.
Top level: {"format":1,"id":"lower-case-with-hyphens","name":"Shown name","options":[{"key":"body","label":"Colour","choices":["#a5b4fc","#fda4af"]}],"background":PAINT,"layers":[LAYER,...]}
PAINT: "#rrggbb" or "#rrggbbaa", "$optionKey", {"radial":[colour,colour,...]} or {"linear":[...]}. Nothing else is a paint: no colour names, rgb(), "none" or "transparent"; to have no fill or stroke, leave the field out.
LAYER: {"shape":"circle"|"ellipse"|"rect"|"path"|"text", ...}
  circle: x,y,r. ellipse: x,y,rx,ry. rect: x,y (centre),w,h,radius. path: d (SVG path in canvas coordinates). text: x,y,size,text (up to 8 characters).
  Any layer: fill, stroke, width, opacity 0-1, glow 0-40, rotate (degrees), scale, follow (how far it moves toward the pointer),
  only:[states] or except:[states],
  motion:[{"prop":"x"|"y"|"rotate"|"scale"|"scaleY"|"opacity"|"orbit","by":amount,"period":seconds,"wave":"sine"|"loop"|"step"|"blink","phase":shift between copies}],
  repeat:{"count":1-60, "orbit":{"x":50,"y":50,"r":30,"ry":30}} or {"count":3,"step":{"x":7,"y":0}},
  when:{"thinking":{...fields that replace the layer's in that state}}
States: idle, listening, thinking, working, writing, speaking, waiting (needs the person), success, failed, asleep.
Layers are drawn in order. Limits: 120 layers, 400 drawn shapes, 48 KB. No images, links or code.
Make every state look clearly different (eyes, mouth, movement, small symbols). Give it a face that follows the pointer, and blink with a scaleY motion of by -0.9 and wave "blink".`;

/** The pack in what was pasted, or null. An agent often wraps its answer in words or a code block. */
export function readPack(text) {
  try {
    const pack = JSON.parse(text.slice(text.indexOf("{"), text.lastIndexOf("}") + 1));
    return pack && typeof pack === "object" && !Array.isArray(pack) ? pack : null;
  } catch { return null; }
}

export const manageTitle = { en: "Scene packs", ar: "حزم المشاهد" };

/** Where packs are installed and removed (an administrator; the server refuses anyone else). */
export function manage(el, host, changed, lang, editing) {
  const w = lang === "ar"
    ? { intro: "اطلب من أي وكيل ذكي أن يكتب حزمة: انسخ التعليمات، وصف الشخصية التي تريدها، ثم الصق ما يعيده هنا. الحزمة بيانات فقط، بلا شيفرة، وتُضاف إلى حسابك فلا يراها غيرك.", copy: "انسخ التعليمات للوكيل", copied: "نُسخت", paste: "الصق الحزمة (JSON)", name: "الاسم", nameHint: "يُؤخذ من الحزمة، ويمكنك تغييره", replaces: (n) => `سيحلّ محلّ الحزمة المثبّتة «${n}»`, example: "ضع المثال", install: "ثبّت", installed: "ثُبّتت", count: (n, max) => `أضفت ${n} من ${max}`, full: (max) => `لديك ${max} حزم، وهو الحد. احذف إحداها لتضيف أخرى.`, preset: "هذا المعرّف لحزمة تأتي مع التطبيق، فستأخذ حزمتك معرّفاً جديداً.", bad: "هذا ليس JSON.", update: "حدّث", cancel: "إلغاء", updating: "عدّل الحزمة أو الصق نسخة جديدة منها. ستأخذ الصور الرمزية التي تستخدمها الشكل الجديد.", pack: "الحزمة (JSON)" }
    : { intro: "Ask any AI agent to write a pack: copy the instructions, describe the character you want, then paste what it answers here. A pack is data only, with no code. It is added to your account, and only you see it.", copy: "Copy instructions for your agent", copied: "Copied", paste: "Paste the pack (JSON)", name: "Name", nameHint: "Taken from the pack; change it if you like", replaces: (n) => `This replaces the installed pack “${n}”`, example: "Put in the example", install: "Install", installed: "Installed", count: (n, max) => `${n} of ${max} added`, full: (max) => `You have ${max} packs, the most there can be. Delete one to add another.`, preset: "That id belongs to a preset, so yours will get a new one.", bad: "That is not JSON.", update: "Update", cancel: "Cancel", updating: "Change the pack, or paste a new version of it. Avatars that use it take the new look.", pack: "The pack (JSON)" };
  const box = el.appendChild(document.createElement("div"));
  Object.assign(box.style, { display: "grid", gap: "0.75rem" });
  const make = (tag, text, parent = box) => { const n = parent.appendChild(document.createElement(tag)); if (text) n.textContent = text; return n; };
  const button = (text, parent) => { const b = make("button", text, parent); b.type = "button"; Object.assign(b.style, { padding: "0.4rem 0.75rem", border: "1px solid var(--border)", borderRadius: "0.5rem", background: "transparent", color: "inherit", cursor: "pointer", justifySelf: "start" }); return b; };
  make("p", editing ? w.updating : w.intro).style.margin = "0";
  const copy = button(w.copy, box);
  copy.addEventListener("click", async () => {
    try { await navigator.clipboard.writeText(GUIDE); copy.textContent = w.copied; }
    catch { area.value = GUIDE; area.select(); }
  });
  const label = make("label", editing ? w.pack : w.paste);
  Object.assign(label.style, { display: "grid", gap: "0.35rem", fontWeight: "600" });
  const area = make("textarea", "", label);
  area.rows = editing ? 14 : 8; area.dir = "ltr"; area.spellcheck = false;
  Object.assign(area.style, { width: "100%", fontFamily: "var(--font-mono, monospace)", fontSize: "0.75rem", padding: "0.5rem", borderRadius: "0.5rem", border: "1px solid var(--input)", background: "transparent", color: "inherit" });
  // the name is read out of what was pasted, and can be changed here without touching the JSON
  const nameLabel = make("label", w.name);
  Object.assign(nameLabel.style, { display: "grid", gap: "0.35rem", fontWeight: "600" });
  const name = make("input", "", nameLabel);
  name.type = "text"; name.maxLength = 60; name.dir = "auto"; name.placeholder = w.nameHint; name.disabled = true;
  Object.assign(name.style, { width: "100%", padding: "0.45rem 0.6rem", borderRadius: "0.5rem", border: "1px solid var(--input)", background: "transparent", color: "inherit", font: "inherit", fontWeight: "400" });
  const warns = make("p");
  Object.assign(warns.style, { margin: "0", fontSize: "0.75rem", opacity: "0.8" });
  let installed = [], presets = [], limit = 10, from = null;
  const pasted = () => readPack(area.value);
  const fill = () => {
    const pack = pasted();
    // a name typed here stays until another pack is pasted
    const seen = pack ? `${pack.id}\n${pack.name}` : null;
    if (seen !== from) { from = seen; name.value = typeof pack?.name === "string" ? pack.name.slice(0, 60) : ""; }
    name.disabled = !pack;
    const same = pack && !editing && installed.find((p) => p.id === pack.id);
    const preset = pack && !editing && presets.some((p) => p.id === pack.id);
    // a new pack needs a free place; changing one already kept does not
    const full = !editing && !same && installed.length >= limit;
    warns.textContent = full ? w.full(limit) : preset ? w.preset : same ? w.replaces(same.name) : "";
    install.disabled = full;
    install.style.opacity = full ? "0.5" : "1";
    if (!editing) used.textContent = w.count(installed.length, limit);
  };
  const used = make("p");
  Object.assign(used.style, { margin: "0", fontSize: "0.75rem", opacity: "0.8" });
  area.addEventListener("input", fill);
  const row = make("div");
  Object.assign(row.style, { display: "flex", flexWrap: "wrap", gap: "0.5rem" });
  const sample = editing ? null : button(w.example, row), install = button(editing ? w.update : w.install, row);
  if (editing) button(w.cancel, row).addEventListener("click", () => editing.done());
  const said = make("p");
  said.setAttribute("role", "status");
  said.style.margin = "0";
  sample?.addEventListener("click", async () => { area.value = await (await fetch(new URL("example.json", import.meta.url))).text(); fill(); });
  // what is installed, to say when a pasted pack would replace one
  const refresh = async () => {
    const got = await host.call("avatarscene.list", {});
    installed = got.packs;
    presets = got.presets ?? [];
    limit = got.limit ?? limit;
    fill();
  };
  install.addEventListener("click", async () => {
    said.textContent = "";
    fill();
    const pack = pasted();
    if (!pack) { said.textContent = w.bad; return; }
    if (name.value.trim()) pack.name = name.value.trim();
    // an update keeps the pack's id, so it takes the place of the one being changed
    if (editing) pack.id = editing.id;
    try {
      await host.call("avatarscene.install", { pack });
      changed();
      if (editing) return editing.done();
      said.textContent = w.installed; area.value = ""; await refresh();
    }
    catch (e) { said.textContent = e.message; }
  });
  if (editing) area.value = editing.source;
  fill();
  refresh().catch((e) => { said.textContent = e.message; });
  return { destroy: () => box.remove() };
}
