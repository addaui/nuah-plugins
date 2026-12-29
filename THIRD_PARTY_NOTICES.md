# Third-party notices

The plugins in this repository are under the [Apache License 2.0](LICENSE). Some ship the following material, which keeps its own license. Credit goes to the people who made it, whether or not the license asks for it.

## 3D avatars (`crates/nuah-avatar-pixijs3d/browser`)

The built module carries the npm packages `pixi.js` 8.23.0 and `@pixi/3d` 0.1.0 (https://pixijs.com), both MIT. Their license texts are in `crates/nuah-avatar-pixijs3d/browser/LICENSES.txt`.

## Code editor (`crates/nuah-monaco/browser`)

The built module carries parts of the npm package `monaco-editor` 0.58.0 (https://github.com/microsoft/monaco-editor), MIT, (c) Microsoft Corporation, with its icon font. At build time the places where it writes inline styles are changed (`packages/monaco/rewrite.ts`). The license text is in `crates/nuah-monaco/browser/LICENSE-monaco.txt`.

## Service logos (`crates/nuah-brands/catalogue.json`)

No logo is shipped. The catalogue names icons of **theSVG** (https://github.com/glincker/thesvg, release 4.0.20) with the license that release states for each; an instance fetches one when it is first shown. Only icons whose license allows an unmodified copy to be kept are listed. The logos themselves belong to their owners.

## Emoji font (`crates/nuah-emoji/assets/twemoji.woff2`)

| What | Who | License |
|---|---|---|
| The **Twemoji** artwork | Twitter, Inc. and other contributors; the artwork since version 14 is maintained by the community at https://github.com/jdecked/twemoji | Graphics: CC-BY 4.0 (https://creativecommons.org/licenses/by/4.0/). Credit: "Twemoji, © Twitter, Inc. and other contributors, licensed CC-BY 4.0". |
| The **COLR/CPAL font build** of Twemoji (`twemoji.woff2`, from the npm package `twemoji-colr-font` 15.0.3) | Tilman Vatteroth (https://github.com/mrdrogdrog/twemoji-color-font), made with the `twemoji-colr` tooling from Mozilla (https://github.com/mozilla/twemoji-colr) | SIL Open Font License 1.1. The license text is in `crates/nuah-emoji/assets/LICENSE-twemoji-colr-font.txt`. |

The font file is unchanged. It is served to a person only when they choose the "Twemoji" emoji set.

## Emoji names and search words (`crates/nuah-emoji/assets/catalog.en.json`)

Built by `crates/nuah-emoji/tools/build-catalog.py` from the npm package `emojibase-data` 18.0.0.

| What | Who | License |
|---|---|---|
| **Emojibase** data | Miles Johnson (https://github.com/milesj/emojibase) | MIT. The license text is in `crates/nuah-emoji/assets/LICENSE-emojibase.txt`. |
| The Unicode emoji data and CLDR annotations that Emojibase is built from | Unicode, Inc. (https://www.unicode.org/license.txt) | Unicode License v3 |

## Language logos (`packages/code/src/logos.ts`)

Drawings of programming-language logos taken, as plain shapes, from the npm package `devicon` 2.18.0.

| What | Who | License |
|---|---|---|
| **Devicon** language logos (the "plain" and "original" drawings) | konpa and contributors (https://github.com/devicons/devicon) | MIT, (c) 2015 konpa. The license text is in `packages/code/LICENSE-devicon.txt`. The logos themselves belong to their projects. |

## Code colouring (`packages/code`, a dependency)

The npm package `highlight.js` 11.12.0 (https://highlightjs.org), BSD-3-Clause, (c) Ivan Sagalaev and contributors, is installed as a dependency and is not copied. The same holds for the npm package `prettier` 3.10.1 (https://prettier.io), MIT, (c) James Long and contributors, which lays code out in `packages/code`.
