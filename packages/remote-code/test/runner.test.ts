// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import { AGAIN, makeRunner } from "../src/index";

AGAIN.ms = 1;
const end = { ok: true, stdout: "hello\n", stderr: "", files: [{ name: "chart.png", type: "image/png", data: btoa("\x89PNG") }], ms: 230 };

function runner(answers: unknown[], lang = "en") {
  const calls: [string, unknown][] = [], stages: string[] = [];
  const run = makeRunner(async (op, input) => {
    calls.push([op, input]);
    const a = answers.shift();
    if (a instanceof Error) throw a;
    return a;
  }, () => lang);
  return { calls, stages, go: () => run({ language: "python", source: "print('hello')" }, (r) => stages.push(r.stage)) };
}

describe("the runner", () => {
  it("text_and_pictures_come_back", async () => {
    const r = runner([{ connection: "c", run: "1", result: end }]);
    const got = await r.go();
    expect(got).toMatchObject({ ok: true, stdout: "hello\n", ms: 230 });
    expect([...got.files[0]!.bytes]).toEqual([0x89, 0x50, 0x4e, 0x47]);
    expect(r.calls).toEqual([["remote_code.run", { language: "python", source: "print('hello')" }]]);
    expect(r.stages).toEqual(["running"]);
  });

  it("a_long_run_is_followed_to_its_end_and_begun_once", async () => {
    const r = runner([{ connection: "c", run: "1" }, { connection: "c", run: "1" }, { connection: "c", run: "1", result: end }]);
    expect((await r.go()).stdout).toBe("hello\n");
    expect(r.calls.slice(1)).toEqual([["remote_code.look", { connection: "c", run: "1" }], ["remote_code.look", { connection: "c", run: "1" }]]);
  });

  it("a_line_that_breaks_once_does_not_lose_the_run", async () => {
    const r = runner([{ connection: "c", run: "1" }, new Error("offline"), { connection: "c", run: "1", result: end }]);
    expect((await r.go()).ok).toBe(true);
    expect(r.calls.filter(([op]) => op === "remote_code.run")).toHaveLength(1);
  });

  it("without_a_connection_it_says_what_to_do_in_the_persons_language", async () => {
    const none = () => Object.assign(new Error("Connect a place that runs code in Settings"), { reason: "remote_code.not_connected" });
    await expect(runner([none()]).go()).rejects.toThrow("Connect a place that runs code in Settings");
    await expect(runner([none()], "ar").go()).rejects.toThrow("الإعدادات");
  });
});
