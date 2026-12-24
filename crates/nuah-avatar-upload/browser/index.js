// SPDX-License-Identifier: Apache-2.0
// Your own picture (ADR 0162): kept small inside the recipe, with a ring around it that shows what is happening.

const SIDE = 256;
/** The longest picture kept, as text; the engine's own limit for settings is larger. */
export const MAX_IMAGE = 180000;
const RING = { listening: "#38bdf8", thinking: "#a78bfa", working: "#fbbf24", writing: "#34d399", speaking: "#34d399", waiting: "#fde047", success: "#4ade80", failed: "#f87171" };
const kept = (v) => typeof v === "string" && /^data:image\/(png|webp|jpeg);base64,[A-Za-z0-9+/=]+$/.test(v);

/** The picked picture cut to a square and shrunk until it fits. */
export async function shrink(file) {
  const bitmap = await createImageBitmap(file);
  const cut = Math.min(bitmap.width, bitmap.height);
  for (const [side, quality] of [[SIDE, 0.9], [SIDE, 0.75], [192, 0.75], [128, 0.7]]) {
    const c = document.createElement("canvas");
    c.width = side; c.height = side;
    c.getContext("2d").drawImage(bitmap, (bitmap.width - cut) / 2, (bitmap.height - cut) / 2, cut, cut, 0, 0, side, side);
    const url = c.toDataURL("image/webp", quality);
    if (url.length <= MAX_IMAGE) return url;
  }
  throw new Error("the picture is too detailed to keep");
}

function prepare(settings) {
  if (!kept(settings.image)) return Promise.resolve(null);
  return new Promise((done, failed) => { const i = new Image(); i.onload = () => done(i); i.onerror = () => failed(new Error("the picture cannot be read")); i.src = settings.image; });
}

function draw(g, f) {
  const { width: w, height: h, state } = f;
  const t = f.animate ? f.time : 0.3;
  g.fillStyle = "#1e293b";
  g.fillRect(0, 0, w, h);
  const shake = state === "failed" && f.animate && f.since < 0.6 ? Math.sin(f.since * 60) * w * 0.03 : 0;
  const poke = f.events.find((e) => e.name === "poke" && e.age < 0.5);
  const grow = 1 + (poke ? Math.sin(poke.age * 2 * Math.PI) * 0.12 : 0) + (state === "success" && f.animate && f.since < 1 ? Math.sin(f.since * Math.PI) * 0.08 : 0) + (f.animate && state !== "asleep" ? Math.sin(t * 1.8) * 0.01 : 0);
  const look = f.look ?? { x: 0, y: 0 };
  g.save();
  g.translate(w / 2 + shake + look.x * w * 0.015, h / 2 + look.y * h * 0.015);
  g.scale(grow * 1.04, grow * 1.04);
  if (f.assets) {
    g.globalAlpha = state === "asleep" ? 0.45 : 1;
    const side = Math.max(w, h);
    g.drawImage(f.assets, -side / 2, -side / 2, side, side);
  } else {
    g.fillStyle = "#64748b";
    const up = (h * (f.inset || 0)) / 2;
    g.beginPath(); g.arc(0, -w * 0.1 - up, w * 0.17, 0, Math.PI * 2); g.fill();
    g.beginPath(); g.ellipse(0, w * 0.34 - up, w * 0.32, w * 0.22, 0, Math.PI, Math.PI * 2); g.fill();
  }
  g.restore();
  g.globalAlpha = 1;
  const ring = RING[state];
  if (ring) {
    const line = Math.max(2, w * 0.045), turning = state === "thinking" || state === "working" || state === "writing";
    g.strokeStyle = ring;
    g.lineWidth = line;
    g.shadowColor = ring;
    g.shadowBlur = line * 2;
    g.globalAlpha = state === "waiting" && f.animate ? 0.55 + 0.45 * Math.abs(Math.sin(t * 3)) : 1;
    if (turning) {
      g.setLineDash([w * 0.5, w * 0.32]);
      g.lineDashOffset = f.animate ? -t * w * (state === "writing" ? 1.4 : 0.7) : 0;
    }
    g.beginPath();
    g.roundRect(line / 2, line / 2, w - line, h - line, w * 0.16);
    g.stroke();
  }
  if (state === "asleep") {
    g.globalAlpha = 1; g.shadowBlur = 0; g.setLineDash([]);
    g.fillStyle = "#e2e8f0";
    g.font = `700 ${Math.round(h * 0.2)}px sans-serif`;
    g.fillText("z", w * 0.68, h * (0.3 - (f.animate ? (t % 2) * 0.05 : 0)));
  }
}

function builder(el, { settings, onChange, lang }) {
  const words = lang === "ar" ? { pick: "اختر صورة", bad: "تعذّر استخدام هذه الصورة.", note: "تُقصّ إلى مربع وتُصغّر على جهازك." } : { pick: "Choose a picture", bad: "That picture could not be used.", note: "It is cropped to a square and shrunk on your device." };
  const box = el.appendChild(document.createElement("div"));
  Object.assign(box.style, { display: "grid", gap: "0.5rem", justifyItems: "start" });
  const label = box.appendChild(document.createElement("label"));
  label.textContent = words.pick;
  Object.assign(label.style, { display: "grid", gap: "0.35rem", fontWeight: "600" });
  const input = label.appendChild(document.createElement("input"));
  input.type = "file";
  input.accept = "image/png,image/jpeg,image/webp,image/gif";
  const note = box.appendChild(document.createElement("p"));
  note.setAttribute("role", "status");
  note.textContent = words.note;
  Object.assign(note.style, { margin: "0", fontSize: "0.75rem", opacity: "0.75" });
  input.addEventListener("change", async () => {
    const file = input.files?.[0];
    if (!file) return;
    try { onChange({ ...settings, image: await shrink(file) }); note.textContent = words.note; }
    catch { note.textContent = words.bad; }
  });
  return { destroy: () => box.remove() };
}

export function generators() {
  return [{
    id: "upload", order: 40,
    title: { en: "Your picture", ar: "صورتك" },
    description: { en: "Upload any picture; a ring around it shows what is happening", ar: "ارفع أي صورة، وتُظهر حلقة حولها ما يجري" },
    states: ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"],
    initial: () => ({ image: "" }),
    builder, prepare, draw,
  }];
}
