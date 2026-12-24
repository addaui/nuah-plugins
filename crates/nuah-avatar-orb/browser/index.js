// SPDX-License-Identifier: Apache-2.0
// Spirit orbs (ADR 0162): a glowing orb drawn by a shader, with a face on top. One shared WebGL context draws every orb in turn,
// so a page may show many; where WebGL is not available a gradient takes its place.

const VERT = "attribute vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }";
const FRAG = `
precision mediump float;
uniform vec2 size; uniform float time, hue, speed, glow, ring, seed, lift;
vec3 hsl(float h, float s, float l){ vec3 c = clamp(abs(mod(h*6.0+vec3(0.0,4.0,2.0),6.0)-3.0)-1.0,0.0,1.0); return l + s*(c-0.5)*(1.0-abs(2.0*l-1.0)); }
float hash(vec2 v){ return fract(sin(dot(v, vec2(127.1,311.7)) + seed)*43758.5453); }
float noise(vec2 v){ vec2 i=floor(v), f=fract(v); f=f*f*(3.0-2.0*f); return mix(mix(hash(i),hash(i+vec2(1,0)),f.x), mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x), f.y); }
void main(){
  vec2 uv = (gl_FragCoord.xy*2.0 - size - vec2(0.0, size.y*lift)) / min(size.x, size.y*(1.0-lift));
  float t = time*speed;
  vec2 c = uv - vec2(0.0, sin(time*1.3)*0.025);
  float r = length(c), R = 0.58 + 0.012*sin(t*2.0);
  vec3 col = hsl(hue, 0.55, 0.07) + hsl(hue, 0.7, 0.12) * (1.0 - clamp(length(uv)*0.75, 0.0, 1.0));
  col += hsl(hue, 0.85, 0.6) * glow * 0.55 * exp(-max(r-R,0.0)*6.0) * step(R, r);
  if (r < R) {
    float z = sqrt(R*R - r*r)/R;
    vec2 w = c/(0.35+z) * 2.2;
    float n = noise(w + vec2(t*0.6, -t*0.4)) * 0.65 + noise(w*2.3 - vec2(t*0.9, t*0.2)) * 0.35;
    vec3 body = hsl(hue + (n-0.5)*0.12, 0.85, 0.45 + n*0.28);
    body += pow(1.0-z, 2.2) * hsl(hue+0.08, 0.9, 0.75) * 0.8;
    body += vec3(1.0) * pow(max(0.0, 1.0 - length(c - vec2(-0.2,0.24))*3.2), 2.0) * 0.65;
    col = mix(col, body, smoothstep(R, R-0.02, r));
  }
  if (ring > 0.5) {
    float a = -0.35; mat2 m = mat2(cos(a), -sin(a), sin(a), cos(a)); vec2 q = m*c;
    float e = abs(length(q*vec2(1.0, 3.4)) - 0.86);
    float behind = (q.y > 0.0 && r < R) ? 0.0 : 1.0;
    float spin = 0.55 + 0.45*sin(atan(q.y*3.4, q.x)*2.0 - t*3.0);
    col += hsl(hue+0.1, 0.9, 0.78) * exp(-e*38.0) * spin * behind;
  }
  gl_FragColor = vec4(col, 1.0);
}`;

let shared;
function context() {
  if (shared !== undefined) return shared;
  shared = null;
  const canvas = document.createElement("canvas");
  const gl = canvas.getContext?.("webgl", { preserveDrawingBuffer: true, antialias: false });
  if (!gl) return null;
  const compile = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s)); return s; };
  const program = gl.createProgram();
  gl.attachShader(program, compile(gl.VERTEX_SHADER, VERT));
  gl.attachShader(program, compile(gl.FRAGMENT_SHADER, FRAG));
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(program, "p");
  gl.enableVertexAttribArray(at);
  gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  const u = Object.fromEntries(["size", "time", "hue", "speed", "glow", "ring", "seed", "lift"].map((n) => [n, gl.getUniformLocation(program, n)]));
  canvas.addEventListener("webglcontextlost", () => { shared = undefined; });
  shared = { canvas, gl, u };
  return shared;
}

/** How an orb behaves in a state: how fast it swirls, how much it glows, a shift of its colour, and its face. */
export const MOODS = {
  idle: { speed: 0.6, glow: 0.8, face: "open" }, listening: { speed: 0.9, glow: 1.0, face: "wide" }, thinking: { speed: 2.2, glow: 0.9, face: "up" },
  working: { speed: 3.0, glow: 1.1, face: "open" }, writing: { speed: 2.0, glow: 1.2, face: "down" }, speaking: { speed: 1.4, glow: 1.1, face: "talk" },
  waiting: { speed: 0.5, glow: 1.3, face: "wide", pulse: true }, success: { speed: 1.6, glow: 1.5, face: "happy" }, failed: { speed: 0.25, glow: 0.45, face: "sad", hue: 0 },
  asleep: { speed: 0.15, glow: 0.35, face: "shut" },
};

function face(g, f, mood) {
  const { width: w, height: h } = f;
  const tall = h * (1 - (f.inset || 0));
  const u = Math.min(w, tall);
  const look = f.look ?? (mood.face === "up" ? { x: 0.5, y: -0.8 } : mood.face === "down" ? { x: 0, y: 0.7 } : { x: 0, y: 0 });
  const bob = f.animate ? -Math.sin(f.time * 1.3) * u * 0.0125 : 0;
  const poke = f.events.find((e) => e.name === "poke" && e.age < 0.7);
  const kind = poke ? "happy" : mood.face;
  const cx = w / 2 + look.x * u * 0.05, cy = tall / 2 + look.y * u * 0.045 + bob;
  const blink = f.animate && (f.time + (f.settings.seed?.length ?? 0)) % 4.2 < 0.13;
  g.strokeStyle = g.fillStyle = "rgba(10,12,30,0.88)";
  g.lineWidth = Math.max(1.2, u * 0.028);
  g.lineCap = "round";
  for (const side of [-1, 1]) {
    const x = cx + side * u * 0.115, y = cy - u * 0.02;
    g.beginPath();
    if (kind === "shut" || blink) { g.arc(x, y - u * 0.015, u * 0.04, 0.2 * Math.PI, 0.8 * Math.PI); g.stroke(); }
    else if (kind === "happy") { g.arc(x, y + u * 0.025, u * 0.042, 1.15 * Math.PI, 1.85 * Math.PI); g.stroke(); }
    else {
      const r = u * (kind === "wide" ? 0.052 : 0.042);
      g.ellipse(x, y, r * 0.85, r * (kind === "sad" ? 0.7 : 1.15), 0, 0, Math.PI * 2); g.fill();
      g.fillStyle = "#fff"; g.beginPath(); g.arc(x - r * 0.25, y - r * 0.4, r * 0.3, 0, Math.PI * 2); g.fill(); g.fillStyle = "rgba(10,12,30,0.88)";
    }
  }
  const my = cy + u * 0.085;
  g.beginPath();
  if (kind === "talk" && f.animate) { g.ellipse(cx, my, u * 0.032, u * (0.012 + 0.025 * Math.abs(Math.sin(f.time * 11))), 0, 0, Math.PI * 2); g.fill(); }
  else if (kind === "sad") { g.arc(cx, my + u * 0.035, u * 0.04, 1.2 * Math.PI, 1.8 * Math.PI); g.stroke(); }
  else if (kind === "shut" || kind === "up") { g.moveTo(cx - u * 0.02, my); g.lineTo(cx + u * 0.02, my); g.stroke(); }
  else { g.arc(cx, my - u * 0.02, u * (kind === "happy" ? 0.055 : 0.035), 0.15 * Math.PI, 0.85 * Math.PI); g.stroke(); }
  if (kind === "shut") { g.fillStyle = "#fff"; g.font = `700 ${Math.round(u * 0.15)}px sans-serif`; g.fillText("z", w * 0.72, tall * (0.28 - (f.animate ? (f.time % 2) * 0.04 : 0))); }
}

function draw(g, f) {
  const mood = MOODS[f.state] ?? MOODS.idle;
  const hue = ((mood.hue ?? Number(f.settings.hue ?? 250)) % 360) / 360;
  const { width: w, height: h } = f;
  const pw = Math.max(1, Math.round(w * (f.dpr || 1))), ph = Math.max(1, Math.round(h * (f.dpr || 1)));
  const glow = mood.glow * (mood.pulse && f.animate ? 0.75 + 0.35 * Math.abs(Math.sin(f.time * 3)) : 1) + (f.events.some((e) => e.name === "poke") ? 0.4 : 0);
  const s = context();
  if (s) {
    const { gl, u, canvas } = s;
    if (canvas.width !== pw || canvas.height !== ph) { canvas.width = pw; canvas.height = ph; }
    gl.viewport(0, 0, pw, ph);
    gl.uniform2f(u.size, pw, ph);
    gl.uniform1f(u.lift, f.inset || 0);
    gl.uniform1f(u.time, f.animate ? f.time % 600 : 2);
    gl.uniform1f(u.hue, hue);
    gl.uniform1f(u.speed, mood.speed);
    gl.uniform1f(u.glow, glow);
    gl.uniform1f(u.ring, f.settings.ring === false ? 0 : 1);
    gl.uniform1f(u.seed, [...String(f.settings.seed ?? "")].reduce((n, c) => (n * 31 + c.codePointAt(0)) % 1000, 7));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    g.drawImage(canvas, 0, 0, w, h);
  } else {
    g.fillStyle = `hsl(${hue * 360} 55% 9%)`; g.fillRect(0, 0, w, h);
    const mid = h * (1 - (f.inset || 0)) / 2;
    const grad = g.createRadialGradient(w * 0.4, mid - w * 0.15, w * 0.02, w / 2, mid, w * 0.32);
    grad.addColorStop(0, `hsl(${hue * 360} 95% 82%)`); grad.addColorStop(1, `hsl(${hue * 360} 80% 48%)`);
    g.fillStyle = grad; g.beginPath(); g.arc(w / 2, mid, w * 0.29, 0, Math.PI * 2); g.fill();
  }
  face(g, f, mood);
}

const fresh = () => Math.random().toString(36).slice(2, 8);
const hueOf = (seed) => [...seed].reduce((n, c) => (n * 47 + c.codePointAt(0)) % 360, 190);

/** A colour of a hue, as the field shows it, and back. */
export function hexOfHue(hue) {
  const part = (n) => { const k = (n + hue / 30) % 12; return Math.round(255 * (0.6 - 0.34 * Math.max(-1, Math.min(k - 3, 9 - k, 1)))).toString(16).padStart(2, "0"); };
  return `#${part(0)}${part(8)}${part(4)}`;
}
export function hueOfHex(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b), d = max - Math.min(r, g, b);
  if (!d) return 0;
  const h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return Math.round((h * 60 + 360) % 360);
}
const HUES = [190, 225, 260, 295, 330, 5, 30, 50, 110, 160];

function builder(el, { settings, onChange, lang, ui }) {
  const words = lang === "ar" ? { hue: "اللون", ring: "حلقة تدور حولها" } : { hue: "Colour", ring: "A ring around it" };
  let now = { ...settings };
  const box = el.appendChild(document.createElement("div"));
  Object.assign(box.style, { display: "flex", flexWrap: "wrap", gap: "1rem", alignItems: "center" });
  const colour = ui.colour(box.appendChild(document.createElement("div")), {
    label: words.hue, value: hexOfHue(Number(now.hue ?? 250)), choices: HUES.map(hexOfHue), custom: "hue",
    onChange: (hex) => { now = { ...now, hue: hueOfHex(hex) }; onChange(now); },
  });
  const ring = box.appendChild(document.createElement("label"));
  Object.assign(ring.style, { display: "flex", gap: "0.5rem", alignItems: "center" });
  const check = ring.appendChild(document.createElement("input"));
  check.type = "checkbox"; check.checked = now.ring !== false;
  ring.appendChild(document.createTextNode(words.ring));
  check.addEventListener("change", () => { now = { ...now, ring: check.checked }; onChange(now); });
  return { destroy: () => { colour.destroy(); box.remove(); } };
}

export function generators() {
  return [{
    id: "orb", order: 20,
    title: { en: "Spirit orbs", ar: "كرات الأرواح" },
    description: { en: "A glowing orb that swirls with what it is doing", ar: "كرة متوهجة تدور بحسب ما تفعله" },
    states: ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"],
    variations: Infinity,
    initial: (seed) => ({ seed, hue: hueOf(seed), ring: true }),
    random: () => ({ seed: fresh(), hue: Math.floor(Math.random() * 360), ring: Math.random() > 0.25 }),
    builder, draw,
  }];
}
