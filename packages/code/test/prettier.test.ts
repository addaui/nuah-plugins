import { describe, expect, it } from "vitest";
import { run, handles } from "../src/prettier-core";

describe("laying code out with Prettier (ADR 0204)", () => {
  it("lays out JavaScript, TypeScript, CSS, SCSS, YAML, HTML and Markdown", async () => {
    expect(await run("javascript", "const a={b:1}")).toEqual({ formatted: "const a = { b: 1 };" });
    expect(await run("typescript", "let x:number=1")).toEqual({ formatted: "let x: number = 1;" });
    expect(await run("css", "a{color:red}")).toEqual({ formatted: "a {\n  color: red;\n}" });
    expect(await run("scss", ".a{.b{c:d}}")).toEqual({ formatted: ".a {\n  .b {\n    c: d;\n  }\n}" });
    expect(await run("yaml", "a:   1\nb: [1,2]")).toEqual({ formatted: "a: 1\nb: [1, 2]" });
    expect(await run("html", "<div><p>hi</p></div>")).toEqual({ formatted: "<div><p>hi</p></div>" });
    expect(await run("markdown", "*  a\n*  b")).toEqual({ formatted: "- a\n- b" });
  });
  it("knows the common names of those languages", async () => {
    for (const name of ["js", "jsx", "mjs", "ts", "tsx", "css", "scss", "yml", "yaml", "md", "html", "htm"]) expect(handles(name), name).toBe(true);
    expect(handles("vue")).toBe(false);
    expect(handles("python")).toBe(false);
    expect(handles("json")).toBe(false);
    expect((await run("jsx", "const a=<div className='x'>hi</div>"))?.formatted).toBe('const a = <div className="x">hi</div>;');
    expect((await run("tsx", "const a:number=1;const b=<b>{a}</b>"))?.formatted).toContain("const a: number = 1;");
  });
  it("says where a mistake is, in one line, for each language", async () => {
    const js = await run("javascript", "const = ;");
    expect(js).toMatchObject({ problem: { line: 1, code: "syntax" } });
    expect(js!.problem!.arg).not.toContain("\n");
    expect(js!.formatted).toBeUndefined();
    expect(await run("typescript", "let x: = 1")).toMatchObject({ problem: { code: "syntax", line: 1 } });
    expect(await run("css", "a{color:red;;}\nb{")).toMatchObject({ problem: { code: "syntax", line: 2 } });
    expect(await run("yaml", "a: [1,\nb: 2")).toMatchObject({ problem: { code: "syntax" } });
    const multi = await run("javascript", "let a = 1;\nlet b = ;");
    expect(multi!.problem).toMatchObject({ line: 2, code: "syntax" });
  });
  it("gives code that is already laid out back as it is, and doing it twice is doing it once", async () => {
    const once = (await run("javascript", "if(a){b()}else{c()}"))!.formatted!;
    expect((await run("javascript", once))!.formatted).toBe(once);
  });
  it("keeps a line comment and a blank line, and puts no final blank line", async () => {
    expect((await run("javascript", "// note\n\nlet a = 1\n\n\n"))!.formatted).toBe("// note\n\nlet a = 1;");
  });
  it("gives nothing for a language it does not do, and for code that is too long", async () => {
    expect(await run("python", "x = 1")).toBeNull();
    expect(await run("javascript", "a;\n".repeat(120_000))).toBeNull();
  });
});
