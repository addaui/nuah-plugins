// SPDX-License-Identifier: Apache-2.0
/**
 * One 3D renderer for every avatar on the page. A box asks for a frame; the scene of its recipe is posed, rendered off screen
 * and copied into the box's own 2D canvas, all in one call. Browsers allow only a few 3D contexts, and the app owns the boxes.
 */
import "./csp.ts";
import { DirectionalLight, PointLight, View3D, Container3D, type Pass3D } from "@pixi/3d";
import { BloomEffect, OutlinePass } from "@pixi/3d/extras";
import { Application, Container, CubeTexture, Texture } from "pixi.js";
import { CHARACTERS, wear } from "./characters.ts";
import { makeKit, makeProps, mix } from "./kit.ts";
import { pose, type Moment } from "./pose.ts";
import { BACKDROPS, recipeOf, type Recipe } from "./recipe.ts";

/** The off-screen picture is this large; a box wider than this is stretched from it. */
const LARGEST = 512;
/** How many built scenes are kept; the least recently drawn goes first. */
const KEPT = 32;

interface Scene { holder: Container; view: View3D; pose(m: Moment): void; destroy(): void }
export interface Stats { backend: "WebGPU" | "WebGL2" | ""; frames: number; ms: number; scenes: number }
export const stats: Stats = { backend: "", frames: 0, ms: 0, scenes: 0 };

let app: Application | null = null, starting: Promise<void> | null = null, reflections: CubeTexture | null = null;
const scenes = new Map<string, Scene>();

/** A small studio painted in code, for metal and glass to reflect: soft panels of light on a dim room. */
function studio(): CubeTexture {
  const side = (top: string, bottom: string, panels: [number, number, number, number, string][]) => {
    const c = document.createElement("canvas");
    c.width = c.height = 128;
    const g = c.getContext("2d")!;
    const fill = g.createLinearGradient(0, 0, 0, 128);
    fill.addColorStop(0, top);
    fill.addColorStop(1, bottom);
    g.fillStyle = fill;
    g.fillRect(0, 0, 128, 128);
    g.filter = "blur(6px)";
    for (const [x, y, w, h, colour] of panels) { g.fillStyle = colour; g.fillRect(x, y, w, h); }
    return Texture.from(c).source;
  };
  return CubeTexture.from({
    faces: {
      left: side("#5a5f86", "#15131f", [[24, 14, 34, 90, "#ffd9f0"]]),
      right: side("#5a5f86", "#15131f", [[70, 20, 26, 80, "#bfe4ff"]]),
      top: side("#c9d2ff", "#8f96c4", [[28, 28, 72, 72, "#ffffff"]]),
      bottom: side("#241d30", "#0c0a12", []),
      front: side("#6a6f96", "#1b1826", [[14, 12, 40, 34, "#ffffff"]]),
      back: side("#454a6c", "#131119", [[50, 40, 30, 60, "#8f7bff"]]),
    },
  });
}

async function start(): Promise<void> {
  const make = async (preference: "webgpu" | "webgl") => {
    const made = new Application();
    await made.init({ preference, width: LARGEST, height: LARGEST, backgroundAlpha: 0, antialias: true, autoStart: false, preserveDrawingBuffer: true, useBackBuffer: true, hello: false });
    return made;
  };
  let made: Application;
  try { made = await make("webgpu"); }
  catch (e) { console.info("avatar-pixijs3d: WebGPU is not usable here, trying WebGL2", e); made = await make("webgl"); }
  const renderer = made.renderer as unknown as { gpu?: { device: { lost: Promise<unknown> } }; gl?: unknown };
  // PixiJS may settle for its 2D canvas renderer or WebGL 1, which draw no 3D: fail, so that the saved still is shown
  if (!renderer.gpu && !(typeof WebGL2RenderingContext === "function" && renderer.gl instanceof WebGL2RenderingContext)) {
    made.destroy();
    throw new Error("neither WebGPU nor WebGL2 works here");
  }
  stats.backend = renderer.gpu ? "WebGPU" : "WebGL2";
  // a lost device takes every scene with it; the next frame starts again
  void renderer.gpu?.device.lost.then(() => { if (app === made) stop(); });
  made.canvas.addEventListener("webglcontextlost", () => { if (app === made) stop(); });
  app = made;
  reflections = studio();
}

function stop() {
  const old = app;
  app = null;
  starting = null;
  scenes.clear();
  reflections = null;
  stats.scenes = 0;
  try { old?.destroy(); } catch { /* it was lost already */ }
}

/** Resolves once frames can be drawn; fails where neither WebGPU nor WebGL2 works. */
export function ready(): Promise<void> {
  if (app) return Promise.resolve();
  return (starting ??= start().catch((e) => { starting = null; throw e; }));
}

/** What a scene is rendered for: its size, and how much of its foot a caption covers. */
interface Size { width: number; height: number; inset: number }

function build(recipe: Recipe, size: Size, glow: boolean): Scene {
  const px = size.height;
  const [sky, ground] = BACKDROPS[recipe.backdrop];
  // cartoon shading shows a colour as it is only under gentle light
  const light = recipe.finish === "toon" ? 0.42 : 1;
  const passes: Pass3D[] = [];
  // the width is in the scene's units, not pixels
  if (recipe.finish === "toon") passes.push(new OutlinePass({ width: 0.022, color: 0x161226 }));
  if (glow) passes.push(new BloomEffect({ threshold: 0.92, intensity: 0.55, radius: 0.7 }));
  const shiny = recipe.finish === "metal" || recipe.finish === "glass";
  const view = new View3D({
    width: size.width, height: size.height, passes, toneMapping: "none", composite: recipe.finish === "glass",
    background: { skyColor: sky, groundColor: ground },
    environment: shiny ? reflections : { skyColor: 0xe8ecff, groundColor: mix(ground, 0x6a5a80, 0.6), intensity: recipe.finish === "toon" ? 0.55 : 0.85 },
  });
  view.camera.fov = 28;
  // a tall box steps back until the width fits, and looks a little low so the figure stands above a caption
  const back = Math.max(1, (size.height / size.width) * 0.98);
  const low = size.inset * 7.2 * back * Math.tan((14 * Math.PI) / 180) * 1.15;
  view.camera.position.set(0, 0.22 - low, 7.2 * back);
  view.camera.lookAt({ x: 0, y: -low, z: 0 });
  const sun = new DirectionalLight({ color: 0xfff4ea, intensity: 2.1 * light });
  sun.position.set(-2.4, 3.2, 6);
  view.root.addChild(sun);
  sun.lookAt({ x: 0, y: 0, z: 0 });
  const rim = new PointLight({ color: recipe.accent, intensity: 9 * light, range: 12 });
  rim.position.set(2.6, 1.2, -1.6);
  view.root.addChild(rim);
  const mood = new PointLight({ color: 0xffffff, intensity: 0, range: 10 });
  mood.position.set(-1.2, -0.4, 2.6);
  view.root.addChild(mood);

  const kit = makeKit(recipe);
  const body = new Container3D(), around = new Container3D();
  view.root.addChild(body, around);
  const character = CHARACTERS[recipe.kind](kit, body);
  wear(kit, character, recipe.accessory);
  const props = makeProps(kit, around);

  const holder = new Container();
  holder.addChild(view);
  return {
    holder, view,
    pose(m) {
      const p = pose(m);
      const t = m.animate ? m.time : 1.2;
      body.position.set(0, p.lift, 0);
      body.rotation.set(p.nod * 0.5, p.turn * 0.55, p.lean * 0.6);
      body.scale.set(2 - p.squash, p.squash, 2 - p.squash);
      character.head.rotation.set(p.nod * 0.5, p.turn * 0.45, p.lean * 0.4);
      character.move(p, t);
      mood.color = p.tint;
      mood.intensity = p.tinted * 11 * light;
      rim.intensity = 9 * p.shine * light;
      props(p, m);
    },
    destroy() {
      view.destroy({ children: true });
      holder.destroy();
      for (const pass of passes) pass.destroy?.();
      kit.destroy();
    },
  };
}

/** A small box need not be drawn as often: it keeps its last picture for a moment. */
const SMALL = 192, SMALL_EVERY = 1000 / 15;
const kept = new WeakMap<HTMLCanvasElement, { picture: HTMLCanvasElement; at: number; what: string }>();

let canGlow = true;
function sceneFor(settings: Record<string, unknown>, size: Size): { key: string; scene: Scene } {
  const recipe = recipeOf(settings);
  const key = `${size.width}x${size.height} ${size.inset} ${JSON.stringify(recipe)}`;
  let scene = scenes.get(key);
  if (scene) scenes.delete(key);
  else scene = build(recipe, size, recipe.glow && canGlow);
  scenes.set(key, scene);
  while (scenes.size > KEPT) {
    const [oldest, gone] = scenes.entries().next().value!;
    scenes.delete(oldest);
    gone.destroy();
  }
  stats.scenes = scenes.size;
  return { key, scene };
}

/** The size rendered for a box this many device pixels wide: a few steps, so scenes are not rebuilt as boxes differ slightly. */
export const step = (pixels: number) => [64, 96, 128, 192, 256, 384, LARGEST].find((s) => s >= pixels) ?? LARGEST;

/** Draws one frame of a recipe over the whole of `g`, `width` by `height`. Answers false while the renderer is starting. */
export function draw(g: CanvasRenderingContext2D, settings: Record<string, unknown>, moment: Moment, width: number, height: number, dpr: number, inset = 0): boolean {
  if (!app) { void ready().catch(() => {}); return false; }
  const px = step(Math.round(Math.max(width, height) * dpr));
  // the picture has the box's shape, its longer side a step
  const long = Math.max(width, height) || 1;
  const size: Size = { width: Math.max(1, Math.round((px * width) / long)), height: Math.max(1, Math.round((px * height) / long)), inset };
  const began = performance.now();
  const at = [0, 0, width, height] as const;
  const small = px <= SMALL && moment.animate && !moment.events.length;
  const what = small ? `${moment.state} ${size.width}x${size.height} ${inset} ${JSON.stringify(settings)}` : "";
  const last = small ? kept.get(g.canvas as HTMLCanvasElement) : undefined;
  if (last && last.what === what && began - last.at < SMALL_EVERY) {
    g.drawImage(last.picture, ...at);
    return true;
  }
  const known = scenes.size;
  const { key, scene } = sceneFor(settings, size);
  const fresh = scenes.size !== known;
  try {
    scene.pose(moment);
    app.renderer.render({ container: scene.holder, clear: true });
  } catch (e) {
    // glow needs a float colour buffer, which some older devices lack: draw without it from now on
    if (!canGlow) throw e;
    console.warn("avatar-pixijs3d: drawing without glow", e);
    canGlow = false;
    scenes.delete(key);
    scene.destroy();
    return draw(g, settings, moment, width, height, dpr, inset);
  }
  const drawn = app.canvas as HTMLCanvasElement;
  g.drawImage(drawn, 0, 0, size.width, size.height, ...at);
  if (small) {
    const mine = last ?? { picture: document.createElement("canvas"), at: 0, what: "" };
    if (mine.picture.width !== size.width || mine.picture.height !== size.height) { mine.picture.width = size.width; mine.picture.height = size.height; }
    const c = mine.picture.getContext("2d")!;
    c.clearRect(0, 0, size.width, size.height);
    c.drawImage(drawn, 0, 0, size.width, size.height, 0, 0, size.width, size.height);
    mine.at = began;
    mine.what = what;
    kept.set(g.canvas as HTMLCanvasElement, mine);
  }
  // the first frame of a scene builds shaders; it is not what a frame costs
  if (!fresh) {
    stats.frames++;
    stats.ms += (performance.now() - began - stats.ms) * (stats.frames < 20 ? 1 / stats.frames : 0.05);
  }
  return true;
}
