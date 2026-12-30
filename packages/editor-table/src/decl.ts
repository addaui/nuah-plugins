// SPDX-License-Identifier: Apache-2.0
/** What this plugin declares to editor.element (also written to its crate's kinds.json by the build). Only types are imported, so the build can read it. */
import type { ElementKindDecl } from "@nuah/editor-core";

export const PLUGIN = "@nuah/editor-table";
export const KIND = `${PLUGIN}/table`;
export const DECL: ElementKindDecl = {
  kind: KIND, version: 1, shape: "content", placement: "block", label: { en: "Table" }, group: "layout", icon: "table", keywords: "grid rows columns",
  nodes: ["table", "tableRow", "tableHeader", "tableCell"],
};
