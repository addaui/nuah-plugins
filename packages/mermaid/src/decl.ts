// SPDX-License-Identifier: Apache-2.0
/** What this plugin declares to editor.element (also written to its crate's kinds.json by the build). Only types are imported, so the build can read it. */
import type { ElementKindDecl } from "@nuah/editor-core";

export const KIND = "@nuah/mermaid/diagram";
/** `page` is drawn light on a light page and dark on a dark one; the others are Mermaid's own, and stay what they are. */
export const THEMES = ["page", "default", "dark", "neutral", "forest"] as const;
const NAMES: Record<(typeof THEMES)[number], { en: string; ar: string }> = {
  page: { en: "Like the page", ar: "مثل الصفحة" }, default: { en: "Light", ar: "فاتح" }, dark: { en: "Dark", ar: "داكن" }, neutral: { en: "Grey", ar: "رمادي" }, forest: { en: "Green", ar: "أخضر" },
};
export const DECL: ElementKindDecl = {
  kind: KIND, version: 1, shape: "card", placement: "block", label: { en: "Diagram", ar: "مخطط" }, icon: "flow", group: "media",
  keywords: "mermaid flowchart sequence chart graph", state: "text", accepts: [".mmd", ".mermaid", "text/vnd.mermaid"],
  schema: { type: "object", properties: { theme: { enum: [...THEMES] }, source: { type: "string", maxLength: 100000, description: "The diagram, on a page that is not live" } } },
  input: { content: "source", fallback: "source", schema: { type: "object", required: ["source"], additionalProperties: false, properties: {
    source: { type: "string", maxLength: 100000, description: "The diagram in Mermaid's language (flowchart, sequenceDiagram, ...)" },
    theme: { enum: [...THEMES], description: "How it is drawn; page (the usual) follows the page, light or dark" } } } },
  options: [{ id: "theme", type: "choice", pinned: true, inherit: true, default: "page", label: { en: "Theme", ar: "النمط" }, choices: THEMES.map((t) => ({ value: t, label: NAMES[t] })) }],
};
