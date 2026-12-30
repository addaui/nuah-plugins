// SPDX-License-Identifier: Apache-2.0
/** What this plugin declares to editor.element (also written to its crate's kinds.json by the build). Only types are imported, so the build can read it. */
import type { ElementKindDecl } from "@nuah/editor-core";

export const PLUGIN = "@nuah/editor-image";
export const KIND = `${PLUGIN}/image`;
export const WIDTH = { min: 25, max: 100 };
/** No SVG: it is a program as much as a picture. */
export const ACCEPTS = ["image/png", "image/jpeg", "image/gif", "image/webp", ".png", ".jpg", ".jpeg", ".gif", ".webp"];
const properties = {
  file: { type: "string", maxLength: 200, description: "The id of the picture's file" },
  alt: { type: "string", maxLength: 2000, description: "What it shows, for who cannot see it" },
  caption: { type: "string", maxLength: 2000, description: "A line shown under it" },
  width: { type: "integer", minimum: WIDTH.min, maximum: WIDTH.max, description: "Percent of the page's width; as large as it is when left out" },
};
export const DECL: ElementKindDecl = {
  kind: KIND, version: 1, shape: "card", placement: "block", label: { en: "Picture" }, icon: "image", group: "media", keywords: "image photo upload", accepts: ACCEPTS,
  schema: { type: "object", properties },
  input: { fallback: "alt", schema: { type: "object", required: ["file"], additionalProperties: false, properties } },
};
