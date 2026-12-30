// SPDX-License-Identifier: Apache-2.0
/** Loro, when a page is live. A page that is not live never loads it (a document kept as JSON: nothing of it is shared while written). */
import type * as Kit from "./live-kit";

let loaded: typeof Kit | null = null;
let loading: Promise<typeof Kit> | null = null;

export const loadLive = (): Promise<typeof Kit> => {
  loading ??= import("./live-kit").then((m) => (loaded = m));
  loading.catch(() => { loading = null; });
  return loading;
};
export function kit(): typeof Kit {
  if (!loaded) throw new Error("live is not loaded");
  return loaded;
}
