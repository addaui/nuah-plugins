export type AvatarState = "idle" | "listening" | "thinking" | "working" | "writing" | "speaking" | "waiting" | "success" | "failed" | "asleep";
export type Words = string | { en: string; [lang: string]: string };
export type Settings = Record<string, unknown>;
export interface Frame {
  settings: Settings; state: AvatarState; asked: AvatarState; time: number; since: number; look: { x: number; y: number } | null; energy: number;
  lang: string; size: number; width: number; height: number; dpr: number; animate: boolean; assets?: unknown; events: { name: string; age: number }[];
  /** The lower share of the box (0 to 0.4) the Face covers with a caption: fill the box, keep the subject above it. */
  inset?: number;
}
export interface Generator {
  id: string; plugin?: string; order?: number; title: Words; description?: Words; states: AvatarState[];
  /** "2d" when not said. */
  dimension?: "2d" | "3d";
  /** How many looks its choices make; Infinity when they cannot be counted. */
  variations?: number;
  /** When it was added to the instance, in milliseconds; left out for what came with a plugin. */
  added?: number;
  /** Set for a generator that was added to the instance and can be changed or taken away (Numas ADR 0164). */
  installed?: { id: string; source: string; remove(): Promise<void> };
  /** The figures it draws, each shown as its own choice (Numas ADR 0164). */
  characters?: { key: string; title: Words; settings(seed: string): Settings }[];
  characterOf?(settings: Settings): string;
  initial(seed: string): Settings;
  /** Given the current settings, a generator with characters keeps the character. */
  random?(seed: string, current?: Settings): Settings;
  builder?(el: HTMLElement, props: { settings: Settings; onChange(settings: Settings): void; lang: string; ui: Controls }): { destroy(): void };
  prepare?(settings: Settings): Promise<unknown>;
  draw?(g: CanvasRenderingContext2D, frame: Frame): void;
  mount?(el: HTMLElement, frame: Frame): { update(frame: Frame): void; destroy?(): void };
  still?(frame: Frame, px: number): Promise<string>;
}
/** A colour as a builder asks for it: the Face decides how it is picked. */
export interface ColourField {
  label: string; value: string; choices: (string | { value: string; label?: string; css?: string })[];
  /** True lets any colour be picked, "hue" any hue; otherwise only the choices. */
  custom?: boolean | "hue";
  onChange(value: string): void;
}
export interface Controls { colour(el: HTMLElement, field: ColourField): { set(value: string): void; destroy(): void } }
export interface Manager { plugin: string; title?: Words; manage(el: HTMLElement, host: Host, changed: () => void, lang: string, editing?: { id: string; source: string; done(): void }): { destroy(): void } }
export interface Host { call(op: string, input: object): Promise<unknown> }
export interface Stage { update(next: Partial<{ settings: Settings; state: AvatarState; energy: number; lang: string; animate: boolean; inset: number }>): void; react(event: string): void; destroy(): void }
export const STATES: AvatarState[];
export const STILL_STATES: AvatarState[];
export const STILL_BELOW: number;
export function nearest(state: AvatarState, supported?: AvatarState[]): AvatarState;
export function lookAt(box: { left: number; top: number; width: number; height: number }, point: { x: number; y: number } | null, reach?: number): { x: number; y: number } | null;
export function stage(el: HTMLElement, generator: Generator, props: Parameters<Stage["update"]>[0], onError?: (e: unknown) => void): Stage;
export function stills(generator: Generator, settings: Settings, px?: number): Promise<Partial<Record<AvatarState, string>>>;
export function loadGenerators(modules: { plugin: string; point: string; url: string }[], host: Host, importer?: (url: string) => Promise<unknown>): Promise<{ generators: Generator[]; managers: Manager[] }>;
