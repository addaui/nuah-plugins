// SPDX-License-Identifier: Apache-2.0
/** Everything of Loro, in the one file that names it: built as `live.js` beside `host.js`, and loaded when a page is live. */
import * as crdt from "loro-crdt";
import * as pm from "loro-prosemirror";
import { setShared } from "@nuah/browser-kit";

export { crdt, pm };
/** What element modules may ask for on a live page (ADR 0095). */
export const share = () => setShared({ "loro-prosemirror": pm });
