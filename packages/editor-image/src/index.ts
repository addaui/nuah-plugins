// SPDX-License-Identifier: Apache-2.0
/**
 * @nuah/editor-image (ADR 0094): a picture as a card element. The block keeps the id of a file, a description, a caption and a width;
 * the file itself is the product's. The Face gives the way to it as its service `pictures`: without that, a picture shows its words.
 */
import type { EditorApi, ElementCtx, View } from "@nuah/editor-api";
import { ACCEPTS, DECL, KIND, WIDTH } from "./decl";
export { DECL, KIND };

export interface Pictures {
  /** Keeps a file and gives its id. */
  upload?(file: Blob, name: string): Promise<string>;
  /** Where the browser finds it. */
  address?(id: string): Promise<string>;
  /** Lets the person pick one that is already kept. */
  choose?(): Promise<string | null>;
}

const clamp = (n: number) => Math.round(Math.min(WIDTH.max, Math.max(WIDTH.min, n)));
const str = (v: unknown) => (typeof v === "string" ? v : "");
type Made = "figure" | "div" | "figcaption" | "strong" | "span" | "img" | "input";
function el<K extends Made>(tag: K, more: { [P in keyof HTMLElementTagNameMap[K]]?: HTMLElementTagNameMap[K][P] } = {}): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  Object.assign(e, more);
  return e;
}

function card(place: HTMLElement, ctx: ElementCtx, pictures: Pictures | undefined): View {
  let cur = ctx, file: string | null = null, dead = false, dragged: number | null = null;
  const figure = el("figure", { className: "nuah-image" }), frame = el("div", { className: "nuah-image-frame" }), under = el("figcaption");
  figure.append(frame);
  place.append(figure);

  const missing = () => {
    const box = el("div", { className: "nuah-image-missing" });
    const alt = str(cur.data.alt);
    if (alt) box.append(el("strong", { textContent: alt }), " ");
    box.append(el("span", { textContent: "This picture is not here" }));
    frame.replaceChildren(box);
  };
  const load = async (id: string) => {
    file = id;
    try {
      if (!id || !pictures?.address) throw new Error("no picture");
      const src = await pictures.address(id);
      if (dead || file !== id) return;
      const img = el("img", { alt: str(cur.data.alt), draggable: false });
      img.addEventListener("error", missing);
      img.src = src;
      frame.replaceChildren(img, ...(handle ? [handle] : []));
    } catch { if (!dead && file === id) missing(); }
  };

  const width = () => (typeof cur.data.width === "number" ? clamp(cur.data.width) : null);
  let handle: HTMLElement | null = null;
  const words: [string, HTMLInputElement][] = [];
  if (ctx.editable) {
    handle = el("div", { className: "nuah-image-size", tabIndex: 0, title: "Width: drag, or use the arrow keys" });
    const says: Record<string, string> = { role: "slider", "aria-label": "Width of the picture", "aria-valuemin": String(WIDTH.min), "aria-valuemax": String(WIDTH.max) };
    for (const k in says) handle.setAttribute(k, says[k]!);
    handle.addEventListener("keydown", (e) => {
      const now = width() ?? WIDTH.max, to = { ArrowRight: now + 5, ArrowUp: now + 5, ArrowLeft: now - 5, ArrowDown: now - 5, Home: WIDTH.min, End: WIDTH.max }[e.key];
      if (to === undefined) return;
      e.preventDefault();
      cur.set({ width: clamp(to) });
    });
    handle.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      const h = e.currentTarget as HTMLElement, from = e.clientX, start = figure.getBoundingClientRect().width, whole = place.getBoundingClientRect().width || 1;
      const way = cur.dir === "rtl" ? -1 : 1;
      try { h.setPointerCapture(e.pointerId); } catch { /* the pointer is already gone */ }
      const move = (m: PointerEvent) => { dragged = clamp(((start + way * (m.clientX - from)) / whole) * 100); show(); };
      const end = (m: Event) => {
        h.removeEventListener("pointermove", move); h.removeEventListener("pointerup", end); h.removeEventListener("pointercancel", end);
        const to = dragged;
        dragged = null;
        if (m.type === "pointerup" && to !== null) cur.set({ width: to });
        show();
      };
      h.addEventListener("pointermove", move); h.addEventListener("pointerup", end); h.addEventListener("pointercancel", end);
    });
    for (const [k, label, hint] of [["caption", "Caption", "Caption"], ["alt", "Description", "Description, for who cannot see it"]] as const) {
      const input = el("input", { type: "text", className: `nuah-image-${k}`, placeholder: hint, maxLength: 2000, dir: "auto" });
      input.setAttribute("aria-label", label);
      input.addEventListener("input", () => cur.set({ [k]: input.value || undefined }));
      words.push([k, input]);
    }
    figure.append(...words.map(([, i]) => i));
  }
  const show = () => {
    const w = dragged ?? width();
    figure.style.width = w === null ? "" : `${w}%`;
    handle?.setAttribute("aria-valuenow", String(w ?? WIDTH.max));
    for (const [k, i] of words) if (i.value !== str(cur.data[k])) i.value = str(cur.data[k]);
    const img = frame.querySelector("img");
    if (img) img.alt = str(cur.data.alt);
    if (!cur.editable) {
      under.textContent = str(cur.data.caption);
      if (under.textContent) figure.append(under); else under.remove();
    }
  };
  show();
  void load(str(cur.data.file));
  return {
    update(c) { cur = c; show(); if (str(c.data.file) !== file) void load(str(c.data.file)); },
    destroy() { dead = true; figure.remove(); },
  };
}

/** The computer's own window for choosing files. */
function fromComputer(done: (files: File[]) => void) {
  const input = el("input", { type: "file", accept: ACCEPTS.join(","), multiple: true });
  input.addEventListener("change", () => { const files = [...(input.files ?? [])]; if (files.length) done(files); });
  input.click();
}

export default function register(api: EditorApi) {
  const pictures = api.service("pictures") as Pictures | undefined;
  const text = (s: string, more: string) => s.replace(/\s+/g, " ").replace(new RegExp(`[\\\\${more}]`, "g"), "\\$&");
  api.element({
    kind: KIND,
    views: { card: (place, ctx) => card(place, ctx, pictures) },
    ways: {
      slash: [
        { label: DECL.label, init: (c) => { fromComputer((files) => c.insertFiles(files)); return null; } },
        ...(pictures?.choose ? [{ id: "kept", label: { en: "Picture from this project" }, icon: "image", group: "media", keywords: "image photo file", init: async () => { const id = await pictures.choose!(); return id ? { data: { file: id } } : null; } }] : []),
      ],
      files: [{ accept: ACCEPTS, make: async (f) => {
        if (!pictures?.upload) throw new Error("Pictures cannot be uploaded here");
        return { data: { file: await pictures.upload(f, f.name), alt: f.name.replace(/\.[^.]+$/, "") } };
      } }],
      menu: (ctx) => (ctx.editable && ctx.data.width != null ? [{ label: "Its own size", onclick: () => ctx.set({ width: undefined }) }] : []),
    },
    fallback: (ctx) => ({ text: str(ctx.data.alt) || str(ctx.data.caption) || "Picture" }),
    markdown: { to: (ctx) => `![${text(str(ctx.data.alt), "[\\]")}](/files/${str(ctx.data.file)}${str(ctx.data.caption) ? ` "${text(str(ctx.data.caption), '"')}"` : ""})` },
  });
}
