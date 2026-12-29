// SPDX-License-Identifier: Apache-2.0
import { expect, test, vi } from "vitest";
import { codeEditor, POINT } from "../src/index";

const entry = (url: string, languages: string[], point = POINT) => ({ plugin: "@t/ed", point, url, data: { languages } });
const good = { edit: () => ({}) as never, compare: () => ({}) as never };

test("the first editor that knows the language is fetched once", async () => {
  const get = vi.fn(async () => ({ default: good }));
  const list = [entry("/x.js", ["python"], "other.point"), entry("/a.js", ["rust"]), entry("/b.js", ["python"])];
  expect(await codeEditor(list, "python", get)).toBe(good);
  expect(await codeEditor(list, "python", get)).toBe(good);
  expect(get.mock.calls).toEqual([["/b.js"]]);
});

test("without an editor, or with one that cannot be used, there is none, and it is tried again", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  expect(await codeEditor(undefined, "python")).toBeNull();
  expect(await codeEditor([entry("/c.js", ["rust"])], "python")).toBeNull();
  const get = vi.fn().mockRejectedValueOnce(new Error("away")).mockResolvedValueOnce({ default: {} }).mockResolvedValue({ default: good });
  const list = [entry("/d.js", ["python"])];
  expect([await codeEditor(list, "python", get), await codeEditor(list, "python", get), await codeEditor(list, "python", get)]).toEqual([null, null, good]);
});
