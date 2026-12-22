import { describe, expect, it } from "vitest";
import { checkJson, prettyJson } from "../src/json";

const bad = (text: string) => { const p = checkJson(text); expect(p, text).not.toBeNull(); return p!; };

describe("checking JSON", () => {
  it("accepts every kind of value, and the spaces around it", () => {
    for (const ok of ["{}", "[]", '{"a":[1,2.5,-3e+2,true,false,null,"x\\n\\u00e9"],"b":{"c":{}}}', " \n\t[ ]\r\n", "0", '"s"', "-0.5", "1E3", "null"]) expect(checkJson(ok), ok).toBeNull();
  });
  it("says where a mistake is, by line and column from 1", () => {
    expect(bad('{"a":1,}')).toMatchObject({ line: 1, column: 7, code: "trailing-comma" });
    expect(bad('{\n  "a": 1,\n  "b" 2\n}')).toMatchObject({ line: 3, column: 7, code: "expected-colon" });
    expect(bad("[1 2]")).toMatchObject({ line: 1, column: 4, code: "expected-comma" });
    expect(bad('{"a":1} x')).toMatchObject({ line: 1, column: 9, code: "extra" });
  });
  it("tells the common habits of models apart", () => {
    expect(bad("{'a':1}")).toMatchObject({ code: "single-quote", column: 2 });
    expect(bad("{a:1}")).toMatchObject({ code: "unquoted-key", column: 2 });
    expect(bad('// note\n{"a":1}')).toMatchObject({ code: "comments", line: 1, column: 1 });
    expect(bad('{"a":1 /* x */}')).toMatchObject({ code: "comments", column: 8 });
    expect(bad("[1,]")).toMatchObject({ code: "trailing-comma", column: 3 });
    expect(bad('{"a":undefined}')).toMatchObject({ code: "unexpected-word", arg: "undefined" });
    expect(bad("[NaN]")).toMatchObject({ code: "unexpected-word", arg: "NaN" });
    expect(bad("[True]")).toMatchObject({ code: "unexpected-word", arg: "True" });
  });
  it("says when it ends too soon, and for empty text", () => {
    expect(bad('{"a":1')).toMatchObject({ code: "end", line: 1, column: 7 });
    expect(bad("[1,2")).toMatchObject({ code: "end" });
    expect(bad("")).toMatchObject({ code: "end", line: 1, column: 1 });
    expect(bad("  \n ")).toMatchObject({ code: "end" });
  });
  it("finds mistakes in strings and numbers", () => {
    expect(bad('"abc')).toMatchObject({ code: "unterminated", column: 1 });
    expect(bad('"a\\qb"')).toMatchObject({ code: "bad-escape", column: 3 });
    expect(bad('"a\\u12G4"')).toMatchObject({ code: "bad-escape" });
    expect(bad('"a\nb"')).toMatchObject({ code: "bad-char" });
    for (const n of ["01", "1.", "-", ".5", "+1", "1e", "0x10"]) expect(bad(`[${n}]`), n).toMatchObject({ code: expect.stringMatching(/bad-number|unexpected-char/) });
    expect(bad("[01]")).toMatchObject({ code: "bad-number", column: 2 });
  });
  it("reports the first mistake only", () => {
    expect(bad("{a:1,b:2,}")).toMatchObject({ code: "unquoted-key", column: 2 });
  });
});

describe("pretty-printing JSON", () => {
  it("indents by two spaces and keeps the order of keys", () => {
    expect(prettyJson('{"b":[1,2,{"c":null}],"a":"x"}')).toBe('{\n  "b": [\n    1,\n    2,\n    {\n      "c": null\n    }\n  ],\n  "a": "x"\n}');
  });
  it("keeps every number and string exactly as written", () => {
    const src = '[1.0,12345678901234567890,1e3,-0,"\\u00e9\\n","a\\/b"]';
    const out = prettyJson(src)!;
    for (const part of ["1.0", "12345678901234567890", "1e3", "-0", '"\\u00e9\\n"', '"a\\/b"']) expect(out).toContain(part);
  });
  it("keeps empty objects and arrays on one line", () => {
    expect(prettyJson('{"a":{},"b":[]}')).toBe('{\n  "a": {},\n  "b": []\n}');
    expect(prettyJson("[]")).toBe("[]");
  });
  it("gives nothing for JSON that is not valid, and doing it twice is doing it once", () => {
    expect(prettyJson('{"a":1,}')).toBeNull();
    const once = prettyJson('{"a":[1,2]}')!;
    expect(prettyJson(once)).toBe(once);
  });
});
