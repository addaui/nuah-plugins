// SPDX-License-Identifier: Apache-2.0
/**
 * @nuah/monaco: Monaco, the editor of VS Code, for the point `code_editor.editor`. It edits and it compares two texts. It does not check
 * code against types: that would need the packages of the code, which are not in the page.
 */
import { onPageTurn, pageIsDark } from "@nuah/browser-kit/page";
import type { CodeEditorModule } from "@nuah/code-editor";
import * as monaco from "monaco-editor/editor/editor.api.js";
import "./parts";
import { behind, hex } from "./colours";

declare global { interface Window { MonacoEnvironment?: monaco.Environment } }
window.MonacoEnvironment = { getWorker: () => new Worker(new URL("./editor.worker.js", import.meta.url), { type: "module", name: "code-editor" }) };

/** Its own rules, from beside this file. Code is measured when an editor is made, so they are there before the module is. */
await new Promise<void>((resolve, reject) => {
  const link = Object.assign(document.createElement("link"), { rel: "stylesheet", href: new URL("./index.css", import.meta.url).href, onload: () => resolve(), onerror: () => reject(new Error("the editor's rules cannot be loaded")) });
  document.head.append(link);
});

/** Monaco has one theme for the whole page: that of the last element an editor was put in. */
function dress(host: HTMLElement) {
  const dark = pageIsDark(host), css = getComputedStyle(host), paper = behind(host), ink = hex(css.color);
  const line = hex(css.borderTopColor);
  monaco.editor.defineTheme("page", {
    base: dark ? "vs-dark" : "vs", inherit: true, rules: [],
    colors: { "editor.background": paper, "editorGutter.background": paper, "diffEditor.unchangedRegionBackground": paper, ...(ink ? { "editor.foreground": ink } : {}), ...(line ? { "diffEditor.border": line, "editorWidget.border": line } : {}), focusBorder: "#00000000" },
  });
  monaco.editor.setTheme("page");
}
const shared = (host: HTMLElement) => {
  const css = getComputedStyle(host), size = parseFloat(css.fontSize) || 13;
  return {
    automaticLayout: true, fontFamily: css.fontFamily, fontSize: size, lineHeight: Math.round(size * 1.6), minimap: { enabled: false }, scrollBeyondLastLine: false, overviewRulerLanes: 0, renderLineHighlight: "line",
    lineNumbersMinChars: 3, padding: { top: 8, bottom: 8 }, wordWrap: "on", scrollbar: { alwaysConsumeMouseWheel: false, verticalScrollbarSize: 10, horizontalScrollbarSize: 10 }, stickyScroll: { enabled: false }, tabSize: 4, contextmenu: true,
    quickSuggestions: false, suggestOnTriggerCharacters: false,
  } satisfies monaco.editor.IEditorOptions & monaco.editor.IGlobalEditorOptions;
};
/** As high as the code; the page's `min-height` and `max-height` hold it. */
const fit = (host: HTMLElement, e: monaco.editor.ICodeEditor) => {
  const grow = () => { host.style.height = `${e.getContentHeight() + 2}px`; };
  grow();
  return e.onDidContentSizeChange(grow);
};
const turned = (host: HTMLElement) => onPageTurn(() => requestAnimationFrame(() => { if (host.isConnected) dress(host); }));

const editor: CodeEditorModule = {
  edit(host, o) {
    dress(host);
    const e = monaco.editor.create(host, { ...shared(host), value: o.value, language: o.language, ariaLabel: o.label, readOnly: o.readOnly ?? false, domReadOnly: o.readOnly ?? false });
    let quiet = false;
    e.onDidChangeModelContent(() => { if (!quiet) o.onChange?.(e.getValue()); });
    if (o.onSubmit) e.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, () => o.onSubmit!());
    const size = fit(host, e), off = turned(host);
    return {
      set(value, language) {
        const m = e.getModel()!;
        if (m.getLanguageId() !== language) monaco.editor.setModelLanguage(m, language);
        if (m.getValue() !== value) { quiet = true; m.setValue(value); quiet = false; }
      },
      focus: () => e.focus(),
      destroy() { off(); size.dispose(); const m = e.getModel(); e.dispose(); m?.dispose(); },
    };
  },
  compare(host, o) {
    dress(host);
    const d = monaco.editor.createDiffEditor(host, { ...shared(host), readOnly: true, originalEditable: false, domReadOnly: true, originalAriaLabel: o.label, modifiedAriaLabel: o.label, renderSideBySide: true, renderSideBySideInlineBreakpoint: 700, hideUnchangedRegions: { enabled: true }, renderOverviewRuler: false, renderMarginRevertIcon: false, renderGutterMenu: false });
    let models: monaco.editor.ITextModel[] = [];
    const set = ({ before, after, language }: { before: string; after: string; language: string }) => {
      const old = models;
      models = [before, after].map((t) => monaco.editor.createModel(t, language));
      d.setModel({ original: models[0]!, modified: models[1]! });
      old.forEach((m) => m.dispose());
    };
    set(o);
    const both = [d.getOriginalEditor(), d.getModifiedEditor()];
    const grow = () => { host.style.height = `${Math.max(...both.map((e) => e.getContentHeight())) + 2}px`; };
    grow();
    const sizes = [...both.map((e) => e.onDidContentSizeChange(grow)), d.onDidUpdateDiff(grow)], off = turned(host);
    return { set, destroy() { off(); sizes.forEach((s) => s.dispose()); d.dispose(); models.forEach((m) => m.dispose()); } };
  },
};
export default editor;
