// SPDX-License-Identifier: Apache-2.0
/** Building a 3D avatar by hand. Plain DOM, styled through the CSSOM so the instance's policy allows it. */
import { ACCESSORIES, BACKDROPS, FINISHES, SWATCHES, recipeOf, type Backdrop, type Recipe } from "./recipe.ts";
import { words } from "./words.ts";
import type { Stats } from "./stage.ts";

const el = <K extends keyof HTMLElementTagNameMap>(parent: Element, tag: K, style: Partial<CSSStyleDeclaration> = {}, text = ""): HTMLElementTagNameMap[K] => {
  const made = document.createElement(tag);
  Object.assign(made.style, style);
  if (text) made.textContent = text;
  parent.appendChild(made);
  return made;
};

/** The colour field the Face supplies (Numas ADR 0164). */
export interface Controls {
  colour(el: HTMLElement, field: { label: string; value: string; choices: (string | { value: string; label?: string; css?: string })[]; custom?: boolean | "hue"; onChange(value: string): void }): { set(value: string): void; destroy(): void };
}
export interface Props { settings: Record<string, unknown>; onChange(s: Record<string, unknown>): void; lang: string; ui: Controls }

export function builder(host: HTMLElement, props: Props, load: () => Promise<{ ready(): Promise<void>; stats: Stats }>) {
  const t = words(props.lang);
  let now = recipeOf(props.settings);
  const marks: (() => void)[] = [];
  const box = el(host, "div", { display: "grid", gap: "0.85rem" });
  const change = (next: Partial<Recipe>) => { now = { ...now, ...next }; props.onChange({ ...now }); marks.forEach((m) => m()); };

  const section = (title: string) => {
    const set = el(box, "fieldset", { margin: "0", padding: "0", border: "0", minWidth: "0" });
    el(set, "legend", { padding: "0", marginBottom: "0.35rem", fontSize: "0.8125rem", fontWeight: "600" }, title);
    return el(set, "div", { display: "flex", flexWrap: "wrap", gap: "0.35rem", alignItems: "center" });
  };
  const choice = (row: Element, label: string, on: () => boolean, pick: () => void, style: Partial<CSSStyleDeclaration> = {}) => {
    const b = el(row, "button", { font: "inherit", fontSize: "0.8125rem", color: "inherit", background: "transparent", borderWidth: "1px", borderStyle: "solid", borderRadius: "999px", padding: "0.25rem 0.7rem", cursor: "pointer", ...style }, label);
    b.type = "button";
    const mark = () => {
      const pressed = on();
      b.setAttribute("aria-pressed", String(pressed));
      b.style.borderColor = pressed ? "var(--primary, currentColor)" : "var(--border, #8885)";
      b.style.boxShadow = pressed ? "0 0 0 1px var(--primary, currentColor)" : "none";
    };
    marks.push(mark);
    mark();
    b.addEventListener("click", pick);
    return b;
  };
  const finishes = section(t.finish);
  for (const finish of FINISHES) choice(finishes, t.finishes[finish], () => now.finish === finish, () => change({ finish }));
  const wears = section(t.wear);
  for (const accessory of ACCESSORIES) choice(wears, t.accessory[accessory], () => now.accessory === accessory, () => change({ accessory }));
  const row = el(box, "div", { display: "flex", flexWrap: "wrap", gap: "1rem" });
  const fields = (["color", "accent"] as const).map((key) => props.ui.colour(el(row, "div"), {
    label: key === "color" ? t.colour : t.accent, value: now[key], choices: [...SWATCHES], custom: true,
    onChange: (value) => change({ [key]: value }),
  }));
  const hex = (n: number) => `#${n.toString(16).padStart(6, "0")}`;
  const backdrops = (Object.keys(BACKDROPS) as Backdrop[]).map((name) => ({ value: name, label: t.backdrops[name], css: `linear-gradient(${hex(BACKDROPS[name][0])}, ${hex(BACKDROPS[name][1])})` }));
  fields.push(props.ui.colour(el(row, "div"), { label: t.backdrop, value: now.backdrop, choices: backdrops, onChange: (value) => change({ backdrop: value as Backdrop }) }));
  const glow = el(box, "label", { display: "flex", gap: "0.5rem", alignItems: "center", fontSize: "0.875rem" });
  const check = el(glow, "input");
  check.type = "checkbox";
  check.checked = now.glow;
  glow.appendChild(document.createTextNode(t.glow));
  check.addEventListener("change", () => change({ glow: check.checked }));
  marks.push(() => { check.checked = now.glow; });

  // what is drawing, and how long a frame takes here, to judge the library by
  const info = el(box, "p", { margin: "0", fontSize: "0.75rem", opacity: "0.7" }, t.starting);
  let clock: ReturnType<typeof setInterval> | undefined, gone = false;
  load().then(async (stage) => {
    await stage.ready();
    if (gone) return;
    const say = () => { info.textContent = t.info(stage.stats.backend, stage.stats.ms.toFixed(1)); };
    say();
    clock = setInterval(say, 1000);
  }).catch(() => { info.textContent = t.failed; });

  return { destroy: () => { gone = true; clearInterval(clock); fields.forEach((f) => f.destroy()); box.remove(); } };
}
