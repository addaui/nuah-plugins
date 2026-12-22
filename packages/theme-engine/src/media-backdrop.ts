// SPDX-License-Identifier: Apache-2.0
// An own backdrop (ADR 0208): a picture, an animated GIF or a video a person uploaded, behind the page. The engine does not know where files are
// kept; a product gives it a resolver that turns a file's id into something the browser can play (a blob URL). The picture is veiled with the
// page's own colour so words stay readable, it is still when the look is still (a video is paused, a GIF shows its first frame), and a video
// stops while the tab is hidden.

export interface MediaFile { url: string; type: string }
export type MediaResolver = (id: string) => Promise<MediaFile | null>;
export interface MediaOptions { /** 0 to 1: how much of the picture shows through the page's colour. */ strength: number; /** Nothing moves: a video is paused and a GIF is shown as one picture. */ still: boolean }

let resolver: MediaResolver | null = null;
/** The product says how to get a file a person uploaded. */
export function setMediaResolver(r: MediaResolver | null): void { resolver = r; }

/** How much of the page's colour is laid over the picture: none at full strength, most of it when the backdrop is meant to be quiet. */
export const veilOf = (strength: number): number => Math.max(0, Math.min(0.85, 1 - (0.2 + 0.8 * strength)));

let shown = "", turn = 0, watching = false;
const host = (): HTMLElement | null => document.getElementById("backdrop-media");
const pauseWhenHidden = () => { const v = host()?.querySelector("video"); if (!v) return; if (document.hidden) v.pause(); else if (v.dataset.still !== "true") void v.play?.().catch?.(() => {}); };

/** Remove the backdrop. */
export function clearMedia(): void { turn++; shown = ""; host()?.remove(); if (document.documentElement.dataset.backdrop === "media") delete document.documentElement.dataset.backdrop; }

/** Put the file behind the page (or change how it shows, if it is the one already there). */
export async function showMedia(id: string, o: MediaOptions): Promise<boolean> {
  const mine = ++turn;
  const key = `${id}|${o.still}`;
  const el = host();
  if (el && shown === key) { applyVeil(el, o); return true; }
  const file = await resolver?.(id).catch(() => null);
  if (mine !== turn || !file) { if (mine === turn) clearMedia(); return false; }
  host()?.remove();
  const box = document.createElement("div");
  box.id = "backdrop-media"; box.setAttribute("aria-hidden", "true");
  for (const [k, v] of Object.entries({ position: "fixed", inset: "0", "z-index": "-1", "pointer-events": "none", overflow: "hidden" })) box.style.setProperty(k, v);
  const fit = (m: HTMLElement) => { for (const [k, v] of Object.entries({ width: "100%", height: "100%", "object-fit": "cover", display: "block" })) m.style.setProperty(k, v); };
  let media: HTMLElement;
  if (file.type.startsWith("video/")) {
    const v = document.createElement("video");
    v.src = file.url; v.muted = true; v.loop = true; v.playsInline = true; v.autoplay = !o.still; v.disablePictureInPicture = true; v.dataset.still = String(o.still);
    v.setAttribute("muted", ""); v.setAttribute("playsinline", "");
    if (o.still) v.addEventListener("loadeddata", () => v.pause(), { once: true });
    media = v;
  } else {
    const img = document.createElement("img");
    img.alt = ""; img.src = file.url; img.decoding = "async";
    media = img;
    // a still look shows an animated picture as one frame
    if (o.still) img.addEventListener("load", () => {
      const c = document.createElement("canvas"); c.width = img.naturalWidth; c.height = img.naturalHeight;
      c.getContext("2d")?.drawImage(img, 0, 0); fit(c); img.replaceWith(c);
    }, { once: true });
  }
  fit(media); box.append(media);
  const veil = document.createElement("div"); veil.dataset.veil = "";
  for (const [k, v] of Object.entries({ position: "absolute", inset: "0", background: "var(--bg)" })) veil.style.setProperty(k, v);
  box.append(veil);
  applyVeil(box, o);
  document.body.prepend(box);
  document.documentElement.dataset.backdrop = "media";
  shown = key;
  if (!watching) { watching = true; document.addEventListener("visibilitychange", pauseWhenHidden); }
  return true;
}

function applyVeil(box: HTMLElement, o: MediaOptions): void {
  (box.querySelector("[data-veil]") as HTMLElement | null)?.style.setProperty("opacity", String(veilOf(o.strength)));
}
