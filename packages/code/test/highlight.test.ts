import { describe, expect, it } from "vitest";
import { highlight } from "../src/highlight";

const text = (lines: { segs: { t: string }[] }[]) => lines.map((l) => l.segs.map((s) => s.t).join("")).join("\n");

describe("colouring code", () => {
  it("returns lines of pieces that name what each piece is, and no HTML", async () => {
    const r = await highlight("const a = 'x';", "js");
    expect(r.language).toBe("javascript");
    expect(r.lines).toHaveLength(1);
    const segs = r.lines[0]!.segs;
    expect(segs.find((s) => s.t === "const")?.c).toBe("k");
    expect(segs.find((s) => s.t === "'x'")?.c).toBe("s");
    expect(text(r.lines)).toBe("const a = 'x';");
  });
  it("splits a piece that runs over several lines, on each line", async () => {
    const r = await highlight("/* one\ntwo */\nlet a;", "js");
    expect(r.lines).toHaveLength(3);
    expect(r.lines[0]!.segs.every((s) => s.c === "c")).toBe(true);
    expect(r.lines[1]!.segs[0]!.c).toBe("c");
    expect(r.lines[2]!.segs[0]!.c).toBe("k");
  });
  it("gives back the characters it was given, such as < and &", async () => {
    const code = 'if (a < b && "c" > d) {}';
    expect(text((await highlight(code, "js")).lines)).toBe(code);
    expect(text((await highlight("<p>&amp;</p>", "html")).lines)).toBe("<p>&amp;</p>");
  });
  it("keeps every line, empty ones and a last one that is empty", async () => {
    const code = "a\n\nb\n";
    expect((await highlight(code, "python")).lines).toHaveLength(4);
    expect(text((await highlight(code, "python")).lines)).toBe(code);
  });
  it("knows common names for a language, and shows a language it does not know as plain text", async () => {
    for (const [name, want] of [["ts", "typescript"], ["sh", "bash"], ["py", "python"], ["c++", "cpp"], ["yml", "yaml"], ["rs", "rust"]] as const) {
      expect((await highlight("x", name)).language).toBe(want);
    }
    const r = await highlight("who knows", "klingon");
    expect(r.language).toBe("text");
    expect(r.lines[0]!.segs).toEqual([{ t: "who knows" }]);
  });
  it("guesses the language when there is none, and says plain text when it cannot tell", async () => {
    const r = await highlight("def add(a, b):\n    return a + b\n\nprint(add(1, 2))", "");
    expect(r.language).toBe("python");
    expect((await highlight("hello there my friend", "")).language).toBe("text");
  });
  it("marks the added and removed lines of a diff", async () => {
    const r = await highlight("@@ -1 +1 @@\n-old\n+new\n same", "diff");
    expect(r.lines.map((l) => l.diff)).toEqual([undefined, "del", "add", undefined]);
  });
});
