// SPDX-License-Identifier: Apache-2.0
/** Tables that come from other programs made into ones we can keep, and ours as Markdown for a copy as plain text. */
import type { Node as PmNode, Slice } from "prosemirror-model";

const BLOCKS = "p,div,h1,h2,h3,h4,h5,h6,ul,ol,li,pre,blockquote,table,tbody,thead,tfoot,tr,td,th";

/** The tables of a pasted page: merged cells split (the words stay in the first), a header only in the first row, only words in a cell. */
export function cleanTables(html: string): string {
  if (!/<table/i.test(html)) return html;
  const doc = new DOMParser().parseFromString(html, "text/html");
  for (const table of [...doc.querySelectorAll("table")].filter((t) => !t.parentElement?.closest("table"))) {
    const grid: (HTMLElement | null)[][] = [];
    [...table.rows].forEach((tr, r) => {
      const row = (grid[r] ??= []);
      let c = 0;
      for (const cell of [...tr.cells]) {
        while (row[c]) c++;
        for (let y = 0; y < Math.max(1, Math.min(cell.rowSpan, table.rows.length - r)); y++) {
          for (let x = 0; x < Math.max(1, cell.colSpan); x++) (grid[r + y] ??= [])[c + x] = y || x ? doc.createElement("td") : cell;
        }
      }
    });
    const width = Math.max(1, ...grid.map((r) => r.length));
    const header = !!grid[0]?.some((c) => c?.tagName === "TH");
    const body = doc.createElement("tbody");
    grid.forEach((row, r) => {
      const tr = body.appendChild(doc.createElement("tr"));
      for (let c = 0; c < width; c++) {
        const from = row[c], cell = tr.appendChild(doc.createElement(header && r === 0 ? "th" : "td"));
        const side = from?.style.textAlign || from?.getAttribute("align");
        if (side) cell.style.textAlign = side;
        if (from) cell.append(...from.childNodes);
        flatten(cell);
      }
    });
    const clean = doc.createElement("table");
    clean.append(body);
    table.replaceWith(clean);
  }
  return doc.body.innerHTML;
}

/** Paragraphs and lists in a cell become lines. */
function flatten(cell: HTMLElement) {
  for (;;) {
    const b = cell.querySelector(BLOCKS);
    if (!b) return;
    const before = cell.ownerDocument.createRange();
    before.setStart(cell, 0); before.setEndBefore(b);
    if (before.toString().trim()) b.before(cell.ownerDocument.createElement("br"));
    const after = b.nextSibling;
    if (after?.nodeType === 3 && after.textContent?.trim()) b.after(cell.ownerDocument.createElement("br"));
    b.replaceWith(...b.childNodes);
  }
}

const MARKS: Record<string, string> = { bold: "**", italic: "*", strike: "~~", highlight: "==" };
function words(cell: PmNode): string {
  let out = "";
  cell.forEach((n) => {
    if (n.type.name === "hardBreak") { out += "<br>"; return; }
    let t = n.isText ? n.text! : n.textContent;
    const has = (m: string) => n.marks.find((x) => x.type.name === m);
    t = has("code") ? `\`${t}\`` : t;
    for (const [m, s] of Object.entries(MARKS)) if (has(m) && t.trim()) t = t.replace(/^(\s*)([\s\S]*?)(\s*)$/, `$1${s}$2${s}$3`);
    if (has("link")) t = `[${t}](${has("link")!.attrs.href})`;
    out += t.replace(/\|/g, "\\|");
  });
  return out;
}

/** A copy that holds a table (more than the words of one cell) as Markdown; else nothing, and the editor's own way is used. */
export function markdownOf(slice: Slice): string {
  const line = (row: PmNode) => `| ${row.content.content.map(words).join(" | ")} |`;
  const table = (rows: readonly PmNode[]) => {
    const first = rows[0]!, sides = first.content.content.map((c) => ({ left: ":---", center: ":---:", right: "---:" })[c.attrs.align as string] ?? "---");
    return [line(first), `| ${sides.join(" | ")} |`, ...rows.slice(1).map(line)].join("\n");
  };
  const many = (rows: readonly PmNode[]) => rows.length > 1 || (rows[0]?.childCount ?? 0) > 1;
  const kids = slice.content.content;
  if (kids.length && kids.every((n) => n.type.name === "tableRow")) return many(kids) ? table(kids) : "";
  if (!kids.some((n) => n.type.name === "table" && many(n.content.content))) return "";
  return kids.map((n) => (n.type.name === "table" ? table(n.content.content) : n.textBetween(0, n.content.size, "\n", (l) => (l.type.name === "hardBreak" ? "\n" : "")))).join("\n\n");
}
