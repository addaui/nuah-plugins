// SPDX-License-Identifier: Apache-2.0
/**
 * The point `code_editor.editor`: a plugin brings an editor for code as a Browser module, whose default export is a `CodeEditorModule`.
 * A page that asks for one gets the first that knows the language, or nothing: then it shows a plain field, so code can always be written.
 */
export const POINT = "code_editor.editor";

export interface EditorOptions {
  value: string;
  /** A name such as `python` or `typescript`. */
  language: string;
  /** What it is, for a screen reader. */
  label: string;
  readOnly?: boolean;
  onChange?: (value: string) => void;
  /** Ctrl+Enter, or ⌘+Enter. */
  onSubmit?: () => void;
}
export interface CodeEditor {
  /** Another text, or another language. The same text changes nothing, so the cursor stays. */
  set(value: string, language: string): void;
  focus(): void;
  destroy(): void;
}
export interface CompareOptions { before: string; after: string; language: string; label: string }
export interface Comparison { set(o: Pick<CompareOptions, "before" | "after" | "language">): void; destroy(): void }
/**
 * An editor takes the colours and the font of the element it is put in, and makes that element as high as the code. The page says with
 * `min-height` and `max-height` how small and how large it may be.
 */
export interface CodeEditorModule {
  edit(host: HTMLElement, o: EditorOptions): CodeEditor;
  /** Two texts and what changed between them. Nobody can write in it. */
  compare(host: HTMLElement, o: CompareOptions): Comparison;
}

/** One module as the server's `describe` lists it under `browser`. */
export interface ModuleEntry { plugin: string; point: string; url: string; data?: { languages?: string[] } | null }

const loaded = new Map<string, Promise<CodeEditorModule | null>>();
const usable = (m: unknown): m is CodeEditorModule => !!m && typeof (m as CodeEditorModule).edit === "function" && typeof (m as CodeEditorModule).compare === "function";

/** The editor for this language, fetched once. None when no plugin brings one, or when it cannot be loaded; a later call tries that again. */
export function codeEditor(list: ModuleEntry[] | undefined, language: string, importer: (url: string) => Promise<{ default?: unknown }> = (u) => import(/* @vite-ignore */ u)): Promise<CodeEditorModule | null> {
  const found = list?.find((e) => e.point === POINT && e.data?.languages?.includes(language));
  if (!found) return Promise.resolve(null);
  let p = loaded.get(found.url);
  if (!p) {
    p = importer(found.url).then((m) => { if (!usable(m.default)) throw new Error(`${found.plugin} brings no editor`); return m.default; }).catch((e: unknown) => { console.warn(e); loaded.delete(found.url); return null; });
    loaded.set(found.url, p);
  }
  return p;
}
