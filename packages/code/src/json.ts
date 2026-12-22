/** A mistake in some JSON: where it is (from 1) and what kind it is. The words for it belong to the page that shows it. */
export interface Problem { line: number; column: number; code: ProblemCode; arg?: string }
export type ProblemCode =
  | "end" | "extra" | "comments" | "trailing-comma" | "single-quote" | "unquoted-key" | "expected-key" | "expected-colon" | "expected-comma"
  | "unterminated" | "bad-escape" | "bad-char" | "bad-number" | "unexpected-word" | "unexpected-char" | "syntax";

type Node = { k: "obj"; items: { key: string; value: Node }[] } | { k: "arr"; items: Node[] } | { k: "lit"; raw: string };
class Fail extends Error { constructor(readonly pos: number, readonly code: ProblemCode, readonly arg?: string) { super(code); } }

/** Strict JSON, read by hand so the place of a mistake is the same in every browser. Comments and trailing commas are named as what they are. */
function parse(text: string): Node {
  let i = 0;
  const ws = () => {
    for (;;) {
      const c = text[i];
      if (c === " " || c === "\t" || c === "\n" || c === "\r") i++;
      else if (c === "/" && (text[i + 1] === "/" || text[i + 1] === "*")) throw new Fail(i, "comments");
      else return;
    }
  };
  const word = () => { const m = /^[A-Za-z_$][\w$]*/.exec(text.slice(i)); return m ? m[0] : ""; };
  const string = (): string => {
    const start = i++;
    for (;;) {
      const c = text[i];
      if (c === undefined) throw new Fail(start, "unterminated");
      if (c === '"') { i++; return text.slice(start, i); }
      if (c < " ") throw new Fail(i, "bad-char");
      if (c === "\\") {
        const e = text[i + 1];
        if (e !== undefined && '"\\/bfnrt'.includes(e)) i += 2;
        else if (e === "u" && /^[0-9a-fA-F]{4}/.test(text.slice(i + 2, i + 6))) i += 6;
        else throw new Fail(i, "bad-escape");
      } else i++;
    }
  };
  const value = (): Node => {
    ws();
    const c = text[i];
    if (c === undefined) throw new Fail(i, "end");
    if (c === "{") return object();
    if (c === "[") return array();
    if (c === '"') return { k: "lit", raw: string() };
    if (c === "'") throw new Fail(i, "single-quote");
    if (c === "-" || (c >= "0" && c <= "9")) {
      const m = /^-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?/.exec(text.slice(i));
      const after = m ? text[i + m[0].length] : undefined;
      if (!m || (after !== undefined && /[\d.\w]/.test(after))) throw new Fail(i, "bad-number");
      i += m[0].length;
      return { k: "lit", raw: m[0] };
    }
    const w = word();
    if (w) {
      if (w === "true" || w === "false" || w === "null") { i += w.length; return { k: "lit", raw: w }; }
      throw new Fail(i, "unexpected-word", w);
    }
    throw new Fail(i, "unexpected-char", c);
  };
  const object = (): Node => {
    i++;
    const items: { key: string; value: Node }[] = [];
    ws();
    if (text[i] === "}") { i++; return { k: "obj", items }; }
    for (;;) {
      ws();
      const c = text[i];
      if (c === undefined) throw new Fail(i, "end");
      if (c !== '"') throw new Fail(i, c === "'" ? "single-quote" : /[A-Za-z_$\d]/.test(c) ? "unquoted-key" : "expected-key");
      const key = string();
      ws();
      if (text[i] === undefined) throw new Fail(i, "end");
      if (text[i] !== ":") throw new Fail(i, "expected-colon");
      i++;
      items.push({ key, value: value() });
      ws();
      const d = text[i];
      if (d === undefined) throw new Fail(i, "end");
      if (d === "}") { i++; return { k: "obj", items }; }
      if (d !== ",") throw new Fail(i, "expected-comma");
      const comma = i++;
      ws();
      if (text[i] === "}") throw new Fail(comma, "trailing-comma");
    }
  };
  const array = (): Node => {
    i++;
    const items: Node[] = [];
    ws();
    if (text[i] === "]") { i++; return { k: "arr", items }; }
    for (;;) {
      items.push(value());
      ws();
      const d = text[i];
      if (d === undefined) throw new Fail(i, "end");
      if (d === "]") { i++; return { k: "arr", items }; }
      if (d !== ",") throw new Fail(i, "expected-comma");
      const comma = i++;
      ws();
      if (text[i] === "]") throw new Fail(comma, "trailing-comma");
    }
  };
  const root = value();
  ws();
  if (i < text.length) throw new Fail(i, "extra");
  return root;
}

const where = (text: string, pos: number) => {
  const before = text.slice(0, pos).split("\n");
  return { line: before.length, column: before[before.length - 1]!.length + 1 };
};

/** The first mistake in some JSON, or null when it is valid. */
export function checkJson(text: string): Problem | null {
  try { parse(text); return null; } catch (e) {
    if (!(e instanceof Fail)) throw e;
    return { ...where(text, e.pos), code: e.code, ...(e.arg ? { arg: e.arg } : {}) };
  }
}

const print = (n: Node, depth: number): string => {
  const pad = "  ".repeat(depth + 1), end = "  ".repeat(depth);
  if (n.k === "lit") return n.raw;
  if (n.k === "arr") return n.items.length ? `[\n${n.items.map((x) => pad + print(x, depth + 1)).join(",\n")}\n${end}]` : "[]";
  return n.items.length ? `{\n${n.items.map((x) => `${pad}${x.key}: ${print(x.value, depth + 1)}`).join(",\n")}\n${end}}` : "{}";
};

/** JSON laid out with two-space indents. Numbers and strings stay exactly as written. Nothing for JSON that is not valid. */
export function prettyJson(text: string): string | null {
  try { return print(parse(text), 0); } catch (e) { if (e instanceof Fail) return null; throw e; }
}
